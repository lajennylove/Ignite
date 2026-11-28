//! The statements whose SQL differs between the databases the panel runs on (SQLite, MySQL and
//! MariaDB, and PostgreSQL), written for the connected one. Laravel runs the same code on each
//! database and lets its query grammars write the SQL; these helpers write what those grammars
//! write, for the statements Orbit's query builder does not cover yet.

use orbit_orm::{Driver, Error, Model, Transaction, Value};

/// An `INSERT` of one row that does nothing when the row would break a unique key, as Laravel's
/// `insertOrIgnore` (<https://laravel.com/docs/12.x/queries#inserts>). Its grammars write
/// `insert ignore into` on MySQL and MariaDB, `insert or ignore into` on SQLite, and
/// `insert into ... on conflict do nothing` on PostgreSQL, and so does this. The values are
/// `?` placeholders, one per column, in the order of `columns`.
pub(crate) fn insert_or_ignore(driver: Driver, table: &str, columns: &[&str]) -> String {
    let columns_list = columns.join(", ");
    let marks = vec!["?"; columns.len()].join(", ");
    match driver {
        Driver::MySql => format!("INSERT IGNORE INTO {table} ({columns_list}) VALUES ({marks})"),
        #[cfg(feature = "postgres")]
        Driver::Postgres => {
            format!("INSERT INTO {table} ({columns_list}) VALUES ({marks}) ON CONFLICT DO NOTHING")
        }
        #[cfg(feature = "sqlite")]
        Driver::Sqlite => {
            format!("INSERT OR IGNORE INTO {table} ({columns_list}) VALUES ({marks})")
        }
    }
}

/// A `LIKE` condition on `column` that matches the search pattern bound to its `?` without
/// regard to case, with `\` escaping `%`, `_` and `\` in the pattern (see
/// [`ignite_core::escape_like`]). MySQL and MariaDB compare without case in the panel's
/// collation and escape with `\` by default. SQLite compares ASCII without case but has no
/// default escape character, so it is named. PostgreSQL escapes with `\` by default but compares
/// with case, so it uses `ILIKE`, as Laravel's PostgreSQL grammar does for a `whereLike` that is
/// not case sensitive.
pub(crate) fn like_without_case(driver: Driver, column: &str) -> String {
    match driver {
        Driver::MySql => format!("{column} LIKE ?"),
        #[cfg(feature = "postgres")]
        Driver::Postgres => format!("{column} ILIKE ?"),
        #[cfg(feature = "sqlite")]
        Driver::Sqlite => format!("{column} LIKE ? ESCAPE '\\'"),
    }
}

/// Writes the row of `M` whose primary key is in `values`, in place of the one that has it, if
/// any. Every column of the row is in `values`. MySQL, MariaDB and SQLite run Orbit's `replace`
/// (`REPLACE INTO`), as the panel always has. PostgreSQL has no `REPLACE`, so it runs Laravel's
/// `upsert` (<https://laravel.com/docs/12.x/queries#upserts>), which its grammar writes as
/// `insert ... on conflict (key) do update set`: with every column given, the row ends the same.
pub(crate) async fn replace<M: Model>(
    tx: &mut Transaction,
    values: &[(&str, Value)],
) -> Result<(), Error> {
    #[cfg(feature = "postgres")]
    if tx.driver() == Driver::Postgres {
        let columns: Vec<&str> = values.iter().map(|(column, _)| *column).collect();
        let updates: Vec<String> = columns
            .iter()
            .filter(|column| **column != M::PRIMARY_KEY)
            .map(|column| format!("{column} = EXCLUDED.{column}"))
            .collect();
        let sql = format!(
            "INSERT INTO {} ({}) VALUES ({}) ON CONFLICT ({}) DO UPDATE SET {}",
            M::TABLE,
            columns.join(", "),
            vec!["?"; columns.len()].join(", "),
            M::PRIMARY_KEY,
            updates.join(", ")
        );
        let binds: Vec<Value> = values.iter().map(|(_, value)| value.clone()).collect();
        orbit_orm::raw::execute(tx, &sql, &binds).await?;
        return Ok(());
    }
    M::query().replace(tx, values).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_or_ignore_on_mysql_is_insert_ignore() {
        assert_eq!(
            insert_or_ignore(Driver::MySql, "role_user", &["user_id", "role_id"]),
            "INSERT IGNORE INTO role_user (user_id, role_id) VALUES (?, ?)"
        );
    }

    #[cfg(feature = "postgres")]
    #[test]
    fn insert_or_ignore_on_postgres_does_nothing_on_conflict() {
        assert_eq!(
            insert_or_ignore(Driver::Postgres, "role_user", &["user_id", "role_id"]),
            "INSERT INTO role_user (user_id, role_id) VALUES (?, ?) ON CONFLICT DO NOTHING"
        );
    }

    #[cfg(feature = "sqlite")]
    #[test]
    fn insert_or_ignore_on_sqlite_is_insert_or_ignore() {
        assert_eq!(
            insert_or_ignore(Driver::Sqlite, "role_user", &["user_id", "role_id"]),
            "INSERT OR IGNORE INTO role_user (user_id, role_id) VALUES (?, ?)"
        );
    }

    #[test]
    fn like_on_mysql_is_unchanged() {
        assert_eq!(
            like_without_case(Driver::MySql, "roles.name"),
            "roles.name LIKE ?"
        );
    }
}
