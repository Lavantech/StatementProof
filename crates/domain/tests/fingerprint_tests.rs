use statementproof_domain::Fingerprint;

#[test]
fn a_fingerprint_keeps_every_byte() {
    let bytes: [u8; 32] = std::array::from_fn(|position| u8::try_from(position).unwrap());

    assert_eq!(Fingerprint::from_sha256(bytes).sha256(), &bytes);
}

#[test]
fn a_fingerprint_is_written_and_read_as_lowercase_hex() {
    let written = "00ff".repeat(16);
    let fingerprint = Fingerprint::from_hex(&written).unwrap();

    assert_eq!(fingerprint.sha256()[..2], [0, 255]);
    assert_eq!(fingerprint.to_string(), written);
}

#[test]
fn anything_but_a_whole_fingerprint_is_refused() {
    let whole = "ab".repeat(32);
    for written in [
        "",
        &whole[2..],
        &whole[1..],
        &format!("{whole}ab"),
        &whole.to_uppercase(),
        &whole.replace('a', "g"),
    ] {
        assert_eq!(Fingerprint::from_hex(written), None, "{written}");
    }
}
