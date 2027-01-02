use std::collections::BTreeSet;

use statementproof_application::{ItemResult, Mistake, ReviewCause};
use statementproof_domain::Fingerprint;
use statementproof_local_workspace::{
    Configuration, LocalWorkspace, PageMistake, PageReading, PageToRead, ReadingProgress,
};
use statementproof_made_up_statements::draw_pages;

use crate::bank_files::BankFiles;
use crate::made_up_assistant::{answer, read_everything, read_on};
use crate::mood::Mood;
use crate::synthetic_statement::text_of;

const LINES_ON_A_PAGE: usize = 50;
const MOST_CHARACTERS: usize = 12_000;
const TOTAL: &str = "Total interest charges|$1.00";

struct Home {
    files: BankFiles,
    workspace: LocalWorkspace,
}

impl Home {
    fn new() -> Self {
        let files = BankFiles::new();
        files.add_month(0);
        Self::open(files)
    }

    fn open(files: BankFiles) -> Self {
        let configuration = Configuration::parse(&files.settings("")).unwrap();
        let workspace = LocalWorkspace::open(configuration).unwrap();
        Self { files, workspace }
    }

    fn process(&self) -> Vec<ItemResult> {
        let items = self.workspace.process().unwrap().items.into_iter();
        items.map(|item| item.assessment.result).collect()
    }

    fn pdfs(&self) -> Vec<Fingerprint> {
        let statements = self.workspace.take_in().unwrap().statements;
        statements.iter().map(|pdf| pdf.fingerprint).collect()
    }

    fn waiting(&self) -> Vec<usize> {
        let review = self.workspace.review().unwrap();
        let waiting = self.workspace.pages_waiting(&review).unwrap();
        waiting.into_values().collect()
    }

    fn allows_another(&self, pdf: Fingerprint) -> bool {
        self.workspace.allow_another_reading(pdf).unwrap()
    }

    fn next_pages(&self) -> Vec<PageToRead> {
        let progress = self.workspace.read_pages(Vec::new(), Vec::new());
        progress.unwrap().pages
    }
}

fn review<const N: usize>(causes: [ReviewCause; N]) -> Vec<ItemResult> {
    vec![ItemResult::NeedsReview(BTreeSet::from(causes))]
}

fn left_out() -> Vec<ItemResult> {
    review([
        ReviewCause::PdfEntryNotReadByAi,
        ReviewCause::BalanceChangeDiffers,
    ])
}

#[test]
fn a_statement_that_the_assistant_reads_is_recorded_with_its_real_words() {
    let home = Home::new();
    assert_eq!(home.process(), review([ReviewCause::PagesNotRead]));
    assert_eq!(home.waiting(), [1]);

    let pages = home.next_pages();
    let progress = home
        .workspace
        .read_pages(answer(Mood::Careful, &pages), Vec::new())
        .unwrap();

    assert_eq!(progress.accepted, 1);
    assert_eq!((progress.pages.len(), progress.pages_left), (0, 0));
    assert_eq!(progress.mistakes, []);
    assert_eq!(home.waiting(), [0; 0]);
    let results = home.process();
    let [ItemResult::New(statement)] = &results[..] else {
        panic!("{results:?}");
    };
    let transactions = &statement.contents().transactions;
    let read: Vec<(&str, i64)> = transactions
        .iter()
        .map(|transaction| (transaction.description.as_str(), transaction.amount.cents()))
        .collect();
    assert_eq!(
        read,
        [("SYNTHETIC CAFE", -4_25), ("SYNTHETIC SHOP", -615_50)]
    );
}

#[test]
fn a_reading_can_be_looked_up_with_its_real_words() {
    let home = Home::new();
    let [pdf] = home.pdfs()[..] else {
        panic!("one statement is there");
    };
    assert!(home.workspace.reading_of(&pdf).unwrap().is_empty());

    read_everything(Mood::Careful, &home.workspace);

    let reading = home.workspace.reading_of(&pdf).unwrap();
    let amounts: Vec<&str> = reading[&1]
        .iter()
        .map(|proposal| proposal.amount.as_str())
        .collect();
    assert_eq!(amounts, ["$4.25", "$615.50"]);
}

#[test]
fn a_page_shows_no_name_number_or_amount() {
    let home = Home::new();

    let [page] = &home.next_pages()[..] else {
        panic!("one page waits");
    };

    assert_eq!(
        page.lines,
        [
            "1| Statement period: Jan 1, 2020 – Jan 28, 2020",
            "2| Account number: **** **** **** W1",
            "3| Previous balance  New balance  Minimum payment",
            "4| A2  A3  A4",
            "5| Trans date  Post date  Description  Amount (CAD)",
            "6| Jan 3  Jan 4  W5 W6  A7",
            "7| Jan 15  Jan 16  W8 W9  A10",
        ]
    );
}

#[test]
fn a_transaction_that_was_left_out_is_named_once_and_then_left_to_the_owner() {
    let home = Home::new();
    let pages = home.next_pages();
    let page = Some(pages[0].page.clone());
    let left_out_again = || answer(Mood::LeavesOneOut, &pages);

    let first = home
        .workspace
        .read_pages(left_out_again(), Vec::new())
        .unwrap();
    let second = home
        .workspace
        .read_pages(left_out_again(), Vec::new())
        .unwrap();

    assert_eq!(
        first.mistakes,
        [
            PageMistake {
                page,
                transaction: None,
                line: Some(7),
                mistake: Mistake::TransactionLeftOut,
            },
            PageMistake {
                page: None,
                transaction: None,
                line: None,
                mistake: Mistake::DoesNotAddUp,
            },
        ]
    );
    assert_eq!(first.pages, pages);
    assert_eq!((second.accepted, second.mistakes), (1, Vec::new()));
    assert_eq!(second.pages, []);
    assert_eq!(home.process(), left_out());
}

#[test]
fn a_reading_that_was_corrected_in_time_is_recorded() {
    let home = Home::new();
    let first = answer(Mood::LeavesOneOut, &home.next_pages());
    home.workspace.read_pages(first, Vec::new()).unwrap();

    assert_eq!(read_everything(Mood::Careful, &home.workspace), 1);

    assert!(matches!(home.process()[..], [ItemResult::New(_)]));
}

#[test]
fn a_pdf_is_given_up_after_three_wrong_answers_about_one_page() {
    let home = Home::new();
    let pages = home.next_pages();
    for tries_left in [2, 1, 0] {
        let progress = home
            .workspace
            .read_pages(answer(Mood::Invents, &pages), Vec::new())
            .unwrap();

        assert_eq!(progress.accepted, 0);
        let [mistake] = &progress.mistakes[..] else {
            panic!("one transaction is wrong");
        };
        assert_eq!(mistake.page.as_ref(), Some(&pages[0].page));
        assert_eq!(mistake.transaction, Some(1));
        assert_eq!(mistake.mistake, Mistake::AmountNotPrinted);
        assert_eq!(progress.pages.is_empty(), tries_left == 0);
        assert_eq!(home.waiting().is_empty(), tries_left == 0);
    }

    assert_eq!(home.process(), review([ReviewCause::PagesNotRead]));
    assert_eq!(home.workspace.statements(&BTreeSet::new()).unwrap(), []);
    assert!(home.allows_another(home.pdfs()[0]));
    assert_eq!(home.waiting(), [1]);
    read_everything(Mood::Careful, &home.workspace);
    assert!(matches!(home.process()[..], [ItemResult::New(_)]));
}

#[test]
fn an_exchange_rate_that_stays_left_out_never_holds_a_statement_back() {
    let files = BankFiles::new();
    let foreign = format!("{}\n20.00 USD|1.36950|1.4 exchange rate", text_of(0));
    files.write("a.pdf", draw_pages(&[&foreign]));
    let home = Home::open(files);
    let pages = home.next_pages();
    let read = || {
        let careless = answer(Mood::Careful, &pages);
        home.workspace.read_pages(careless, Vec::new()).unwrap()
    };

    for _ in 0..2 {
        let progress = read();
        let mistakes = progress.mistakes.iter().map(|mistake| mistake.mistake);
        assert_eq!(
            mistakes.collect::<Vec<_>>(),
            [Mistake::ForeignDetailsLeftOut]
        );
        assert_eq!(progress.pages, pages);
    }
    assert_eq!(read().accepted, 1);

    assert!(matches!(home.process()[..], [ItemResult::New(_)]));
}

#[test]
fn a_reading_that_only_lacks_details_is_kept_when_the_assistant_gives_up() {
    for gives_up_at_once in [true, false] {
        let files = BankFiles::new();
        let foreign = format!("{}\n20.00 USD|1.36950|1.4 exchange rate", text_of(0));
        files.write("a.pdf", draw_pages(&[&foreign]));
        let home = Home::open(files);
        let pages = home.next_pages();
        let read = |mood| {
            let answer = answer(mood, &pages);
            home.workspace.read_pages(answer, Vec::new()).unwrap()
        };

        assert_eq!(read(Mood::Careful).accepted, 0);
        let last = if gives_up_at_once {
            let unreadable = vec![pages[0].page.clone()];
            home.workspace.read_pages(Vec::new(), unreadable).unwrap()
        } else {
            assert_eq!(read(Mood::Invents).accepted, 0);
            read(Mood::Invents)
        };

        assert!(last.mistakes.is_empty() && last.pages.is_empty());
        assert!(matches!(home.process()[..], [ItemResult::New(_)]));
    }
}

#[test]
fn a_page_the_assistant_cannot_read_holds_back_only_its_own_pdf() {
    let files = BankFiles::new();
    files.write("a.pdf", draw_pages(&[&*text_of(0), TOTAL]));
    files.add_month(1);
    let home = Home::open(files);
    let pages = home.next_pages();
    assert_eq!(pages.len(), 3);
    assert_eq!(home.waiting().iter().sum::<usize>(), 3);

    let progress = home
        .workspace
        .read_pages(
            answer(Mood::Careful, &pages[2..]),
            vec![pages[1].page.clone()],
        )
        .unwrap();

    assert_eq!((progress.accepted, progress.pages.len()), (1, 0));
    assert_eq!(home.waiting(), [0; 0]);
    assert!(matches!(
        &home.process()[..],
        [ItemResult::NeedsReview(_), ItemResult::New(_)]
    ));
}

#[test]
fn the_owner_can_have_a_pdf_read_again_three_times() {
    let home = Home::new();
    home.files.add_month(1);
    read_everything(Mood::LeavesOneOut, &home.workspace);
    let pdfs = home.pdfs();
    for _ in 0..3 {
        assert!(home.allows_another(pdfs[0]));
        assert_eq!(read_everything(Mood::LeavesOneOut, &home.workspace), 2);
    }

    assert!(!home.allows_another(pdfs[0]));
    assert_eq!(home.waiting(), [0; 0]);
    assert!(home.allows_another(pdfs[1]));
    assert_eq!(home.waiting(), [1]);
}

#[test]
fn only_a_reading_that_was_thrown_away_counts_as_another_one() {
    let home = Home::new();
    let pdf = home.pdfs()[0];
    for _ in 0..4 {
        assert!(home.allows_another(pdf));
    }
    read_everything(Mood::LeavesOneOut, &home.workspace);

    assert!(home.allows_another(pdf));

    assert_eq!(home.waiting(), [1]);
}

#[test]
fn a_reading_survives_a_restart() {
    let home = Home::new();
    read_everything(Mood::Careful, &home.workspace);

    let restarted = Home::open(home.files);

    assert_eq!(restarted.waiting(), [0; 0]);
    assert!(matches!(restarted.process()[..], [ItemResult::New(_)]));
}

#[test]
fn an_answer_about_a_page_that_does_not_wait_is_named() {
    let home = Home::new();
    let pages = home.next_pages();
    read_everything(Mood::Careful, &home.workspace);

    let unknown = |page: &str| PageReading {
        page: page.to_owned(),
        transactions: Vec::new(),
    };
    let read_twice = pages[0].page.clone();
    let progress = home
        .workspace
        .read_pages(
            vec![unknown(&read_twice), unknown("made-up")],
            vec!["also-made-up".to_owned()],
        )
        .unwrap();

    assert_eq!(progress.accepted, 0);
    assert_eq!(
        progress.unknown_pages,
        [read_twice.as_str(), "made-up", "also-made-up"]
    );
}

#[test]
fn pages_come_in_parts_that_an_assistant_can_take_in() {
    let files = BankFiles::new();
    let page = |words: usize| {
        let line = "interest ".repeat(words) + "|$1.00\n";
        line.repeat(LINES_ON_A_PAGE)
    };
    let pages = [text_of(0), page(6), page(6), page(6), page(6), page(40)];
    files.write("long.pdf", draw_pages(&pages));
    let home = Home::open(files);
    let go_on = |progress: &ReadingProgress| {
        assert_eq!(progress.mistakes, []);
        read_on(Mood::Careful, &home.workspace, progress)
    };
    let shown = |progress: &ReadingProgress| (progress.pages.len(), progress.pages_left);

    let first = home.workspace.read_pages(Vec::new(), Vec::new()).unwrap();
    let second = go_on(&first);
    let third = go_on(&second);

    assert_eq!(shown(&first), (4, 2));
    assert_eq!(shown(&second), (1, 1));
    assert_eq!(shown(&third), (1, 0));
    let characters = |page: &PageToRead| page.lines.iter().map(String::len).sum::<usize>();
    assert!(first.pages.iter().map(characters).sum::<usize>() <= MOST_CHARACTERS);
    assert!(characters(&third.pages[0]) > MOST_CHARACTERS);
}
