//! Read-only emoticon metadata queries.
//!
//! WeChat stores installed packages, custom emoticons, recent-use state and
//! non-store sticker metadata in `emoticon/emoticon.db`. This module exposes
//! metadata only; it never returns stored AES/auth keys or binary payloads.

use anyhow::{Context, Result};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::Path;

pub fn query_emoticon_db(path: &Path, limit: usize) -> Result<Value> {
    let connection =
        Connection::open(path).with_context(|| format!("打开 {} 失败", path.display()))?;
    query_emoticon_connection(&connection, limit)
}

fn query_emoticon_connection(connection: &Connection, limit: usize) -> Result<Value> {
    let limit = limit.clamp(1, 1_000) as i64;

    let packages = if table_exists(connection, "kStoreEmoticonPackageTable")? {
        let has_files = table_exists(connection, "kStoreEmoticonFilesTable")?;
        let sql = if has_files {
            "SELECT package_id_, package_name_, payment_status_, download_status_,
                    install_time_, remove_time_, sort_order_, introduction_,
                    copyright_, author_, store_icon_url_, panel_url_,
                    (SELECT COUNT(*) FROM kStoreEmoticonFilesTable f
                     WHERE f.package_id_ = p.package_id_)
             FROM kStoreEmoticonPackageTable p
             ORDER BY sort_order_ ASC, install_time_ DESC
             LIMIT ?1"
        } else {
            "SELECT package_id_, package_name_, payment_status_, download_status_,
                    install_time_, remove_time_, sort_order_, introduction_,
                    copyright_, author_, store_icon_url_, panel_url_, 0
             FROM kStoreEmoticonPackageTable
             ORDER BY sort_order_ ASC, install_time_ DESC
             LIMIT ?1"
        };
        let mut statement = connection.prepare(sql)?;
        let rows = statement.query_map([limit], |row| {
            Ok(json!({
                "package_id": row.get::<_, i64>(0).unwrap_or_default(),
                "name": row.get::<_, String>(1).unwrap_or_default(),
                "payment_status": row.get::<_, i64>(2).unwrap_or_default(),
                "download_status": row.get::<_, i64>(3).unwrap_or_default(),
                "install_time": row.get::<_, i64>(4).unwrap_or_default(),
                "remove_time": row.get::<_, i64>(5).unwrap_or_default(),
                "sort_order": row.get::<_, i64>(6).unwrap_or_default(),
                "introduction": row.get::<_, String>(7).unwrap_or_default(),
                "copyright": row.get::<_, String>(8).unwrap_or_default(),
                "author": row.get::<_, String>(9).unwrap_or_default(),
                "store_icon_url": row.get::<_, String>(10).unwrap_or_default(),
                "panel_url": row.get::<_, String>(11).unwrap_or_default(),
                "file_count": row.get::<_, i64>(12).unwrap_or_default(),
            }))
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    } else {
        Vec::new()
    };

    let recent = query_md5_like_table(connection, "kExpressRecentUseEemoticonTable", "Key", limit)?;
    let favorites = query_md5_like_table(connection, "kFavEmoticonOrderTable", "md5", limit)?;
    let custom = query_md5_like_table(connection, "kCustomEmoticonOrderTable", "md5", limit)?;

    let non_store = if table_exists(connection, "kNonStoreEmoticonTable")? {
        let mut statement = connection.prepare(
            "SELECT type, md5, caption, product_id, thumb_url, tp_url, cdn_url,
                    extern_url, extern_md5, encrypt_url,
                    CASE WHEN length(aes_key) > 0 THEN 1 ELSE 0 END,
                    CASE WHEN length(auth_key) > 0 THEN 1 ELSE 0 END
             FROM kNonStoreEmoticonTable
             LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], |row| {
            Ok(json!({
                "type": row.get::<_, i64>(0).unwrap_or_default(),
                "md5": row.get::<_, String>(1).unwrap_or_default(),
                "caption": row.get::<_, String>(2).unwrap_or_default(),
                "product_id": row.get::<_, String>(3).unwrap_or_default(),
                "thumb_url": row.get::<_, String>(4).unwrap_or_default(),
                "tp_url": row.get::<_, String>(5).unwrap_or_default(),
                "cdn_url": row.get::<_, String>(6).unwrap_or_default(),
                "extern_url": row.get::<_, String>(7).unwrap_or_default(),
                "extern_md5": row.get::<_, String>(8).unwrap_or_default(),
                "encrypt_url": row.get::<_, String>(9).unwrap_or_default(),
                "has_aes_key": row.get::<_, i64>(10).unwrap_or_default() != 0,
                "has_auth_key": row.get::<_, i64>(11).unwrap_or_default() != 0,
            }))
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    } else {
        Vec::new()
    };

    let counts = json!({
        "packages": packages.len(),
        "recent": recent.len(),
        "favorites": favorites.len(),
        "custom": custom.len(),
        "non_store": non_store.len(),
    });
    let total = packages.len() + recent.len() + favorites.len() + custom.len() + non_store.len();

    Ok(json!({
        "packages": packages,
        "recent": recent,
        "favorites": favorites,
        "custom": custom,
        "non_store": non_store,
        "counts": counts,
        "total": total,
    }))
}

fn table_exists(connection: &Connection, table: &str) -> Result<bool> {
    let exists: i64 = connection.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
        [table],
        |row| row.get(0),
    )?;
    Ok(exists != 0)
}

fn query_md5_like_table(
    connection: &Connection,
    table: &str,
    column: &str,
    limit: i64,
) -> Result<Vec<Value>> {
    if !table_exists(connection, table)? {
        return Ok(Vec::new());
    }
    let sql = format!("SELECT \"{column}\" FROM \"{table}\" ORDER BY rowid DESC LIMIT ?1");
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map([limit], |row| {
        Ok(json!({
            "md5": row.get::<_, String>(0).unwrap_or_default(),
        }))
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

#[cfg(test)]
mod tests {
    use super::query_emoticon_connection;
    use rusqlite::Connection;

    fn fixture() -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "
                CREATE TABLE kStoreEmoticonPackageTable (
                    package_id_ INTEGER,
                    package_name_ TEXT,
                    payment_status_ INTEGER,
                    download_status_ INTEGER,
                    install_time_ INTEGER,
                    remove_time_ INTEGER,
                    sort_order_ INTEGER,
                    introduction_ TEXT,
                    full_description_ TEXT,
                    copyright_ TEXT,
                    author_ TEXT,
                    store_icon_url_ TEXT,
                    panel_url_ TEXT
                );
                CREATE TABLE kStoreEmoticonFilesTable (
                    package_id_ INTEGER,
                    md5_ TEXT,
                    type_ INTEGER,
                    sort_order_ INTEGER,
                    emoticon_size_ INTEGER,
                    emoticon_offset_ INTEGER,
                    thumb_size_ INTEGER,
                    thumb_offset_ INTEGER
                );
                CREATE TABLE kExpressRecentUseEemoticonTable (
                    Key TEXT,
                    ValueInt64 INTEGER,
                    ValueDouble REAL,
                    ValueStdStr TEXT,
                    ValueBlob BLOB
                );
                CREATE TABLE kFavEmoticonOrderTable (md5 TEXT);
                CREATE TABLE kCustomEmoticonOrderTable (md5 TEXT);
                CREATE TABLE kNonStoreEmoticonTable (
                    type INTEGER,
                    md5 TEXT,
                    caption TEXT,
                    product_id TEXT,
                    aes_key TEXT,
                    thumb_url TEXT,
                    tp_url TEXT,
                    auth_key TEXT,
                    cdn_url TEXT,
                    extern_url TEXT,
                    extern_md5 TEXT,
                    encrypt_url TEXT
                );
                INSERT INTO kStoreEmoticonPackageTable VALUES
                    (1, 'Pack', 1, 2, 123, 0, 1, 'intro', 'full', 'copy', 'author', 'icon', 'panel');
                INSERT INTO kStoreEmoticonFilesTable VALUES
                    (1, 'a', 1, 1, 10, 0, 5, 0),
                    (1, 'b', 1, 2, 10, 10, 5, 5);
                INSERT INTO kExpressRecentUseEemoticonTable VALUES ('m1', 1, 0.0, '', NULL);
                INSERT INTO kFavEmoticonOrderTable VALUES ('m2');
                INSERT INTO kCustomEmoticonOrderTable VALUES ('m3');
                INSERT INTO kNonStoreEmoticonTable VALUES
                    (1, 'm4', 'cap', 'p', 'secret-aes', 'thumb', 'tp', 'secret-auth', 'cdn', 'ext', 'em', 'enc');
                ",
            )
            .unwrap();
        connection
    }

    #[test]
    fn reads_metadata_without_exposing_keys() {
        let value = query_emoticon_connection(&fixture(), 20).unwrap();
        assert_eq!(value["packages"][0]["file_count"], 2);
        assert_eq!(value["counts"]["packages"], 1);
        assert_eq!(value["counts"]["non_store"], 1);
        assert_eq!(value["non_store"][0]["has_aes_key"], true);
        assert!(value["non_store"][0].get("aes_key").is_none());
        assert!(value["non_store"][0].get("auth_key").is_none());
    }

    #[test]
    fn empty_database_returns_empty_sections() {
        let value = query_emoticon_connection(&Connection::open_in_memory().unwrap(), 20).unwrap();
        assert_eq!(value["total"], 0);
        assert!(value["packages"].as_array().unwrap().is_empty());
    }
}
