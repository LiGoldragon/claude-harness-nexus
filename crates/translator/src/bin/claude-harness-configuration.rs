//! Writes the first Matrix file the Claude Harness Nexus starts from.
//!
//! `claude-harness-configuration <file> '<Configuration datom>'`, for example
//! `claude-harness-configuration ~/.local/state/nexus/main/claude-harness-matrix.signal
//! '{ /home/li/.claude/projects main 3600000 }'`: the transcripts, the Herdr
//! Session a pane is started in, and the Follow time, in milliseconds: how
//! long a Follow outlasts a session let go, set long, since growth is
//! answered at once. It writes a file only where there is
//! none: once one is there its Nexus alone writes it, and every change after
//! the first configuration is a `Configure` on the Nexus's meta socket
//! (`claude-harness-meta`). Where a file is there it refuses, and says so.
use claude_harness::matrix::Configuration;
use claude_harness_nexus_wire::matrix_file::{Matrix, MatrixFile};
use translator_serving::{Budgeting, ValidTextBudget};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let (Some(path), Some(text), None) = (arguments.next(), arguments.next(), arguments.next())
    else {
        return Err("usage: claude-harness-configuration <file> '<Configuration datom>'".into());
    };
    let configuration =
        shared_translator::decode::<Configuration>(&text, &mut ValidTextBudget::MAXIMUM.budget())
            .map_err(|error| format!("not a Configuration: {error:?}"))?;
    MatrixFile::at(path)
        .create(&Matrix::of(configuration))
        .map_err(|error| error.to_string())?;
    Ok(())
}
