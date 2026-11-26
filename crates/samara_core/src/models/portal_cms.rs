use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct PortalSettings {
    pub id:               i16,
    pub hero_title:       String,
    pub hero_sub:         String,
    pub meta_description: String,
    pub footer_text:      String,
    pub contact_email:    Option<String>,
    pub contact_phone:    Option<String>,
    pub robots_extra:     Option<String>,
    pub updated_at:       DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct UpdatePortalSettings {
    pub hero_title:       Option<String>,
    pub hero_sub:         Option<String>,
    pub meta_description: Option<String>,
    pub footer_text:      Option<String>,
    pub contact_email:    Option<String>,
    pub contact_phone:    Option<String>,
    pub robots_extra:     Option<String>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct PortalSocialLink {
    pub id:         Uuid,
    pub label:      String,
    pub url:        String,
    pub icon:       String,
    pub sort_order: i32,
    pub is_active:  bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSocialLink {
    pub label:      String,
    pub url:        String,
    pub icon:       Option<String>,
    pub sort_order: Option<i32>,
    pub is_active:  Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateSocialLink {
    pub label:      Option<String>,
    pub url:        Option<String>,
    pub icon:       Option<String>,
    pub sort_order: Option<i32>,
    pub is_active:  Option<bool>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct CmsPage {
    pub id:               Uuid,
    pub slug:             String,
    pub title:            String,
    pub body:             String,
    pub meta_description: Option<String>,
    pub is_published:     bool,
    pub show_in_footer:   bool,
    pub sort_order:       i32,
    pub created_by:       Option<Uuid>,
    pub created_at:       DateTime<Utc>,
    pub updated_at:       DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct CmsPagePublic {
    pub slug:             String,
    pub title:            String,
    pub body:             String,
    pub meta_description: Option<String>,
    pub updated_at:       DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct CmsPageFooter {
    pub slug:  String,
    pub title: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateCmsPage {
    pub slug:             String,
    pub title:            String,
    pub body:             Option<String>,
    pub meta_description: Option<String>,
    pub is_published:     Option<bool>,
    pub show_in_footer:   Option<bool>,
    pub sort_order:       Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateCmsPage {
    pub slug:             Option<String>,
    pub title:            Option<String>,
    pub body:             Option<String>,
    pub meta_description: Option<String>,
    pub is_published:     Option<bool>,
    pub show_in_footer:   Option<bool>,
    pub sort_order:       Option<i32>,
}
