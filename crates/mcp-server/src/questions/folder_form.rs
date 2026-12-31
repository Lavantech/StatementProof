use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use statementproof_local_workspace::PlannedFolder;

use super::form::{Form, Kind, Question, form_id_from};
use super::question_names::EXPORT_FOLDER;
use super::shown_text::quoted_in_full;

pub(crate) const WHERE_TO_SAVE_FORM: &str = "where_to_save";

const MAY_READ: &str = "May StatementProof read the PDF files in this folder and its subfolders, \
    now and later?";
const WHAT_READING_MEANS: &str = "Your assistant then sees the pages of the statements, with \
    names, numbers and amounts hidden. No file in the folder is changed. To take the permission \
    back, run: statementproof folders";
const MAY_SAVE: &str = "May StatementProof save your exports in this folder, now and later?";
const IS_CREATED: &str = "The folder does not exist yet. StatementProof creates it, and only you \
    can open it.";
const IS_KEPT: &str = "The files that are already in it stay as they are.";
const WHERE_TO_SAVE: &str = "Where should StatementProof save your exports, now and later?";
const OTHER_FOLDERS: &str = "You can name any other folder. StatementProof creates it when it does \
    not exist yet.";

pub(crate) fn reading_form(real_path: &Path) -> Form {
    let folder = shown(real_path);
    Form {
        id: form_id_from(&[real_path.as_os_str().as_bytes()]),
        message: format!("{MAY_READ}\n\n{folder}\n\n{WHAT_READING_MEANS}"),
        questions: Vec::new(),
    }
}

pub(crate) fn saving_form(planned: &PlannedFolder) -> Form {
    let folder = shown(&planned.real_path);
    let consequence = if planned.exists { IS_KEPT } else { IS_CREATED };
    Form {
        id: form_id_from(&[
            MAY_SAVE.as_bytes(),
            planned.real_path.as_os_str().as_bytes(),
        ]),
        message: format!("{MAY_SAVE}\n\n{folder}\n\n{consequence}"),
        questions: Vec::new(),
    }
}

pub(crate) fn where_to_save_form(suggested: &Path) -> Form {
    let folder = shown(suggested);
    let question = Question {
        suggested: suggested.display().to_string(),
        is_required: false,
        ..Question::new(EXPORT_FOLDER, "Folder", Kind::Text)
    };
    Form {
        id: WHERE_TO_SAVE_FORM.to_owned(),
        message: format!("{WHERE_TO_SAVE}\n\nSuggested: {folder}\n\n{OTHER_FOLDERS}"),
        questions: vec![question.with_hint("The full path, such as ~/Documents/budget")],
    }
}

fn shown(folder: &Path) -> String {
    quoted_in_full(&folder.display().to_string())
}
