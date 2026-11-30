//! The SQLite database: opening it and bringing its schema up to date.

use std::path::Path;

use rusqlite::Connection;

/// One schema change. The database records the version of the last change it
/// has, so every change runs once.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    /// Higher than the version of every earlier migration.
    pub version: i32,
    pub sql: &'static str,
}

/// Opens the database at `path`, creating it when it does not exist, and
/// runs the migrations it does not have yet, in order.
///
/// Each migration runs in its own transaction together with the version
/// update, so an interrupted migration leaves the database at the version
/// before it and runs again on the next open.
pub fn open_database(path: &Path, migrations: &[Migration]) -> rusqlite::Result<Connection> {
    let mut conn = Connection::open(path)?;
    // Several connections use the database at the same time (the app and the
    // inventory scanner); write-ahead logging lets them read while another
    // writes.
    conn.execute_batch("PRAGMA journal_mode=WAL;")?;
    migrate(&mut conn, migrations)?;
    Ok(conn)
}

fn migrate(conn: &mut Connection, migrations: &[Migration]) -> rusqlite::Result<()> {
    let current: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for migration in migrations.iter().filter(|m| m.version > current) {
        let tx = conn.transaction()?;
        tx.execute_batch(migration.sql)?;
        tx.pragma_update(None, "user_version", migration.version)?;
        tx.commit()?;
        tracing::info!(
            target: "hexdesk::persist",
            version = migration.version,
            "database migrated"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIGRATIONS: &[Migration] = &[
        Migration {
            version: 2,
            sql: "CREATE TABLE notes (id INTEGER PRIMARY KEY, text TEXT NOT NULL);",
        },
        Migration {
            version: 3,
            sql: "ALTER TABLE notes ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;",
        },
    ];

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("hexdesk-persist-db-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{name}.sqlite"));
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
        path
    }

    fn version(conn: &Connection) -> i32 {
        conn.query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn a_new_database_gets_every_migration() {
        let conn = open_database(&scratch("new"), MIGRATIONS).unwrap();
        assert_eq!(version(&conn), 3);
        conn.execute("INSERT INTO notes (text, pinned) VALUES ('a', 1)", [])
            .unwrap();
    }

    #[test]
    fn an_existing_database_only_gets_the_migrations_it_lacks() {
        let path = scratch("existing");
        drop(open_database(&path, &MIGRATIONS[..1]).unwrap());
        let conn = open_database(&path, MIGRATIONS).unwrap();
        assert_eq!(version(&conn), 3);
        // Opening again runs nothing: a second ALTER TABLE would fail.
        drop(conn);
        assert_eq!(version(&open_database(&path, MIGRATIONS).unwrap()), 3);
    }

    #[test]
    fn a_failing_migration_leaves_the_previous_version() {
        let path = scratch("failing");
        let broken = [
            MIGRATIONS[0],
            Migration {
                version: 3,
                sql: "ALTER TABLE notes ADD COLUMN pinned INTEGER; SELECT * FROM missing;",
            },
        ];
        assert!(open_database(&path, &broken).is_err());
        let conn = open_database(&path, &MIGRATIONS[..1]).unwrap();
        assert_eq!(version(&conn), 2);
        // The rolled-back column is not there, so the real migration still works.
        drop(conn);
        assert_eq!(version(&open_database(&path, MIGRATIONS).unwrap()), 3);
    }

    #[test]
    fn the_database_uses_write_ahead_logging() {
        let conn = open_database(&scratch("wal"), &[]).unwrap();
        let mode: String = conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
    }
}
