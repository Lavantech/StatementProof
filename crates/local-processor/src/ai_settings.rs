use std::path::PathBuf;

use serde::Deserialize;

const OLLAMA: &str = "http://127.0.0.1:11434";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiSettings {
    pub model: ModelSettings,
    pub may_send_full_text: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelSettings {
    Local {
        address: String,
        name: String,
    },
    Cloud {
        provider: CloudProvider,
        name: String,
        key_file: PathBuf,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CloudProvider {
    Anthropic,
    OpenAi,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct WrittenAi {
    local: Option<WrittenLocalModel>,
    cloud: Option<WrittenCloudModel>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenLocalModel {
    #[serde(default = "ollama")]
    address: String,
    model: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenCloudModel {
    provider: CloudProvider,
    model: String,
    key_file: PathBuf,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum WrittenAiChoice {
    Local,
    Cloud,
    CloudWithFullText,
}

impl WrittenAi {
    pub(crate) fn chosen(&self, choice: WrittenAiChoice) -> Option<AiSettings> {
        let model = match choice {
            WrittenAiChoice::Local => self.local.as_ref().map(|local| ModelSettings::Local {
                address: local.address.clone(),
                name: local.model.clone(),
            }),
            WrittenAiChoice::Cloud | WrittenAiChoice::CloudWithFullText => {
                self.cloud.as_ref().map(|cloud| ModelSettings::Cloud {
                    provider: cloud.provider,
                    name: cloud.model.clone(),
                    key_file: cloud.key_file.clone(),
                })
            }
        };
        Some(AiSettings {
            model: model?,
            may_send_full_text: choice != WrittenAiChoice::Cloud,
        })
    }

    pub(crate) fn key_file(&self) -> Option<&PathBuf> {
        self.cloud.as_ref().map(|cloud| &cloud.key_file)
    }
}

impl WrittenAiChoice {
    pub(crate) fn table(self) -> &'static str {
        match self {
            Self::Local => "[ai.local]",
            Self::Cloud | Self::CloudWithFullText => "[ai.cloud]",
        }
    }
}

fn ollama() -> String {
    OLLAMA.to_owned()
}
