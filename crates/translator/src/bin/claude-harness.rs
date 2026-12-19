use claude_harness_nexus_wire::ClaudeHarnessNexus;
use translator_client::{TextCommand, TextInvocation, TextLane};

fn main() -> std::process::ExitCode {
    TextInvocation::run::<ClaudeHarnessNexus>(TextLane::PublicText, std::env::args().skip(1))
}
