use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use statementproof_made_up_statements::{Scan, as_recognized_by_tesseract, draw_scans};

use crate::bank_files::BankFiles;

const RECOGNIZE_THE_SAME_EVERY_TIME: &str = "#!/bin/sh\ncat > /dev/null\ncat \"$0.answer\"\n";

pub(crate) struct ScannedFiles {
    pub(crate) files: BankFiles,
    pub(crate) tesseract: PathBuf,
}

impl ScannedFiles {
    pub(crate) fn recognized_as(text: &str) -> Self {
        let files = BankFiles::new();
        files.write("scan.pdf", draw_scans(&[Scan::blank(1_700, 2_200)]));
        let tesseract = files.folder("tesseract");
        fs::write(&tesseract, RECOGNIZE_THE_SAME_EVERY_TIME).unwrap();
        fs::set_permissions(&tesseract, Permissions::from_mode(0o700)).unwrap();
        let answer = tesseract.with_extension("answer");
        fs::write(answer, as_recognized_by_tesseract(text)).unwrap();
        Self { files, tesseract }
    }

    pub(crate) fn settings(&self, more: &str) -> String {
        let tesseract = format!("tesseract = {:?}\n{more}", self.tesseract);
        self.files.settings(&tesseract)
    }
}
