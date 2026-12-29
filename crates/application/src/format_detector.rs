use statementproof_domain::SourceFormat;

pub trait FormatDetector {
    fn detect(&self, document: &[u8]) -> SourceFormat;
}
