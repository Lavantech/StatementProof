pub(crate) fn numbered_lines(document: &[u8]) -> impl Iterator<Item = (u64, &[u8])> {
    (1..).zip(document.split(|byte| *byte == b'\n'))
}

pub(crate) fn filled_lines(document: &[u8]) -> impl Iterator<Item = (u64, &[u8])> {
    numbered_lines(document).filter(|(_, text)| !matches!(*text, b"" | b"\r"))
}
