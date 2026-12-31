use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ValueRef};
use statementproof_application::ExportFormat;
use statementproof_domain::{Currency, Date, Fingerprint, MaskedAccount, TransactionKind};

pub(crate) struct Stored<T>(pub(crate) T);

impl FromSql for Stored<Date> {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        read(value.as_str()?.parse().ok())
    }
}

impl FromSql for Stored<Currency> {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        read(Currency::from_code(value.as_str()?).ok())
    }
}

impl FromSql for Stored<MaskedAccount> {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        read(MaskedAccount::from_printed(value.as_str()?))
    }
}

impl FromSql for Stored<PathBuf> {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        Ok(Self(OsStr::from_bytes(value.as_blob()?).into()))
    }
}

impl FromSql for Stored<Fingerprint> {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let sha256 = value.as_blob()?.try_into().ok();
        read(sha256.map(Fingerprint::from_sha256))
    }
}

impl FromSql for Stored<ExportFormat> {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        read(value.as_str()?.parse().ok())
    }
}

impl FromSql for Stored<TransactionKind> {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        read(value.as_str()?.parse().ok())
    }
}

fn read<T>(value: Option<T>) -> FromSqlResult<Stored<T>> {
    value.map(Stored).ok_or(FromSqlError::InvalidType)
}
