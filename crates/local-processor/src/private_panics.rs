use std::io::{self, Write};
use std::panic;

pub fn hide_panic_messages() {
    panic::set_hook(Box::new(|panic| {
        let place = panic.location().map(ToString::to_string);
        drop(writeln!(
            io::stderr(),
            "statementproof: an internal error happened at {}",
            place.unwrap_or_default()
        ));
    }));
}
