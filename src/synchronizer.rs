//! Synchronizes tracked short links in `linkxtr-links` with `link`-type bio blocks (`SPEC.md` §5.3).

use chrono::Utc;
use uuid::Uuid;

use linkxtr_links::manager::LinkManager;
use linkxtr_links::models::{Link, LinkUpdate, NewLink};

use crate::config::BiopageConfig;
use crate::enums::BlockType;
use crate::error::BioPageError;
use crate::models::{BioBlock, BioPage};
use crate::validators::{SafeUrlValidator, ValidatedBlock};

/// Synchronizes `link`-type bio blocks with tracked short links in `linkxtr-links`.
#[derive(Debug, Default, Clone, Copy)]
pub struct BioBlockLinkSynchronizer;

impl BioBlockLinkSynchronizer {
    /// Returns `true` when adding a block should auto-create a tracked short link.
    #[must_use]
    pub fn should_auto_create(
        config: &BiopageConfig,
        block_type: BlockType,
        link_id: Option<i64>,
        url: Option<&str>,
    ) -> bool {
        if !config.auto_create_short_links || block_type != BlockType::Link || link_id.is_some() {
            return false;
        }
        url.is_some_and(is_trackable_web_url)
    }

    /// Creates a tracked short link inheriting `page` campaign, tenant, owner, and pixels.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::LinkIntegration`] if short-link creation fails.
    pub fn create_for_page(
        link_manager: &LinkManager,
        page: &BioPage,
        label: Option<&str>,
        url: &str,
        pixel_ids: &[i64],
    ) -> Result<Link, BioPageError> {
        let slug = format!("bp-{}", generate_ulid_lowercase());
        let mut input = NewLink::new(slug, url);
        input.tenant_id = page.tenant_id.clone();
        input.owner_type = page.owner_type.clone();
        input.owner_id = page.owner_id.clone();
        input.campaign_id = page.campaign_id;
        input.title = label.map(str::to_owned);
        input.created_by = page.created_by;

        Ok(link_manager.create_link(input, pixel_ids)?)
    }

    /// Updates an existing linked short link or lazily creates one when missing.
    ///
    /// Returns `Some(new_link_id)` when a new short link was created and should be stored on `block`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::LinkIntegration`] if short-link creation/update fails.
    pub fn sync_on_block_update(
        config: &BiopageConfig,
        link_manager: &LinkManager,
        page: &BioPage,
        block: &BioBlock,
        validated: &ValidatedBlock,
        pixel_ids: &[i64],
    ) -> Result<Option<i64>, BioPageError> {
        if validated.block_type != BlockType::Link {
            return Ok(None);
        }
        let Some(url) = validated.url.as_deref().filter(|u| is_trackable_web_url(u)) else {
            return Ok(None);
        };

        if let Some(link_id) = block.link_id {
            let update = LinkUpdate {
                destination_url: Some(url.to_owned()),
                title: Some(validated.label.clone()),
                ..Default::default()
            };
            let _ = link_manager.update_link(link_id, update, None)?;
            return Ok(None);
        }

        if config.auto_create_short_links {
            let created = Self::create_for_page(
                link_manager,
                page,
                validated.label.as_deref(),
                url,
                pixel_ids,
            )?;
            return Ok(Some(created.id));
        }

        Ok(None)
    }

    /// Propagates attached `pixel_ids` onto all short links owned by blocks of `page`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::LinkIntegration`] if updating any linked short link fails.
    pub fn sync_page_pixels(
        link_manager: &LinkManager,
        blocks: &[BioBlock],
        pixel_ids: &[i64],
    ) -> Result<(), BioPageError> {
        for block in blocks {
            if let Some(link_id) = block.link_id {
                let _ =
                    link_manager.update_link(link_id, LinkUpdate::default(), Some(pixel_ids))?;
            }
        }
        Ok(())
    }

    /// Keeps `campaign_id` aligned on all short links owned by blocks of `page`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::LinkIntegration`] if updating any linked short link fails.
    pub fn sync_page_metadata(
        link_manager: &LinkManager,
        page: &BioPage,
        blocks: &[BioBlock],
    ) -> Result<(), BioPageError> {
        for block in blocks {
            if let Some(link_id) = block.link_id {
                let update = LinkUpdate {
                    campaign_id: Some(page.campaign_id),
                    ..Default::default()
                };
                let _ = link_manager.update_link(link_id, update, None)?;
            }
        }
        Ok(())
    }
}

fn is_trackable_web_url(url: &str) -> bool {
    SafeUrlValidator::extract_scheme(url).is_some_and(|s| s == "http" || s == "https")
}

fn generate_ulid_lowercase() -> String {
    const CROCKFORD: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
    let millis = u64::try_from(Utc::now().timestamp_millis()).unwrap_or(0);
    let rand_bytes = *Uuid::new_v4().as_bytes();
    let mut random_u128 = u128::from_be_bytes(rand_bytes);
    let mut out = [b'0'; 26];

    let mut ts = millis;
    for i in (0..10).rev() {
        out[i] = CROCKFORD[(ts & 0x1F) as usize];
        ts >>= 5;
    }
    for i in (10..26).rev() {
        out[i] = CROCKFORD[(random_u128 & 0x1F) as usize];
        random_u128 >>= 5;
    }

    std::str::from_utf8(&out)
        .unwrap_or("00000000000000000000000000")
        .to_owned()
}
