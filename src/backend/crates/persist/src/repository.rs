//! Durable application records and their SQLite repositories.

use std::path::Path;

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::{open_database, Migration};

/// The application database. Its connection is private so callers can only
/// use repository operations and cannot make schema assumptions.
pub struct Database {
    connection: Connection,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct QuantityChange {
    pub id: i64,
    pub unique_name: String,
    pub item_name: String,
    pub old_qty: i64,
    pub new_qty: i64,
    pub delta: i64,
    pub timestamp: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank: Option<u8>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Trade {
    pub id: i64,
    pub timestamp: String,
    pub with_player: String,
    pub direction: String,
    pub item_name: String,
    pub item_url: String,
    pub quantity: i64,
    pub platinum: i64,
    pub source: String,
    pub notes: String,
    pub session_id: String,
    pub trade_type: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct TrackedItem {
    pub unique_name: String,
    pub display_name: String,
    pub added_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct SnapshotPoint {
    pub date: String,
    pub quantity: i64,
    pub change: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct SavedRiven {
    pub id: String,
    pub weapon: String,
    pub label: String,
    pub stats_json: String,
    pub verdict: String,
    pub score: f64,
    pub saved_at: String,
}

/// Shipped schema changes, oldest first. Never edit a released migration.
const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 2,
        sql: "CREATE TABLE IF NOT EXISTS quantity_changes (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                unique_name TEXT    NOT NULL,
                item_name   TEXT    NOT NULL,
                old_qty     INTEGER NOT NULL,
                new_qty     INTEGER NOT NULL,
                delta       INTEGER NOT NULL,
                timestamp   INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS trades (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp   TEXT    NOT NULL,
                with_player TEXT    NOT NULL DEFAULT '',
                direction   TEXT    NOT NULL DEFAULT 'sold',
                item_name   TEXT    NOT NULL,
                item_url    TEXT    NOT NULL DEFAULT '',
                quantity    INTEGER NOT NULL DEFAULT 1,
                platinum    INTEGER NOT NULL DEFAULT 0,
                source      TEXT    NOT NULL DEFAULT 'manual',
                notes       TEXT    NOT NULL DEFAULT ''
            );
            CREATE TABLE IF NOT EXISTS saved_rivens (
                id          TEXT    PRIMARY KEY,
                weapon      TEXT    NOT NULL,
                label       TEXT    NOT NULL,
                stats_json  TEXT    NOT NULL,
                verdict     TEXT    NOT NULL DEFAULT '',
                score       REAL    NOT NULL DEFAULT 0,
                saved_at    TEXT    NOT NULL
            );
            CREATE TABLE IF NOT EXISTS tracked_items (
                unique_name  TEXT PRIMARY KEY,
                display_name TEXT NOT NULL,
                added_at     TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS item_snapshots (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                unique_name TEXT    NOT NULL,
                date        TEXT    NOT NULL,
                quantity    INTEGER NOT NULL,
                UNIQUE(unique_name, date)
            );",
    },
    Migration {
        version: 3,
        sql: "ALTER TABLE trades ADD COLUMN session_id TEXT NOT NULL DEFAULT '';
             ALTER TABLE trades ADD COLUMN trade_type TEXT NOT NULL DEFAULT '';",
    },
    Migration {
        version: 4,
        sql: "ALTER TABLE quantity_changes ADD COLUMN rank INTEGER;",
    },
];

impl Database {
    /// Opens the application database, applies its migrations and prunes the
    /// bounded change log. User-owned records are never pruned here.
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let connection = open_database(path, MIGRATIONS)?;
        connection.execute_batch(
            "DELETE FROM quantity_changes WHERE timestamp < unixepoch('now', '-7 days');",
        )?;
        Ok(Self { connection })
    }

    pub fn add_tracked_item(&self, unique_name: &str, display_name: &str) -> rusqlite::Result<()> {
        let now = jiff::Timestamp::now()
            .strftime("%Y-%m-%dT%H:%M:%SZ")
            .to_string();
        self.connection.execute(
            "INSERT OR IGNORE INTO tracked_items (unique_name, display_name, added_at)
             VALUES (?1, ?2, ?3)",
            params![unique_name, display_name, now],
        )?;
        Ok(())
    }

    pub fn remove_tracked_item(&self, unique_name: &str) -> rusqlite::Result<()> {
        self.connection.execute(
            "DELETE FROM tracked_items WHERE unique_name = ?1",
            params![unique_name],
        )?;
        self.connection.execute(
            "DELETE FROM item_snapshots WHERE unique_name = ?1",
            params![unique_name],
        )?;
        Ok(())
    }

    pub fn tracked_items(&self) -> rusqlite::Result<Vec<TrackedItem>> {
        let mut statement = self.connection.prepare(
            "SELECT unique_name, display_name, added_at FROM tracked_items ORDER BY display_name",
        )?;
        let rows = statement
            .query_map([], |row| {
                Ok(TrackedItem {
                    unique_name: row.get(0)?,
                    display_name: row.get(1)?,
                    added_at: row.get(2)?,
                })
            })?
            .filter_map(Result::ok)
            .collect();
        Ok(rows)
    }

    /// Records the first observed quantity for a tracked item on a date.
    pub fn record_snapshot(
        &self,
        unique_name: &str,
        date: &str,
        quantity: i64,
    ) -> rusqlite::Result<()> {
        self.connection.execute(
            "INSERT OR IGNORE INTO item_snapshots (unique_name, date, quantity)
             VALUES (?1, ?2, ?3)",
            params![unique_name, date, quantity],
        )?;
        Ok(())
    }

    pub fn snapshots(
        &self,
        unique_name: &str,
        days: Option<u32>,
    ) -> rusqlite::Result<Vec<SnapshotPoint>> {
        let raw = match days {
            Some(days) => {
                let cutoff = format!("-{days} days");
                let mut statement = self.connection.prepare(
                    "SELECT date, quantity FROM item_snapshots
                     WHERE unique_name = ?1 AND date >= date('now', ?2)
                     ORDER BY date ASC",
                )?;
                let rows: Vec<(String, i64)> = statement
                    .query_map(params![unique_name, cutoff], |row| {
                        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
                    })?
                    .filter_map(Result::ok)
                    .collect();
                rows
            }
            None => {
                let mut statement = self.connection.prepare(
                    "SELECT date, quantity FROM item_snapshots
                     WHERE unique_name = ?1 ORDER BY date ASC",
                )?;
                let rows: Vec<(String, i64)> = statement
                    .query_map(params![unique_name], |row| {
                        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
                    })?
                    .filter_map(Result::ok)
                    .collect();
                rows
            }
        };

        Ok(raw
            .iter()
            .enumerate()
            .map(|(index, (date, quantity))| SnapshotPoint {
                date: date.clone(),
                quantity: *quantity,
                change: if index == 0 {
                    0
                } else {
                    *quantity - raw[index - 1].1
                },
            })
            .collect())
    }

    pub fn save_riven(&self, riven: &SavedRiven) -> rusqlite::Result<()> {
        self.connection.execute(
            "INSERT INTO saved_rivens (id, weapon, label, stats_json, verdict, score, saved_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                riven.id,
                riven.weapon,
                riven.label,
                riven.stats_json,
                riven.verdict,
                riven.score,
                riven.saved_at
            ],
        )?;
        Ok(())
    }

    pub fn saved_rivens(&self) -> rusqlite::Result<Vec<SavedRiven>> {
        let mut statement = self.connection.prepare(
            "SELECT id, weapon, label, stats_json, verdict, score, saved_at
             FROM saved_rivens ORDER BY saved_at DESC LIMIT 50",
        )?;
        let rows = statement
            .query_map([], |row| {
                Ok(SavedRiven {
                    id: row.get(0)?,
                    weapon: row.get(1)?,
                    label: row.get(2)?,
                    stats_json: row.get(3)?,
                    verdict: row.get(4)?,
                    score: row.get(5)?,
                    saved_at: row.get(6)?,
                })
            })?
            .filter_map(Result::ok)
            .collect();
        Ok(rows)
    }

    pub fn delete_saved_riven(&self, id: &str) -> rusqlite::Result<()> {
        self.connection
            .execute("DELETE FROM saved_rivens WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Replaces the name, stats and rating of a saved riven in one statement;
    /// whether there is one with this id.
    pub fn update_saved_riven(
        &self,
        id: &str,
        label: &str,
        stats_json: &str,
        verdict: &str,
        score: f64,
    ) -> rusqlite::Result<bool> {
        let changed = self.connection.execute(
            "UPDATE saved_rivens SET label = ?1, stats_json = ?2, verdict = ?3, score = ?4
             WHERE id = ?5",
            params![label, stats_json, verdict, score, id],
        )?;
        Ok(changed > 0)
    }

    pub fn rename_saved_riven(&self, id: &str, label: &str) -> rusqlite::Result<()> {
        self.connection.execute(
            "UPDATE saved_rivens SET label = ?1 WHERE id = ?2",
            params![label, id],
        )?;
        Ok(())
    }

    pub fn saved_riven_count(&self) -> rusqlite::Result<i64> {
        self.connection
            .query_row("SELECT COUNT(*) FROM saved_rivens", [], |row| row.get(0))
    }

    pub fn add_trade(&self, trade: &Trade) -> rusqlite::Result<i64> {
        self.connection.execute(
            "INSERT INTO trades (timestamp, with_player, direction, item_name, item_url, quantity, platinum, source, notes, session_id, trade_type)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                trade.timestamp,
                trade.with_player,
                trade.direction,
                trade.item_name,
                trade.item_url,
                trade.quantity,
                trade.platinum,
                trade.source,
                trade.notes,
                trade.session_id,
                trade.trade_type,
            ],
        )?;
        Ok(self.connection.last_insert_rowid())
    }

    pub fn trades(&self) -> rusqlite::Result<Vec<Trade>> {
        let mut statement = self.connection.prepare(
            "SELECT id, timestamp, with_player, direction, item_name, item_url,
                    quantity, platinum, source, notes, session_id, trade_type
             FROM trades ORDER BY timestamp DESC",
        )?;
        let rows = statement
            .query_map([], |row| {
                Ok(Trade {
                    id: row.get(0)?,
                    timestamp: row.get(1)?,
                    with_player: row.get(2)?,
                    direction: row.get(3)?,
                    item_name: row.get(4)?,
                    item_url: row.get(5)?,
                    quantity: row.get(6)?,
                    platinum: row.get(7)?,
                    source: row.get(8)?,
                    notes: row.get(9)?,
                    session_id: row.get(10)?,
                    trade_type: row.get(11)?,
                })
            })?
            .filter_map(Result::ok)
            .collect();
        Ok(rows)
    }

    pub fn record_quantity_change(
        &self,
        unique_name: &str,
        item_name: &str,
        old_qty: i64,
        new_qty: i64,
        timestamp: i64,
        rank: Option<u8>,
    ) -> rusqlite::Result<()> {
        self.connection.execute(
            "INSERT INTO quantity_changes
             (unique_name, item_name, old_qty, new_qty, delta, timestamp, rank)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                unique_name,
                item_name,
                old_qty,
                new_qty,
                new_qty - old_qty,
                timestamp,
                rank
            ],
        )?;
        Ok(())
    }

    /// Every quantity change at or after `since` (Unix seconds), oldest
    /// first.
    pub fn quantity_changes_since(&self, since: i64) -> rusqlite::Result<Vec<QuantityChange>> {
        let mut statement = self.connection.prepare(
            "SELECT id, unique_name, item_name, old_qty, new_qty, delta, timestamp, rank
             FROM quantity_changes WHERE timestamp >= ?1 ORDER BY id ASC",
        )?;
        let rows = statement
            .query_map([since], |row| {
                Ok(QuantityChange {
                    id: row.get(0)?,
                    unique_name: row.get(1)?,
                    item_name: row.get(2)?,
                    old_qty: row.get(3)?,
                    new_qty: row.get(4)?,
                    delta: row.get(5)?,
                    timestamp: row.get(6)?,
                    rank: row.get(7)?,
                })
            })?
            .filter_map(Result::ok)
            .collect();
        Ok(rows)
    }

    /// The whole change log, newest first.
    pub fn quantity_changes(&self) -> rusqlite::Result<Vec<QuantityChange>> {
        let mut statement = self.connection.prepare(
            "SELECT id, unique_name, item_name, old_qty, new_qty, delta, timestamp, rank
             FROM quantity_changes ORDER BY id DESC",
        )?;
        let rows = statement
            .query_map([], |row| {
                Ok(QuantityChange {
                    id: row.get(0)?,
                    unique_name: row.get(1)?,
                    item_name: row.get(2)?,
                    old_qty: row.get(3)?,
                    new_qty: row.get(4)?,
                    delta: row.get(5)?,
                    timestamp: row.get(6)?,
                    rank: row.get(7)?,
                })
            })?
            .filter_map(Result::ok)
            .collect();
        Ok(rows)
    }

    pub fn clear_quantity_changes(&self) -> rusqlite::Result<()> {
        self.connection
            .execute("DELETE FROM quantity_changes", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(name: &str) -> std::path::PathBuf {
        let directory = std::env::temp_dir().join("hexdesk-persist-repository-tests");
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join(format!("{name}-{}.sqlite", std::process::id()));
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
        path
    }

    fn database(name: &str) -> Database {
        Database::open(&path(name)).unwrap()
    }

    #[test]
    fn repositories_round_trip_records_without_exposing_sql() {
        let database = database("records");

        database.add_tracked_item("/Item", "Item").unwrap();
        database.record_snapshot("/Item", "2026-11-30", 2).unwrap();
        database.record_snapshot("/Item", "2026-12-01", 5).unwrap();
        database
            .record_quantity_change("/Item", "Item", 2, 5, 1_764_547_200, None)
            .unwrap();
        let trade = Trade {
            id: 0,
            timestamp: "2026-12-01T10:00:00Z".into(),
            with_player: "Tenno".into(),
            direction: "sold".into(),
            item_name: "Item".into(),
            item_url: "item".into(),
            quantity: 1,
            platinum: 10,
            source: "manual".into(),
            notes: String::new(),
            session_id: "session".into(),
            trade_type: "sale".into(),
        };
        assert!(database.add_trade(&trade).unwrap() > 0);

        assert_eq!(database.tracked_items().unwrap()[0].unique_name, "/Item");
        assert_eq!(database.snapshots("/Item", None).unwrap()[1].change, 3);
        assert_eq!(database.quantity_changes().unwrap()[0].delta, 3);
        assert_eq!(database.trades().unwrap()[0].session_id, "session");
    }

    #[test]
    fn an_edited_riven_is_replaced_and_keeps_its_id_and_date() {
        let database = database("update-riven");
        let riven = SavedRiven {
            id: "1".into(),
            weapon: "soma".into(),
            label: "Soma".into(),
            stats_json: "[1]".into(),
            verdict: "GREAT".into(),
            score: 1.0,
            saved_at: "2026-12-01T10:00:00".into(),
        };
        database.save_riven(&riven).unwrap();

        assert!(database
            .update_saved_riven("1", "Keeper", "[2]", "BAD", 0.0)
            .unwrap());
        assert!(!database
            .update_saved_riven("2", "Other", "[3]", "BAD", 0.0)
            .unwrap());

        let edited = SavedRiven {
            label: "Keeper".into(),
            stats_json: "[2]".into(),
            verdict: "BAD".into(),
            score: 0.0,
            ..riven
        };
        assert_eq!(database.saved_rivens().unwrap(), [edited]);
    }

    #[test]
    fn deleting_a_tracked_item_also_deletes_its_snapshots() {
        let database = database("remove-tracked");
        database.add_tracked_item("/Item", "Item").unwrap();
        database.record_snapshot("/Item", "2026-12-01", 5).unwrap();

        database.remove_tracked_item("/Item").unwrap();

        assert!(database.tracked_items().unwrap().is_empty());
        assert!(database.snapshots("/Item", None).unwrap().is_empty());
    }

    #[test]
    fn opening_a_previous_schema_preserves_records_and_applies_later_migrations() {
        let path = path("upgrade");
        let connection = open_database(&path, &MIGRATIONS[..1]).unwrap();
        connection
            .execute(
                "INSERT INTO trades
                 (timestamp, with_player, direction, item_name, item_url, quantity, platinum, source, notes)
                 VALUES ('2026-01-01T00:00:00Z', 'Tenno', 'sold', 'Item', 'item', 1, 10, 'manual', '')",
                [],
            )
            .unwrap();
        drop(connection);

        let database = Database::open(&path).unwrap();

        let version: i32 = database
            .connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, 4);
        let trades = database.trades().unwrap();
        assert_eq!(trades.len(), 1);
        assert_eq!(trades[0].with_player, "Tenno");
        assert!(trades[0].session_id.is_empty());
        assert!(trades[0].trade_type.is_empty());
    }
}
