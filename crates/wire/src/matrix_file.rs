//! The Matrix and the file it is kept in. A session outlives a restart of the
//! Nexus, so the whole Matrix is one archive in the place's state directory.
//! The Nexus alone writes it: the translator's tool writes the first one,
//! where there is none, and the Nexus reads it when it starts and rewrites it
//! whole when it holds what cannot be read again: a session kept or kept no
//! more, its harness up or down, a reset kept or done, a Configure. What a
//! session's rows tell, its state, its tokens, its work in flight and how far
//! its transcript was read, is written with the next of those, and read again
//! from the transcript when the Nexus starts. Each writer stages the Matrix
//! in a file of its own beside the path, named by the temporary-file library
//! as it makes it, so neither truncates nor removes the other's. A file of an
//! earlier format is not upgraded: it is refused when it is read, the Nexus
//! does not start, and the place gets a new file from the configuration
//! tool, the Follow time set there. A Follow time of zero or less is not
//! kept: a first configuration that has one is refused when it is written
//! and when it is read, so the Nexus does not start on it.

use capsule::signal::Milliseconds;
use claude_harness::matrix::{Configuration, Kept, Resets, Sessions};
use claude_harness::signal::Observed;
use claude_harness::FollowTime;
use signal::{ByteViewable, Restorable, Signal, Signalizable};
use std::io::Write;
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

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

    /// Whether it tells more than `written` does beyond what its sessions'
    /// rows tell: a session kept or kept no more, its harness up or down
    /// (its pane), a reset kept or done, a configuration. A session's state,
    /// its tokens, its work in flight and its offset are its rows': a Matrix
    /// that moved only those is not written, and a Nexus that stops before
    /// the next write reads those rows again, from the offset written, to
    /// the same state.
    pub fn changed_beyond_rows(&self, written: &Matrix) -> bool {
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
                        work_id_vector: _,
                    } = now;
                    let Observed {
                        session_id,
                        thread_name,
                        model,
                        state: _,
                        tokens: _,
                        pane_option,
                    } = observed;
                    session_id != &then.observed.session_id
                        || thread_name != &then.observed.thread_name
                        || model != &then.observed.model
                        || pane_option != &then.observed.pane_option
                        || directory != &then.directory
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
    /// The configuration's Follow time is zero or less, which is not kept.
    FollowTimeNotKept {
        path: PathBuf,
        milliseconds: Milliseconds,
    },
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
            Self::FollowTimeNotKept { path, milliseconds } => write!(
                formatter,
                "{}: the Follow time {} is zero or less, and a Follow time is kept only above zero",
                path.display(),
                milliseconds.0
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
        let matrix: Matrix = Signal::<Matrix>::from(bytes)
            .restore()
            .map_err(|error| self.unarchived(error.to_string()))?;
        self.follow_time_kept(&matrix)?;
        Ok(matrix)
    }

    /// The Matrix's Follow time, where it is kept: above zero.
    fn follow_time_kept(&self, matrix: &Matrix) -> Result<(), MatrixFileError> {
        let milliseconds = matrix.configuration.milliseconds;
        if milliseconds.is_kept() {
            Ok(())
        } else {
            Err(MatrixFileError::FollowTimeNotKept {
                path: self.path.clone(),
                milliseconds,
            })
        }
    }

    fn bytes(&self) -> Result<Vec<u8>, MatrixFileError> {
        std::fs::read(&self.path).map_err(|error| self.unreachable(error))
    }

    /// The first Matrix, where there is none. Nothing is written where a file
    /// is there: that is told first. Then it is archived whole in a file of
    /// its own beside the path and linked to the path, which the kernel
    /// refuses where a file came there meanwhile, so a Matrix a Nexus keeps,
    /// and the file it is staging, are never written over. A Follow time of
    /// zero or less is refused, and nothing is written.
    pub fn create(&self, matrix: &Matrix) -> Result<(), MatrixFileError> {
        self.follow_time_kept(matrix)?;
        if self.path.symlink_metadata().is_ok() {
            return Err(self.present());
        }
        match self.archived_beside(matrix)?.persist_noclobber(&self.path) {
            Ok(_) => Ok(()),
            Err(persisting) if persisting.error.kind() == std::io::ErrorKind::AlreadyExists => {
                Err(self.present())
            }
            Err(persisting) => Err(self.unreachable(persisting.error)),
        }
    }

    /// The Matrix archived whole beside the path, then renamed over it, so a
    /// reader sees the old file or the new and never half of one.
    pub fn write(&self, matrix: &Matrix) -> Result<(), MatrixFileError> {
        self.archived_beside(matrix)?
            .persist(&self.path)
            .map(|_| ())
            .map_err(|persisting| self.unreachable(persisting.error))
    }

    /// The Matrix archived whole, and kept on disk, in a file of its own in
    /// the directory of the path, which becomes the file. The file's name is
    /// the temporary-file library's, made only where nothing has it, so two
    /// writers never share one; it is removed where it does not become the
    /// file.
    fn archived_beside(&self, matrix: &Matrix) -> Result<NamedTempFile, MatrixFileError> {
        let archive = matrix
            .signalize()
            .map_err(|error| self.unarchived(error.to_string()))?;
        // A path of a file has a directory, empty where it is relative to
        // the working one; only a root or an empty path has none.
        let directory = self
            .path
            .parent()
            .ok_or_else(|| self.unreachable(std::io::ErrorKind::InvalidInput.into()))?;
        let mut staged =
            NamedTempFile::new_in(directory).map_err(|error| self.unreachable(error))?;
        staged
            .write_all(archive.bytes())
            .and_then(|()| staged.as_file().sync_all())
            .map_err(|error| self.unreachable(error))?;
        Ok(staged)
    }

    fn present(&self) -> MatrixFileError {
        MatrixFileError::Present {
            path: self.path.clone(),
        }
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
