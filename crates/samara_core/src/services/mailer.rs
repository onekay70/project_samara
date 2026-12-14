use lettre::{
    message::header::ContentType, transport::smtp::authentication::Credentials, AsyncSmtpTransport,
    AsyncTransport, Message, Tokio1Executor,
};
use sqlx::PgPool;
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
pub struct MailJob {
    pub recipient: String,
    pub subject: String,
    pub body_html: String,
    /// Emel mengandungi kredensial (cth. kata laluan sementara) —
    /// kandungan TIDAK disimpan dalam `mail_logs`.
    pub sensitive: bool,
}

/// Teks pengganti yang disimpan dalam `mail_logs.body` untuk emel sensitif.
const REDACTED_BODY: &str = "[REDACTED — kandungan sensitif tidak disimpan]";

/// Handle untuk hantar email tanpa block request handler.
/// Job disalurkan ke channel; worker latar belakang uruskan penghantaran + logging.
#[derive(Clone)]
pub struct Mailer {
    tx: mpsc::Sender<MailJob>,
}

impl Mailer {
    /// Spawn worker latar belakang. Panggil sekali semasa `main()`.
    pub fn spawn(db: PgPool) -> Self {
        let (tx, rx) = mpsc::channel::<MailJob>(200);
        tokio::spawn(worker_loop(db, rx));
        Self { tx }
    }

    /// Bina `Mailer` di atas channel sedia ada (tanpa worker SMTP).
    /// Digunakan oleh ujian untuk menangkap emel yang dihantar.
    pub fn from_sender(tx: mpsc::Sender<MailJob>) -> Self {
        Self { tx }
    }

    /// Queue email. Tidak block, hanya letak dalam channel.
    pub async fn send(&self, job: MailJob) -> Result<(), String> {
        self.tx.send(job).await.map_err(|e| e.to_string())
    }
}

// ---------------------------------------------------------------------
//  Worker loop — baca job dari channel → hantar → log ke mail_logs
// ---------------------------------------------------------------------
async fn worker_loop(db: PgPool, mut rx: mpsc::Receiver<MailJob>) {
    let transport = build_transport();
    let dev_mode = transport.is_none();

    if dev_mode {
        tracing::warn!("⚠️  Mailer berjalan dalam DEV MODE — email tidak dihantar, hanya log.");
    } else {
        tracing::info!("📧 Mailer SMTP aktif.");
    }

    while let Some(job) = rx.recv().await {
        // 1. Insert PENDING log
        let log_id: Option<uuid::Uuid> = sqlx::query_scalar(
            "INSERT INTO mail_logs (recipient, subject, body, status)
             VALUES ($1, $2, $3, 'PENDING') RETURNING id",
        )
        .bind(&job.recipient)
        .bind(&job.subject)
        .bind(if job.sensitive {
            REDACTED_BODY
        } else {
            job.body_html.as_str()
        })
        .fetch_one(&db)
        .await
        .map_err(|e| tracing::error!("Gagal insert mail_log: {e}"))
        .ok();

        // 2. Hantar
        let result = match &transport {
            Some(t) => send_via(t, &job).await,
            None => {
                tracing::info!("[MAIL-DEV] → {} | {}", job.recipient, job.subject);
                Ok(())
            }
        };

        // 3. Update log
        let Some(id) = log_id else { continue };
        match result {
            Ok(_) => {
                let _ =
                    sqlx::query("UPDATE mail_logs SET status='SUCCESS', sent_at=NOW() WHERE id=$1")
                        .bind(id)
                        .execute(&db)
                        .await;
            }
            Err(e) => {
                tracing::error!("Mail gagal ke {}: {e}", job.recipient);
                let _ = sqlx::query("UPDATE mail_logs SET status='FAILED', error=$1 WHERE id=$2")
                    .bind(&e)
                    .bind(id)
                    .execute(&db)
                    .await;
            }
        }
    }
}

// ---------------------------------------------------------------------
//  SMTP helpers
// ---------------------------------------------------------------------
fn build_transport() -> Option<AsyncSmtpTransport<Tokio1Executor>> {
    let host = crate::services::secrets::env_or_file("SMTP_HOST")?;
    let port: u16 = std::env::var("SMTP_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(587);
    let user = crate::services::secrets::env_or_file("SMTP_USER");
    let pass = crate::services::secrets::env_or_file("SMTP_PASS");

    let mut builder = AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&host)
        .ok()?
        .port(port);

    if let (Some(u), Some(p)) = (user, pass) {
        builder = builder.credentials(Credentials::new(u, p));
    }
    Some(builder.build())
}

async fn send_via(
    transport: &AsyncSmtpTransport<Tokio1Executor>,
    job: &MailJob,
) -> Result<(), String> {
    let from = std::env::var("SMTP_FROM")
        .unwrap_or_else(|_| "PROJECT SAMARA <noreply@samara.local>".into());

    let email = Message::builder()
        .from(from.parse().map_err(|e| format!("{e:?}"))?)
        .to(job.recipient.parse().map_err(|e| format!("{e:?}"))?)
        .subject(&job.subject)
        .header(ContentType::TEXT_HTML)
        .body(job.body_html.clone())
        .map_err(|e| e.to_string())?;

    transport.send(email).await.map_err(|e| e.to_string())?;
    Ok(())
}
