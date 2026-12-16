use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::ThemeDefaults;
use crate::enums::BioPageStatus;
use crate::models::{CachedBioBlock, CachedBioPage};
use crate::validators::{ThemeSettings, ThemeValidator};
use linkxtr_links::models::PixelPayload;

/// Persisted Link-in-Bio page entity (`bio_pages`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BioPage {
    /// Auto-increment primary key.
    pub id: i64,
    /// Stable UUID string.
    pub uuid: String,
    /// Optional multi-tenant scope ID.
    pub tenant_id: Option<String>,
    /// Optional polymorphic owner type.
    pub owner_type: Option<String>,
    /// Optional polymorphic owner ID.
    pub owner_id: Option<String>,
    /// Optional parent `link_campaigns.id` association.
    pub campaign_id: Option<i64>,
    /// Normalized lowercase handle (`1..=64` chars).
    pub handle: String,
    /// Public display name (`1..=150` chars).
    pub display_name: String,
    /// Optional short biography text.
    pub bio: Option<String>,
    /// Optional safe `http`/`https` avatar image URL.
    pub avatar_url: Option<String>,
    /// Optional custom `<title>` / `og:title`.
    pub seo_title: Option<String>,
    /// Optional custom `<meta name="description">` / `og:description`.
    pub seo_description: Option<String>,
    /// Optional single-primary-color neutral theme settings.
    pub theme: Option<ThemeSettings>,
    /// Optional `linkxtr-qrcode` styling overrides JSON.
    pub qr_options: Option<Value>,
    /// Publication status (`published`, `draft`, or `archived`).
    pub status: BioPageStatus,
    /// Total persisted view count.
    pub views_count: u64,
    /// Optional creator user ID.
    pub created_by: Option<u64>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
    /// Soft-delete timestamp.
    pub deleted_at: Option<DateTime<Utc>>,
}

impl BioPage {
    /// Converts this [`BioPage`] with its ordered blocks and active pixels into a [`CachedBioPage`].
    #[must_use]
    pub fn to_cached_page(
        &self,
        blocks: Vec<CachedBioBlock>,
        pixels: Vec<PixelPayload>,
        theme_defaults: &ThemeDefaults,
    ) -> CachedBioPage {
        let resolved_theme = self
            .theme
            .clone()
            .unwrap_or_else(|| ThemeValidator::resolve_defaults(theme_defaults));

        CachedBioPage {
            id: self.id,
            uuid: self.uuid.clone(),
            handle: self.handle.clone(),
            display_name: self.display_name.clone(),
            bio: self.bio.clone(),
            avatar_url: self.avatar_url.clone(),
            seo_title: self.seo_title.clone(),
            seo_description: self.seo_description.clone(),
            theme: resolved_theme,
            qr_options: self.qr_options.clone(),
            status: self.status,
            campaign_id: self.campaign_id,
            tenant_id: self.tenant_id.clone(),
            blocks,
            pixels,
        }
    }
}

/// Input payload for creating a [`BioPage`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewBioPage {
    /// Optional multi-tenant scope ID.
    pub tenant_id: Option<String>,
    /// Optional polymorphic owner type.
    pub owner_type: Option<String>,
    /// Optional polymorphic owner ID.
    pub owner_id: Option<String>,
    /// Optional parent `link_campaigns.id`.
    pub campaign_id: Option<i64>,
    /// Desired public handle (normalized & validated before insert).
    pub handle: String,
    /// Public display name.
    pub display_name: String,
    /// Optional biography.
    pub bio: Option<String>,
    /// Optional `http`/`https` avatar URL.
    pub avatar_url: Option<String>,
    /// Optional SEO title.
    pub seo_title: Option<String>,
    /// Optional SEO description.
    pub seo_description: Option<String>,
    /// Optional theme settings.
    pub theme: Option<ThemeSettings>,
    /// Optional `linkxtr-qrcode` styling overrides JSON.
    pub qr_options: Option<Value>,
    /// Initial publication status (default: [`BioPageStatus::Published`]).
    pub status: BioPageStatus,
    /// Optional creator user ID.
    pub created_by: Option<u64>,
}

impl NewBioPage {
    /// Creates a new published [`NewBioPage`] input with required `handle` and `display_name`.
    #[must_use]
    pub fn new(handle: impl Into<String>, display_name: impl Into<String>) -> Self {
        Self {
            tenant_id: None,
            owner_type: None,
            owner_id: None,
            campaign_id: None,
            handle: handle.into(),
            display_name: display_name.into(),
            bio: None,
            avatar_url: None,
            seo_title: None,
            seo_description: None,
            theme: None,
            qr_options: None,
            status: BioPageStatus::Published,
            created_by: None,
        }
    }
}

/// Partial update payload for an existing [`BioPage`].
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BioPageUpdate {
    /// Updated tenant ID (`Some(None)` clears it).
    pub tenant_id: Option<Option<String>>,
    /// Updated campaign ID (`Some(None)` clears it).
    pub campaign_id: Option<Option<i64>>,
    /// Updated handle.
    pub handle: Option<String>,
    /// Updated display name.
    pub display_name: Option<String>,
    /// Updated bio (`Some(None)` clears it).
    pub bio: Option<Option<String>>,
    /// Updated avatar URL (`Some(None)` clears it).
    pub avatar_url: Option<Option<String>>,
    /// Updated SEO title (`Some(None)` clears it).
    pub seo_title: Option<Option<String>>,
    /// Updated SEO description (`Some(None)` clears it).
    pub seo_description: Option<Option<String>>,
    /// Updated theme (`Some(None)` clears custom theme).
    pub theme: Option<Option<ThemeSettings>>,
    /// Updated QR options (`Some(None)` clears it).
    pub qr_options: Option<Option<Value>>,
    /// Updated publication status.
    pub status: Option<BioPageStatus>,
}
