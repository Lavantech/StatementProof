use serde_json::{Value, json};

pub(crate) fn read_rows(page: &str) -> Vec<Value> {
    page.lines().filter_map(read_line).collect()
}

fn read_line(line: &str) -> Option<Value> {
    let (number, text) = line.split_once("| ")?;
    let number: usize = number.parse().ok()?;
    let columns: Vec<&str> = text.split("  ").collect();
    let (transacted, posted, description, amount) = match columns[..] {
        [transacted, posted, description, amount] => {
            (transacted, Some(posted), description, amount)
        }
        [transacted, description, amount] => (transacted, None, description, amount),
        _ => return None,
    };
    let is_refund = description.ends_with("REFUND");
    let is_a_row = amount.starts_with('$') && !transacted.contains('.');
    is_a_row.then(|| {
        json!({
            "first_line": number,
            "last_line": number,
            "transaction_date": transacted,
            "posting_date": posted,
            "description": description,
            "amount": amount,
            "direction": if is_refund { "reduces_debt" } else { "increases_debt" },
        })
    })
}
