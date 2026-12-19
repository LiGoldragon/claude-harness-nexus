//! Writes the Matrix file the Claude Harness Nexus starts from.
//!
//! `claude-harness-configuration <file> '<Configuration datom>'`, for example
//! `claude-harness-configuration ~/.local/state/nexus/main/claude-harness-matrix.signal
//! '{ /home/li/.claude/projects main }'`, the transcripts and the Herdr
//! Session a pane is started in. A file that is there keeps the sessions it
//! holds: only its configuration is replaced. The file is written whole,
//! beside itself and then renamed over it.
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
    let file = MatrixFile::at(path);
    let matrix = if file.exists() {
        Matrix {
            configuration,
            ..file.read()?
        }
    } else {
        Matrix::of(configuration)
    };
    file.write(&matrix)?;
    Ok(())
}
