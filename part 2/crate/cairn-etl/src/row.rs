//! One exported row, read a column at a time into a typed value. A
//! value that will not parse is not carried across as a string: it is
//! refused, with the table, the row's key and the column.

use crate::mdb::Table;
use cairn_core::Date;
use rust_decimal::Decimal;
use std::fmt;
use std::str::FromStr;

/// A value V1 holds that V2's types will not take.
#[derive(Debug, Clone, PartialEq)]
pub struct Refused {
    pub table: String,
    pub id: Option<i32>,
    pub column: String,
    pub value: String,
    pub why: String,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let id = self.id.map_or("?".into(), |i| i.to_string());
        write!(
            f,
            "{} {id}, {}: {:?} ({})",
            self.table, self.column, self.value, self.why
        )
    }
}

pub struct Row<'a> {
    table: &'a Table,
    rec: &'a csv::StringRecord,
    pub id: Option<i32>,
}

impl<'a> Row<'a> {
    /// The row, keyed by its first column (V1's autonumber).
    pub fn new(table: &'a Table, rec: &'a csv::StringRecord) -> Self {
        let id = rec.get(0).and_then(|v| v.parse().ok());
        Row { table, rec, id }
    }

    fn refuse(
        &self,
        column: &str,
        value: &str,
        why: &str,
    ) -> Refused {
        Refused {
            table: self.table.name.clone(),
            id: self.id,
            column: column.to_owned(),
            value: value.to_owned(),
            why: why.to_owned(),
        }
    }

    /// The text as exported. A missing column is a refusal too.
    pub fn raw(&self, column: &str) -> Result<&'a str, Refused> {
        let i = self
            .table
            .column(column)
            .map_err(|e| self.refuse(column, "", &e.0))?;
        Ok(self.rec.get(i).unwrap_or(""))
    }

    pub fn text(&self, column: &str) -> Result<String, Refused> {
        Ok(self.raw(column)?.to_owned())
    }

    pub fn opt_text(
        &self,
        column: &str,
    ) -> Result<Option<String>, Refused> {
        let v = self.raw(column)?;
        Ok((!v.is_empty()).then(|| v.to_owned()))
    }

    fn parsed<T: FromStr>(
        &self,
        column: &str,
        what: &str,
    ) -> Result<Option<T>, Refused> {
        let v = self.raw(column)?;
        if v.is_empty() {
            return Ok(None);
        }
        v.parse().map(Some).map_err(|_| {
            self.refuse(column, v, &format!("not {what}"))
        })
    }

    fn required<T>(
        &self,
        column: &str,
        v: Option<T>,
    ) -> Result<T, Refused> {
        v.ok_or_else(|| self.refuse(column, "", "empty"))
    }

    pub fn opt_int(
        &self,
        column: &str,
    ) -> Result<Option<i32>, Refused> {
        self.parsed(column, "a whole number")
    }

    pub fn int(&self, column: &str) -> Result<i32, Refused> {
        let v = self.opt_int(column)?;
        self.required(column, v)
    }

    /// Money, rates and percentages: exact, never through a float.
    pub fn opt_decimal(
        &self,
        column: &str,
    ) -> Result<Option<Decimal>, Refused> {
        self.parsed(column, "a decimal")
    }

    pub fn decimal(&self, column: &str) -> Result<Decimal, Refused> {
        let v = self.opt_decimal(column)?;
        self.required(column, v)
    }

    pub fn opt_date(
        &self,
        column: &str,
    ) -> Result<Option<Date>, Refused> {
        self.parsed(column, "a YYYY-MM-DD date")
    }

    pub fn date(&self, column: &str) -> Result<Date, Refused> {
        let v = self.opt_date(column)?;
        self.required(column, v)
    }

    /// A date and time, `YYYY-MM-DD HH:MM:SS` as exported.
    pub fn opt_stamp(
        &self,
        column: &str,
    ) -> Result<Option<String>, Refused> {
        let v = self.raw(column)?;
        if v.is_empty() {
            return Ok(None);
        }
        let ok = v.len() == 19
            && v.get(..10).is_some_and(|d| d.parse::<Date>().is_ok())
            && v.as_bytes()[10] == b' ';
        if !ok {
            return Err(self.refuse(
                column,
                v,
                "not a date and time",
            ));
        }
        Ok(Some(v.to_owned()))
    }

    pub fn stamp(&self, column: &str) -> Result<String, Refused> {
        let v = self.opt_stamp(column)?;
        self.required(column, v)
    }

    /// Access's Yes/No, exported as 1 or 0.
    pub fn flag(&self, column: &str) -> Result<bool, Refused> {
        match self.raw(column)? {
            "1" => Ok(true),
            "0" => Ok(false),
            v => Err(self.refuse(column, v, "not 1 or 0")),
        }
    }

    /// A value from one of V1's fixed lists, as `cairn-core` types it.
    pub fn status<T, E>(&self, column: &str) -> Result<T, Refused>
    where
        T: for<'s> TryFrom<&'s str, Error = E>,
        E: fmt::Display,
    {
        let v = self.raw(column)?;
        T::try_from(v)
            .map_err(|e| self.refuse(column, v, &e.to_string()))
    }
}
