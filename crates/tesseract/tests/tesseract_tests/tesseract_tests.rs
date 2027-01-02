use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use statementproof_application::EvidenceProblem;
use statementproof_made_up_statements::as_recognized_by_tesseract;
use statementproof_pdf_statements::{PagePicture, RecognizedLine, TextRecognition};
use statementproof_tesseract::Tesseract;

use crate::made_up_program::MadeUpProgram;

fn picture() -> PagePicture {
    PagePicture {
        width: 3,
        height: 2,
        gray: vec![0, 1, 2, 253, 254, 255],
    }
}

fn recognize(program: &MadeUpProgram) -> Result<Vec<RecognizedLine>, EvidenceProblem> {
    Tesseract::new(Some(program.path())).recognize(picture())
}

#[test]
fn every_word_keeps_its_place_on_its_line() {
    let answer = as_recognized_by_tesseract("Nov 16|\"SHOP\t$84.75\n  \nNov 17|CAFE É NOTHING");
    let answer = answer.replace("NOTHING", " ");
    let program = MadeUpProgram::that_answers(&answer);

    let lines = recognize(&program).unwrap();

    let words = |line: &RecognizedLine| -> Vec<(String, u16, u16)> {
        let words = line.words.iter();
        words
            .map(|word| (word.text.clone(), word.left, word.right))
            .collect()
    };
    let word = |text: &str, left, right| (text.to_owned(), left, right);
    let places: Vec<(u16, u16)> = lines
        .iter()
        .map(|line| (line.bottom, line.height))
        .collect();
    assert_eq!(places, [(136, 36), (196, 36), (256, 36)]);
    assert_eq!(
        words(&lines[0]),
        [
            word("Nov", 100, 154),
            word("16", 172, 208),
            word("\"SHOP", 520, 610),
            word("$84.75", 628, 736)
        ]
    );
    assert_eq!(words(&lines[1]), []);
    assert_eq!(
        words(&lines[2])[2..],
        [word("CAFE", 520, 592), word("É", 610, 628)]
    );
}

#[test]
fn the_program_gets_the_picture_without_a_file() {
    let program = MadeUpProgram::that_answers(&as_recognized_by_tesseract("Nov"));

    recognize(&program).unwrap();

    let seen = fs::read(program.beside("seen")).unwrap();
    assert_eq!(seen, b"P5\n3 2\n255\n\x00\x01\x02\xfd\xfe\xff");
    let asked = fs::read_to_string(program.beside("asked")).unwrap();
    assert_eq!(asked, "stdin stdout --psm 6 tsv\n");
}

#[test]
fn a_program_that_fails_or_talks_nonsense_makes_the_scan_unclear() {
    let complete = as_recognized_by_tesseract("Nov");
    for program in [
        MadeUpProgram::that_runs("cat > /dev/null; exit 1"),
        MadeUpProgram::that_runs("exit 1"),
        MadeUpProgram::that_answers(&complete.replace("\t36\t", "\thigh\t")),
        MadeUpProgram::that_answers(&complete.replace("level", "depth")),
        MadeUpProgram::that_runs("cat > /dev/null; printf '\\377'"),
        MadeUpProgram::that_runs("cat > /dev/null; exec yes"),
    ] {
        assert_eq!(
            recognize(&program).err(),
            Some(EvidenceProblem::ScanUnclear)
        );
    }
}

#[test]
fn a_program_that_hangs_is_stopped() {
    let program = MadeUpProgram::that_runs("exec sleep 60");
    let started = Instant::now();

    let tesseract = Tesseract::new(Some(program.path()));
    let tesseract = tesseract.that_takes_at_most(Duration::from_millis(50));

    assert_eq!(
        tesseract.recognize(picture()).err(),
        Some(EvidenceProblem::ScanUnclear)
    );
    assert!(started.elapsed() < Duration::from_secs(30));
}

#[test]
fn the_program_is_looked_for_where_the_owner_keeps_programs() {
    let program = MadeUpProgram::that_answers(&as_recognized_by_tesseract("Nov"));
    let folders = program.path().parent().unwrap().into();

    let tesseract = Tesseract::new(None).that_is_looked_for_in(folders);

    assert!(tesseract.recognize(picture()).is_ok());
    assert!(program.beside("seen").exists());
}

#[test]
fn a_missing_program_is_named_as_the_reason() {
    let nowhere = Tesseract::new(Some(PathBuf::from("/nowhere/tesseract")));

    assert_eq!(
        nowhere.recognize(picture()).err(),
        Some(EvidenceProblem::TextRecognitionMissing)
    );
}
