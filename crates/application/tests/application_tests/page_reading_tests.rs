use std::collections::BTreeSet;

use statementproof_application::{
    Candidate, Confirmation, ConfirmedStatement, Evidence, ItemResult, Misread, Misreading,
    Mistake, OwnerDecisions, PrintedDates, ProposalStore, ProposedTransaction, ReadingProblem,
    ReviewCause, RowProblem, StatementEntry, StatementEvidence, StatementPdf, StoreProblem,
    assess_pdf, discard_wrong_reading, find_misreadings, process_statements, record_reading,
    unread_pages, unread_pages_of,
};
use statementproof_domain::{
    AmountOwed, Currency, Date, ForeignDetails, StatementPeriod, TransactionKind,
};

use crate::agreeing_statement::march;
use crate::in_memory_store::InMemoryStore;
use crate::made_up_reading::{RULES, printed_pages, proposed};
use crate::pdfs::{answered, intake, key, of_account, pdf, without_closing_balance};

const PAGE: &str = "Purchases\n4  5  CAFE NORTH  450";
const EMPTY_PAGE: &str = "Total  450";
const IS_THE_LAST_TRY: bool = false;

fn pdf_printing(
    fingerprint: u8,
    pages: &[&str],
    change: impl Fn(&mut StatementEvidence),
) -> StatementPdf {
    pdf(fingerprint, "CAFE", |evidence| {
        evidence.text = printed_pages(pages);
        change(evidence);
    })
}

fn right_answer() -> Vec<ProposedTransaction> {
    vec![proposed(2, ["5", "CAFE NORTH", "450"])]
}

fn unread(store: &InMemoryStore, pdfs: &[StatementPdf]) -> Vec<(u8, usize)> {
    let unread = unread_pages(pdfs, &RULES, store).unwrap();
    unread
        .into_iter()
        .map(|unread| (unread.pdf.sha256()[0], unread.page.number))
        .collect()
}

fn read_next_page(
    store: &mut InMemoryStore,
    pdf: &StatementPdf,
    answer: &[ProposedTransaction],
) -> Result<(), ReadingProblem> {
    let unread = unread_pages([pdf], &RULES, store).unwrap();
    record_reading(&unread[0], answer, IS_THE_LAST_TRY, store)
}

fn process(store: &mut InMemoryStore, pdfs: &[StatementPdf]) -> Vec<ItemResult> {
    let intake = intake(pdfs.to_vec());
    let items = process_statements(intake, &RULES, store).unwrap().items;
    items
        .into_iter()
        .map(|item| item.assessment.result)
        .collect()
}

fn read_and_process(pdf: &StatementPdf, answer: &[ProposedTransaction]) -> ItemResult {
    let mut store = InMemoryStore::default();
    assert_eq!(read_next_page(&mut store, pdf, answer), Ok(()));
    process(&mut store, std::slice::from_ref(pdf)).remove(0)
}

fn mistakes(pdf: &StatementPdf, answer: &[ProposedTransaction]) -> Vec<(usize, Mistake)> {
    let mut store = InMemoryStore::default();
    let refused = read_next_page(&mut store, pdf, answer);
    assert!(store.proposals(&pdf.fingerprint).unwrap().is_empty());
    let Err(ReadingProblem::Misread(misreadings)) = refused else {
        panic!("{refused:?}");
    };
    of_page_one(misreadings)
}

fn of_page_one(misreadings: Vec<Misreading>) -> Vec<(usize, Mistake)> {
    misreadings
        .into_iter()
        .map(|misreading| match misreading.misread {
            Misread::Transaction { page: 1, position } => (position, misreading.mistake),
            other => panic!("{other:?}"),
        })
        .collect()
}

fn told_until_the_last_try(page: &str, answer: &[ProposedTransaction]) -> Vec<(usize, Mistake)> {
    let pdf = pdf_printing(1, &[page], |_| {});
    let mut store = InMemoryStore::default();
    let unread = unread_pages([&pdf], &RULES, &store).unwrap();
    let mut read = |is_last_try| record_reading(&unread[0], answer, is_last_try, &mut store);
    let told = match read(false) {
        Err(ReadingProblem::Misread(misreadings)) => of_page_one(misreadings),
        _ => Vec::new(),
    };
    assert_eq!(read(true), Ok(()));
    told
}

fn review(causes: impl IntoIterator<Item = ReviewCause>) -> ItemResult {
    ItemResult::NeedsReview(causes.into_iter().collect())
}

fn over_lines(
    lines: [usize; 2],
    dates: [Option<&str>; 2],
    [description, amount]: [&str; 2],
) -> ProposedTransaction {
    let [transaction_date, posting_date] = dates.map(|date| date.map(str::to_owned));
    ProposedTransaction {
        last_line: lines[1],
        transaction_date,
        posting_date,
        ..proposed(lines[0], ["", description, amount])
    }
}

#[test]
fn a_pdf_is_read_once_and_recorded() {
    let pdfs = [pdf_printing(1, &[PAGE], |_| {})];
    let mut store = InMemoryStore::default();
    assert_eq!(unread(&store, &pdfs), [(1, 1)]);

    read_next_page(&mut store, &pdfs[0], &right_answer()).unwrap();

    assert_eq!(unread(&store, &pdfs), []);
    assert!(matches!(
        process(&mut store, &pdfs)[..],
        [ItemResult::New(_)]
    ));
    assert_eq!(
        process(&mut store, &pdfs),
        [ItemResult::Unchanged(key("1234"))]
    );
    assert_eq!(unread(&store, &pdfs), []);
    let recorded = &store.details[&key("1234")];
    let transactions = &recorded.contents().transactions;
    assert_eq!(transactions.len(), 1);
    assert_eq!(transactions[0].description, "CAFE NORTH");
    assert_eq!(transactions[0].amount.cents(), -450);
    assert_eq!(transactions[0].bank_id, None);
}

#[test]
fn an_interrupted_reading_continues_with_the_missing_page() {
    let pdfs = [
        pdf_printing(1, &[PAGE, EMPTY_PAGE], |_| {}),
        pdf_printing(2, &[PAGE], of_account("9876")),
    ];
    let mut store = InMemoryStore::default();
    assert_eq!(unread(&store, &pdfs), [(1, 1), (1, 2), (2, 1)]);

    read_next_page(&mut store, &pdfs[0], &right_answer()).unwrap();
    read_next_page(&mut store, &pdfs[1], &right_answer()).unwrap();

    assert_eq!(unread(&store, &pdfs), [(1, 2)]);
    let results = process(&mut store, &pdfs);
    assert_eq!(results[0], review([ReviewCause::PagesNotRead]));
    assert!(matches!(results[1..], [ItemResult::New(_)]));

    read_next_page(&mut store, &pdfs[0], &[]).unwrap();

    assert!(matches!(
        process(&mut store, &pdfs[..1])[..],
        [ItemResult::New(_)]
    ));
}

#[test]
fn only_a_result_that_waits_for_the_pages_names_them() {
    let pdf = pdf_printing(1, &[PAGE, EMPTY_PAGE], |_| {});
    let mut store = InMemoryStore::default();
    read_next_page(&mut store, &pdf, &right_answer()).unwrap();
    let unread_after = |result: &ItemResult| {
        let unread = unread_pages_of(&pdf, result, &store).unwrap();
        let numbers = unread.iter().map(|unread| unread.page.number);
        numbers.collect::<Vec<_>>()
    };

    assert_eq!(unread_after(&review([ReviewCause::PagesNotRead])), [2]);
    assert_eq!(unread_after(&ItemResult::Unchanged(key("1234"))), []);
}

#[test]
fn a_page_that_another_program_read_meanwhile_is_not_read_twice() {
    let pdf = pdf_printing(1, &[PAGE], |_| {});
    let mut store = InMemoryStore {
        read_meanwhile: Some(right_answer()),
        ..InMemoryStore::default()
    };

    assert_eq!(read_next_page(&mut store, &pdf, &[]), Ok(()));

    assert!(matches!(
        process(&mut store, &[pdf])[..],
        [ItemResult::New(_)]
    ));
}

#[test]
fn a_reading_that_cannot_be_saved_is_reported() {
    let pdf = pdf_printing(1, &[PAGE], |_| {});
    let mut store = InMemoryStore {
        proposal_problem: Some(StoreProblem::Unavailable),
        ..InMemoryStore::default()
    };

    assert_eq!(
        read_next_page(&mut store, &pdf, &right_answer()),
        Err(ReadingProblem::Store(StoreProblem::Unavailable))
    );
}

#[test]
fn an_answer_that_is_not_printed_on_the_page_is_never_used() {
    let printed = proposed(2, ["5", "CAFE NORTH", "450"]);
    let with_dates = |dates| over_lines([2, 2], dates, ["CAFE NORTH", "450"]);
    let on_lines = |lines| over_lines(lines, [Some("4"), Some("5")], ["CAFE NORTH", "450"]);
    let pdf = pdf_printing(1, &[PAGE], |_| {});
    for (wrong, mistake) in [
        (with_dates([Some("4"), Some("6")]), Mistake::DateNotPrinted),
        (with_dates([Some("3"), Some("5")]), Mistake::DateNotPrinted),
        (with_dates([None, Some("6")]), Mistake::DateNotPrinted),
        (
            proposed(2, ["5", "CAFE SOUTH", "450"]),
            Mistake::DescriptionNotPrinted,
        ),
        (
            proposed(2, ["5", "", "450"]),
            Mistake::DescriptionNotPrinted,
        ),
        (
            proposed(2, ["5", "CAFE", "4500"]),
            Mistake::AmountNotPrinted,
        ),
        (on_lines([1, 1]), Mistake::DateNotPrinted),
        (on_lines([2, 1]), Mistake::LinesNotOnPage),
        (on_lines([0, 2]), Mistake::LinesNotOnPage),
        (on_lines([2, 3]), Mistake::LinesNotOnPage),
    ] {
        assert_eq!(mistakes(&pdf, &[wrong]), [(1, mistake)]);
    }
    assert_eq!(
        mistakes(&pdf, &[printed.clone(), printed.clone()]),
        [(1, Mistake::LinesUsedTwice), (2, Mistake::LinesUsedTwice)]
    );
    assert!(matches!(
        read_and_process(&pdf, &[printed]),
        ItemResult::New(_)
    ));
}

#[test]
fn only_the_wrong_transactions_of_an_answer_are_named() {
    let page = "4  5  CAFE  225\n4  5  SHOP  225\n4  5  PARK  300";
    let pdf = pdf_printing(1, &[page], |_| {});
    let answer = [
        proposed(1, ["5", "CAFE", "225"]),
        proposed(2, ["5", "SHOP", "22"]),
        over_lines([3, 3], [Some("4"), None], ["LAKE", "300"]),
    ];

    assert_eq!(
        mistakes(&pdf, &answer),
        [
            (2, Mistake::AmountNotPrinted),
            (3, Mistake::DescriptionNotPrinted)
        ]
    );
}

#[test]
fn two_equal_transactions_are_both_read_from_their_own_lines() {
    let page = "4  5  CAFE  225\n4  5  CAFE  225";
    let pdf = pdf_printing(1, &[page], |evidence| evidence.entries.clear());
    let line = |line| proposed(line, ["5", "CAFE", "225"]);

    assert!(matches!(
        read_and_process(&pdf, &[line(2), line(1)]),
        ItemResult::New(_)
    ));
}

#[test]
fn parts_of_different_transactions_are_never_put_together() {
    let page = "Statement\nTotal  450\n4  5\nCAFE\n200\n7  8\nSHOP\n250";
    let pdf = pdf_printing(1, &[page], |evidence| evidence.entries.clear());
    let cafe = |lines, texts| over_lines(lines, [Some("4"), Some("5")], texts);
    let shop = |lines, texts| over_lines(lines, [Some("7"), Some("8")], texts);
    let right_shop = || shop([6, 8], ["SHOP", "250"]);
    assert!(matches!(
        read_and_process(&pdf, &[cafe([3, 5], ["CAFE", "200"]), right_shop()]),
        ItemResult::New(_)
    ));

    for (cafe, shop, mistake) in [
        (
            cafe([3, 8], ["SHOP", "200"]),
            shop([3, 8], ["CAFE", "250"]),
            Mistake::LinesUsedTwice,
        ),
        (
            cafe([3, 6], ["CAFE", "200"]),
            right_shop(),
            Mistake::LinesUsedTwice,
        ),
        (
            cafe([1, 5], ["Statement", "200"]),
            right_shop(),
            Mistake::DescriptionNotPrinted,
        ),
    ] {
        assert_eq!(mistakes(&pdf, &[cafe, shop])[0], (1, mistake));
    }
}

#[test]
fn a_date_or_a_sign_the_page_prints_once_is_not_used_twice_or_left_out() {
    for (page, dates, mistake) in [
        (
            "5  CAFE  450",
            [Some("5"), Some("5")],
            Mistake::DateNotPrinted,
        ),
        (
            "4  5  CAFE  450  CR",
            [Some("4"), Some("5")],
            Mistake::SignLeftOut,
        ),
        (
            "4  5  CAFE  450  -",
            [Some("4"), Some("5")],
            Mistake::SignLeftOut,
        ),
    ] {
        let pdf = pdf_printing(1, &[page], |evidence| evidence.entries.clear());

        let answer = [over_lines([1, 1], dates, ["CAFE", "450"])];

        assert_eq!(mistakes(&pdf, &answer), [(1, mistake)]);
    }
}

fn foreign(details: [Option<&str>; 3]) -> ForeignDetails {
    let [amount, currency, exchange_rate] = details.map(|text| text.map(str::to_owned));
    ForeignDetails {
        amount,
        currency,
        exchange_rate,
    }
}

#[test]
fn foreign_details_count_only_when_the_lines_print_them() {
    let page = "4  5  CAFE  450\n329 USD  1.3678 exchange rate\nUSD 450 1.5";
    let pdf = pdf_printing(1, &[page], |_| {});
    let answer = |last_line, details| ProposedTransaction {
        foreign: foreign(details),
        ..over_lines([1, last_line], [Some("4"), Some("5")], ["CAFE", "450"])
    };
    let right = [Some("329"), Some("USD"), Some("1.3678")];
    for (last_line, details, mistake) in [
        (1, right, Mistake::ForeignDetailsNotPrinted),
        (
            2,
            [Some("328"), Some("USD"), Some("1.3678")],
            Mistake::ForeignDetailsNotPrinted,
        ),
        (
            2,
            [Some("329"), Some("EUR"), Some("1.3678")],
            Mistake::ForeignDetailsNotPrinted,
        ),
        (
            2,
            [Some("329"), Some("USD"), Some("1.3")],
            Mistake::ForeignDetailsNotPrinted,
        ),
        (
            2,
            [Some("450"), Some("USD"), Some("1.3678")],
            Mistake::ForeignDetailsNotPrinted,
        ),
    ] {
        assert_eq!(
            mistakes(&pdf, &[answer(last_line, details)]),
            [(1, mistake)]
        );
    }
    for (last_line, details) in [
        (2, right),
        (2, [Some("329"), Some("USD"), None]),
        (2, [None, None, Some("1.3678")]),
        (2, [None; 3]),
        (3, [Some("450"), Some("USD"), Some("1.3678")]),
    ] {
        assert!(matches!(
            read_and_process(&pdf, &[answer(last_line, details)]),
            ItemResult::New(_)
        ));
    }
}

fn recorded(pdf: &StatementPdf, answer: &[ProposedTransaction]) -> Vec<ProposedTransaction> {
    let mut store = InMemoryStore::default();
    let unread = unread_pages([pdf], &RULES, &store).unwrap();
    assert_eq!(
        record_reading(&unread[0], answer, false, &mut store),
        Ok(())
    );
    store.proposals(&pdf.fingerprint).unwrap()[&1].clone()
}

#[test]
fn foreign_details_that_the_page_prints_clearly_are_recorded_without_the_assistant() {
    let cafe = || over_lines([1, 1], [Some("4"), Some("5")], ["CAFE", "450"]);
    let shop = |line| over_lines([line, line], [Some("6"), Some("7")], ["SHOP", "0"]);
    let whole = [Some("329"), Some("USD"), Some("1.3678")];
    let rate = "329 USD  1.3678 exchange rate";
    for (below, answer, details, last_line) in [
        (rate.to_owned(), vec![cafe()], whole, 2),
        (format!("NORTH ROAD\n\n{rate}"), vec![cafe()], whole, 4),
        (
            format!("{rate}\n6  7  SHOP  0"),
            vec![cafe(), shop(3)],
            whole,
            2,
        ),
        (
            format!("6  7  SHOP  0\n{rate}"),
            vec![shop(2), cafe()],
            whole,
            3,
        ),
        (
            "12.50 EUR at 1.3678".to_owned(),
            vec![cafe()],
            [Some("12.50"), Some("EUR"), None],
            2,
        ),
        (
            "EUR  12.50\n12.50 EUR".to_owned(),
            vec![cafe()],
            [Some("12.50"), Some("EUR"), None],
            2,
        ),
        (
            "12,500.00 DONG  NORTH ROAD".to_owned(),
            vec![cafe()],
            [Some("12,500.00"), Some("DONG"), None],
            2,
        ),
        (
            "12.50 Hong Kong Dollar NORTH".to_owned(),
            vec![cafe()],
            [Some("12.50"), Some("Hong Kong Dollar"), None],
            2,
        ),
        (
            "12.50 SINGAPORE  450\nDOLLAR  NORTH".to_owned(),
            vec![cafe()],
            [Some("12.50"), Some("SINGAPORE DOLLAR"), None],
            3,
        ),
        (
            "TAUX DE CHANGE 1,3678".to_owned(),
            vec![cafe()],
            [None, None, Some("1,3678")],
            2,
        ),
        ("A12.50 EUR".to_owned(), vec![cafe()], [None; 3], 1),
        (
            "500 JPY".to_owned(),
            vec![cafe()],
            [Some("500"), Some("JPY"), None],
            2,
        ),
        (
            "12.50 UNIT ED STATES DOL LAR".to_owned(),
            vec![cafe()],
            [Some("12.50"), Some("UNIT ED STATES DOL LAR"), None],
            2,
        ),
        ("Total 12.50".to_owned(), vec![cafe()], [None; 3], 1),
        ("12.50  Total".to_owned(), vec![cafe()], [None; 3], 1),
        (
            "12.50 NORTH 7 DOLLAR".to_owned(),
            vec![cafe()],
            [None; 3],
            1,
        ),
        ("12.50 CR".to_owned(), vec![cafe()], [None; 3], 1),
        ("12.50 CAD".to_owned(), vec![cafe()], [None; 3], 1),
        ("CAD 4.50".to_owned(), vec![cafe()], [None; 3], 1),
        ("450 EUR".to_owned(), vec![cafe()], [None; 3], 1),
        (
            "NORTH ROAD 12 EUROPE".to_owned(),
            vec![cafe()],
            [None; 3],
            1,
        ),
        (
            format!("One\nTwo\nThree\n{rate}"),
            vec![cafe()],
            [None; 3],
            1,
        ),
        (
            "Our exchange rate has a fee".to_owned(),
            vec![cafe()],
            [None; 3],
            1,
        ),
    ] {
        let pdf = pdf_printing(1, &[&format!("4  5  CAFE  450\n{below}")], |_| {});
        let recorded = recorded(&pdf, &answer);
        let position = recorded.iter().position(|one| one.last_line == last_line);
        let found = position.map(|position| &recorded[position].foreign);

        assert_eq!(found, Some(&foreign(details)), "{below}");
    }
}

#[test]
fn a_foreign_amount_in_the_row_or_beside_a_name_is_recorded() {
    let pdf = pdf_printing(1, &["4  5  CAFE 12,500.00 DONG  450"], |_| {});
    for description in ["CAFE 12,500.00 DONG", "CAFE"] {
        let answer = over_lines([1, 1], [Some("4"), Some("5")], [description, "450"]);

        let recorded = recorded(&pdf, &[answer]);

        assert_eq!(
            recorded[0].foreign,
            foreign([Some("12,500.00"), Some("DONG"), None]),
            "{description}"
        );
    }
}

#[test]
fn an_unclear_rate_on_the_lines_of_a_transaction_is_never_left_out() {
    let pdf = pdf_printing(1, &["4  5  CAFE  450\nExchange rate 1.3678 1.4"], |_| {});
    let answer = [over_lines([1, 2], [Some("4"), Some("5")], ["CAFE", "450"])];
    let mut store = InMemoryStore::default();
    let unread = unread_pages([&pdf], &RULES, &store).unwrap();

    let result = record_reading(&unread[0], &answer, true, &mut store);

    let Err(ReadingProblem::Misread(misreadings)) = result else {
        panic!("the rate is missing");
    };
    assert_eq!(
        of_page_one(misreadings),
        [(1, Mistake::ForeignDetailsLeftOut)]
    );
}

#[test]
fn an_amount_is_not_called_foreign_while_the_currency_of_the_card_is_unknown() {
    let answer = [over_lines([1, 1], [Some("4"), Some("5")], ["CAFE", "450"])];
    for (below, is_recorded) in [("12.50 USD", false), ("12.50 EUR", true)] {
        let page = format!("4  5  CAFE  450\n{below}");
        let pdf = pdf_printing(1, &[&page], |evidence| {
            evidence.currency = Evidence::NotFound;
        });
        let mut store = InMemoryStore::default();
        let unread = unread_pages([&pdf], &RULES, &store).unwrap();

        let result = record_reading(&unread[0], &answer, false, &mut store);

        assert_eq!(result.is_ok(), is_recorded, "{below}");
    }
}

#[test]
fn unclear_foreign_details_may_only_be_left_out_at_the_last_try() {
    let answer = [over_lines([1, 1], [Some("4"), Some("5")], ["CAFE", "450"])];
    for below in [
        "12.50 EUR\n13.10 EUR",
        "12.50 EUR\n12.50 USD",
        "12.50 EUR\n13.10 USD",
        "NORTH CUP 12 ROAD",
        "329 USD  1.3678  1.5 exchange rate",
    ] {
        let page = format!("4  5  CAFE  450\n{below}");

        assert_eq!(
            told_until_the_last_try(&page, &answer),
            [(1, Mistake::ForeignDetailsLeftOut)],
            "{below}"
        );
    }
}

#[test]
fn a_description_may_only_be_cut_short_at_the_last_try() {
    let page = "4 5 CAFE ON LAKE  Food  450\nNORTH ROAD";
    let told = |description| {
        let answer = over_lines([1, 2], [Some("4"), Some("5")], [description, "450"]);
        told_until_the_last_try(page, &[answer])
    };

    for whole in ["CAFE ON LAKE", "CAFE ON LAKE Food NORTH ROAD", "NORTH ROAD"] {
        assert_eq!(told(whole), [], "{whole}");
    }
    for cut_short in ["CAFE ON", "ON LAKE", "CAFE", "CAFE ON LAKE Food NORTH"] {
        let mistake = [(1, Mistake::DescriptionCutShort)];
        assert_eq!(told(cut_short), mistake, "{cut_short}");
    }
}

#[test]
fn a_category_counts_only_when_it_fills_columns_of_the_lines() {
    let page = "4  5  FAR TRAVEL  Meals and  450\n\nFun  Sports\nTravel";
    let pdf = pdf_printing(1, &[page], |_| {});
    let answer = |last_line, category: Option<&str>| ProposedTransaction {
        category: category.map(str::to_owned),
        ..over_lines(
            [1, last_line],
            [Some("4"), Some("5")],
            ["FAR TRAVEL", "450"],
        )
    };

    for (last_line, category) in [
        (3, ""),
        (3, "Travel"),
        (3, "TRAVEL"),
        (3, "FAR TRAVEL"),
        (3, "Meals"),
        (3, "meals and"),
        (3, "Meals and450"),
        (3, "Meals and 450"),
        (3, "Fun Sports"),
        (3, "Fun Meals and"),
        (3, "Meals and Fun Sports"),
        (1, "Meals and Fun"),
    ] {
        assert_eq!(
            mistakes(&pdf, &[answer(last_line, Some(category))]),
            [(1, Mistake::CategoryNotPrinted)],
            "{category}"
        );
    }
    for (last_line, category) in [
        (1, None),
        (3, Some("Meals and Fun")),
        (3, Some("Sports")),
        (4, Some("Meals and Fun Travel")),
        (4, Some("Travel")),
    ] {
        assert!(matches!(
            read_and_process(&pdf, &[answer(last_line, category)]),
            ItemResult::New(_)
        ));
    }
}

#[test]
fn a_category_with_the_name_of_the_shop_is_printed_twice() {
    let answer = || ProposedTransaction {
        category: Some("Travel".to_owned()),
        ..over_lines([1, 1], [Some("4"), Some("5")], ["Travel", "450"])
    };
    let once = pdf_printing(1, &["4  5  Travel  450"], |_| {});
    let twice = pdf_printing(1, &["4  5  Travel  Travel  450"], |_| {});

    assert_eq!(
        mistakes(&once, &[answer()]),
        [(1, Mistake::CategoryNotPrinted)]
    );
    assert!(matches!(
        read_and_process(&twice, &[answer()]),
        ItemResult::New(_)
    ));
}

#[test]
fn a_fee_named_after_the_exchange_rate_needs_no_rate() {
    for name in ["EXCHANGE RATE ADJUSTMENT", "EXCHANGE RATE FEE 2.5%"] {
        let pdf = pdf_printing(1, &[&format!("4  5  {name}  450")], |_| {});
        let answer = over_lines([1, 1], [Some("4"), Some("5")], [name, "450"]);
        let result = read_and_process(&pdf, &[answer]);
        assert!(matches!(result, ItemResult::New(_)), "{name}");
    }
}

#[test]
fn an_exchange_rate_is_only_missing_when_several_numbers_could_be_it() {
    for (line, is_missing) in [
        ("TAUX DE CHANGE 1,3678 1,4", true),
        ("Exchange Rate: 1.3678", false),
        ("The exchange rate has a fee", false),
        ("NORTH 1.3678", false),
    ] {
        let pdf = pdf_printing(1, &[&format!("4  5  CAFE  450\n{line}")], |_| {});
        let answer = [over_lines([1, 2], [Some("4"), Some("5")], ["CAFE", "450"])];
        if is_missing {
            assert_eq!(
                mistakes(&pdf, &answer),
                [(1, Mistake::ForeignDetailsLeftOut)],
                "{line}"
            );
        } else {
            let result = read_and_process(&pdf, &answer);
            assert!(matches!(result, ItemResult::New(_)), "{line}");
        }
    }
}

#[test]
fn a_posting_date_only_the_assistant_names_does_not_count() {
    let printed = |dates| {
        move |evidence: &mut StatementEvidence| {
            evidence.entries[0].dates = dates;
        }
    };
    let one = PrintedDates::One(march(5));
    let two = PrintedDates::Two(march(4), march(5));
    for (page, on_the_pdf, dates, is_proven) in [
        ("5  CAFE  450", one, [None, Some("5")], false),
        ("5  CAFE  450  28", one, [Some("5"), Some("28")], false),
        ("4  5  CAFE  450", two, [None, Some("4")], false),
        ("4  5  CAFE  450", two, [None, Some("5")], true),
        (
            "4  5  CAFE  450",
            PrintedDates::Unclear,
            [None, Some("5")],
            false,
        ),
        (
            "4  5  CAFE  450",
            PrintedDates::Unclear,
            [Some("4"), Some("5")],
            true,
        ),
    ] {
        let pdf = pdf_printing(1, &[page], printed(on_the_pdf));

        let result = read_and_process(&pdf, &[over_lines([1, 1], dates, ["CAFE", "450"])]);

        if is_proven {
            assert!(matches!(result, ItemResult::New(_)));
        } else {
            assert_eq!(result, review([ReviewCause::PostingDateMissing]));
        }
    }
}

#[test]
fn transactions_that_cancel_out_and_are_not_on_the_pdf_block_the_statement() {
    let page = format!("{PAGE}\n1  2  Opened  300\n1  2  Paid  300\n1  2  Fee  0");
    let mut paid = over_lines([4, 4], [Some("1"), Some("2")], ["Paid", "300"]);
    paid.kind = TransactionKind::Payment;
    let opened = over_lines([3, 3], [Some("1"), Some("2")], ["Opened", "300"]);
    let free = over_lines([5, 5], [Some("1"), Some("2")], ["Fee", "0"]);
    let cafe = || proposed(2, ["5", "CAFE NORTH", "450"]);
    let pdf = pdf_printing(1, &[&page], |_| {});

    assert_eq!(
        read_and_process(&pdf, &[cafe(), opened, paid]),
        review([ReviewCause::AiRowNotOnPdf])
    );
    assert!(matches!(
        read_and_process(&pdf, &[cafe(), free]),
        ItemResult::New(_)
    ));
}

#[test]
fn a_purchase_and_two_payments_that_cancel_it_block_the_statement() {
    let page = format!("{PAGE}\n1  2  Opened  300\n1  2  Paid  100\n1  2  Paid  200");
    let paid = |line, amount| ProposedTransaction {
        kind: TransactionKind::Payment,
        ..over_lines([line, line], [Some("1"), Some("2")], ["Paid", amount])
    };
    let answer = [
        proposed(2, ["5", "CAFE NORTH", "450"]),
        over_lines([3, 3], [Some("1"), Some("2")], ["Opened", "300"]),
        paid(4, "100"),
        paid(5, "200"),
    ];

    assert_eq!(
        read_and_process(&pdf_printing(1, &[&page], |_| {}), &answer),
        review([ReviewCause::AiRowNotOnPdf])
    );
}

#[test]
fn a_recorded_statement_is_not_read_again_from_another_copy_of_the_pdf() {
    let mut store = InMemoryStore::default();
    let original = pdf_printing(1, &[PAGE], |_| {});
    read_next_page(&mut store, &original, &right_answer()).unwrap();
    process(&mut store, &[original]);

    for change in [
        (|_: &mut StatementEvidence| {}) as fn(&mut StatementEvidence),
        without_closing_balance,
        |evidence| evidence.currency = Evidence::NotFound,
    ] {
        let copy = [pdf_printing(2, &[PAGE], change)];
        assert_eq!(unread(&store, &copy), []);
        assert_eq!(
            process(&mut store, &copy),
            [ItemResult::Unchanged(key("1234"))]
        );
    }

    let another_total = pdf_printing(3, &[PAGE], |evidence| {
        evidence.opening_balance = Evidence::Found {
            value: AmountOwed::from_cents(20_000),
            page: 1,
        };
    });
    assert_eq!(unread(&store, &[another_total]), [(3, 1)]);
}

#[test]
fn a_transaction_that_was_left_out_blocks_the_statement_and_is_named() {
    let pdf = pdf_printing(1, &[EMPTY_PAGE, PAGE], |evidence| {
        evidence.entries = vec![StatementEntry {
            page: 2,
            line: 2,
            dates: PrintedDates::One(march(5)),
            printed_cents: 450,
        }];
    });
    let mut store = InMemoryStore::default();
    for _ in 0..2 {
        read_next_page(&mut store, &pdf, &[]).unwrap();
    }

    assert_eq!(
        misreadings(&store, &pdf),
        [
            Misreading {
                misread: Misread::Line { page: 2, line: 2 },
                mistake: Mistake::TransactionLeftOut,
            },
            Misreading {
                misread: Misread::Statement,
                mistake: Mistake::DoesNotAddUp,
            },
        ]
    );
    assert_eq!(
        process(&mut store, &[pdf]),
        [review([
            ReviewCause::PdfEntryNotReadByAi,
            ReviewCause::BalanceChangeDiffers
        ])]
    );
}

fn misreadings(store: &InMemoryStore, pdf: &StatementPdf) -> Vec<Misreading> {
    find_misreadings(&pdf.fingerprint, &intake(vec![pdf.clone()]), &RULES, store).unwrap()
}

#[test]
fn a_transaction_that_is_unclear_or_made_up_is_named_by_its_page() {
    let second = "4  5  CAFE NORTH  450\n4  5  SHOP  300-\n1  2  Opened  300\n1  2  Paid  300";
    let pdf = pdf_printing(1, &["7  8  LAKE  0", second], |_| {});
    let mut paid = over_lines([4, 4], [Some("1"), Some("2")], ["Paid", "300"]);
    paid.kind = TransactionKind::Payment;
    let mut store = InMemoryStore::default();
    let first = [over_lines([1, 1], [Some("7"), Some("8")], ["LAKE", "0"])];
    read_next_page(&mut store, &pdf, &first).unwrap();
    let answer = [
        proposed(1, ["5", "CAFE NORTH", "450"]),
        proposed(2, ["5", "SHOP", "300-"]),
        over_lines([3, 3], [Some("1"), Some("2")], ["Opened", "300"]),
        paid,
    ];
    read_next_page(&mut store, &pdf, &answer).unwrap();

    let of_page_two = |position, mistake| Misreading {
        misread: Misread::Transaction { page: 2, position },
        mistake,
    };
    assert_eq!(
        misreadings(&store, &pdf),
        [
            of_page_two(2, Mistake::AmountUnclear),
            of_page_two(3, Mistake::NotATransaction),
            of_page_two(4, Mistake::NotATransaction),
        ]
    );
    assert_eq!(
        process(&mut store, &[pdf]),
        [review([
            ReviewCause::AiRowUnread,
            ReviewCause::AiRowNotOnPdf
        ])]
    );
}

#[test]
fn a_wrong_reading_is_noticed_before_the_owner_names_the_currency() {
    let without_currency = |evidence: &mut StatementEvidence| {
        evidence.currency = Evidence::NotFound;
        evidence.entries = vec![StatementEntry {
            page: 1,
            line: 2,
            dates: PrintedDates::Two(march(4), march(5)),
            printed_cents: 450,
        }];
    };
    let pdf = pdf_printing(1, &[PAGE], without_currency);
    let mut store = InMemoryStore::default();
    read_next_page(&mut store, &pdf, &[]).unwrap();

    let found = misreadings(&store, &pdf).into_iter();
    assert_eq!(
        found.map(|found| found.mistake).collect::<Vec<_>>(),
        [Mistake::TransactionLeftOut, Mistake::DoesNotAddUp]
    );
    assert_eq!(
        read_and_process(&pdf, &right_answer()),
        review([ReviewCause::CurrencyNotFound])
    );
}

#[test]
fn a_description_goes_on_after_words_that_belong_to_other_fields() {
    let page = "4  5  CAFE ON  12.50 EUR  450\nNORTH ROAD  Food";
    let pdf = pdf_printing(1, &[page], |_| {});
    let with = |description| ProposedTransaction {
        category: Some("Food".to_owned()),
        foreign: ForeignDetails {
            amount: Some("12.50".to_owned()),
            currency: Some("EUR".to_owned()),
            exchange_rate: None,
        },
        ..over_lines([1, 2], [Some("4"), Some("5")], [description, "450"])
    };

    for whole in ["CAFE ON NORTH ROAD", "CAFE ON", "NORTH ROAD"] {
        assert!(matches!(
            read_and_process(&pdf, &[with(whole)]),
            ItemResult::New(_)
        ));
    }
    for with_a_gap in ["CAFE NORTH ROAD", "CAFE ON ROAD", "NORTH ROAD CAFE ON"] {
        assert_eq!(
            mistakes(&pdf, &[with(with_a_gap)]),
            [(1, Mistake::DescriptionNotPrinted)],
            "{with_a_gap}"
        );
    }
}

#[test]
fn a_mistake_says_which_value_is_unclear() {
    for (problem, mistake) in [
        (RowProblem::InvalidTransactionDate, Mistake::DateUnclear),
        (RowProblem::InvalidPostingDate, Mistake::DateUnclear),
        (
            RowProblem::PostedBeforeTransacted,
            Mistake::PostedBeforeMade,
        ),
        (RowProblem::InvalidAmount, Mistake::AmountUnclear),
        (
            RowProblem::SignContradictsDirection,
            Mistake::SignContradictsType,
        ),
        (
            RowProblem::InvalidForeignDetails,
            Mistake::ForeignDetailsUnclear,
        ),
    ] {
        assert_eq!(Mistake::from(problem), mistake);
    }
}

#[test]
fn a_right_reading_has_no_misreadings() {
    let right = pdf_printing(1, &[PAGE], |_| {});
    let incomplete = pdf_printing(2, &[PAGE], without_closing_balance);
    let mut store = InMemoryStore::default();
    assert_eq!(misreadings(&store, &right), []);
    for pdf in [&right, &incomplete] {
        read_next_page(&mut store, pdf, &right_answer()).unwrap();
        assert_eq!(misreadings(&store, pdf), []);
    }
    let absent = pdf_printing(3, &[PAGE], |_| {}).fingerprint;
    assert_eq!(
        find_misreadings(&absent, &intake(vec![right]), &RULES, &store),
        Ok(Vec::new())
    );
}

#[test]
fn a_pdf_without_a_currency_waits_for_the_owner_after_the_reading() {
    let candidate = |value| Candidate { value, page: 1 };
    for (evidence_of_currency, cause) in [
        (Evidence::NotFound, ReviewCause::CurrencyNotFound),
        (
            Evidence::Conflicting {
                candidates: vec![candidate(Currency::Cad), candidate(Currency::Usd)],
            },
            ReviewCause::CurrencyConflicting,
        ),
    ] {
        let pdf = pdf_printing(1, &[PAGE], |evidence| {
            evidence.currency = evidence_of_currency.clone();
        });
        let mut store = InMemoryStore::default();
        read_next_page(&mut store, &pdf, &right_answer()).unwrap();

        assert_eq!(
            process(&mut store, std::slice::from_ref(&pdf)),
            [review([cause])]
        );

        let currency = ConfirmedStatement {
            currency: Some(Currency::Cad),
            ..ConfirmedStatement::default()
        };
        let answered = [answered(&pdf, currency)].into_iter().collect();
        let assessment = assess_pdf(&pdf, &answered, &RULES, &store).unwrap();
        assert!(matches!(assessment.result, ItemResult::New(_)));
        assert_eq!(assessment.proposed.len(), 1);
    }
}

#[test]
fn a_statement_whose_details_were_forgotten_is_not_read_again() {
    let pdfs = [pdf_printing(1, &[PAGE], |_| {})];
    let mut store = InMemoryStore::default();
    read_next_page(&mut store, &pdfs[0], &right_answer()).unwrap();
    process(&mut store, &pdfs);
    store.forget_details();
    store.proposed.clear();

    assert_eq!(unread(&store, &pdfs), []);
    assert_eq!(
        process(&mut store, &pdfs),
        [review([ReviewCause::DetailsForgotten])]
    );

    let in_dollars = |evidence: &mut StatementEvidence| {
        evidence.currency = Evidence::Found {
            value: Currency::Usd,
            page: 1,
        };
    };
    let next_month = |evidence: &mut StatementEvidence| {
        evidence.period = Evidence::Found {
            value: StatementPeriod::new(march(31), Date::new(2026, 4, 30).unwrap()).unwrap(),
            page: 1,
        };
    };
    for another_statement in [
        pdf_printing(1, &[PAGE], of_account("9876")),
        pdf_printing(1, &[PAGE], in_dollars),
        pdf_printing(1, &[PAGE], next_month),
    ] {
        assert_eq!(unread(&store, &[another_statement]), [(1, 1)]);
    }
}

#[test]
fn only_a_wrong_reading_of_the_named_pdf_is_discarded() {
    let wrong = || pdf_printing(1, &[PAGE], without_closing_balance);
    let right = || pdf_printing(2, &[PAGE], of_account("9876"));
    let unfinished = || pdf_printing(3, &[PAGE, EMPTY_PAGE], of_account("5555"));
    let absent = pdf_printing(4, &[PAGE], |_| {});
    let mut store = InMemoryStore::default();
    for pdf in [wrong(), right(), unfinished()] {
        read_next_page(&mut store, &pdf, &right_answer()).unwrap();
    }
    let kept = |store: &InMemoryStore| {
        [wrong(), right(), unfinished()].map(|pdf| store.proposals(&pdf.fingerprint).unwrap().len())
    };
    let intake = intake(vec![wrong(), right(), unfinished()]);

    for pdf in [right(), unfinished(), absent] {
        let is_discarded = discard_wrong_reading(&pdf.fingerprint, &intake, &RULES, &mut store);
        assert_eq!(is_discarded, Ok(false));
        assert_eq!(kept(&store), [1, 1, 1]);
    }

    for is_discarded in [true, false] {
        let pdf = wrong().fingerprint;
        let result = discard_wrong_reading(&pdf, &intake, &RULES, &mut store);
        assert_eq!(result, Ok(is_discarded));
        assert_eq!(kept(&store), [0, 1, 1]);
    }
    assert_eq!(store.decisions, []);
}

#[test]
fn a_new_reading_needs_a_new_confirmation_of_the_direction() {
    let pdf = pdf_printing(1, &[PAGE], without_closing_balance);
    let mut store = InMemoryStore::default();
    read_next_page(&mut store, &pdf, &right_answer()).unwrap();
    let both = ConfirmedStatement {
        confirmations: BTreeSet::from([Confirmation::Direction, Confirmation::NoBankIds]),
        ..ConfirmedStatement::default()
    };
    store.decisions = vec![answered(&pdf, both)];

    let fingerprint = pdf.fingerprint;
    let is_discarded = discard_wrong_reading(&fingerprint, &intake(vec![pdf]), &RULES, &mut store);

    assert_eq!(is_discarded, Ok(true));
    let decisions: OwnerDecisions = store.decisions.into_iter().collect();
    assert_eq!(
        decisions.confirmed(&fingerprint).confirmations,
        BTreeSet::from([Confirmation::NoBankIds])
    );
}

#[test]
fn a_proposal_and_a_page_stay_out_of_debug_output() {
    let text = printed_pages(&[PAGE]);

    assert_eq!(
        format!("{:?}", text.pages[0]),
        "PrintedPage { number: 1, .. }"
    );
    assert_eq!(
        format!("{:?}", proposed(2, ["5", "CAFE NORTH", "450"])),
        "ProposedTransaction { first_line: 2, last_line: 2, .. }"
    );
}
