use std::path::{PathBuf, absolute};

use clap::Args;
use clap::builder::{PossibleValuesParser, TypedValueParser};
use statementproof_local_processor::{CloudProvider, Configuration, ModelSettings};
use strum::VariantNames;

use crate::settings::describe;

const GUIDE: &str = "https://github.com/Lavantech/StatementProof/blob/main/docs/ai/README.md";

#[derive(Args)]
pub(crate) struct WantedModel {
    #[arg(
        long,
        value_name = "NAME",
        conflicts_with = "cloud_model",
        help = "Let this model in Ollama read your statements"
    )]
    local_model: Option<String>,
    #[arg(
        long,
        value_name = "NAME",
        requires_all = ["provider", "key_file"],
        help = "Let this cloud model read your statements, with names and amounts hidden"
    )]
    cloud_model: Option<String>,
    #[arg(
        long,
        requires = "cloud_model",
        value_parser = PossibleValuesParser::new(CloudProvider::VARIANTS)
            .try_map(|provider| provider.parse::<CloudProvider>()),
        help = "Who runs the cloud model"
    )]
    provider: Option<CloudProvider>,
    #[arg(
        long,
        value_name = "FILE",
        requires = "cloud_model",
        help = "File that holds your API key for the cloud model and nothing else"
    )]
    key_file: Option<PathBuf>,
}

impl WantedModel {
    pub(crate) fn settings(&self) -> Result<Option<ModelSettings>, String> {
        if let Some(name) = &self.local_model {
            return Ok(Some(ModelSettings::on_this_computer(name)));
        }
        let (Some(name), Some(provider), Some(key_file)) =
            (&self.cloud_model, self.provider, &self.key_file)
        else {
            return Ok(None);
        };
        Ok(Some(ModelSettings::Cloud {
            provider,
            name: name.clone(),
            key_file: absolute(key_file).map_err(describe)?,
        }))
    }
}

pub(crate) fn missing_models(configuration: &Configuration) -> impl Iterator<Item = String> {
    let without_a_model = configuration
        .workspaces
        .iter()
        .filter(|(_, workspace)| workspace.ai.is_none());
    without_a_model.map(|(name, _)| {
        format!(
            "No AI model reads the statements in the workspace {name} yet, so nothing can be \
            exported from it. Choose one: {GUIDE}"
        )
    })
}
