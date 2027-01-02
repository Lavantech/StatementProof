use statementproof_domain::TransactionKind::{
    self, CashAdvance, Fee, Interest, Payment, Purchase, Refund,
};
use statementproof_made_up_statements::{
    COMMON_CASES, KnownTransaction, Line, MadeUpStatement, made_up_statements,
};

const MANY: usize = 500;
const MOST_LINES_ON_A_PAGE: usize = 40;

fn varied() -> Vec<MadeUpStatement> {
    made_up_statements(MANY).split_off(COMMON_CASES)
}

fn texts(statement: &MadeUpStatement) -> String {
    let lines = statement.pages.iter().flatten();
    let texts = lines.filter_map(|line| match line {
        Line::Text(text) => Some(text.as_str()),
        Line::Entry(_) => None,
    });
    texts.collect::<Vec<_>>().join("\n")
}

fn entries(statement: &MadeUpStatement) -> impl Iterator<Item = &KnownTransaction> {
    let lines = statement.pages.iter().flatten();
    lines.filter_map(|line| match line {
        Line::Entry(entry) => Some(entry),
        Line::Text(_) => None,
    })
}

fn percent(part: usize, whole: usize) -> usize {
    part * 100 / whole
}

#[test]
fn every_model_gets_the_same_statements() {
    let names = |statements: &[MadeUpStatement]| -> Vec<(String, String)> {
        let described = statements
            .iter()
            .map(|statement| (statement.name.clone(), texts(statement)));
        described.collect()
    };

    assert_eq!(names(&varied()), names(&varied()));
    assert_eq!(varied().len(), MANY - COMMON_CASES);
    assert_eq!(varied()[0].name, "Card 1000, Jan");
}

#[test]
fn every_kind_of_transaction_is_there_under_its_usual_name() {
    let statements = varied();
    let all: Vec<&KnownTransaction> = statements.iter().flat_map(entries).collect();
    let of_kind = |kind: TransactionKind| all.iter().filter(move |entry| entry.kind == kind);

    for (kind, name) in [
        (Payment, "PAYMENT THANK YOU"),
        (Interest, "INTEREST CHARGE"),
        (Fee, "ANNUAL FEE"),
        (CashAdvance, "CASH ADVANCE"),
    ] {
        assert!(of_kind(kind).count() > 0, "{name}");
        assert!(of_kind(kind).all(|entry| entry.description == name));
    }
    assert!(of_kind(Refund).count() > 0);
    let purchases = of_kind(Purchase).count();
    let foreign = all.iter().filter(|entry| entry.is_foreign()).count();
    assert!((5..15).contains(&percent(foreign, purchases)));
    assert!(percent(purchases, all.len()) > 70);
}

#[test]
fn a_page_is_filled_before_the_next_one_starts() {
    let statements = varied();
    let pages = statements.iter().flat_map(|statement| &statement.pages);

    assert_eq!(pages.map(Vec::len).max(), Some(MOST_LINES_ON_A_PAGE));
    let has_several = |statement: &&MadeUpStatement| statement.pages.len() > 1;
    let long = statements.iter().filter(has_several).count();
    assert!((20..80).contains(&percent(long, statements.len())));
}

#[test]
fn a_credit_shows_its_sign_or_stands_under_its_own_heading() {
    let statements = varied();
    let (with_headings, without): (Vec<_>, Vec<_>) = statements
        .iter()
        .partition(|statement| texts(statement).contains("Payments and credits"));

    assert!((15..35).contains(&percent(with_headings.len(), statements.len())));
    let is_marked =
        |entry: &KnownTransaction| entry.amount.starts_with("-$") || entry.amount.ends_with(" CR");
    let all_without = || without.iter().copied().flat_map(entries);
    for entry in all_without() {
        let is_a_credit = matches!(entry.kind, Payment | Refund);
        assert_eq!(is_marked(entry), is_a_credit, "{}", entry.amount);
    }
    assert!(all_without().any(|entry| entry.amount.ends_with(" CR")));
    assert!(all_without().any(|entry| entry.amount.starts_with("-$")));
    let mut under_headings = with_headings.iter().copied().flat_map(entries);
    assert!(!under_headings.any(is_marked));
}
