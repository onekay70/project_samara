//! Fasa N — skop rekod ikut jabatan pencipta.

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test]
async fn jabatan_scopes_list_and_get(db: PgPool) {
    let app = TestApp::new(db);
    let mut sa = app.logged_in("fn-sa@ujian.test", "SUPER_ADMIN").await;
    let mut a = app.logged_in("fn-a@ujian.test", "PEGAWAI").await;
    let mut b = app.logged_in("fn-b@ujian.test", "PEGAWAI").await;
    let mut c = app.logged_in("fn-c@ujian.test", "PEGAWAI").await;

    app.set_jabatan("fn-a@ujian.test", Some("Unit A")).await;
    app.set_jabatan("fn-b@ujian.test", Some("Unit B")).await;
    app.set_jabatan("fn-c@ujian.test", None).await;

    // Sesi hidup muat jabatan semula pada request seterusnya
    let created = sa
        .post(
            "/api/admin/module-wizard/create",
            json!({
                "kod": "x_jab_n",
                "nama": "Jabatan N",
                "roles": ["PEGAWAI", "SUPER_ADMIN"],
                "fields": [
                    { "name": "tajuk", "label": "Tajuk", "type": "text", "required": true, "searchable": true }
                ]
            }),
        )
        .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);

    let ra = a
        .post("/api/registry/x_jab_n", json!({ "tajuk": "Dari A" }))
        .await;
    assert_eq!(ra.status, StatusCode::OK, "{}", ra.json);
    let id_a = ra.json["id"].as_str().unwrap().to_string();

    let rb = b
        .post("/api/registry/x_jab_n", json!({ "tajuk": "Dari B" }))
        .await;
    assert_eq!(rb.status, StatusCode::OK, "{}", rb.json);
    let id_b = rb.json["id"].as_str().unwrap().to_string();

    let rc = c
        .post("/api/registry/x_jab_n", json!({ "tajuk": "Dari C" }))
        .await;
    assert_eq!(rc.status, StatusCode::OK, "{}", rc.json);
    let id_c = rc.json["id"].as_str().unwrap().to_string();

    let list_a = a.get("/api/registry/x_jab_n?per_page=50").await;
    assert_eq!(list_a.status, StatusCode::OK, "{}", list_a.json);
    let ids_a: Vec<&str> = list_a.json["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids_a, vec![id_a.as_str()]);

    let list_b = b.get("/api/registry/x_jab_n?per_page=50").await;
    let ids_b: Vec<&str> = list_b.json["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids_b, vec![id_b.as_str()]);

    let list_c = c.get("/api/registry/x_jab_n?per_page=50").await;
    let ids_c: Vec<&str> = list_c.json["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids_c, vec![id_c.as_str()]);

    let list_sa = sa.get("/api/registry/x_jab_n?per_page=50").await;
    assert_eq!(list_sa.json["total"].as_i64().unwrap(), 3);

    assert_eq!(
        a.get(&format!("/api/registry/x_jab_n/{id_b}"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        a.get(&format!("/api/registry/x_jab_n/{id_a}"))
            .await
            .status,
        StatusCode::OK
    );

    let patch_cross = a
        .patch(
            &format!("/api/registry/x_jab_n/{id_b}"),
            json!({ "tajuk": "hack" }),
        )
        .await;
    assert_eq!(patch_cross.status, StatusCode::NOT_FOUND);

    let del_cross = a
        .send(
            Method::DELETE,
            &format!("/api/registry/x_jab_n/{id_b}"),
            None,
        )
        .await;
    assert_eq!(del_cross.status, StatusCode::NOT_FOUND);

    let me = a.get("/api/auth/me").await;
    assert_eq!(me.json["jabatan"], "Unit A");
}

#[sqlx::test]
async fn same_jabatan_peer_can_see(db: PgPool) {
    let app = TestApp::new(db);
    let mut sa = app.logged_in("fn2-sa@ujian.test", "SUPER_ADMIN").await;
    let mut a1 = app.logged_in("fn2-a1@ujian.test", "PEGAWAI").await;
    let mut a2 = app.logged_in("fn2-a2@ujian.test", "PEGAWAI").await;
    app.set_jabatan("fn2-a1@ujian.test", Some("Unit X")).await;
    app.set_jabatan("fn2-a2@ujian.test", Some("Unit X")).await;

    assert_eq!(
        sa.post(
            "/api/admin/module-wizard/create",
            json!({
                "kod": "x_jab_peer",
                "nama": "Peer",
                "roles": ["PEGAWAI", "SUPER_ADMIN"],
                "fields": [
                    { "name": "tajuk", "type": "text", "required": true, "searchable": true }
                ]
            }),
        )
        .await
        .status,
        StatusCode::OK
    );

    let row = a1
        .post("/api/registry/x_jab_peer", json!({ "tajuk": "Kongsi" }))
        .await;
    let id = row.json["id"].as_str().unwrap();
    assert_eq!(
        a2.get(&format!("/api/registry/x_jab_peer/{id}"))
            .await
            .status,
        StatusCode::OK
    );
}
