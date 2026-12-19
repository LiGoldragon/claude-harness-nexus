use claude_harness_translator::ClaudeHarnessTranslator;
use translator_serving::{TranslatorError, TranslatorRunning};

fn main() -> Result<(), TranslatorError> {
    match TranslatorRunning::run(ClaudeHarnessTranslator)? {}
}
