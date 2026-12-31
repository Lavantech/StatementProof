use statementproof_domain::Fingerprint;

#[test]
fn a_fingerprint_keeps_every_byte() {
    let bytes: [u8; 32] = std::array::from_fn(|position| u8::try_from(position).unwrap());

    assert_eq!(Fingerprint::from_sha256(bytes).sha256(), &bytes);
}

#[test]
fn a_fingerprint_is_written_as_lowercase_hex() {
    let bytes = std::array::from_fn(|position| if position % 2 == 0 { 0 } else { 255 });

    assert_eq!(
        Fingerprint::from_sha256(bytes).to_string(),
        "00ff".repeat(16)
    );
}
