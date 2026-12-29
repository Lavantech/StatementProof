use statementproof_application::JobId;

#[test]
fn a_job_id_reads_back_as_written() {
    let id = "0123456789abcdef0123456789abcdef";

    assert_eq!(JobId::parse(id).unwrap().to_string(), id);
}

#[test]
fn anything_else_is_not_a_job_id() {
    for text in [
        "",
        "0123456789abcdef0123456789abcde",
        "0123456789abcdef0123456789abcdef0",
        "0123456789ABCDEF0123456789ABCDEF",
        "0123456789abcdeg0123456789abcdef",
        "../3456789abcdef0123456789abcdef",
    ] {
        assert_eq!(JobId::parse(text), None, "{text}");
    }
}
