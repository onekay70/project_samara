use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct VisitorStats {
    pub active_15min:    i64,
    pub total_unique:    i64,
    pub total_pageviews: i64,
}