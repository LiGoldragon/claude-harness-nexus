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

#[cfg(test)]
mod tests {
    use signal::{ContractDigest, Contracted, Handshake, HandshakeReceipt};

    /// These two values identify the 1.0.3 wire to outside clients: the
    /// public socket's greeting and the meta socket's, each the digest of its
    /// contract and of the contracts it imports.
    #[test]
    fn both_sockets_greet_the_release_peer() {
        assert_eq!(
            claude_harness::signal::Input::greeting().contract_digest,
            ContractDigest(-6_230_798_714_045_053_707)
        );
        assert_eq!(
            claude_harness::meta::Input::greeting().contract_digest,
            ContractDigest(-5_858_623_103_051_324_263)
        );
    }

    /// The public contract covers what it imports, so a change in the
    /// harness, the Loom or the Capsule changes the greeting.
    #[test]
    fn the_public_contract_covers_what_it_imports() {
        assert_eq!(
            claude_harness::signal::DIGEST,
            Handshake::composed(
                ContractDigest(2_412_067_060_150_059_198),
                &[
                    nexus::DIGEST,
                    harness::DIGEST,
                    loom::DIGEST,
                    capsule::signal::DIGEST,
                ],
            ),
        );
    }

    /// The Capsule the Nexus calls is greeted with the digest of the
    /// Capsule's own public signal, which is the greeting the Capsule serves
    /// from 1.1.1, its signal coming in nothing wrapped: this value is the
    /// one its own tests pin.
    #[test]
    fn the_capsule_is_greeted_with_its_own_public_signal() {
        assert_eq!(
            capsule::signal::Input::greeting().contract_digest,
            ContractDigest(-3_614_506_294_519_479_433)
        );
    }

    #[test]
    fn a_peer_on_another_contract_is_refused_with_the_current_digest() {
        let other = Handshake {
            contract_digest: ContractDigest(1),
        };
        assert_eq!(
            claude_harness::signal::Input::receipt(&other),
            HandshakeReceipt::ContractMismatch(claude_harness::signal::DIGEST)
        );
        assert_eq!(
            claude_harness::signal::Input::receipt(&claude_harness::meta::Input::greeting()),
            HandshakeReceipt::ContractMismatch(claude_harness::signal::DIGEST)
        );
        assert_eq!(
            claude_harness::meta::Input::receipt(&claude_harness::signal::Input::greeting()),
            HandshakeReceipt::ContractMismatch(claude_harness::meta::DIGEST)
        );
    }

    #[test]
    fn sockets_are_named_after_the_claude_harness_nexus() {
        let names = crate::socket_names();
        assert_eq!(names.public_nexus_socket.0, "claude-harness.sock");
        assert_eq!(names.meta_nexus_socket.0, "claude-harness-meta.sock");
        assert_eq!(
            names.public_translator_socket.0,
            "claude-harness-translator.sock"
        );
        assert_eq!(
            names.meta_translator_socket.0,
            "claude-harness-meta-translator.sock"
        );
    }

    #[test]
    fn the_capsule_is_called_on_its_own_public_socket_in_the_place() {
        use shared_translator::placement::{Place, PlaceName, Runtime, State};
        let place = Place {
            place_name: PlaceName("main".into()),
            runtime: Runtime("/example/run".into()),
            state: State("/example/state".into()),
        };
        let socket = crate::capsule_socket(&place);
        assert_eq!(socket.file_name().unwrap(), "capsule.sock");
        assert_eq!(
            socket.parent(),
            Some(shared_translator::placement::runtime_path(&place).as_path())
        );
    }

    #[test]
    fn the_matrix_file_is_named_for_the_claude_harness() {
        assert_eq!(crate::MATRIX_FILE_NAME, "claude-harness-matrix.signal");
    }
}
