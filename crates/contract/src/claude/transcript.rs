//! A session's transcript: the file Claude writes one JSON row to a line of,
//! from the session's beginning, under the transcripts as
//! `<project directory>/<session id>.jsonl`.
//!
//! A Follow finds the transcript, waits on the kernel until it is longer than
//! the offset read so far, reads to the last whole line, reads each row into a
//! row type of this module's own, tells the events the rows mean, and drops
//! the rows.

use harness::{Event, Offset, Tokens};
use rustix::fs::inotify;
use serde::Deserialize;
use serde_json::Value;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

/// How many directories below the transcripts a transcript lies: the
/// project's.
const DEPTH: usize = 1;

/// What a transcript told, from an offset: the events its new rows mean, and
/// the offset after the last whole line read.
#[derive(Debug, PartialEq, Eq)]
pub struct Followed {
    pub events: Vec<Event>,
    pub offset: Offset,
}

/// One row of a transcript, as far as the Nexus reads it.
#[derive(Deserialize)]
struct Row {
    #[serde(rename = "type")]
    kind: Option<String>,
    #[serde(rename = "isSidechain")]
    sidechain: Option<bool>,
    subtype: Option<String>,
    #[serde(rename = "preventedContinuation")]
    prevented_continuation: Option<bool>,
    #[serde(rename = "turnPosition")]
    turn_position: Option<Value>,
    message: Option<Value>,
}

/// What an assistant row counts: the tokens of the request it answered.
#[derive(Deserialize)]
struct Usage {
    input_tokens: Option<i64>,
    cache_creation_input_tokens: Option<i64>,
    cache_read_input_tokens: Option<i64>,
}

impl Usage {
    fn tokens(&self) -> Tokens {
        Tokens(
            self.input_tokens.unwrap_or(0)
                + self.cache_creation_input_tokens.unwrap_or(0)
                + self.cache_read_input_tokens.unwrap_or(0),
        )
    }
}

impl Row {
    /// The row a line is, or none for a line that is no row of a transcript.
    fn read(line: &str) -> Option<Self> {
        serde_json::from_str(line).ok()
    }

    /// Whether the user row is the one Claude writes when a request is
    /// interrupted: a text that opens with the interruption's own words.
    fn interrupted(&self) -> bool {
        const OPENING: &str = "[Request interrupted by user";
        let Some(content) = self
            .message
            .as_ref()
            .and_then(|message| message.get("content"))
        else {
            return false;
        };
        match content {
            Value::String(text) => text.starts_with(OPENING),
            Value::Array(items) => items.iter().any(|item| {
                item.get("text")
                    .and_then(Value::as_str)
                    .is_some_and(|text| text.starts_with(OPENING))
            }),
            _ => false,
        }
    }

    /// The tokens of an assistant row's usage, where it has one.
    fn usage(&self) -> Option<Tokens> {
        let usage = self.message.as_ref()?.get("usage")?;
        serde_json::from_value::<Usage>(usage.clone())
            .ok()
            .map(|usage| usage.tokens())
    }

    /// The event the row means, if it means one. A row of a side chain is
    /// not the main thread's, and means none.
    fn event(self) -> Option<Event> {
        if self.sidechain == Some(true) {
            return None;
        }
        match self.kind.as_deref()? {
            "user" if self.interrupted() => Some(Event::Interrupted),
            "user"
                if self
                    .turn_position
                    .as_ref()
                    .is_some_and(|position| !position.is_null()) =>
            {
                Some(Event::PromptSubmitted)
            }
            "system"
                if self.subtype.as_deref() == Some("stop_hook_summary")
                    && self.prevented_continuation == Some(false) =>
            {
                Some(Event::TurnEnded)
            }
            "assistant" => self.usage().map(Event::ContextSize),
            _ => None,
        }
    }
}

/// The events the lines of a transcript mean, in order.
pub fn events(lines: &str) -> Vec<Event> {
    lines
        .lines()
        .filter_map(Row::read)
        .filter_map(Row::event)
        .collect()
}

/// The directories that lie under `root`, `depth` levels down at most, and
/// `root` itself.
fn tree(root: &Path, depth: usize) -> Vec<PathBuf> {
    let mut directories = vec![root.to_path_buf()];
    if depth > 0 {
        if let Ok(entries) = std::fs::read_dir(root) {
            for entry in entries.flatten() {
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    directories.extend(tree(&entry.path(), depth - 1));
                }
            }
        }
    }
    directories
}

/// The transcript of the session, where it exists: the file under the
/// transcripts named for the session's id.
fn found(transcripts: &Path, session: &str) -> Option<PathBuf> {
    let name = format!("{session}.jsonl");
    tree(transcripts, DEPTH)
        .into_iter()
        .map(|directory| directory.join(&name))
        .find(|path| path.is_file())
}

/// Blocks until the kernel says something happened under what is watched.
fn wait(watching: &OwnedFd) -> io::Result<()> {
    let mut events = [0u8; 4096];
    rustix::io::read(watching, &mut events)?;
    Ok(())
}

/// The transcript of the session, waited for until it exists. Every
/// directory under the transcripts is watched for what is created in it, or,
/// where the transcripts are not there yet, the nearest directory that is.
fn transcript(transcripts: &Path, session: &str) -> io::Result<PathBuf> {
    let watching = inotify::init(inotify::CreateFlags::CLOEXEC)?;
    loop {
        // Watched before it is looked at, so what is created between the two
        // is not missed.
        let existing: Vec<PathBuf> = if transcripts.is_dir() {
            tree(transcripts, DEPTH)
        } else {
            transcripts
                .ancestors()
                .find(|ancestor| ancestor.is_dir())
                .map(|nearest| vec![nearest.to_path_buf()])
                .ok_or(io::ErrorKind::NotFound)?
        };
        for directory in existing {
            inotify::add_watch(
                &watching,
                &directory,
                inotify::WatchFlags::CREATE | inotify::WatchFlags::MOVED_TO,
            )?;
        }
        if let Some(path) = found(transcripts, session) {
            return Ok(path);
        }
        wait(&watching)?;
    }
}

/// The whole lines of the file after the offset, when there are any.
fn whole_lines(path: &Path, offset: i64) -> io::Result<Option<Vec<u8>>> {
    let mut file = File::open(path)?;
    let from = u64::try_from(offset).unwrap_or(0);
    if file.metadata()?.len() <= from {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(from))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map(|last| bytes[..=last].to_vec()))
}

/// What the session's transcript tells after the offset, waiting for the
/// transcript to exist and to be longer than the offset by a whole line.
pub fn follow(transcripts: &str, session: &str, offset: Offset) -> io::Result<Followed> {
    let path = transcript(Path::new(transcripts), session)?;
    let watching = inotify::init(inotify::CreateFlags::CLOEXEC)?;
    loop {
        // Watched before it is measured, as the directories are.
        inotify::add_watch(&watching, &path, inotify::WatchFlags::MODIFY)?;
        if let Some(lines) = whole_lines(&path, offset.0)? {
            let read = i64::try_from(lines.len()).unwrap_or(i64::MAX);
            return Ok(Followed {
                events: events(&String::from_utf8_lossy(&lines)),
                offset: Offset(offset.0.saturating_add(read)),
            });
        }
        wait(&watching)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROMPT: &str = r#"{"parentUuid":null,"isSidechain":false,"promptId":"419847c6","type":"user","message":{"role":"user","content":"Fix the build."},"uuid":"6cbd3db6","timestamp":"2026-12-18T16:02:31.854Z","turnPosition":0,"userType":"external","sessionId":"abc","version":"2.1.341"}"#;
    const TOOL_RESULT: &str = r#"{"isSidechain":false,"type":"user","message":{"role":"user","content":[{"type":"tool_result","content":"ok","tool_use_id":"toolu_01"}]},"turnPosition":null}"#;
    const SIDECHAIN_PROMPT: &str = r#"{"isSidechain":true,"type":"user","message":{"role":"user","content":"Look it up."},"turnPosition":0}"#;
    const ASSISTANT: &str = r#"{"isSidechain":false,"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Done."}],"usage":{"input_tokens":6,"cache_creation_input_tokens":1204,"cache_read_input_tokens":47000,"output_tokens":91}}}"#;
    const SIDECHAIN_ASSISTANT: &str = r#"{"isSidechain":true,"type":"assistant","message":{"usage":{"input_tokens":9,"cache_creation_input_tokens":0,"cache_read_input_tokens":0}}}"#;
    const ASSISTANT_WITHOUT_USAGE: &str =
        r#"{"isSidechain":false,"type":"assistant","message":{"content":[]}}"#;
    const ENDED: &str = r#"{"isSidechain":false,"type":"system","subtype":"stop_hook_summary","hookCount":1,"preventedContinuation":false,"level":"suggestion"}"#;
    const CONTINUED: &str = r#"{"isSidechain":false,"type":"system","subtype":"stop_hook_summary","hookCount":1,"preventedContinuation":true}"#;
    const OTHER_SYSTEM: &str = r#"{"isSidechain":false,"type":"system","subtype":"compact_boundary","content":"Conversation compacted"}"#;
    const INTERRUPTED: &str = r#"{"isSidechain":false,"type":"user","message":{"role":"user","content":[{"type":"text","text":"[Request interrupted by user]"}]}}"#;
    const INTERRUPTED_FOR_TOOL_USE: &str = r#"{"isSidechain":false,"type":"user","message":{"role":"user","content":[{"type":"text","text":"[Request interrupted by user for tool use]"}]}}"#;
    const SUMMARY: &str = r#"{"type":"summary","summary":"A session","leafUuid":"x"}"#;

    #[test]
    fn each_row_the_notion_names_means_its_event() {
        let lines = [
            PROMPT,
            ASSISTANT,
            ENDED,
            INTERRUPTED,
            INTERRUPTED_FOR_TOOL_USE,
        ]
        .join("\n");
        assert_eq!(
            events(&lines),
            vec![
                Event::PromptSubmitted,
                Event::ContextSize(Tokens(48_210)),
                Event::TurnEnded,
                Event::Interrupted,
                Event::Interrupted,
            ]
        );
    }

    #[test]
    fn a_row_that_means_no_event_is_dropped() {
        let lines = [
            TOOL_RESULT,
            SIDECHAIN_PROMPT,
            SIDECHAIN_ASSISTANT,
            ASSISTANT_WITHOUT_USAGE,
            CONTINUED,
            OTHER_SYSTEM,
            SUMMARY,
            "not json",
            "",
        ]
        .join("\n");
        assert_eq!(events(&lines), Vec::<Event>::new());
    }

    #[test]
    fn the_context_is_the_three_input_counts_and_not_the_output() {
        let usage =
            r#"{"type":"assistant","message":{"usage":{"input_tokens":3,"output_tokens":900}}}"#;
        assert_eq!(events(usage), vec![Event::ContextSize(Tokens(3))]);
    }

    #[test]
    fn a_transcript_is_followed_after_its_offset_to_its_last_whole_line() {
        let directory =
            std::env::temp_dir().join(format!("claude-transcript-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        let project = directory.join("-home-li-primary");
        std::fs::create_dir_all(&project).expect("a project");
        let first = format!("{PROMPT}\n");
        let second = format!("{ASSISTANT}\n");
        // The third line is not whole yet.
        std::fs::write(project.join("abc.jsonl"), format!("{first}{second}{ENDED}"))
            .expect("a transcript");
        let transcripts = directory.to_str().expect("a path");
        let followed = follow(transcripts, "abc", Offset(0)).expect("a follow");
        assert_eq!(
            followed,
            Followed {
                events: vec![Event::PromptSubmitted, Event::ContextSize(Tokens(48_210))],
                offset: Offset((first.len() + second.len()) as i64),
            }
        );
        // From where it was read to, the rest is told once it is whole.
        let mut grown = std::fs::OpenOptions::new()
            .append(true)
            .open(project.join("abc.jsonl"))
            .expect("append");
        std::io::Write::write_all(&mut grown, b"\n").expect("a newline");
        let followed = follow(transcripts, "abc", followed.offset).expect("a follow");
        assert_eq!(followed.events, vec![Event::TurnEnded]);
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn the_transcript_of_another_session_is_not_followed() {
        let directory = std::env::temp_dir().join(format!("claude-other-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        let project = directory.join("project");
        std::fs::create_dir_all(&project).expect("a project");
        std::fs::write(project.join("other.jsonl"), format!("{PROMPT}\n")).expect("a transcript");
        assert_eq!(found(&directory, "abc"), None);
        assert_eq!(
            found(&directory, "other"),
            Some(project.join("other.jsonl"))
        );
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn a_transcript_not_yet_written_is_waited_for() {
        let directory = std::env::temp_dir().join(format!("claude-waited-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("the transcripts");
        let transcripts = directory.to_str().expect("a path").to_owned();
        let writer = {
            let directory = directory.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(200));
                let project = directory.join("-home-li-primary");
                std::fs::create_dir_all(&project).expect("a project");
                let path = project.join("late.jsonl");
                std::fs::write(&path, "").expect("created, still empty");
                std::thread::sleep(std::time::Duration::from_millis(200));
                std::fs::write(&path, format!("{INTERRUPTED}\n")).expect("written");
            })
        };
        let followed = follow(&transcripts, "late", Offset(0)).expect("a follow");
        assert_eq!(followed.events, vec![Event::Interrupted]);
        writer.join().expect("the writer");
        let _ = std::fs::remove_dir_all(directory);
    }
}
