use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use strum::{EnumString, VariantNames};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, EnumString, VariantNames)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum CloudProvider {
    Anthropic,
    OpenAi,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AiModels {
    local: Option<WrittenLocalModel>,
    cloud: Option<WrittenCloudModel>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenLocalModel {
    #[serde(default = "ollama")]
    address: String,
    model: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenCloudModel {
    provider: CloudProvider,
    model: String,
    key_file: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, EnumString, VariantNames)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum AiChoice {
    Local,
    Cloud,
    CloudWithFullText,
}

impl ModelSettings {
    #[must_use]
    pub fn on_this_computer(name: &str) -> Self {
        Self::Local {
            address: ollama(),
            name: name.to_owned(),
        }
    }
}

impl AiModels {
    #[must_use]
    pub fn chosen(&self, choice: AiChoice) -> Option<AiSettings> {
        let model = match choice {
            AiChoice::Local => self.local.as_ref().map(|local| ModelSettings::Local {
                address: local.address.clone(),
                name: local.model.clone(),
            }),
            AiChoice::Cloud | AiChoice::CloudWithFullText => {
                self.cloud.as_ref().map(|cloud| ModelSettings::Cloud {
                    provider: cloud.provider,
                    name: cloud.model.clone(),
                    key_file: cloud.key_file.clone(),
                })
            }
        };
        Some(AiSettings {
            model: model?,
            may_send_full_text: choice != AiChoice::Cloud,
        })
    }

    pub(crate) fn key_file(&self) -> Option<&PathBuf> {
        self.cloud.as_ref().map(|cloud| &cloud.key_file)
    }
}

impl AiChoice {
    #[must_use]
    pub fn table(self) -> &'static str {
        match self {
            Self::Local => "[ai.local]",
            Self::Cloud | Self::CloudWithFullText => "[ai.cloud]",
        }
    }
}

fn ollama() -> String {
    OLLAMA.to_owned()
}
