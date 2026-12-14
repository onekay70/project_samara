//! Stor sesi berasaskan PostgreSQL (jadual `sessions`).
//!
//! - Sesi kekal selepas server dimulakan semula, dan boleh dikongsi oleh
//!   beberapa instans aplikasi.
//! - ID sesi TIDAK disimpan secara terus: kunci jadual ialah SHA-256 bagi ID.
//!   Jika pangkalan data bocor, nilai dalam jadual tidak boleh digunakan
//!   sebagai kuki sesi.
//! - Sesi tamat dibuang oleh `spawn_cleanup` (dan sentiasa ditapis semasa `load`).

use std::{collections::HashMap, time::Duration};

use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tower_sessions::{
    cookie::time::OffsetDateTime,
    session::{Id, Record},
    session_store, SessionStore,
};

#[derive(Debug, Clone)]
pub struct PgSessionStore {
    pool: PgPool,
}

impl PgSessionStore {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Kunci dalam DB: hex(SHA-256(id)).
    fn key(id: &Id) -> String {
        hex::encode(Sha256::digest(id.to_string().as_bytes()))
    }
}

fn backend(e: sqlx::Error) -> session_store::Error {
    session_store::Error::Backend(e.to_string())
}

#[async_trait::async_trait]
impl SessionStore for PgSessionStore {
    async fn create(&self, record: &mut Record) -> session_store::Result<()> {
        let data = serde_json::to_value(&record.data)
            .map_err(|e| session_store::Error::Encode(e.to_string()))?;

        // Elak pertembungan ID: jika kunci sudah wujud, jana ID baharu.
        loop {
            let done = sqlx::query(
                "INSERT INTO sessions (id, data, expiry_date)
                 VALUES ($1, $2, to_timestamp($3))
                 ON CONFLICT (id) DO NOTHING",
            )
            .bind(Self::key(&record.id))
            .bind(&data)
            .bind(record.expiry_date.unix_timestamp() as f64)
            .execute(&self.pool)
            .await
            .map_err(backend)?
            .rows_affected();

            if done == 1 {
                return Ok(());
            }
            record.id = Id::default();
        }
    }

    async fn save(&self, record: &Record) -> session_store::Result<()> {
        let data = serde_json::to_value(&record.data)
            .map_err(|e| session_store::Error::Encode(e.to_string()))?;

        sqlx::query(
            "INSERT INTO sessions (id, data, expiry_date)
             VALUES ($1, $2, to_timestamp($3))
             ON CONFLICT (id) DO UPDATE
                SET data = EXCLUDED.data, expiry_date = EXCLUDED.expiry_date",
        )
        .bind(Self::key(&record.id))
        .bind(&data)
        .bind(record.expiry_date.unix_timestamp() as f64)
        .execute(&self.pool)
        .await
        .map_err(backend)?;
        Ok(())
    }

    async fn load(&self, id: &Id) -> session_store::Result<Option<Record>> {
        let row: Option<(serde_json::Value, i64)> = sqlx::query_as(
            "SELECT data, EXTRACT(EPOCH FROM expiry_date)::BIGINT
             FROM sessions WHERE id = $1 AND expiry_date > NOW()",
        )
        .bind(Self::key(id))
        .fetch_optional(&self.pool)
        .await
        .map_err(backend)?;

        let Some((data, expiry)) = row else {
            return Ok(None);
        };

        let data: HashMap<String, serde_json::Value> = serde_json::from_value(data)
            .map_err(|e| session_store::Error::Decode(e.to_string()))?;
        let expiry_date = OffsetDateTime::from_unix_timestamp(expiry)
            .map_err(|e| session_store::Error::Decode(e.to_string()))?;

        Ok(Some(Record {
            id: *id,
            data,
            expiry_date,
        }))
    }

    async fn delete(&self, id: &Id) -> session_store::Result<()> {
        sqlx::query("DELETE FROM sessions WHERE id = $1")
            .bind(Self::key(id))
            .execute(&self.pool)
            .await
            .map_err(backend)?;
        Ok(())
    }
}

/// Buang sesi tamat. Pulangkan bilangan baris yang dibuang.
pub async fn purge_expired(pool: &PgPool) -> Result<u64, sqlx::Error> {
    Ok(
        sqlx::query("DELETE FROM sessions WHERE expiry_date <= NOW()")
            .execute(pool)
            .await?
            .rows_affected(),
    )
}

/// Tugas latar belakang: bersihkan sesi tamat secara berkala.
pub fn spawn_cleanup(pool: PgPool, every: Duration) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(every);
        loop {
            tick.tick().await;
            match purge_expired(&pool).await {
                Ok(0) => {}
                Ok(n) => tracing::debug!("Sesi tamat dibuang: {n}"),
                Err(e) => tracing::warn!("Gagal buang sesi tamat: {e}"),
            }
        }
    })
}
