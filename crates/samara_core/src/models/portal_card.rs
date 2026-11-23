use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct PortalCardView {
    pub id:           Uuid,
    pub title:        String,
    pub description:  String,
    pub icon:         String,
    pub link_url:     Option<String>,
    pub layout_order: i32,
    pub is_active:    bool,
    pub created_at:   DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePortalCard {
    pub title:        String,
    pub description:  String,
    pub icon:         Option<String>,
    pub link_url:     Option<String>,
    pub layout_order: Option<i32>,
    pub is_active:    Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct UpdatePortalCard {
    pub title:        Option<String>,
    pub description:  Option<String>,
    pub icon:         Option<String>,
    pub link_url:     Option<String>,
    pub layout_order: Option<i32>,
    pub is_active:    Option<bool>,
}