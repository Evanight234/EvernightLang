//! Penyimpanan teks lokal opsional. Tidak menerima SQL atau URI dari program.
use crate::Value;
use sqlx::{sqlite::SqliteConnectOptions, Connection};
use std::{cell::RefCell, collections::HashMap, path::PathBuf, rc::Rc, time::Duration};

pub const LIST: u16 = 2050;
pub const WRITE: u16 = 2051;

pub fn module() -> Value {
    let map: HashMap<_, _> = [("daftar", LIST), ("transaksi", WRITE)]
        .into_iter()
        .map(|(name, id)| {
            (
                name.to_owned(),
                Value::FungsiAsli {
                    name: name.to_owned(),
                    id,
                },
            )
        })
        .collect();
    Value::Kamus(Rc::new(RefCell::new(map)))
}

type Changes = Vec<(String, Option<String>)>;
fn key(v: &Value) -> Result<String, &'static str> {
    match v {
        Value::Teks(s) if !s.trim().is_empty() && s.len() <= 128 && !s.contains('\0') => {
            Ok(s.clone())
        }
        _ => Err("Pemilik dan kunci harus teks 1..128 byte"),
    }
}
fn changes(v: &Value) -> Result<Changes, &'static str> {
    let Value::Daftar(rows) = v else {
        return Err("Perubahan harus daftar");
    };
    let rows = rows.borrow();
    if !(1..=100).contains(&rows.len()) {
        return Err("Gunakan 1..100 perubahan");
    }
    rows.iter()
        .map(|row| {
            let Value::Daftar(pair) = row else {
                return Err("Gunakan [kunci, nilai]");
            };
            let pair = pair.borrow();
            match pair.as_slice() {
                [k, Value::Kosong] => Ok((key(k)?, None)),
                [k, Value::Teks(s)] if s.len() <= 16384 => Ok((key(k)?, Some(s.clone()))),
                _ => Err("Nilai harus teks maksimal 16384 byte atau kosong"),
            }
        })
        .collect()
}

pub fn run(id: u16, path: PathBuf, args: &[Value]) -> Result<Value, &'static str> {
    if path.extension().and_then(|e| e.to_str()) != Some("sqlite3") {
        return Err("Gunakan berkas .sqlite3");
    }
    let (owner, ops) = match (id, args) {
        (LIST, [_, owner]) => (key(owner)?, vec![]),
        (WRITE, [_, owner, rows]) => (key(owner)?, changes(rows)?),
        _ => {
            return Err("sqlite.daftar(path,pemilik) atau sqlite.transaksi(path,pemilik,perubahan)")
        }
    };
    let rows = std::thread::Builder::new()
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .build()
                .map_err(|_| "Runtime SQLite gagal")?;
            rt.block_on(async {
                tokio::time::timeout(Duration::from_secs(5), store(path, owner, ops))
                    .await
                    .map_err(|_| "Batas waktu SQLite; periksa hasil sebelum mencoba ulang")?
                    .map_err(|_| "Transaksi SQLite gagal; periksa skema, kapasitas dan berkas")
            })
        })
        .map_err(|_| "Worker SQLite gagal")?
        .join()
        .map_err(|_| "Worker SQLite berhenti")??;
    let values = rows.into_iter().map(|(k, v)| (k, Value::Teks(v))).collect();
    Ok(Value::Kamus(Rc::new(RefCell::new(values))))
}

async fn store(
    path: PathBuf,
    owner: String,
    ops: Changes,
) -> Result<Vec<(String, String)>, sqlx::Error> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .busy_timeout(Duration::from_millis(750));
    let mut db = sqlx::SqliteConnection::connect_with(&options).await?;
    let mut tx = db.begin().await?;
    let version: i64 = sqlx::query_scalar("PRAGMA user_version")
        .fetch_one(&mut *tx)
        .await?;
    if version == 0 {
        let n: i64 =
            sqlx::query_scalar("SELECT count(*) FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'")
                .fetch_one(&mut *tx)
                .await?;
        if n != 0 {
            return Err(sqlx::Error::Protocol(
                "Basis data bukan milik adapter".into(),
            ));
        }
        sqlx::query("CREATE TABLE eve_kv(owner TEXT NOT NULL,k TEXT NOT NULL,v TEXT NOT NULL,PRIMARY KEY(owner,k)) WITHOUT ROWID").execute(&mut *tx).await?;
        sqlx::query("PRAGMA user_version=1")
            .execute(&mut *tx)
            .await?;
    } else if version != 1 {
        return Err(sqlx::Error::Protocol("Versi skema tidak cocok".into()));
    }
    for (k, v) in ops {
        if let Some(v) = v {
            sqlx::query(
                "INSERT INTO eve_kv VALUES(?,?,?) ON CONFLICT(owner,k) DO UPDATE SET v=excluded.v",
            )
            .bind(&owner)
            .bind(k)
            .bind(v)
            .execute(&mut *tx)
            .await?;
        } else {
            sqlx::query("DELETE FROM eve_kv WHERE owner=? AND k=?")
                .bind(&owner)
                .bind(k)
                .execute(&mut *tx)
                .await?;
        }
    }
    let rows = sqlx::query_as("SELECT k,v FROM eve_kv WHERE owner=? ORDER BY k LIMIT 257")
        .bind(&owner)
        .fetch_all(&mut *tx)
        .await?;
    if rows.len() > 256 {
        return Err(sqlx::Error::Protocol("Terlalu banyak entri".into()));
    }
    tx.commit().await?;
    Ok(rows)
}
