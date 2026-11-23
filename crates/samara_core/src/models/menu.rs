use serde::Serialize;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
pub struct MenuNode {
    pub id:       Uuid,
    pub title:    String,
    pub url:      String,
    pub icon:     Option<String>,
    pub children: Vec<MenuNode>,
}