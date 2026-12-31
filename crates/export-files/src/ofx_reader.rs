use roxmltree::{Document, Node};
use statementproof_application::{ExportedStatement, ExportedTransaction};
use statementproof_domain::{Date, ForeignDetails};

use crate::amount::to_cents;
use crate::memo::{Memo, read_memo};
use crate::original_currency::OriginalCurrency;
use crate::type_names::{kind_of_ofx_type, ofx_type};

const DATE_DIGITS: usize = 8;
const ACCOUNT_DIGITS: usize = 4;

pub(crate) fn read_ofx(file: &[u8]) -> Option<ExportedStatement> {
    let document = Document::parse(str::from_utf8(file).ok()?).ok()?;
    read_statement(document.root_element())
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
        balance_cents: to_cents(&text(child(balance, "BALAMT")?))?,
        balance_date: date(child(balance, "DTASOF")?)?,
        transactions: transactions?,
    })
}

fn read_transaction(node: Node<'_, '_>) -> Option<ExportedTransaction> {
    let cents = to_cents(&text(child(node, "TRNAMT")?))?;
    let printed_type = text(child(node, "TRNTYPE")?);
    let kind = kind_of_ofx_type(&printed_type);
    let name = text(child(node, "NAME")?);
    let Memo {
        full_name,
        category,
        foreign,
    } = child(node, "MEMO")
        .map(|memo| read_memo(&name, &text(memo)))
        .unwrap_or_default();
    let description = full_name.unwrap_or_else(|| name.clone());
    let is_consistent = printed_type == ofx_type(kind, cents)
        && description.starts_with(&name)
        && has_its_original_currency(node, &foreign, cents);
    if !is_consistent {
        return None;
    }
    let transacted = match child(node, "DTUSER") {
        Some(printed) => Some(date(printed)?),
        None => None,
    };
    Some(ExportedTransaction {
        posted: date(child(node, "DTPOSTED")?)?,
        transacted,
        kind,
        cents,
        description,
        category,
        foreign,
        bank_id: child(node, "FITID").map(text),
    })
}

fn has_its_original_currency(node: Node<'_, '_>, foreign: &ForeignDetails, cents: i64) -> bool {
    let printed = child(node, "ORIGCURRENCY").map(|original| {
        ["CURSYM", "CURRATE"].map(|tag| child(original, tag).map(text).unwrap_or_default())
    });
    let expected = OriginalCurrency::of(foreign, cents);
    printed == expected.map(|original| [original.code.to_owned(), original.rate.to_string()])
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
