use std::fmt;

const LONGEST_NAME: usize = 50;
const UNKNOWN: &str = "unknown";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Category {
    name: String,
}

impl Category {
    #[must_use]
    pub fn new(name: &str) -> Option<Self> {
        let name = name.trim();
        let is_usable = !name.is_empty()
            && name.chars().count() <= LONGEST_NAME
            && !name.chars().any(char::is_control)
            && !name.eq_ignore_ascii_case(UNKNOWN);
        is_usable.then(|| Self {
            name: name.to_owned(),
        })
    }
}

impl fmt::Display for Category {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.name)
    }
}
