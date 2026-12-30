use statementproof_application::StatementField;

pub(crate) const PLAIN_DATE: &str = "date";

const TRANSACTION_ID: &[&str] = &[
    "transaction id",
    "fitid",
    "transaction number",
    "transaction no",
    "transaction reference number",
    "reference number",
    "reference no",
    "ref number",
    "ref no",
    "id de transaction",
    "identifiant de transaction",
    "numero de transaction",
    "no de transaction",
    "n de transaction",
    "numero de reference",
    "no de reference",
    "n de reference",
];
const TRANSACTION_DATE: &[&str] = &[
    "transaction date",
    "trans date",
    "date of transaction",
    "purchase date",
    "date transaction",
    "date de transaction",
    "date de la transaction",
    "date d achat",
    "date de l achat",
];
const POSTING_DATE: &[&str] = &[
    "post date",
    "posting date",
    "posted date",
    "date posted",
    "booking date",
    "settlement date",
    "date processed",
    "processed date",
    "date d inscription",
    "date de comptabilisation",
    "date comptable",
    "date de report",
    "date de traitement",
];
const DESCRIPTION: &[&str] = &[
    "description",
    "transaction description",
    "details",
    "transaction details",
    "description 1",
    "payee",
    "merchant",
    "merchant name",
    "narrative",
    "name",
    "memo",
    "libelle",
    "libelle de la transaction",
    "libelle de l operation",
    "libelle operation",
    "description de la transaction",
    "details de la transaction",
    "commercant",
    "nom du commercant",
    "marchand",
    "nom du marchand",
    "beneficiaire",
];
const TYPE: &[&str] = &[
    "type",
    "transaction type",
    "type of transaction",
    "type de transaction",
    "type d operation",
    "type operation",
];
const AMOUNT: &[&str] = &[
    "amount",
    "transaction amount",
    "billing amount",
    "montant",
    "montant de la transaction",
    "montant de l operation",
];
const DEBIT: &[&str] = &[
    "debit",
    "debits",
    "debit amount",
    "withdrawal",
    "withdrawals",
    "money out",
    "paid out",
    "montant debit",
    "montant au debit",
    "retrait",
    "retraits",
];
const CREDIT: &[&str] = &[
    "credit",
    "credits",
    "credit amount",
    "deposit",
    "deposits",
    "money in",
    "paid in",
    "montant credit",
    "montant au credit",
    "depot",
    "depots",
];
const CURRENCY: &[&str] = &[
    "currency",
    "currency code",
    "devise",
    "code devise",
    "code de devise",
];

pub(crate) fn names_of(field: StatementField) -> &'static [&'static str] {
    match field {
        StatementField::TransactionId => TRANSACTION_ID,
        StatementField::TransactionDate => TRANSACTION_DATE,
        StatementField::PostingDate => POSTING_DATE,
        StatementField::Description => DESCRIPTION,
        StatementField::Type => TYPE,
        StatementField::Amount => AMOUNT,
        StatementField::Debit => DEBIT,
        StatementField::Credit => CREDIT,
        StatementField::Currency => CURRENCY,
    }
}
