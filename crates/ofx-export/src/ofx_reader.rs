use roxmltree::{Document, Node};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use statementproof_application::{
    ExportReader, ExportedContents, ExportedStatement, ExportedTransaction, UnreadableExport,
};
use statementproof_domain::Date;

const DATE_DIGITS: usize = 8;
const ACCOUNT_DIGITS: usize = 4;

pub struct OfxReader;

impl ExportReader for OfxReader {
    fn read(&self, file: &[u8]) -> Result<ExportedContents, UnreadableExport> {
        let text = str::from_utf8(file).map_err(|_| UnreadableExport)?;
        let document = Document::parse(text).map_err(|_| UnreadableExport)?;
        read_statement(document.root_element())
            .map(ExportedContents::Statement)
            .ok_or(UnreadableExport)
    }
}

fn read_statement(ofx: Node<'_, '_>) -> Option<ExportedStatement> {
    let statement = descend(ofx, &["CREDITCARDMSGSRSV1", "CCSTMTTRNRS", "CCSTMTRS"])?;
    let list = child(statement, "BANKTRANLIST")?;
    let balance = child(statement, "LEDGERBAL")?;
    let account = text(descend(statement, &["CCACCTFROM", "ACCTID"])?);
    let transactions: Option<Vec<ExportedTransaction>> = list
        .children()
        .filter(|node| node.has_tag_name("STMTTRN"))
        .map(read_transaction)
        .collect();
    Some(ExportedStatement {
        account_digits: account
            .get(account.len().checked_sub(ACCOUNT_DIGITS)?..)?
            .to_owned(),
        currency: text(child(statement, "CURDEF")?),
        first_day: date(child(list, "DTSTART")?)?,
        last_day: date(child(list, "DTEND")?)?,
        balance_cents: cents(child(balance, "BALAMT")?)?,
        balance_date: date(child(balance, "DTASOF")?)?,
        transactions: transactions?,
    })
}

fn read_transaction(node: Node<'_, '_>) -> Option<ExportedTransaction> {
    let cents = cents(child(node, "TRNAMT")?)?;
    let is_charge = match text(child(node, "TRNTYPE")?).as_str() {
        "DEBIT" => true,
        "CREDIT" => false,
        _ => return None,
    };
    let name = text(child(node, "NAME")?);
    let description = child(node, "MEMO").map_or(name.clone(), text);
    if is_charge != (cents < 0) || !description.starts_with(&name) {
        return None;
    }
    let transacted = match child(node, "DTUSER") {
        Some(printed) => Some(date(printed)?),
        None => None,
    };
    Some(ExportedTransaction {
        posted: date(child(node, "DTPOSTED")?)?,
        transacted,
        cents,
        description,
        bank_id: child(node, "FITID").map(text),
    })
}

fn descend<'a, 'input>(from: Node<'a, 'input>, path: &[&str]) -> Option<Node<'a, 'input>> {
    path.iter().try_fold(from, |node, tag| child(node, tag))
}

fn child<'a, 'input>(parent: Node<'a, 'input>, tag: &str) -> Option<Node<'a, 'input>> {
    let mut matching = parent.children().filter(|node| node.has_tag_name(tag));
    let found = matching.next()?;
    matching.next().is_none().then_some(found)
}

fn text(node: Node<'_, '_>) -> String {
    node.text().unwrap_or_default().to_owned()
}

fn date(node: Node<'_, '_>) -> Option<Date> {
    let printed = text(node);
    let digits = printed.get(..DATE_DIGITS)?;
    Date::strptime("%Y%m%d", digits).ok()
}

fn cents(node: Node<'_, '_>) -> Option<i64> {
    let amount: Decimal = text(node).parse().ok()?;
    let cents = amount.checked_mul(Decimal::ONE_HUNDRED)?;
    cents.is_integer().then(|| cents.to_i64()).flatten()
}
