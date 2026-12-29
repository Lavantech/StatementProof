use syncengine_domain::Fingerprint;

#[test]
fn a_fingerprint_keeps_every_byte() {
    let bytes: [u8; 32] = std::array::from_fn(|position| u8::try_from(position).unwrap());

    assert_eq!(Fingerprint::from_sha256(bytes).sha256(), &bytes);
}
