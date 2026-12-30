use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use statementproof_ai_reading::{Disclosure, LanguageModel, PageReader};
use statementproof_language_models::{
    AnthropicModel, ApiKey, NotALocalModel, OllamaModel, OpenAiModel, UnreadableKey,
};

use crate::{AiSettings, CloudProvider, ModelSettings};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiSetupProblem {
    AddressNotLocal(String),
    ModelNotLocal(String),
    KeyUnreadable(PathBuf),
}

pub fn open_page_reader(settings: &AiSettings) -> Result<PageReader, AiSetupProblem> {
    let disclosure = if settings.may_send_full_text {
        Disclosure::FullText
    } else {
        Disclosure::HiddenWords
    };
    Ok(PageReader::new(open_model(&settings.model)?, disclosure))
}

fn open_model(settings: &ModelSettings) -> Result<Arc<dyn LanguageModel>, AiSetupProblem> {
    match settings {
        ModelSettings::Local { address, name } => match OllamaModel::new(address, name) {
            Ok(model) => Ok(Arc::new(model)),
            Err(NotALocalModel::Address) => Err(AiSetupProblem::AddressNotLocal(address.clone())),
            Err(NotALocalModel::Name) => Err(AiSetupProblem::ModelNotLocal(name.clone())),
        },
        ModelSettings::Cloud {
            provider,
            name,
            key_file,
        } => {
            let key = ApiKey::read(key_file)
                .map_err(|UnreadableKey| AiSetupProblem::KeyUnreadable(key_file.clone()))?;
            Ok(match provider {
                CloudProvider::Anthropic => Arc::new(AnthropicModel::new(name, key)),
                CloudProvider::OpenAi => Arc::new(OpenAiModel::new(name, key)),
            })
        }
    }
}

impl fmt::Display for AiSetupProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AddressNotLocal(address) => write!(
                formatter,
                "the address {address} under [ai.local] is not on this computer or your network"
            ),
            Self::ModelNotLocal(name) => write!(
                formatter,
                "the model {name} under [ai.local] runs in the cloud. Choose a downloaded model"
            ),
            Self::KeyUnreadable(file) => write!(
                formatter,
                "cannot read a key from the file {} named under [ai.cloud]",
                file.display()
            ),
        }
    }
}
