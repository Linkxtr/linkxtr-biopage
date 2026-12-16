use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::enums::{BlockType, SocialPlatform};

/// Persisted content block belonging to a [`super::BioPage`] (`bio_blocks`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BioBlock {
    /// Auto-increment primary key.
    pub id: i64,
    /// Stable UUID string.
    pub uuid: String,
    /// Owning bio page ID.
    pub bio_page_id: i64,
    /// Optional linked short link ID in `links`.
    pub link_id: Option<i64>,
    /// Block type discriminator.
    pub block_type: BlockType,
    /// Optional display label.
    pub label: Option<String>,
    /// Optional validated URL (`link` and `social` blocks only).
    pub url: Option<String>,
    /// Validated JSON payload specific to `block_type`.
    pub payload: Option<Value>,
    /// Ascending display sort position (`0`-based).
    pub sort_order: u32,
    /// Whether this block is enabled.
    pub is_active: bool,
    /// Inclusive scheduled start timestamp.
    pub starts_at: Option<DateTime<Utc>>,
    /// Inclusive scheduled end timestamp.
    pub ends_at: Option<DateTime<Utc>>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Input payload for adding a [`BioBlock`] to a bio page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewBioBlock {
    /// Block type discriminator.
    pub block_type: BlockType,
    /// Optional existing short link ID (skips auto-creation when `Some`).
    pub link_id: Option<i64>,
    /// Block label (required for `link` and `heading`).
    pub label: Option<String>,
    /// Target URL (required for `link` and `social`).
    pub url: Option<String>,
    /// Type-specific JSON payload.
    pub payload: Option<Value>,
    /// Optional explicit sort position (defaults to appending at `max + 1`).
    pub sort_order: Option<u32>,
    /// Active flag (default: `true`).
    pub is_active: bool,
    /// Optional inclusive schedule start time.
    pub starts_at: Option<DateTime<Utc>>,
    /// Optional inclusive schedule end time.
    pub ends_at: Option<DateTime<Utc>>,
}

impl NewBioBlock {
    /// Creates an active [`NewBioBlock`] of the given `block_type`.
    #[must_use]
    pub const fn new(block_type: BlockType) -> Self {
        Self {
            block_type,
            link_id: None,
            label: None,
            url: None,
            payload: None,
            sort_order: None,
            is_active: true,
            starts_at: None,
            ends_at: None,
        }
    }

    /// Creates a `link` block input with `label` and `url`.
    #[must_use]
    pub fn link(label: impl Into<String>, url: impl Into<String>) -> Self {
        let mut block = Self::new(BlockType::Link);
        block.label = Some(label.into());
        block.url = Some(url.into());
        block
    }

    /// Creates a `social` block input for `platform` and `url`.
    #[must_use]
    pub fn social(platform: SocialPlatform, url: impl Into<String>) -> Self {
        let mut block = Self::new(BlockType::Social);
        block.url = Some(url.into());
        block.payload = Some(json!({ "platform": platform.as_str() }));
        block
    }

    /// Creates a `contact` block input with a contact JSON object.
    #[must_use]
    pub fn contact(payload: Value) -> Self {
        let mut block = Self::new(BlockType::Contact);
        block.payload = Some(payload);
        block
    }

    /// Creates a `heading` block input with `label`.
    #[must_use]
    pub fn heading(label: impl Into<String>) -> Self {
        let mut block = Self::new(BlockType::Heading);
        block.label = Some(label.into());
        block
    }

    /// Creates a `text` block input with `body`.
    #[must_use]
    pub fn text(body: impl Into<String>) -> Self {
        let mut block = Self::new(BlockType::Text);
        block.payload = Some(json!({ "body": body.into() }));
        block
    }

    /// Creates a `divider` block input.
    #[must_use]
    pub const fn divider() -> Self {
        Self::new(BlockType::Divider)
    }

    /// Creates a `qr_card` block input.
    #[must_use]
    pub const fn qr_card() -> Self {
        Self::new(BlockType::QrCard)
    }
}

/// Partial update payload for an existing [`BioBlock`].
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BioBlockUpdate {
    /// Optional updated block type.
    pub block_type: Option<BlockType>,
    /// Optional updated linked short link ID (`Some(None)` clears it).
    pub link_id: Option<Option<i64>>,
    /// Optional updated label (`Some(None)` clears it).
    pub label: Option<Option<String>>,
    /// Optional updated URL (`Some(None)` clears it).
    pub url: Option<Option<String>>,
    /// Optional updated JSON payload (`Some(None)` clears it).
    pub payload: Option<Option<Value>>,
    /// Optional updated sort order.
    pub sort_order: Option<u32>,
    /// Optional updated active flag.
    pub is_active: Option<bool>,
    /// Optional updated schedule start (`Some(None)` clears it).
    pub starts_at: Option<Option<DateTime<Utc>>>,
    /// Optional updated schedule end (`Some(None)` clears it).
    pub ends_at: Option<Option<DateTime<Utc>>>,
}
