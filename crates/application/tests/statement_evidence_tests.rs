use statementproof_application::{Candidate, Evidence};

#[test]
fn debug_output_names_the_page_and_never_the_value() {
    let page = 3;
    for (evidence, shown) in [
        (
            Evidence::Found { value: 1234, page },
            "Found { page: 3, .. }",
        ),
        (Evidence::NotFound, "NotFound"),
        (
            Evidence::Conflicting {
                candidates: vec![Candidate { value: 1234, page }],
            },
            "Conflicting { candidates: [Candidate { page: 3, .. }] }",
        ),
        (Evidence::Confirmed { value: 1234 }, "Confirmed"),
    ] {
        assert_eq!(format!("{evidence:?}"), shown);
    }
}
