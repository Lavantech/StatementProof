use std::collections::BTreeSet;

use statementproof_application::{Evidence, ReviewCause, StatementEvidence};
use statementproof_domain::{AmountOwed, Currency, Date, StatementPeriod};

use super::form::{Choice, Kind, Question, currencies};
use super::open_item::OpenItem;
use super::question_names::{
    ACCOUNT, BALANCE_DATE, CLOSING_BALANCE, CURRENCY, FIRST_DAY, LAST_DAY, OPENING_BALANCE,
};
use super::shown_text::first_of;
use super::wording::amount;

const MOST_VALUES: usize = 10;
const COUNTS_FOR_THE_CARD: &str = "The answer counts for every statement of this card that does \
    not name its currency.";

impl OpenItem<'_> {
    pub(super) fn about_the_statement(&self) -> Vec<Question> {
        let Ok(printed) = &self.item.pdf.evidence else {
            return Vec::new();
        };
        let evidence = self.item.next_decision.statement.fill_gaps(printed);
        let mut questions = Vec::new();
        let is_asked = evidence.is_scanned;
        questions
            .extend((is_asked || is_open(&evidence.account)).then(|| about_the_account(&evidence)));
        questions.extend(about_the_period(&evidence));
        questions.extend(about_a_balance(
            OPENING_BALANCE,
            "What you owed at the start",
            &evidence.opening_balance,
            is_asked,
        ));
        questions.extend(about_a_balance(
            CLOSING_BALANCE,
            "What you owed at the end",
            &evidence.closing_balance,
            is_asked,
        ));
        questions.extend(about_the_balance_date(&evidence));
        questions.extend(self.about_the_currency(&evidence.currency));
        questions
    }

    fn about_the_currency(&self, currency: &Evidence<Currency>) -> Option<Question> {
        let is_open = self.causes.contains(&ReviewCause::CurrencyNotFound)
            || self.causes.contains(&ReviewCause::CurrencyConflicting);
        (is_open || self.typed.has(CURRENCY)).then(|| {
            let shown = shown_on_the_pdf(currency, |currency| currency.code().to_owned());
            Question::new(CURRENCY, "Currency of the statement", currencies())
                .with_hint(shown.unwrap_or_default() + COUNTS_FOR_THE_CARD)
        })
    }
}

fn about_the_period(evidence: &StatementEvidence) -> Vec<Question> {
    let period = &evidence.period;
    if !evidence.is_scanned && !is_open(period) {
        return Vec::new();
    }
    let known = |day: fn(StatementPeriod) -> Date| Some(day(*period.found()?).to_string());
    let shown = shown_on_the_pdf(period, |period| {
        format!("{} to {}", period.first(), period.last())
    });
    vec![
        Question::new(FIRST_DAY, "First day of the statement period", Kind::Day)
            .with_hint(shown.unwrap_or_default())
            .with_suggestion(known(StatementPeriod::first)),
        Question::new(LAST_DAY, "Last day of the statement period", Kind::Day)
            .with_suggestion(known(StatementPeriod::last)),
    ]
}

fn about_a_balance(
    name: &str,
    label: &str,
    balance: &Evidence<AmountOwed>,
    is_asked: bool,
) -> Option<Question> {
    (is_asked || is_open(balance)).then(|| {
        let shown = shown_on_the_pdf(balance, |owed| amount(owed.cents()));
        let hint = "For example 1,234.56. Use a minus sign if the bank owed you.";
        Question::new(name, label, Kind::Text)
            .with_hint(shown.unwrap_or_default() + hint)
            .with_suggestion(balance.found().map(|owed| amount(owed.cents())))
    })
}

fn about_the_balance_date(evidence: &StatementEvidence) -> Option<Question> {
    let is_asked = evidence.is_scanned || is_open(&evidence.balance_date);
    is_asked.then(|| {
        let shown = shown_on_the_pdf(&evidence.balance_date, ToString::to_string);
        let is_required = !is_open(&evidence.period);
        let otherwise = if is_required {
            ""
        } else {
            "If you leave it empty, the last day above is used."
        };
        let question = Question::new(BALANCE_DATE, "Date of the closing balance", Kind::Day)
            .with_hint(shown.unwrap_or_default() + otherwise);
        Question {
            is_required,
            ..question
        }
        .with_suggestion(evidence.balance_date.found().map(ToString::to_string))
    })
}

pub(super) fn asks_for_facts(causes: &BTreeSet<ReviewCause>) -> bool {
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

fn about_the_account(evidence: &StatementEvidence) -> Question {
    let label = "Last four digits of the account number";
    let Evidence::Conflicting { candidates } = &evidence.account else {
        let known = evidence.account.found();
        return Question::new(ACCOUNT, label, Kind::Digits)
            .with_suggestion(known.map(|account| account.last_digits().to_owned()));
    };
    let digits: BTreeSet<&str> = candidates
        .iter()
        .map(|candidate| candidate.value.last_digits())
        .collect();
    if evidence.is_scanned || digits.len() > MOST_VALUES {
        let shown = shown_on_the_pdf(&evidence.account, |account| {
            account.last_digits().to_owned()
        });
        return Question::new(ACCOUNT, label, Kind::Digits).with_hint(shown.unwrap_or_default());
    }
    let choices = digits
        .into_iter()
        .map(|digits| Choice::new(digits, format!("•••• {digits}")));
    Question::new(ACCOUNT, label, Kind::Choice(choices.collect()))
}

fn is_open<T>(evidence: &Evidence<T>) -> bool {
    matches!(evidence, Evidence::NotFound | Evidence::Conflicting { .. })
}

fn shown_on_the_pdf<T>(evidence: &Evidence<T>, show: impl Fn(&T) -> String) -> Option<String> {
    let Evidence::Conflicting { candidates } = evidence else {
        return None;
    };
    let shown = candidates
        .iter()
        .map(|candidate| format!("{} on page {}", show(&candidate.value), candidate.page));
    let shown = first_of(shown.collect(), MOST_VALUES).join(" and ");
    Some(format!("The PDF shows {shown}. "))
}
