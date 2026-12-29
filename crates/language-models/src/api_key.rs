use std::fmt;
use std::fs;
use std::path::Path;

#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey {
    text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnreadableKey;

impl ApiKey {
    pub fn read(file: &Path) -> Result<Self, UnreadableKey> {
        let content = fs::read_to_string(file).map_err(|_| UnreadableKey)?;
        let text = content.trim();
        if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(UnreadableKey);
        }
        Ok(Self {
            text: text.to_owned(),
        })
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("ApiKey").finish_non_exhaustive()
    }
}
