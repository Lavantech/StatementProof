use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::form::{Form, form_id_from};
use super::shown_text::quoted_in_full;

const QUESTION: &str = "May StatementProof read the PDF files in this folder and its subfolders, \
    now and later?";
const CONSEQUENCES: &str = "Your assistant then sees the pages of the statements, with names, \
    numbers and amounts hidden. Nothing in the folder is changed. To take the permission back, \
    run: statementproof folders";

pub(crate) fn folder_form(real_path: &Path) -> Form {
    let folder = quoted_in_full(&real_path.display().to_string());
    Form {
        id: form_id_from(&[real_path.as_os_str().as_bytes()]),
        message: format!("{QUESTION}\n\n{folder}\n\n{CONSEQUENCES}"),
        questions: Vec::new(),
    }
}
