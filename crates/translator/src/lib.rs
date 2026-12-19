//! The shared translator serves the Claude Harness Nexus's two calls and its
//! native emission: Claude's transcripts and the minting of a session's id.
use claude_harness_nexus_wire::ClaudeHarnessNexus;
use translator_serving::Translator;

pub struct ClaudeHarnessTranslator;

impl Translator for ClaudeHarnessTranslator {
    type Component = ClaudeHarnessNexus;
}

#[cfg(feature = "text")]
impl translator_serving::Translating for ClaudeHarnessTranslator {
    type PublicCall = claude_harness::signal::Input;
    type MetaCall = claude_harness::meta::Input;
    type Emission = claude_harness::emission::Emission;
}
