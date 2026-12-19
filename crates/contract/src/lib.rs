//! The Claude Harness Nexus's contracts, each generated whole from its Ethos:
//! the public `signal`, the `meta` signal, the `matrix` the Nexus holds and
//! the `emission` it sends its translator. The Nexus works on these types and
//! makes no string and works on none: it matches on their variants. Every
//! Claude word, every transcript word and the minting of a session's id are
//! the translator's, under `claude`.

#[path = "generated/signal.rs"]
pub mod signal;

#[path = "generated/meta.rs"]
pub mod meta;

#[path = "generated/matrix.rs"]
pub mod matrix;

#[path = "generated/emission.rs"]
pub mod emission;

#[cfg(feature = "claude")]
pub mod claude;

/// The translator carries each call to the Nexus as it was read: the Nexus's
/// sockets keep nobody out, so the caller goes no further. The bare signal is
/// the call, as the Communication Nexus's is.
#[cfg(feature = "claude")]
mod enveloping {
    use translator_contract::{Answered, Enveloping, NexusFailure};

    macro_rules! bare {
        ($contract:ident) => {
            impl Enveloping for crate::$contract::Input {
                type Caller = shared_translator::Caller;
                type Input = crate::$contract::Input;
                type Response = crate::$contract::Output;

                fn enveloped(_caller: shared_translator::Caller, input: Self::Input) -> Self {
                    input
                }
            }

            impl Answered for crate::$contract::Output {
                type Output = crate::$contract::Output;

                fn answered(response: Self) -> Result<Self::Output, NexusFailure> {
                    Ok(response)
                }
            }
        };
    }

    bare!(signal);
    bare!(meta);
}
