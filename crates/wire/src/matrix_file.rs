//! The Matrix and the file it is kept in. A session outlives a restart of the
//! Nexus, so the whole Matrix is one archive in the place's state directory:
//! the translator's tool writes its configuration, and the Nexus reads it
//! when it starts and rewrites it whole before each answer that changed it.
//! How far each session's transcript was read is written with the next
//! change of anything else.

use claude_harness::matrix::{Configuration, Kept, Resets, Sessions};
use signal::{ByteViewable, Restorable, Signal, Signalizable};
use std::io::Write;
use std::path::{Path, PathBuf};

/// What the Nexus holds: its configuration, the sessions it keeps and the
/// sessions whose harness reset waits for their next Rested.
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Matrix {
    pub configuration: Configuration,
    pub sessions: Sessions,
    pub resets: Resets,
}

impl Matrix {
    /// A Matrix that keeps no session.
    pub fn of(configuration: Configuration) -> Self {
        Self {
            configuration,
            sessions: Sessions(Vec::new()),
            resets: Resets(Vec::new()),
        }
    }

    /// Whether it tells more than `written` does, beyond how far each
    /// session's transcript was read: a Matrix that tells only that is not
    /// written again, so a Follow that read rows which changed nothing costs
    /// no write. A Nexus that stops before the next change reads those rows
    /// again, from the offset written, and they change nothing again.
    pub fn changed_beyond_offsets(&self, written: &Matrix) -> bool {
        self.configuration != written.configuration
            || self.resets != written.resets
            || self.sessions.0.len() != written.sessions.0.len()
            || self
                .sessions
                .0
                .iter()
                .zip(&written.sessions.0)
                .any(|(now, then)| {
                    let Kept {
                        observed,
                        directory,
                        offset: _,
                        work_id_vector,
                    } = now;
                    observed != &then.observed
                        || directory != &then.directory
                        || work_id_vector != &then.work_id_vector
                })
    }
}

/// Why the Matrix file could not be read or written.
#[derive(Debug)]
pub enum MatrixFileError {
    /// The file could not be read or written.
    Unreachable {
        path: PathBuf,
        error: std::io::Error,
    },
    /// The file is not an archive of a `Matrix`.
    Unarchived { path: PathBuf, error: String },
}

impl std::fmt::Display for MatrixFileError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreachable { path, error } => write!(formatter, "{}: {error}", path.display()),
            Self::Unarchived { path, error } => {
                write!(formatter, "{}: not a Matrix: {error}", path.display())
            }
        }
    }
}

impl std::error::Error for MatrixFileError {}

/// The Matrix file at one path.
pub struct MatrixFile {
    path: PathBuf,
}

impl MatrixFile {
    /// The file at `path`, whatever it is called.
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// The file of a place, in its state directory.
    pub fn in_state(state: &Path) -> Self {
        Self::at(state.join(crate::MATRIX_FILE_NAME))
    }

    pub fn exists(&self) -> bool {
        self.path.exists()
    }

    /// The archive at the path, restored.
    pub fn read(&self) -> Result<Matrix, MatrixFileError> {
        let bytes = std::fs::read(&self.path).map_err(|error| self.unreachable(error))?;
        Signal::<Matrix>::from(bytes)
            .restore()
            .map_err(|error| MatrixFileError::Unarchived {
                path: self.path.clone(),
                error: error.to_string(),
            })
    }

    /// The Matrix archived whole beside the path, then renamed over it, so a
    /// reader sees the old file or the new and never half of one.
    pub fn write(&self, matrix: &Matrix) -> Result<(), MatrixFileError> {
        let archive = matrix
            .signalize()
            .map_err(|error| MatrixFileError::Unarchived {
                path: self.path.clone(),
                error: error.to_string(),
            })?;
        let mut next = self.path.clone().into_os_string();
        next.push(".next");
        let next = PathBuf::from(next);
        let mut file = std::fs::File::create(&next).map_err(|error| self.unreachable(error))?;
        file.write_all(archive.bytes())
            .and_then(|()| file.sync_all())
            .map_err(|error| self.unreachable(error))?;
        std::fs::rename(&next, &self.path).map_err(|error| self.unreachable(error))
    }

    fn unreachable(&self, error: std::io::Error) -> MatrixFileError {
        MatrixFileError::Unreachable {
            path: self.path.clone(),
            error,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use capsule::signal::{Directory, Model, Pane, PaneId, QuintupleEffort, Session};
    use claude_harness::signal::Observed;
    use harness::{Offset, SessionId, State, Tokens, Transcripts, WorkId};
    use loom::{Aspect, Domain, Faculty, ThreadName};

    fn matrix() -> Matrix {
        Matrix::of(Configuration {
            transcripts: Transcripts("/example/claude/projects".into()),
            session: Session("main".into()),
        })
    }

    fn directory(label: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("claude-matrix-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("a directory");
        path
    }

    fn kept() -> Kept {
        Kept {
            observed: Observed {
                session_id: SessionId("5c81d2f7-3a06-4e9b-b1d4-08f7a2c6e935".into()),
                thread_name: ThreadName {
                    domain: Domain("Capsule".into()),
                    aspect: Aspect::Spiritual(Faculty("Design".into())),
                },
                model: Model::Opus(QuintupleEffort::High),
                state: State::Dry,
                tokens: Tokens(48_210),
                pane_option: Some(Pane {
                    session: Session("main".into()),
                    pane_id: PaneId("7".into()),
                }),
            },
            directory: Directory("/home/li/primary".into()),
            offset: Offset(1024),
            work_id_vector: vec![WorkId("b1".into())],
        }
    }

    #[test]
    fn the_matrix_written_is_the_matrix_read_with_its_sessions_and_its_resets() {
        let directory = directory("round");
        let file = MatrixFile::in_state(&directory);
        let mut held = matrix();
        held.sessions.0.push(kept());
        held.resets
            .0
            .push(SessionId("5c81d2f7-3a06-4e9b-b1d4-08f7a2c6e935".into()));
        file.write(&held).expect("written");
        assert_eq!(file.read().expect("read"), held);
        assert!(!directory
            .join(format!("{}.next", crate::MATRIX_FILE_NAME))
            .exists());
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn a_matrix_that_moved_only_its_offsets_is_not_changed_beyond_them() {
        let mut written = matrix();
        written.sessions.0.push(kept());
        let mut held = written.clone();
        held.sessions.0[0].offset = Offset(4096);
        assert!(!held.changed_beyond_offsets(&written));
        let mut worked = held.clone();
        worked.sessions.0[0]
            .work_id_vector
            .push(WorkId("b2".into()));
        assert!(worked.changed_beyond_offsets(&written));
        let mut working = held.clone();
        working.sessions.0[0].observed.tokens = Tokens(60_000);
        assert!(working.changed_beyond_offsets(&written));
        let mut waiting = held.clone();
        waiting.resets.0.push(SessionId("other".into()));
        assert!(waiting.changed_beyond_offsets(&written));
        assert!(matrix().changed_beyond_offsets(&written));
    }

    #[test]
    fn what_is_not_a_matrix_is_not_read() {
        let directory = directory("garbage");
        let file = MatrixFile::in_state(&directory);
        assert!(!file.exists());
        assert!(matches!(
            file.read(),
            Err(MatrixFileError::Unreachable { .. })
        ));
        std::fs::write(directory.join(crate::MATRIX_FILE_NAME), b"nothing").expect("written");
        assert!(matches!(
            file.read(),
            Err(MatrixFileError::Unarchived { .. })
        ));
        let _ = std::fs::remove_dir_all(directory);
    }
}
