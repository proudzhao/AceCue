pub(crate) mod commands;
mod deepseek;
mod key_loader;
mod mock;
mod openai_compatible;
mod types;

pub use deepseek::DeepSeekProvider;
pub use key_loader::load_deepseek_api_key;
pub use openai_compatible::{OpenAICompatibleClient, OpenAICompatibleConfig};
pub use types::{ChatRequest, LlmEvent, LlmProvider, Message, MessageRole, Usage, LLM_EVENT};

#[cfg(test)]
mod tests;
