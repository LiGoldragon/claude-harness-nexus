//! Every word Claude's transcripts are called by, and the minting of a session's
//! id: the translator's alone.
//!
//! - [`transcript`]: a session's transcript, found under the transcripts,
//!   waited on, and read into events.
//! - [`emitting`]: each emission, made of those and turned into the outcome
//!   the Nexus matches on.
//!
//! How an emission ends, as the translator module of vision translator 0
//! draws it:
//! - it is done: the emission's own outcome;
//! - what it did could not be done: the emission's `Un…` outcome, carrying the
//!   operating system's error number, and no other number.
//!
//! The translator calls no program and no socket, so no emission here is
//! unobserved.

pub mod emitting;
pub mod transcript;
