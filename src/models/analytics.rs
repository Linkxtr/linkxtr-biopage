use serde::{Deserialize, Serialize};

/// High-level view, visitor, QR, bot, and click-through-rate summary (`SPEC.md` §7.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BioPageAnalyticsSummary {
    /// Target bio page ID.
    pub bio_page_id: i64,
    /// Normalized page handle.
    pub handle: String,
    /// Total recorded views.
    pub total_views: u64,
    /// Distinct `ip_hash` count.
    pub unique_visitors: u64,
    /// Views attributed to QR scans (`?src=qr`).
    pub qr_scans: u64,
    /// Views where `is_robot == false`.
    pub human_views: u64,
    /// Views where `is_robot == true`.
    pub bot_views: u64,
    /// Total tracked short-link clicks across all blocks on the page.
    pub total_block_clicks: u64,
    /// Click-through rate percentage rounded to 2 decimal places (`(clicks / views) * 100`).
    pub click_through_rate: f64,
}

/// Daily aggregated bio page view metrics (`SPEC.md` §7.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyBioViewsPoint {
    /// UTC calendar date formatted as `YYYY-MM-DD`.
    pub date: String,
    /// Total views on this date.
    pub total_views: u64,
    /// Distinct `ip_hash` count on this date.
    pub unique_visitors: u64,
    /// QR-attributed views on this date.
    pub qr_scans: u64,
}

/// Country-level view breakdown row (`SPEC.md` §7.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CountryViewsBreakdownRow {
    /// Uppercase ISO 3166-1 alpha-2 country code, or `"UNKNOWN"` when missing.
    pub country_code: String,
    /// Total views from this country.
    pub total_views: u64,
    /// Distinct `ip_hash` count from this country.
    pub unique_visitors: u64,
}

/// Device-type view breakdown row (`SPEC.md` §7.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceViewsBreakdownRow {
    /// Device category (`desktop`, `mobile`, `tablet`, `bot`, `other`).
    pub device_type: String,
    /// Total views from this device type.
    pub total_views: u64,
    /// Distinct `ip_hash` count from this device type.
    pub unique_visitors: u64,
}

/// Referrer domain view breakdown row (`SPEC.md` §7.5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferrerBreakdownRow {
    /// Lowercased referrer host, or `"DIRECT"` when empty/null.
    pub referrer_domain: String,
    /// Total views from this referrer.
    pub total_views: u64,
    /// Distinct `ip_hash` count from this referrer.
    pub unique_visitors: u64,
}

/// Per-block short-link click performance row (`SPEC.md` §7.6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockClickBreakdownRow {
    /// Block primary key.
    pub block_id: i64,
    /// Stable block UUID.
    pub block_uuid: String,
    /// Block type string (`link`, etc.).
    #[serde(rename = "type")]
    pub block_type: String,
    /// Block display label.
    pub label: Option<String>,
    /// Block URL.
    pub url: Option<String>,
    /// Associated short-link ID, if any.
    pub link_id: Option<i64>,
    /// Associated short-link slug, if any.
    pub link_slug: Option<String>,
    /// Total tracked clicks on the linked short link.
    pub total_clicks: u64,
    /// Distinct clicking `ip_hash` count.
    pub unique_visitors: u64,
    /// QR-attributed clicks on the linked short link.
    pub qr_scans: u64,
    /// Block CTR percentage rounded to 2 decimal places (`(clicks / total_views) * 100`).
    pub ctr_percentage: f64,
}

/// Country × BioBlock click matrix row (`SPEC.md` §7.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CountryBlockMatrixRow {
    /// Uppercase country code, or `"UNKNOWN"` when missing.
    pub country_code: String,
    /// Bio block primary key.
    pub block_id: i64,
    /// Bio block label.
    pub label: Option<String>,
    /// Associated short-link slug.
    pub link_slug: Option<String>,
    /// Total clicks from this country on this block.
    pub total_clicks: u64,
    /// Distinct `ip_hash` count from this country on this block.
    pub unique_visitors: u64,
}
