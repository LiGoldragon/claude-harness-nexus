#![cfg(feature = "text")]
//! The tool that writes the Nexus's Matrix file: the archive it writes is the
//! one the Nexus reads.

use capsule::signal::Session;
use claude_harness::matrix::Configuration;
use claude_harness_nexus_wire::matrix_file::MatrixFile;
use harness::{SessionId, Transcripts};
use std::process::Command;

fn tool(arguments: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_claude-harness-configuration"))
        .args(arguments)
        .output()
        .expect("run the tool")
}

fn directory(label: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "claude-harness-configuration-{label}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("test directory");
    path
}

fn configuration() -> Configuration {
    Configuration {
        transcripts: Transcripts("/home/li/.claude/projects".into()),
        session: Session("main".into()),
    }
}

#[test]
fn the_file_it_writes_is_the_matrix_the_nexus_reads() {
    let directory = directory("written");
    let file = directory.join(claude_harness_nexus_wire::MATRIX_FILE_NAME);
    let output = tool(&[
        file.to_str().expect("path"),
        "{ /home/li/.claude/projects main }",
    ]);
    assert!(output.status.success(), "{output:?}");
    let matrix = MatrixFile::at(&file).read().expect("the archive");
    assert_eq!(matrix.configuration, configuration());
    assert!(matrix.sessions.0.is_empty() && matrix.resets.0.is_empty());
    assert!(!directory
        .join(format!(
            "{}.next",
            claude_harness_nexus_wire::MATRIX_FILE_NAME
        ))
        .exists());
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn a_file_that_is_there_keeps_its_sessions_and_has_its_configuration_replaced() {
    let directory = directory("kept");
    let path = directory.join(claude_harness_nexus_wire::MATRIX_FILE_NAME);
    let file = MatrixFile::at(&path);
    let mut kept = claude_harness_nexus_wire::matrix_file::Matrix::of(configuration());
    kept.resets.0.push(SessionId("5c81d2f7".into()));
    file.write(&kept).expect("a file");
    let output = tool(&[path.to_str().expect("path"), "{ /other/projects side }"]);
    assert!(output.status.success(), "{output:?}");
    let matrix = file.read().expect("the archive");
    assert_eq!(
        matrix.configuration,
        Configuration {
            transcripts: Transcripts("/other/projects".into()),
            session: Session("side".into()),
        }
    );
    assert_eq!(matrix.resets, kept.resets);
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn what_is_not_a_configuration_writes_nothing() {
    let directory = directory("refused");
    let file = directory.join(claude_harness_nexus_wire::MATRIX_FILE_NAME);
    let refused = tool(&[
        file.to_str().expect("path"),
        "{ /home/li/.claude/projects }",
    ]);
    assert!(!refused.status.success());
    assert!(!file.exists());
    assert!(!tool(&[]).status.success());
    let _ = std::fs::remove_dir_all(directory);
}
