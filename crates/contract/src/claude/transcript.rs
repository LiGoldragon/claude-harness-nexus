//! A session's transcript: the file Claude writes one JSON row to a line of,
//! from the session's beginning, under the transcripts as
//! `<project directory>/<session id>.jsonl`.
//!
//! A Follow finds the transcript, waits on the kernel, for the Follow's time
//! at most, until it is longer than the offset read so far, reads to the last
//! whole line, reads each row into a row type of this module's own, tells the
//! events the rows mean, and drops the rows. A Follow whose time passes with
//! no whole line grown is quiet.

use harness::{Event, Failure, Offset, Tokens, WorkId};
use rustix::event::{PollFd, PollFlags, Timespec};
use rustix::fs::inotify;
use serde::Deserialize;
use serde_json::Value;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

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
    #[serde(rename = "isApiErrorMessage")]
    api_error: Option<bool>,
    #[serde(rename = "toolUseResult")]
    tool_use_result: Option<Value>,
    operation: Option<String>,
    content: Option<Value>,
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

/// The notice Claude enqueues when work begun in the background ends: each
/// task it names, with the status it ended in.
struct TaskNotification<'a> {
    text: &'a str,
}

impl<'a> TaskNotification<'a> {
    const OPENING: &'static str = "<task-notification>";
    const STATUS: &'static str = "<status>";
    const TASK_OPENING: &'static str = "<task-id>";
    const TASK_CLOSING: &'static str = "</task-id>";
    /// Ids that name no work begun here: those of a summary told, on resume,
    /// for several ids at once, and those of a Monitor that has no start.
    const UNSTARTED: [&'static str; 2] = ["__orphan_summary__:", "s"];

    /// The notice the text is, where it is one that tells an end: a notice
    /// with no status tells progress.
    fn read(text: &'a str) -> Option<Self> {
        (text.starts_with(Self::OPENING) && text.contains(Self::STATUS)).then_some(Self { text })
    }

    /// The work each task id it names ended.
    fn ended(&self) -> Vec<Event> {
        self.text
            .split(Self::TASK_OPENING)
            .skip(1)
            .filter_map(|rest| rest.split_once(Self::TASK_CLOSING))
            .map(|(id, _)| id.trim())
            .filter(|id| {
                !id.is_empty()
                    && !Self::UNSTARTED
                        .iter()
                        .any(|unstarted| id.starts_with(unstarted))
            })
            .map(|id| Event::WorkEnded(WorkId(id.to_owned())))
            .collect()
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

    /// The failure an assistant row tells, where it is the error Claude
    /// writes in place of an answer and it ends the turn: its stop is no tool
    /// use, which a broken stream Claude recovers from has. Its text is the
    /// failure.
    fn failure(&self) -> Option<Failure> {
        const RECOVERED: &str = "tool_use";
        if self.api_error != Some(true) {
            return None;
        }
        let message = self.message.as_ref()?;
        if message.get("stop_reason").and_then(Value::as_str) == Some(RECOVERED) {
            return None;
        }
        let text = message
            .get("content")
            .and_then(|content| content.get(0))
            .and_then(|first| first.get("text"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        Some(Failure(text.to_owned()))
    }

    /// The work a user row's tool result began in the background, where it
    /// began any: a shell command's task, a subagent launched to run on its
    /// own, or a monitor.
    fn work_started(&self) -> Option<WorkId> {
        const SHELL: &str = "backgroundTaskId";
        const SUBAGENT_STATUS: (&str, &str) = ("status", "async_launched");
        const SUBAGENT: &str = "agentId";
        const MONITOR: &str = "taskId";
        const MONITOR_MARKS: [&str; 2] = ["persistent", "timeoutMs"];
        let result = self.tool_use_result.as_ref()?.as_object()?;
        let id = |key: &str| result.get(key).and_then(Value::as_str).map(str::to_owned);
        let subagent =
            result.get(SUBAGENT_STATUS.0).and_then(Value::as_str) == Some(SUBAGENT_STATUS.1);
        let monitor = MONITOR_MARKS.iter().all(|mark| result.contains_key(*mark));
        id(SHELL)
            .or_else(|| subagent.then(|| id(SUBAGENT)).flatten())
            .or_else(|| monitor.then(|| id(MONITOR)).flatten())
            .map(WorkId)
    }

    /// The events the row means. A row of a side chain is not the main
    /// thread's, and means none.
    fn events(self) -> Vec<Event> {
        if self.sidechain == Some(true) {
            return Vec::new();
        }
        let Some(kind) = self.kind.as_deref() else {
            return Vec::new();
        };
        match kind {
            "user" if self.interrupted() => vec![Event::Interrupted],
            "user" => match self.work_started() {
                Some(work) => vec![Event::WorkStarted(work)],
                None if self
                    .turn_position
                    .as_ref()
                    .is_some_and(|position| !position.is_null()) =>
                {
                    vec![Event::PromptSubmitted]
                }
                None => Vec::new(),
            },
            "system"
                if self.subtype.as_deref() == Some("stop_hook_summary")
                    && self.prevented_continuation == Some(false) =>
            {
                vec![Event::TurnEnded]
            }
            // An error row counts no tokens of its own: it is Claude's, not
            // an answer to the request.
            "assistant" if self.api_error == Some(true) => {
                self.failure().map(Event::Failed).into_iter().collect()
            }
            "assistant" => self.usage().map(Event::ContextSize).into_iter().collect(),
            "queue-operation" if self.operation.as_deref() == Some("enqueue") => self
                .content
                .as_ref()
                .and_then(Value::as_str)
                .and_then(TaskNotification::read)
                .map(|notification| notification.ended())
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }
}

/// The events the lines of a transcript mean, in order.
pub fn events(lines: &str) -> Vec<Event> {
    lines
        .lines()
        .filter_map(Row::read)
        .flat_map(Row::events)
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

/// What is watched, and the time a Follow ends at.
struct Watching {
    watching: OwnedFd,
    deadline: Instant,
}

impl Watching {
    /// Watching from now, for the time; a time too long to tell an instant
    /// by cannot be waited for.
    fn until(time: Duration) -> io::Result<Self> {
        let deadline = Instant::now()
            .checked_add(time)
            .ok_or_else(|| io::Error::from(rustix::io::Errno::INVAL))?;
        Ok(Self {
            watching: inotify::init(
                inotify::CreateFlags::CLOEXEC | inotify::CreateFlags::NONBLOCK,
            )?,
            deadline,
        })
    }

    fn watch(&self, path: &Path, flags: inotify::WatchFlags) -> io::Result<()> {
        inotify::add_watch(&self.watching, path, flags)?;
        Ok(())
    }

    /// Whether the kernel said something happened under what is watched
    /// before the Follow's time passed; what it said is drained.
    fn woken(&self) -> io::Result<bool> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(false);
        }
        let timeout =
            Timespec::try_from(left).map_err(|_| io::Error::from(rustix::io::Errno::INVAL))?;
        let mut polled = [PollFd::new(&self.watching, PollFlags::IN)];
        if rustix::event::poll(&mut polled, Some(&timeout))? == 0 {
            return Ok(false);
        }
        let mut events = [0u8; 4096];
        loop {
            match rustix::io::read(&self.watching, &mut events) {
                Ok(0) => return Ok(true),
                Ok(_) => {}
                Err(rustix::io::Errno::AGAIN) => return Ok(true),
                Err(error) => return Err(error.into()),
            }
        }
    }

    /// The transcript of the session, waited for until it exists or the
    /// time passes. Every directory under the transcripts is watched for what
    /// is created in it, or, where the transcripts are not there yet, the
    /// nearest directory that is.
    fn transcript(&self, transcripts: &Path, session: &str) -> io::Result<Option<PathBuf>> {
        loop {
            // Watched before it is looked at, so what is created between the
            // two is not missed.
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
                self.watch(
                    &directory,
                    inotify::WatchFlags::CREATE | inotify::WatchFlags::MOVED_TO,
                )?;
            }
            if let Some(path) = found(transcripts, session) {
                return Ok(Some(path));
            }
            if !self.woken()? {
                return Ok(None);
            }
        }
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

/// What the session's transcript tells after the offset, waiting, for the
/// time at most, for the transcript to exist and to be longer than the offset
/// by a whole line. None where the time passed first: the Follow is quiet.
pub fn follow(
    transcripts: &str,
    session: &str,
    offset: Offset,
    time: Duration,
) -> io::Result<Option<Followed>> {
    let watching = Watching::until(time)?;
    let Some(path) = watching.transcript(Path::new(transcripts), session)? else {
        return Ok(None);
    };
    loop {
        // Watched before it is measured, as the directories are.
        watching.watch(&path, inotify::WatchFlags::MODIFY)?;
        if let Some(lines) = whole_lines(&path, offset.0)? {
            let read = i64::try_from(lines.len()).unwrap_or(i64::MAX);
            return Ok(Some(Followed {
                events: events(&String::from_utf8_lossy(&lines)),
                offset: Offset(offset.0.saturating_add(read)),
            }));
        }
        if !watching.woken()? {
            return Ok(None);
        }
    }
}
