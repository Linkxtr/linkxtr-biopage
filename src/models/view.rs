use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use linkxtr_links::enums::DeviceType;

/// Persisted bio page view analytics event (`bio_page_views`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BioPageView {
    /// Auto-increment primary key.
    pub id: i64,
    /// Target bio page ID.
    pub bio_page_id: i64,
    /// Optional campaign ID copied from the bio page.
    pub campaign_id: Option<i64>,
    /// Optional multi-tenant scope ID.
    pub tenant_id: Option<String>,
    /// 64-char hex monthly rotating HMAC-SHA256 visitor IP hash.
    pub ip_hash: String,
    /// Optional ISO 3166-1 alpha-2 country code.
    pub country_code: Option<String>,
    /// Optional city name (`<= 100` chars).
    pub city: Option<String>,
    /// Classified device category.
    pub device_type: DeviceType,
    /// Detected operating system name.
    pub os: Option<String>,
    /// Detected browser name.
    pub browser: Option<String>,
    /// Lowercased `Referer` host.
    pub referrer_domain: Option<String>,
    /// Full `Referer` URL.
    pub referrer_url: Option<String>,
    /// `true` when matched as a bot/crawler.
    pub is_robot: bool,
    /// `true` when attributed via `?src=qr`.
    pub is_qr_scan: bool,
    /// View UTC timestamp.
    pub created_at: DateTime<Utc>,
}

/// Input payload for inserting a [`BioPageView`] and incrementing `bio_pages.views_count`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewBioPageView {
    /// Target bio page ID.
    pub bio_page_id: i64,
    /// Optional campaign ID.
    pub campaign_id: Option<i64>,
    /// Optional tenant scope ID.
    pub tenant_id: Option<String>,
    /// 64-char hex monthly rotating HMAC-SHA256 IP hash.
    pub ip_hash: String,
    /// Optional ISO 3166-1 alpha-2 country code.
    pub country_code: Option<String>,
    /// Optional city name.
    pub city: Option<String>,
    /// Classified device type.
    pub device_type: DeviceType,
    /// Optional OS name.
    pub os: Option<String>,
    /// Optional browser name.
    pub browser: Option<String>,
    /// Lowercased `Referer` host.
    pub referrer_domain: Option<String>,
    /// Raw `Referer` URL.
    pub referrer_url: Option<String>,
    /// Bot flag.
    pub is_robot: bool,
    /// QR attribution flag.
    pub is_qr_scan: bool,
    /// View UTC timestamp.
    pub created_at: DateTime<Utc>,
}
