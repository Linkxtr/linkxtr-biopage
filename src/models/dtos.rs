use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use linkxtr_links::models::PixelPayload;

use crate::enums::{BioPageStatus, BlockType};
use crate::validators::ThemeSettings;

/// Immutable cached projection of a single bio block (`SPEC.md` §4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedBioBlock {
    /// Database primary key.
    pub id: i64,
    /// Stable block UUID.
    pub uuid: String,
    /// Block type discriminator.
    pub block_type: BlockType,
    /// Normalized display label.
    pub label: Option<String>,
    /// Validated destination URL.
    pub url: Option<String>,
    /// Short-link slug when linked to a tracked `linkxtr-links` `Link`.
    pub link_slug: Option<String>,
    /// Validated JSON payload.
    pub payload: Option<Value>,
    /// Display sort position.
    pub sort_order: u32,
    /// Active toggle.
    pub is_active: bool,
    /// Optional inclusive start Unix timestamp (seconds).
    pub starts_at_timestamp: Option<i64>,
    /// Optional inclusive end Unix timestamp (seconds).
    pub ends_at_timestamp: Option<i64>,
}

impl CachedBioBlock {
    /// Returns `true` if `is_active` is `true` and `now_unix` (or `Utc::now()`) falls inside
    /// `[starts_at_timestamp, ends_at_timestamp]`.
    #[must_use]
    pub fn is_currently_active(&self, now_unix: Option<i64>) -> bool {
        if !self.is_active {
            return false;
        }

        let now = now_unix.unwrap_or_else(|| Utc::now().timestamp());
        if self.starts_at_timestamp.is_some_and(|start| start > now) {
            return false;
        }

        self.ends_at_timestamp.is_none_or(|end| end >= now)
    }
}

/// Immutable cached projection of a bio page with ordered blocks and active pixels (`SPEC.md` §4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedBioPage {
    /// Database primary key.
    pub id: i64,
    /// Stable page UUID.
    pub uuid: String,
    /// Canonical lowercase handle.
    pub handle: String,
    /// Public display name.
    pub display_name: String,
    /// Optional biography.
    pub bio: Option<String>,
    /// Optional avatar URL.
    pub avatar_url: Option<String>,
    /// Optional SEO title.
    pub seo_title: Option<String>,
    /// Optional SEO description.
    pub seo_description: Option<String>,
    /// Resolved `{ primary_color, mode }` theme.
    pub theme: ThemeSettings,
    /// Optional QR options JSON.
    pub qr_options: Option<Value>,
    /// Current publication status.
    pub status: BioPageStatus,
    /// Optional campaign ID.
    pub campaign_id: Option<i64>,
    /// Optional tenant ID.
    pub tenant_id: Option<String>,
    /// Ordered blocks belonging to this page.
    pub blocks: Vec<CachedBioBlock>,
    /// Active retargeting pixels attached to this page.
    pub pixels: Vec<PixelPayload>,
}

impl CachedBioPage {
    /// Returns `true` when `status == BioPageStatus::Published`.
    #[must_use]
    pub const fn is_published(&self) -> bool {
        matches!(self.status, BioPageStatus::Published)
    }

    /// Returns `true` when `status == BioPageStatus::Archived`.
    #[must_use]
    pub const fn is_archived(&self) -> bool {
        matches!(self.status, BioPageStatus::Archived)
    }

    /// Filters blocks active at `now_unix` (or `Utc::now()`) while preserving `sort_order`.
    #[must_use]
    pub fn active_blocks(&self, now_unix: Option<i64>) -> Vec<&CachedBioBlock> {
        self.blocks
            .iter()
            .filter(|block| block.is_currently_active(now_unix))
            .collect()
    }

    /// Returns `true` when one or more active retargeting pixels are attached.
    #[must_use]
    pub const fn has_pixels(&self) -> bool {
        !self.pixels.is_empty()
    }
}
