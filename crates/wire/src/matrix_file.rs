//! The Matrix and the file it is kept in. A session outlives a restart of the
//! Nexus, so the whole Matrix is one archive in the place's state directory.
//! The Nexus alone writes it: the translator's tool writes the first one,
//! where there is none, and the Nexus reads it when it starts and rewrites it
//! whole before each answer that changed it. How far each session's
//! transcript was read is written with the next change of anything else. A
//! file of an earlier format is not upgraded: it is refused when it is read,
//! the Nexus does not start, and the place gets a new file from the
//! configuration tool, the Follow time set there.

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
    /// The file is not an archive of a `Matrix` of the current format: it is
    /// another file, or a Matrix of an earlier format, which is not upgraded.
    Unarchived { path: PathBuf, error: String },
    /// A Matrix is there already: only the Nexus writes it from then on.
    Present { path: PathBuf },
}

impl std::fmt::Display for MatrixFileError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreachable { path, error } => write!(formatter, "{}: {error}", path.display()),
            Self::Unarchived { path, error } => {
                write!(
                    formatter,
                    "{}: not a Matrix of the current format ({error}); a file of an earlier format is refused, and a new one is made by claude-harness-configuration",
                    path.display()
                )
            }
            Self::Present { path } => write!(
                formatter,
                "{}: a Matrix is there already; its Nexus alone writes it, and Configure on its meta socket changes it",
                path.display()
            ),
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

    /// The Matrix a Nexus starts from: the archive at the path, restored,
    /// where it is of the current format. A file that does not restore as one
    /// is refused, whatever format it is of: nothing is upgraded.
    pub fn read(&self) -> Result<Matrix, MatrixFileError> {
        let bytes = self.bytes()?;
        Signal::<Matrix>::from(bytes)
            .restore()
            .map_err(|error| self.unarchived(error.to_string()))
    }

    fn bytes(&self) -> Result<Vec<u8>, MatrixFileError> {
        std::fs::read(&self.path).map_err(|error| self.unreachable(error))
    }

    /// The first Matrix, where there is none: archived whole beside the path
    /// and linked to it, which the kernel refuses where a file is there, so
    /// a Matrix a Nexus keeps is never written over.
    pub fn create(&self, matrix: &Matrix) -> Result<(), MatrixFileError> {
        let next = self.archived_beside(matrix)?;
        let linked = std::fs::hard_link(&next, &self.path);
        let _ = std::fs::remove_file(&next);
        match linked {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                Err(MatrixFileError::Present {
                    path: self.path.clone(),
                })
            }
            Err(error) => Err(self.unreachable(error)),
        }
    }

    /// The Matrix archived whole beside the path, then renamed over it, so a
    /// reader sees the old file or the new and never half of one.
    pub fn write(&self, matrix: &Matrix) -> Result<(), MatrixFileError> {
        let next = self.archived_beside(matrix)?;
        std::fs::rename(&next, &self.path).map_err(|error| self.unreachable(error))
    }

    /// The Matrix archived whole, and kept on disk, in the file beside the
    /// path that becomes it.
    fn archived_beside(&self, matrix: &Matrix) -> Result<PathBuf, MatrixFileError> {
        let archive = matrix
            .signalize()
            .map_err(|error| self.unarchived(error.to_string()))?;
        let mut next = self.path.clone().into_os_string();
        next.push(".next");
        let next = PathBuf::from(next);
        let mut file = std::fs::File::create(&next).map_err(|error| self.unreachable(error))?;
        file.write_all(archive.bytes())
            .and_then(|()| file.sync_all())
            .map_err(|error| self.unreachable(error))?;
        Ok(next)
    }

    fn unarchived(&self, error: String) -> MatrixFileError {
        MatrixFileError::Unarchived {
            path: self.path.clone(),
            error,
        }
    }

    fn unreachable(&self, error: std::io::Error) -> MatrixFileError {
        MatrixFileError::Unreachable {
            path: self.path.clone(),
            error,
        }
    }
}
