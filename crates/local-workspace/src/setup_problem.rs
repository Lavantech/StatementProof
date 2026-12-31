use std::fmt;

use statementproof_statement_files::WorkspaceProblem;
use statementproof_workspace_store::OpenProblem;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupProblem {
    Folders(WorkspaceProblem),
    State(OpenProblem),
}

impl fmt::Display for SetupProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Folders(WorkspaceProblem::FolderUnavailable(folder)) => {
                write!(formatter, "cannot open the folder {}", folder.display())
            }
            Self::Folders(WorkspaceProblem::FoldersOverlap(one, other)) => write!(
                formatter,
                "the folders {} and {} overlap",
                one.display(),
                other.display()
            ),
            Self::State(problem) => formatter.write_str(match problem {
                OpenProblem::Unavailable => "the database cannot be opened",
                OpenProblem::FromANewerVersion => {
                    "the database comes from a newer version of StatementProof"
                }
                OpenProblem::Damaged => "the database is damaged",
            }),
        }
    }
}
