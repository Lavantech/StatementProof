use std::collections::BTreeSet;

use statementproof_application::{ConfirmedStatement, Evidence, ReviewCause, StatementEvidence};
use statementproof_domain::{AmountOwed, Currency, StatementPeriod};

use super::form::{Choice, Kind, Question, currencies};
use super::open_item::OpenItem;
use super::question_names::{
    ACCOUNT, BALANCE_DATE, CLOSING_BALANCE, CURRENCY, FIRST_DAY, LAST_DAY, OPENING_BALANCE,
};
use super::shown_text::first_of;
use super::transactions::evidence_in;
use super::wording::amount;

const MOST_VALUES: usize = 10;

impl OpenItem<'_> {
    pub(super) fn about_the_statement(&self) -> Vec<Question> {
        let of_the_pdf = evidence_in(&self.item.group);
        let nothing = ConfirmedStatement::default().as_evidence();
        let known = &self.item.next_decision.statement;
        let evidence = known.fill_gaps(of_the_pdf.unwrap_or(&nothing));
        let mut questions = Vec::new();
        questions.extend(is_open(&evidence.account).then(|| about_the_account(&evidence)));
        questions.extend(about_the_period(&evidence.period));
        questions.extend(about_a_balance(
            OPENING_BALANCE,
            "What you owed at the start",
            &evidence.opening_balance,
        ));
        questions.extend(about_a_balance(
            CLOSING_BALANCE,
            "What you owed at the end",
            &evidence.closing_balance,
        ));
        questions.extend(of_the_pdf.and_then(|_| about_the_balance_date(&evidence)));
        questions.extend(self.about_the_currency(&evidence.currency));
        questions
    }

    fn about_the_currency(&self, currency: &Evidence<Currency>) -> Option<Question> {
        let is_open = self.causes.contains(&ReviewCause::CurrencyNotFound)
            || self.causes.contains(&ReviewCause::CurrencyConflicting);
        (is_open || self.typed.has(CURRENCY)).then(|| {
            let shown = shown_on_the_pdf(currency, |currency| currency.code().to_owned());
            Question::new(CURRENCY, "Currency of the statement", currencies())
                .with_hint(shown.unwrap_or_default())
        })
    }
}

fn about_the_period(period: &Evidence<StatementPeriod>) -> Vec<Question> {
    if !is_open(period) {
        return Vec::new();
    }
    let shown = shown_on_the_pdf(period, |period| {
        format!("{} to {}", period.first(), period.last())
    });
    vec![
        Question::new(FIRST_DAY, "First day of the statement period", Kind::Day)
            .with_hint(shown.unwrap_or_default()),
        Question::new(LAST_DAY, "Last day of the statement period", Kind::Day),
    ]
}

fn about_a_balance(name: &str, label: &str, balance: &Evidence<AmountOwed>) -> Option<Question> {
    is_open(balance).then(|| {
        let shown = shown_on_the_pdf(balance, |owed| amount(owed.cents()));
        let hint = "For example 1,234.56. Use a minus sign if the bank owed you.";
        Question::new(name, label, Kind::Text).with_hint(shown.unwrap_or_default() + hint)
    })
}

fn about_the_balance_date(evidence: &StatementEvidence) -> Option<Question> {
    is_open(&evidence.balance_date).then(|| {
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
        return Question::new(ACCOUNT, label, Kind::Digits);
    };
    let digits: BTreeSet<&str> = candidates
        .iter()
        .map(|candidate| candidate.value.last_digits())
        .collect();
    if digits.len() > MOST_VALUES {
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
