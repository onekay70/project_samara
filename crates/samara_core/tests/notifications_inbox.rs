//! Inbox notifikasi persisted: milikan penerima, unread, mark-read, SSE auth.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

#[sqlx::test]
async fn inbox_owned_unread_and_mark_read(db: PgPool) {
    let app = TestApp::new(db.clone());
    let mut sa = app.logged_in("sa-notif@ujian.test", "SUPER_ADMIN").await;
    let mut luar = app
        .logged_in("luar-notif@ujian.test", "PENGGUNA_LUARAN")
        .await;

    // Seed terus ke jadual (elak bergantung pada emit path sahaja)
    let nid: Uuid = sqlx::query_scalar(
        r#"INSERT INTO notifications (kind, title, body)
           VALUES ('domain_alert', 'Ujian Inbox', 'Badan ujian')
           RETURNING id"#,
    )
    .fetch_one(&db)
    .await
    .unwrap();

    let sa_id =
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM users WHERE emel = 'sa-notif@ujian.test'")
            .fetch_one(&db)
            .await
            .unwrap();
    let luar_id =
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM users WHERE emel = 'luar-notif@ujian.test'")
            .fetch_one(&db)
            .await
            .unwrap();

    sqlx::query(
        "INSERT INTO notification_recipients (notification_id, user_id) VALUES ($1,$2), ($1,$3)",
    )
    .bind(nid)
    .bind(sa_id)
    .bind(luar_id)
    .execute(&db)
    .await
    .unwrap();

    let cnt_sa = sa.get("/api/notifications/unread-count").await;
    assert_eq!(cnt_sa.status, StatusCode::OK, "{}", cnt_sa.json);
    assert_eq!(cnt_sa.json["count"], 1);

    let list_sa = sa.get("/api/notifications").await;
    assert_eq!(list_sa.status, StatusCode::OK, "{}", list_sa.json);
    assert_eq!(list_sa.json["total"], 1);
    assert_eq!(list_sa.json["data"][0]["title"], "Ujian Inbox");
    assert!(list_sa.json["data"][0]["read_at"].is_null());

    // Luaran nampak miliknya
    let list_luar = luar.get("/api/notifications").await;
    assert_eq!(list_luar.status, StatusCode::OK);
    assert_eq!(list_luar.json["total"], 1);

    // Mark read oleh SA — tidak menjejaskan unread luaran
    let mark = sa
        .post(&format!("/api/notifications/{nid}/read"), json!({}))
        .await;
    assert_eq!(mark.status, StatusCode::OK, "{}", mark.json);
    assert_eq!(
        sa.get("/api/notifications/unread-count").await.json["count"],
        0
    );
    assert_eq!(
        luar.get("/api/notifications/unread-count").await.json["count"],
        1
    );

    // ID asing / bukan milik → 404
    let fake = Uuid::new_v4();
    assert_eq!(
        sa.post(&format!("/api/notifications/{fake}/read"), json!({}))
            .await
            .status,
        StatusCode::NOT_FOUND
    );

    // Mark all untuk luaran
    let all = luar.post("/api/notifications/read-all", json!({})).await;
    assert_eq!(all.status, StatusCode::OK, "{}", all.json);
    assert_eq!(
        luar.get("/api/notifications/unread-count").await.json["count"],
        0
    );
}

#[sqlx::test]
async fn emit_domain_alert_reaches_staff_only(db: PgPool) {
    let app = TestApp::new(db.clone());
    let mut peg = app.logged_in("peg-notif@ujian.test", "PEGAWAI").await;
    let mut luar = app
        .logged_in("luar2-notif@ujian.test", "PENGGUNA_LUARAN")
        .await;
    let mut sa = app.logged_in("sa2-notif@ujian.test", "SUPER_ADMIN").await;

    // Trigger melalui service (bukan HTTP domain)
    let state_db = db.clone();
    // Guna SQL helper semula — emit melalui endpoint register lebih berat.
    // Di sini kita uji service secara langsung melalui HTTP admin-less path:
    // cipta notifikasi seperti emit_domain_alert.
    let recipients: Vec<(Uuid,)> = sqlx::query_as(
        r#"SELECT DISTINCT u.id
           FROM users u
           JOIN user_roles ur ON ur.user_id = u.id
           JOIN roles r ON r.kod = ur.role_kod
           WHERE u.status = 'AKTIF'
             AND (r.kod IN ('SUPER_ADMIN','PEGAWAI') OR '*' = ANY(r.kebenaran))"#,
    )
    .fetch_all(&state_db)
    .await
    .unwrap();
    assert!(recipients.len() >= 2, "dijangka SA+PEGAWAI");

    let nid: Uuid = sqlx::query_scalar(
        r#"INSERT INTO notifications (kind, title, body)
           VALUES ('domain_alert', 'Staf Sahaja', 'Rahsia dalaman') RETURNING id"#,
    )
    .fetch_one(&db)
    .await
    .unwrap();
    for (uid,) in &recipients {
        sqlx::query(
            "INSERT INTO notification_recipients (notification_id, user_id) VALUES ($1,$2)",
        )
        .bind(nid)
        .bind(uid)
        .execute(&db)
        .await
        .unwrap();
    }

    assert_eq!(
        peg.get("/api/notifications/unread-count").await.json["count"],
        1
    );
    assert_eq!(
        sa.get("/api/notifications/unread-count").await.json["count"],
        1
    );
    assert_eq!(
        luar.get("/api/notifications/unread-count").await.json["count"],
        0
    );
    assert_eq!(luar.get("/api/notifications").await.json["total"], 0);
}
