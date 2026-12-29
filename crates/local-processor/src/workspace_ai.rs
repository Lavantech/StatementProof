use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use statementproof_ai_reading::{ColumnNameReader, Disclosure, LanguageModel, PageReader};
use statementproof_application::{AiReaders, AssessmentRules, MissingPostingDates};
use statementproof_language_models::{
    AnthropicModel, ApiKey, NotALocalModel, OllamaModel, OpenAiModel, UnreadableKey,
};
use statementproof_pdf_statements::PdfStatementReader;

use crate::{AiSettings, CloudProvider, ModelSettings};

#[derive(Clone, Default)]
pub(crate) struct WorkspaceAi {
    readers: Option<Arc<Readers>>,
}

struct Readers {
    pages: PageReader,
    columns: ColumnNameReader,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiSetupProblem {
    AddressNotLocal(String),
    ModelNotLocal(String),
    KeyUnreadable(PathBuf),
}

impl WorkspaceAi {
    pub(crate) fn open(settings: &AiSettings) -> Result<Self, AiSetupProblem> {
        let disclosure = if settings.may_send_full_text {
            Disclosure::FullText
        } else {
            Disclosure::HiddenWords
        };
        let model = open_model(&settings.model)?;
        Ok(Self {
            readers: Some(Arc::new(Readers {
                pages: PageReader::new(Arc::clone(&model), disclosure),
                columns: ColumnNameReader::new(model),
            })),
        })
    }

    pub(crate) fn is_chosen(&self) -> bool {
        self.readers.is_some()
    }

    pub(crate) fn rules(&self, missing_posting_dates: MissingPostingDates) -> AssessmentRules<'_> {
        AssessmentRules {
            missing_posting_dates,
            proposals: &PdfStatementReader,
            ai: self.readers.as_deref().map(|readers| AiReaders {
                pages: &readers.pages,
                columns: &readers.columns,
            }),
        }
    }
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

impl fmt::Debug for WorkspaceAi {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WorkspaceAi")
            .field("is_chosen", &self.is_chosen())
            .finish()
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
