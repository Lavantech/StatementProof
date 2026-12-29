mod support;

use statementproof_application::MatchCertainty::{Alone, MostEntriesShared, Unclear};
use statementproof_application::{
    Evidence, MatchCertainty, ParsedStatement, PrintedDates, RowProblem, StatementEvidence,
    match_statements,
};
use statementproof_domain::StatementPeriod;
use support::{Purchase, csv_with, march, pdf_between, pdf_with};

const FIRST_CARD: [Purchase; 4] = [(3, 1_250), (9, 335), (9, 335), (20, 8_400)];
const SECOND_CARD: [Purchase; 4] = [(2, 999), (11, 4_500), (15, 335), (28, 12_000)];

type Group = (Vec<usize>, Vec<usize>, MatchCertainty);

fn matches(csvs: &[ParsedStatement], pdfs: &[StatementEvidence]) -> Vec<Group> {
    let csvs: Vec<&ParsedStatement> = csvs.iter().collect();
    let pdfs: Vec<&StatementEvidence> = pdfs.iter().collect();
    let mut groups: Vec<Group> = match_statements(&csvs, &pdfs)
        .into_iter()
        .map(|group| (group.csvs, group.pdfs, group.certainty))
        .collect();
    groups.sort_by(|left, right| (&left.0, &left.1).cmp(&(&right.0, &right.1)));
    groups
}

#[test]
fn each_csv_finds_its_own_pdf_in_any_order() {
    let csvs = [csv_with(&FIRST_CARD), csv_with(&SECOND_CARD)];

    assert_eq!(
        matches(&csvs, &[pdf_with(&SECOND_CARD), pdf_with(&FIRST_CARD)]),
        [
            (vec![0], vec![1], MostEntriesShared),
            (vec![1], vec![0], MostEntriesShared)
        ]
    );
    assert_eq!(
        matches(&csvs, &[pdf_with(&FIRST_CARD), pdf_with(&SECOND_CARD)]),
        [
            (vec![0], vec![0], MostEntriesShared),
            (vec![1], vec![1], MostEntriesShared)
        ]
    );
}

#[test]
fn the_same_month_on_two_cards_is_not_a_match() {
    assert_eq!(
        matches(&[csv_with(&FIRST_CARD)], &[pdf_with(&SECOND_CARD)]),
        [(vec![], vec![0], Alone), (vec![0], vec![], Alone)]
    );
}

#[test]
fn the_same_amounts_on_other_days_are_not_a_match() {
    let a_day_later = FIRST_CARD.map(|(day, cents)| (day + 1, cents));

    assert_eq!(
        matches(&[csv_with(&FIRST_CARD)], &[pdf_with(&a_day_later)]),
        [(vec![], vec![0], Alone), (vec![0], vec![], Alone)]
    );
}

#[test]
fn a_pair_that_contradicts_itself_is_still_a_pair() {
    let mut changed = FIRST_CARD;
    changed[3].1 += 1;

    assert_eq!(
        matches(&[csv_with(&changed)], &[pdf_with(&FIRST_CARD)]),
        [(vec![0], vec![0], MostEntriesShared)]
    );
}

#[test]
fn exactly_half_is_not_enough_on_either_side() {
    let half = &FIRST_CARD[..2];
    let more_than_half = &FIRST_CARD[..3];

    for (csv, pdf) in [(half, &FIRST_CARD[..]), (&FIRST_CARD[..], half)] {
        assert_eq!(
            matches(&[csv_with(csv)], &[pdf_with(pdf)]),
            [(vec![0], vec![0], Unclear)]
        );
    }
    for (csv, pdf) in [
        (more_than_half, &FIRST_CARD[..]),
        (&FIRST_CARD[..], more_than_half),
    ] {
        assert_eq!(
            matches(&[csv_with(csv)], &[pdf_with(pdf)]),
            [(vec![0], vec![0], MostEntriesShared)]
        );
    }
}

#[test]
fn repeated_purchases_count_as_often_as_both_sides_have_them() {
    let once = [(9, 335)];
    let often = [(9, 335); 4];

    assert_eq!(
        matches(&[csv_with(&often)], &[pdf_with(&once)]),
        [(vec![0], vec![0], Unclear)]
    );
}

#[test]
fn two_pdfs_that_fit_one_csv_stay_together() {
    let mut nearly_the_same = FIRST_CARD;
    nearly_the_same[0].1 += 1;

    assert_eq!(
        matches(
            &[csv_with(&FIRST_CARD), csv_with(&SECOND_CARD)],
            &[
                pdf_with(&FIRST_CARD),
                pdf_with(&SECOND_CARD),
                pdf_with(&nearly_the_same)
            ]
        ),
        [
            (vec![0], vec![0, 2], MostEntriesShared),
            (vec![1], vec![1], MostEntriesShared)
        ]
    );
}

#[test]
fn two_csvs_that_fit_one_pdf_stay_together() {
    assert_eq!(
        matches(
            &[csv_with(&FIRST_CARD), csv_with(&FIRST_CARD[..3])],
            &[pdf_with(&FIRST_CARD)]
        ),
        [(vec![0, 1], vec![0], MostEntriesShared)]
    );
}

#[test]
fn one_purchase_in_common_does_not_blur_two_clear_pairs() {
    let mut second_card = SECOND_CARD;
    second_card[0] = FIRST_CARD[0];

    assert_eq!(
        matches(
            &[csv_with(&FIRST_CARD), csv_with(&second_card)],
            &[pdf_with(&FIRST_CARD), pdf_with(&second_card)]
        ),
        [
            (vec![0], vec![0], MostEntriesShared),
            (vec![1], vec![1], MostEntriesShared)
        ]
    );
}

#[test]
fn a_csv_with_other_dates_too_still_matches_the_pdf_it_covers() {
    let longer = [(3, 1_250), (9, 335), (18, 700), (19, 800), (20, 900)];
    let pdf = pdf_between(1, 10, &[(3, 1_250), (9, 335)]);

    assert_eq!(
        matches(&[csv_with(&longer)], &[pdf]),
        [(vec![0], vec![0], MostEntriesShared)]
    );
}

#[test]
fn a_csv_over_consecutive_pdfs_matches_each_of_them() {
    let first_half = pdf_between(1, 14, &FIRST_CARD[..3]);
    let second_half = pdf_between(15, 31, &FIRST_CARD[3..]);
    let later_pdf_first = [second_half, first_half];

    assert_eq!(
        matches(&[csv_with(&FIRST_CARD)], &later_pdf_first),
        [
            (vec![0], vec![0], MostEntriesShared),
            (vec![0], vec![1], MostEntriesShared)
        ]
    );
    let shorter_copy = csv_with(&FIRST_CARD[..3]);
    assert_eq!(
        matches(&[csv_with(&FIRST_CARD), shorter_copy], &later_pdf_first),
        [(vec![0, 1], vec![0, 1], MostEntriesShared)]
    );
}

#[test]
fn pdfs_that_share_a_day_are_not_consecutive() {
    let pdfs = [
        pdf_between(1, 15, &FIRST_CARD[..3]),
        pdf_between(15, 31, &FIRST_CARD[3..]),
    ];

    assert_eq!(
        matches(&[csv_with(&FIRST_CARD)], &pdfs),
        [(vec![0], vec![0, 1], MostEntriesShared)]
    );
}

#[test]
fn a_csv_that_mixes_two_cards_is_unclear() {
    let both: Vec<Purchase> = FIRST_CARD.into_iter().chain(SECOND_CARD).collect();

    assert_eq!(
        matches(
            &[csv_with(&both)],
            &[pdf_with(&FIRST_CARD), pdf_with(&SECOND_CARD)]
        ),
        [(vec![0], vec![0, 1], Unclear)]
    );
}

#[test]
fn a_pdf_without_clear_dates_is_never_more_than_a_possible_match() {
    let mut pdf = pdf_with(&FIRST_CARD);
    pdf.period = Evidence::NotFound;
    for entry in &mut pdf.entries {
        entry.dates = PrintedDates::Unclear;
    }

    assert_eq!(
        matches(&[csv_with(&FIRST_CARD)], &[pdf]),
        [(vec![0], vec![0], Unclear)]
    );
}

#[test]
fn a_pdf_without_readable_entries_may_belong_to_a_csv_of_the_same_dates() {
    let mut march_pdf = pdf_with(&[]);
    let csv = [csv_with(&FIRST_CARD)];
    assert_eq!(
        matches(&csv, &[march_pdf.clone()]),
        [(vec![0], vec![0], Unclear)]
    );

    march_pdf.period = Evidence::NotFound;
    assert_eq!(
        matches(&csv, &[march_pdf.clone()]),
        [(vec![0], vec![0], Unclear)]
    );

    march_pdf.period = Evidence::Found {
        value: StatementPeriod::new(march(21), march(31)).unwrap(),
        page: 1,
    };
    assert_eq!(
        matches(&csv, &[march_pdf]),
        [(vec![], vec![0], Alone), (vec![0], vec![], Alone)]
    );
}

#[test]
fn a_csv_without_transactions_may_only_belong_to_a_pdf_without_entries() {
    assert_eq!(
        matches(&[csv_with(&[])], &[pdf_with(&FIRST_CARD), pdf_with(&[])]),
        [(vec![], vec![0], Alone), (vec![0], vec![1], Unclear)]
    );
}

#[test]
fn a_row_that_could_not_be_read_is_not_shared() {
    let mut csv = csv_with(&FIRST_CARD);
    csv.rows[0].outcome = Err(RowProblem::InvalidAmount);
    csv.rows[1].outcome = Err(RowProblem::InvalidAmount);

    assert_eq!(
        matches(&[csv], &[pdf_with(&FIRST_CARD)]),
        [(vec![0], vec![0], Unclear)]
    );
}

#[test]
fn nothing_to_match_gives_no_groups() {
    assert_eq!(matches(&[], &[]), []);
}
