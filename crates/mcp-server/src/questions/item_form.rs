use std::collections::BTreeSet;

use base16ct::lower::encode_string;
use sha2::{Digest, Sha256};
use statementproof_application::{
    Assessment, BlockedStatement, Confirmation, ConfirmedStatement, Evidence, ItemResult,
    MissingFact, ReviewCause, ReviewItem, SourceContent, StatementEvidence, StatementField,
    StatementGroup, StatementProblem, UnknownColumns,
};
use statementproof_domain::{AmountOwed, Currency};
use strum::IntoEnumIterator;

use super::answers::{
    ACCOUNT, ANSWER_AGAIN, Answers, BALANCE_DATE, CLOSING_BALANCE, COLUMN_NAMES, CSV_CURRENCY,
    CURRENCY, DATE_ORDER, DAY_FIRST, FIRST_DAY, LAST_DAY, MONTH_FIRST, NOT_USED, OPENING_BALANCE,
    PURCHASES_NEGATIVE, PURCHASES_POSITIVE, READ_AGAIN, SOURCE_SIGN, column_question,
    confirmation_question,
};
use super::form::{Choice, Form, Kind, Question, plain};
use super::transactions::{as_read, as_written, differences, evidence_in};
use super::wording::{amount, confirm, explain, name_field, name_needed};

const ID_LENGTH: usize = 16;
const CURRENCIES: [Currency; 3] = [Currency::Cad, Currency::Usd, Currency::Aud];

#[derive(Clone)]
pub(crate) struct Refusal {
    pub(crate) answers: Answers,
    pub(crate) problem: Option<Problem>,
}

#[derive(Clone)]
pub(crate) enum Problem {
    Unreadable(&'static str),
    StillBlocked(Box<BlockedStatement>),
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Showing {
    pub(crate) uses_ai: bool,
    pub(crate) asks_about_the_csv_first: bool,
    pub(crate) shows_transactions: bool,
}

struct Open<'a> {
    item: &'a ReviewItem,
    typed: Answers,
    problem: Option<&'a Problem>,
    causes: BTreeSet<ReviewCause>,
    showing: Showing,
}

pub(crate) fn form_id(item: &ReviewItem) -> String {
    let decision = &item.next_decision;
    let mut hash = Sha256::new();
    for source in &decision.sources {
        hash.update(source.to_string());
    }
    hash.update(decision.revision.to_be_bytes());
    encode_string(&hash.finalize())
        .chars()
        .take(ID_LENGTH)
        .collect()
}

pub(crate) fn open_causes(item: &ReviewItem) -> BTreeSet<ReviewCause> {
    causes_of(&item.assessment.result)
}

pub(crate) fn item_form(
    item: &ReviewItem,
    refusal: Option<&Refusal>,
    showing: Showing,
) -> Option<Form> {
    let mut causes = open_causes(item);
    if causes.is_empty() || causes.contains(&ReviewCause::AiReadingUnfinished) {
        return None;
    }
    let problem = refusal.and_then(|refusal| refusal.problem.as_ref());
    if let Some(Problem::StillBlocked(blocked)) = problem {
        causes.extend(causes_of(&blocked.assessment.result));
    }
    let open = Open {
        item,
        typed: refusal
            .map(|refusal| refusal.answers.clone())
            .unwrap_or_default(),
        problem,
        causes,
        showing,
    };
    let questions: Vec<Question> = open
        .questions()
        .into_iter()
        .map(|question| open.suggest_what_was_typed(question))
        .collect();
    (!questions.is_empty()).then(|| Form {
        id: form_id(item),
        message: open.message(),
        questions,
    })
}

impl Open<'_> {
    fn questions(&self) -> Vec<Question> {
        let mut questions = self.about_the_csv();
        let is_csv_alone = evidence_in(&self.item.group).is_none()
            && (!questions.is_empty() || self.causes.contains(&ReviewCause::PdfMissing));
        let waits_for_the_csv = !questions.is_empty() && self.showing.asks_about_the_csv_first;
        if !waits_for_the_csv && (is_csv_alone || asks_for_facts(&self.causes)) {
            questions.extend(self.about_the_statement());
        }
        questions.extend(self.about_the_direction());
        questions.extend(self.to_confirm());
        questions.extend(self.to_start_over());
        questions
    }

    fn groups(&self) -> impl Iterator<Item = &StatementGroup> {
        let blocked = match self.problem {
            Some(Problem::StillBlocked(blocked)) => Some(&blocked.group),
            _ => None,
        };
        blocked.into_iter().chain([&self.item.group])
    }

    fn about_the_csv(&self) -> Vec<Question> {
        if let Some(unknown) = self.item.group.unknown_columns() {
            return self.about_columns(unknown);
        }
        let is_missing = |fact| {
            let mut contents = self
                .groups()
                .flat_map(|group| &group.sources)
                .map(|source| &source.content);
            contents.any(|content| match content {
                SourceContent::Csv(Err(StatementProblem::NeedsConfirmation(missing))) => {
                    missing.contains(&fact)
                }
                _ => false,
            })
        };
        [
            (
                MissingFact::Columns,
                Question::new(
                    COLUMN_NAMES,
                    "Names of the columns, in the order of the file",
                    Kind::Text,
                )
                .with_hint(
                    "The file has no names. For example: Transaction Date, Description, Amount",
                ),
            ),
            (
                MissingFact::Currency,
                Question::new(CSV_CURRENCY, "Currency of the amounts", currencies())
                    .with_hint("The CSV does not name it."),
            ),
            (
                MissingFact::DateOrder,
                Question::new(
                    DATE_ORDER,
                    "Order of day and month",
                    Kind::Choice(vec![
                        Choice::new(MONTH_FIRST, "Month first, as in 01/31/2026"),
                        Choice::new(DAY_FIRST, "Day first, as in 31/01/2026"),
                    ]),
                )
                .with_hint("Every date in the CSV could be read both ways."),
            ),
        ]
        .into_iter()
        .filter(|(fact, question)| is_missing(*fact) || self.typed.has(&question.name))
        .map(|(_, question)| question)
        .collect()
    }

    fn about_columns(&self, unknown: &UnknownColumns) -> Vec<Question> {
        let unused = Choice::new(NOT_USED, "Nothing StatementProof needs");
        let fields =
            StatementField::iter().map(|field| Choice::new(field.code(), name_field(field)));
        let choices: Vec<Choice> = [unused].into_iter().chain(fields).collect();
        let suggested = &self.item.assessment.suggested_columns;
        unknown
            .columns
            .iter()
            .enumerate()
            .map(|(position, column)| {
                let suggested = suggested.get(position).copied().flatten();
                let label = format!("What the column {} holds", plain(&column.name));
                let question = Question::new(
                    column_question(position),
                    label,
                    Kind::Choice(choices.clone()),
                );
                let question = if self.showing.shows_transactions {
                    question.with_hint(format!("For example: {}", plain(&column.example)))
                } else {
                    question
                };
                Question {
                    suggested: suggested.map_or(NOT_USED, StatementField::code).to_owned(),
                    ..question
                }
            })
            .collect()
    }

    fn about_the_statement(&self) -> Vec<Question> {
        let of_the_pdf = evidence_in(&self.item.group);
        let nothing = ConfirmedStatement::default().as_evidence();
        let known = &self.item.next_decision.statement;
        let evidence = known.fill_gaps(of_the_pdf.unwrap_or(&nothing));
        let day = |name, label| Question::new(name, label, Kind::Day);
        let owed = |name, label, balance: &Evidence<AmountOwed>| {
            let hint = "For example 1,234.56. Use a minus sign if the bank owed you.";
            let shown = shown_on_the_pdf(balance, |owed| amount(owed.cents()));
            is_open(balance).then(|| {
                Question::new(name, label, Kind::Text).with_hint(shown.unwrap_or_default() + hint)
            })
        };
        let mut questions: Vec<Question> = is_open(&evidence.account)
            .then(|| about_the_account(&evidence))
            .into_iter()
            .collect();
        if is_open(&evidence.period) {
            let shown = shown_on_the_pdf(&evidence.period, |period| {
                format!("{} to {}", period.first(), period.last())
            });
            let first = day(FIRST_DAY, "First day of the statement period");
            questions.push(first.with_hint(shown.unwrap_or_default()));
            questions.push(day(LAST_DAY, "Last day of the statement period"));
        }
        questions.extend(owed(
            OPENING_BALANCE,
            "What you owed at the start",
            &evidence.opening_balance,
        ));
        questions.extend(owed(
            CLOSING_BALANCE,
            "What you owed at the end",
            &evidence.closing_balance,
        ));
        if of_the_pdf.is_some() && is_open(&evidence.balance_date) {
            let shown = shown_on_the_pdf(&evidence.balance_date, ToString::to_string);
            let is_required = !is_open(&evidence.period);
            let otherwise = if is_required {
                ""
            } else {
                "If you leave it empty, the last day above is used."
            };
            let question = day(BALANCE_DATE, "Date of the closing balance")
                .with_hint(shown.unwrap_or_default() + otherwise);
            questions.push(Question {
                is_required,
                ..question
            });
        }
        let is_currency_open = self.causes.contains(&ReviewCause::CurrencyNotFound)
            || self.causes.contains(&ReviewCause::CurrencyConflicting);
        if is_currency_open || self.typed.has(CURRENCY) {
            let shown = shown_on_the_pdf(&evidence.currency, |currency| currency.code().to_owned());
            questions.push(
                Question::new(CURRENCY, "Currency of the statement", currencies())
                    .with_hint(shown.unwrap_or_default()),
            );
        }
        questions
    }

    fn about_the_direction(&self) -> Option<Question> {
        let can_be_chosen = self.typed.has(SOURCE_SIGN)
            || (self.causes.contains(&ReviewCause::DirectionUnproven)
                && self.groups().any(can_be_read_both_ways));
        can_be_chosen.then(|| {
            Question::new(
                SOURCE_SIGN,
                "How the CSV writes a purchase",
                Kind::Choice(vec![
                    Choice::new(PURCHASES_POSITIVE, "A purchase is a positive number"),
                    Choice::new(PURCHASES_NEGATIVE, "A purchase is a negative number"),
                ]),
            )
            .with_hint("Look for a purchase you remember.")
        })
    }

    fn to_confirm(&self) -> Vec<Question> {
        let is_direction_chosen = self.about_the_direction().is_some();
        Confirmation::ALL
            .into_iter()
            .filter(|confirmation| {
                let is_asked_otherwise =
                    *confirmation == Confirmation::Direction && is_direction_chosen;
                let is_open = self.causes.contains(&confirmation.resolves())
                    || self.typed.is_yes(&confirmation_question(*confirmation));
                is_open && !is_asked_otherwise
            })
            .map(|confirmation| {
                Question::new(
                    confirmation_question(confirmation),
                    confirm(confirmation),
                    Kind::Yes,
                )
            })
            .collect()
    }

    fn to_start_over(&self) -> Vec<Question> {
        let is_read_wrong =
            self.item.assessment.proposed.is_some() && is_about_transactions(&self.causes);
        let read_again = (self.showing.uses_ai && is_read_wrong).then(|| {
            Question::new(READ_AGAIN, "Let AI read the PDF again", Kind::Yes)
                .with_hint("Another model in the configuration may read it better.")
        });
        let answer_again = self.item.has_csv_answers.then(|| {
            Question::new(
                ANSWER_AGAIN,
                "Take my earlier answers about the CSV back",
                Kind::Yes,
            )
            .with_hint("Choose this if one of them was wrong. You can answer again right after.")
        });
        read_again.into_iter().chain(answer_again).collect()
    }

    fn suggest_what_was_typed(&self, question: Question) -> Question {
        if !self.typed.has(&question.name) {
            return question;
        }
        Question {
            suggested: self.typed.get(&question.name).to_owned(),
            ..question
        }
    }

    fn message(&self) -> String {
        let mut lines = vec![file_names(&self.item.group), String::new()];
        let assessment = match self.problem {
            Some(Problem::Unreadable(reason)) => {
                lines.push(format!("Nothing was saved. {reason}"));
                &self.item.assessment
            }
            Some(Problem::StillBlocked(blocked)) => {
                lines.push("Nothing was saved, because with these answers:".to_owned());
                &blocked.assessment
            }
            None => &self.item.assessment,
        };
        lines.extend(self.explanations(&causes_of(&assessment.result)));
        if self.showing.shows_transactions {
            lines.extend(self.transactions(assessment));
        }
        lines.join("\n")
    }

    fn explanations(&self, causes: &BTreeSet<ReviewCause>) -> Vec<String> {
        let asks_about_the_csv = !self.about_the_csv().is_empty();
        let mut reasons: Vec<&str> = causes
            .iter()
            .map(|cause| match cause {
                ReviewCause::SourceUnreadable => {
                    "The CSV does not say everything StatementProof needs to know."
                }
                cause => explain(*cause),
            })
            .collect();
        let asks_for_a_pdf = asks_about_the_csv
            && !self.showing.asks_about_the_csv_first
            && evidence_in(&self.item.group).is_none()
            && self.problem.is_none();
        if asks_for_a_pdf {
            reasons.push(explain(ReviewCause::PdfMissing));
        }
        let mut lines: Vec<String> = reasons
            .into_iter()
            .map(|reason| format!("- {reason}"))
            .collect();
        if let Some(unknown) = self.item.group.unknown_columns() {
            let missing: Vec<&str> = unknown.missing.iter().copied().map(name_needed).collect();
            lines.push(format!(
                "- StatementProof does not know which column holds {}. \
                A choice that is already made is only a suggestion.",
                missing.join(", ")
            ));
        }
        lines
    }

    fn transactions(&self, assessment: &Assessment) -> Vec<String> {
        let group = self.groups().next();
        let latest = group.unwrap_or(&self.item.group);
        let mut lines = differences(latest, assessment);
        if self.about_the_direction().is_some() {
            lines.extend(as_written(latest));
        } else if self.causes.contains(&ReviewCause::DirectionUnproven) {
            lines.extend(as_read(latest));
        }
        if !lines.is_empty() {
            lines.insert(0, String::new());
        }
        lines
    }
}

pub(super) fn file_names(group: &StatementGroup) -> String {
    let names: Vec<String> = group
        .sources
        .iter()
        .map(|source| plain(&source.file.path().display().to_string()))
        .collect();
    names.join(" and ")
}

fn causes_of(result: &ItemResult) -> BTreeSet<ReviewCause> {
    match result {
        ItemResult::NeedsReview(causes) => causes.clone(),
        ItemResult::New(_) | ItemResult::Unchanged(_) | ItemResult::Corrected(_) => BTreeSet::new(),
    }
}

fn can_be_read_both_ways(group: &StatementGroup) -> bool {
    group
        .sources
        .iter()
        .any(|source| matches!(source.content, SourceContent::CsvInEitherDirection { .. }))
}

fn about_the_account(evidence: &StatementEvidence) -> Question {
    let label = "Last four digits of the account number";
    let Evidence::Conflicting { candidates } = &evidence.account else {
        return Question::new(ACCOUNT, label, Kind::Digits);
    };
    let digits: BTreeSet<&str> = candidates
        .iter()
        .map(|candidate| candidate.value.last_digits())
        .collect();
    let choices = digits
        .into_iter()
        .map(|digits| Choice::new(digits, format!("•••• {digits}")));
    Question::new(ACCOUNT, label, Kind::Choice(choices.collect()))
}

fn asks_for_facts(causes: &BTreeSet<ReviewCause>) -> bool {
    use ReviewCause::{
        AccountConflicting, AccountNotFound, BalanceDateConflicting, BalanceDateNotFound,
        ClosingBalanceConflicting, ClosingBalanceNotFound, CurrencyConflicting, CurrencyNotFound,
        OpeningBalanceConflicting, OpeningBalanceNotFound, PeriodConflicting, PeriodNotFound,
    };
    causes.iter().any(|cause| {
        matches!(
            cause,
            AccountConflicting
                | AccountNotFound
                | BalanceDateConflicting
                | BalanceDateNotFound
                | ClosingBalanceConflicting
                | ClosingBalanceNotFound
                | CurrencyConflicting
                | CurrencyNotFound
                | OpeningBalanceConflicting
                | OpeningBalanceNotFound
                | PeriodConflicting
                | PeriodNotFound
        )
    })
}

fn is_about_transactions(causes: &BTreeSet<ReviewCause>) -> bool {
    use ReviewCause::{
        AiRowNotOnPdf, AiRowUnread, BalanceChangeDiffers, NoRowInPeriod, PdfEntryNotReadByAi,
        PostingDateMissing,
    };
    causes.iter().any(|cause| {
        matches!(
            cause,
            AiRowNotOnPdf
                | AiRowUnread
                | BalanceChangeDiffers
                | NoRowInPeriod
                | PdfEntryNotReadByAi
                | PostingDateMissing
        )
    })
}

fn is_open<T>(evidence: &Evidence<T>) -> bool {
    matches!(evidence, Evidence::NotFound | Evidence::Conflicting { .. })
}

fn shown_on_the_pdf<T>(evidence: &Evidence<T>, show: impl Fn(&T) -> String) -> Option<String> {
    let Evidence::Conflicting { candidates } = evidence else {
        return None;
    };
    let shown: Vec<String> = candidates
        .iter()
        .map(|candidate| format!("{} on page {}", show(&candidate.value), candidate.page))
        .collect();
    Some(format!("The PDF shows {}. ", shown.join(" and ")))
}

fn currencies() -> Kind {
    Kind::Choice(
        CURRENCIES
            .map(|currency| Choice::new(currency.code(), currency.code()))
            .to_vec(),
    )
}
