//! The Claude Harness Nexus's own wire: its name, which its sockets are named
//! after, the Capsule Nexus's name, which the socket it calls is named after,
//! and the file its whole Matrix is kept in. The exchange layer, the lanes and
//! the admission they share are every Nexus's, in `nexus-exchange`, and the
//! bootstrap a Nexus starts with is every Nexus's, in `nexus-serving`. The two
//! calls its sockets answer are the contracts' own bare signals.

pub mod matrix_file;

pub use nexus_exchange::ValidAdmission;

use nexus_exchange::{ComponentName, ComponentTitle, Named, SocketNaming, SocketPaths};
use shared_translator::placement::Place;
use std::path::PathBuf;

/// The Claude Harness Nexus, which its sockets are named after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClaudeHarnessNexus;

impl Named for ClaudeHarnessNexus {
    fn name() -> ComponentName {
        ComponentName("claude-harness".into())
    }

    fn title() -> ComponentTitle {
        ComponentTitle("Claude Harness Nexus".into())
    }
}

/// The Capsule Nexus, which the Nexus calls by Signal: its public socket is
/// named after it, in the same place's runtime directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapsuleNexus;

impl Named for CapsuleNexus {
    fn name() -> ComponentName {
        ComponentName("capsule".into())
    }

    fn title() -> ComponentTitle {
        ComponentTitle("Capsule Nexus".into())
    }
}

pub fn socket_names() -> nexus_exchange::SocketNames {
    ClaudeHarnessNexus::name().socket_names()
}

/// The path of the Capsule Nexus's public socket in a place: where the Nexus
/// calls it. The Capsule's place convention is its runtime directory, and the
/// Notion names no other value to configure.
pub fn capsule_socket(place: &Place) -> PathBuf {
    SocketPaths::<CapsuleNexus>::from(place).public
}

/// The name of the file, in the place's state directory, that holds the
/// Nexus's whole Matrix: an archive of [`matrix_file::Matrix`].
pub const MATRIX_FILE_NAME: &str = "claude-harness-matrix.signal";
