//! High-level [`BioPageManager`] facade coordinating CRUD, short-link sync, QR, rendering & analytics.

use std::sync::Arc;

use chrono::Utc;

use linkxtr_links::config::GeoDriver;
use linkxtr_links::detectors::{
    CloudflareGeoDetector, DeviceDetector, GeoDetector, LightweightAgentDetector,
    MaxMindGeoDetector, NullGeoDetector,
};
use linkxtr_links::manager::LinkManager;
use linkxtr_links::pixel::PixelScriptRenderer;

use crate::analytics::BioPageAnalytics;
use crate::cache::{BioPageCache, InMemoryBioPageCache, NullBioPageCache};
use crate::config::BiopageConfig;
use crate::engine::{BioPageOutcome, BioPageResolutionEngine, PendingView, ViewContext};
use crate::enums::BioPageStatus;
use crate::error::BioPageError;
use crate::models::{BioBlock, BioBlockUpdate, BioPage, BioPageUpdate, NewBioBlock, NewBioPage};
use crate::render::BioPageQrGenerator;
use crate::store::BioPageStore;
use crate::synchronizer::BioBlockLinkSynchronizer;
use crate::url_builder::BioPageUrlBuilder;
use crate::validators::{BlockValidator, HandleValidator, SafeUrlValidator, ThemeValidator};

/// Headless entrypoint for managing bio pages, blocks, pixels, QR codes, rendering, and analytics.
#[derive(Clone)]
pub struct BioPageManager {
    config: BiopageConfig,
    store: Arc<dyn BioPageStore>,
    link_manager: Arc<LinkManager>,
    engine: Arc<BioPageResolutionEngine>,
    analytics: BioPageAnalytics,
    url_builder: BioPageUrlBuilder,
    qr_generator: BioPageQrGenerator,
    pixel_renderer: PixelScriptRenderer,
}

impl std::fmt::Debug for BioPageManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BioPageManager")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl BioPageManager {
    /// Builds a [`BioPageManager`] using default cache and detector drivers from `config`.
    #[must_use]
    pub fn from_config(
        config: BiopageConfig,
        store: Arc<dyn BioPageStore>,
        link_manager: Arc<LinkManager>,
    ) -> Self {
        let cache: Arc<dyn BioPageCache> = if config.cache.enabled {
            Arc::new(InMemoryBioPageCache::new())
        } else {
            Arc::new(NullBioPageCache)
        };
        let geo: Arc<dyn GeoDetector> = match config.geo.driver {
            GeoDriver::Cloudflare => Arc::new(CloudflareGeoDetector),
            GeoDriver::MaxMind => Arc::new(MaxMindGeoDetector::new(
                config.geo.maxmind_database_path.clone(),
                None,
            )),
            GeoDriver::Null => Arc::new(NullGeoDetector),
        };
        let device: Arc<dyn DeviceDetector> = Arc::new(LightweightAgentDetector);

        Self::with_drivers(config, store, link_manager, cache, geo, device)
    }

    /// Builds a [`BioPageManager`] with custom cache, GeoIP, and device detector implementations.
    #[must_use]
    pub fn with_drivers(
        config: BiopageConfig,
        store: Arc<dyn BioPageStore>,
        link_manager: Arc<LinkManager>,
        cache: Arc<dyn BioPageCache>,
        geo: Arc<dyn GeoDetector>,
        device: Arc<dyn DeviceDetector>,
    ) -> Self {
        let engine = Arc::new(BioPageResolutionEngine::new(
            config.clone(),
            Arc::clone(&store),
            cache,
            geo,
            device,
        ));
        let analytics = BioPageAnalytics::new(Arc::clone(&store));
        let url_builder = BioPageUrlBuilder::from_config(&config);
        let qr_generator = BioPageQrGenerator::new(config.qr.clone());

        Self {
            config,
            store,
            link_manager,
            engine,
            analytics,
            url_builder,
            qr_generator,
            pixel_renderer: PixelScriptRenderer,
        }
    }

    /// Validates handle/theme/avatar, creates a [`BioPage`], and attaches `pixel_ids`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError`] on invalid handle, theme, avatar URL, duplicate handle, or storage failure.
    pub fn create(
        &self,
        mut input: NewBioPage,
        pixel_ids: &[i64],
    ) -> Result<BioPage, BioPageError> {
        input.handle = HandleValidator::validate(&input.handle, &self.config.reserved_handles)?;
        if input.display_name.trim().is_empty() {
            return Err(BioPageError::InvalidBioPage(
                "Display name cannot be empty.".to_owned(),
            ));
        }
        input.display_name = input.display_name.trim().to_owned();

        if let Some(ref theme) = input.theme {
            input.theme = Some(ThemeValidator::validate_settings(theme)?);
        }
        validate_avatar_url(input.avatar_url.as_deref())?;

        self.store.create_page(input, pixel_ids)
    }

    /// Updates a [`BioPage`], syncs short-link pixels/campaign metadata, and invalidates cache.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError`] if not found, validation fails, or storage/cache fails.
    pub fn update(
        &self,
        id: i64,
        mut update: BioPageUpdate,
        pixel_ids: Option<&[i64]>,
    ) -> Result<BioPage, BioPageError> {
        let existing = self
            .store
            .find_page_by_id(id)?
            .ok_or_else(|| BioPageError::NotFound(format!("id:{id}")))?;

        if let Some(ref handle) = update.handle {
            update.handle = Some(HandleValidator::validate(
                handle,
                &self.config.reserved_handles,
            )?);
        }
        if let Some(ref display_name) = update.display_name {
            let trimmed = display_name.trim();
            if trimmed.is_empty() {
                return Err(BioPageError::InvalidBioPage(
                    "Display name cannot be empty.".to_owned(),
                ));
            }
            update.display_name = Some(trimmed.to_owned());
        }
        if let Some(Some(ref theme)) = update.theme {
            update.theme = Some(Some(ThemeValidator::validate_settings(theme)?));
        }
        if let Some(Some(ref avatar)) = update.avatar_url {
            validate_avatar_url(Some(avatar.as_str()))?;
        }

        let campaign_changed = update.campaign_id.is_some();
        let updated = self.store.update_page(id, update, pixel_ids)?;
        let blocks = self.store.list_blocks_for_page(id)?;

        if let Some(ids) = pixel_ids {
            BioBlockLinkSynchronizer::sync_page_pixels(&self.link_manager, &blocks, ids)?;
        }
        if campaign_changed {
            BioBlockLinkSynchronizer::sync_page_metadata(&self.link_manager, &updated, &blocks)?;
        }

        self.engine
            .forget_cached_handle(&existing.handle, existing.tenant_id.as_deref())?;
        if updated.handle != existing.handle || updated.tenant_id != existing.tenant_id {
            self.engine
                .forget_cached_handle(&updated.handle, updated.tenant_id.as_deref())?;
        }

        Ok(updated)
    }

    /// Transitions a bio page to [`BioPageStatus::Published`].
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError`] if the page does not exist or persistence fails.
    pub fn publish(&self, id: i64) -> Result<BioPage, BioPageError> {
        self.update(
            id,
            BioPageUpdate {
                status: Some(BioPageStatus::Published),
                ..Default::default()
            },
            None,
        )
    }

    /// Transitions a bio page to [`BioPageStatus::Draft`].
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError`] if the page does not exist or persistence fails.
    pub fn draft(&self, id: i64) -> Result<BioPage, BioPageError> {
        self.update(
            id,
            BioPageUpdate {
                status: Some(BioPageStatus::Draft),
                ..Default::default()
            },
            None,
        )
    }

    /// Transitions a bio page to [`BioPageStatus::Archived`].
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError`] if the page does not exist or persistence fails.
    pub fn archive(&self, id: i64) -> Result<BioPage, BioPageError> {
        self.update(
            id,
            BioPageUpdate {
                status: Some(BioPageStatus::Archived),
                ..Default::default()
            },
            None,
        )
    }

    /// Soft-deletes a bio page and flushes its cached handle entries.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError`] on storage or cache failure.
    pub fn delete(&self, id: i64) -> Result<bool, BioPageError> {
        let existing = self.store.find_page_by_id(id)?;
        let deleted = self.store.soft_delete_page(id)?;
        if deleted && let Some(page) = existing {
            self.engine
                .forget_cached_handle(&page.handle, page.tenant_id.as_deref())?;
        }
        Ok(deleted)
    }

    /// Finds an active bio page by handle (normalized) and optional `tenant_id`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    pub fn find_by_handle(
        &self,
        handle: &str,
        tenant_id: Option<&str>,
    ) -> Result<Option<BioPage>, BioPageError> {
        let normalized = HandleValidator::normalize(handle);
        self.store.find_page_by_handle(&normalized, tenant_id)
    }

    /// Replaces attached retargeting pixels, propagates to block short links, and flushes cache.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError`] if the page is missing or persistence/sync fails.
    pub fn sync_pixels(&self, page_id: i64, pixel_ids: &[i64]) -> Result<BioPage, BioPageError> {
        let page = self
            .store
            .find_page_by_id(page_id)?
            .ok_or_else(|| BioPageError::NotFound(format!("id:{page_id}")))?;
        self.store.sync_pixels(page_id, pixel_ids)?;
        let blocks = self.store.list_blocks_for_page(page_id)?;
        BioBlockLinkSynchronizer::sync_page_pixels(&self.link_manager, &blocks, pixel_ids)?;
        self.engine
            .forget_cached_handle(&page.handle, page.tenant_id.as_deref())?;
        self.store
            .find_page_by_id(page_id)?
            .ok_or_else(|| BioPageError::NotFound(format!("id:{page_id}")))
    }

    /// Validates and appends a [`BioBlock`], auto-creating a tracked short link when configured.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError`] on invalid block attributes, missing page, or storage failure.
    pub fn add_block(
        &self,
        page_id: i64,
        mut input: NewBioBlock,
    ) -> Result<BioBlock, BioPageError> {
        let page = self
            .store
            .find_page_by_id(page_id)?
            .ok_or_else(|| BioPageError::NotFound(format!("id:{page_id}")))?;

        let validated = BlockValidator::validate(
            input.block_type,
            input.label.as_deref(),
            input.url.as_deref(),
            input.payload.as_ref(),
            input.starts_at,
            input.ends_at,
        )?;

        input.label = validated.label;
        input.url = validated.url;
        input.payload = validated.payload;

        if BioBlockLinkSynchronizer::should_auto_create(
            &self.config,
            input.block_type,
            input.link_id,
            input.url.as_deref(),
        ) && let Some(ref url) = input.url
        {
            let pixel_ids = self.store.list_pixel_ids_for_page(page_id)?;
            let link = BioBlockLinkSynchronizer::create_for_page(
                &self.link_manager,
                &page,
                input.label.as_deref(),
                url,
                &pixel_ids,
            )?;
            input.link_id = Some(link.id);
        }

        let created = self.store.add_block(page_id, input)?;
        self.engine
            .forget_cached_handle(&page.handle, page.tenant_id.as_deref())?;
        Ok(created)
    }

    /// Validates and updates an existing [`BioBlock`], syncing its linked short link & cache.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError`] on validation failure, missing block/page, or storage failure.
    pub fn update_block(
        &self,
        block_id: i64,
        mut update: BioBlockUpdate,
    ) -> Result<BioBlock, BioPageError> {
        let existing = self
            .store
            .find_block_by_id(block_id)?
            .ok_or_else(|| BioPageError::NotFound(format!("block:{block_id}")))?;
        let page = self
            .store
            .find_page_by_id(existing.bio_page_id)?
            .ok_or_else(|| BioPageError::NotFound(format!("id:{}", existing.bio_page_id)))?;

        let block_type = update.block_type.unwrap_or(existing.block_type);
        let merged_label = update
            .label
            .clone()
            .unwrap_or_else(|| existing.label.clone());
        let merged_url = update.url.clone().unwrap_or_else(|| existing.url.clone());
        let merged_payload = update
            .payload
            .clone()
            .unwrap_or_else(|| existing.payload.clone());
        let merged_starts = update.starts_at.unwrap_or(existing.starts_at);
        let merged_ends = update.ends_at.unwrap_or(existing.ends_at);

        let validated = BlockValidator::validate(
            block_type,
            merged_label.as_deref(),
            merged_url.as_deref(),
            merged_payload.as_ref(),
            merged_starts,
            merged_ends,
        )?;

        update.block_type = Some(validated.block_type);
        update.label = Some(validated.label.clone());
        update.url = Some(validated.url.clone());
        update.payload = Some(validated.payload.clone());

        let pixel_ids = self.store.list_pixel_ids_for_page(page.id)?;
        if let Some(new_link_id) = BioBlockLinkSynchronizer::sync_on_block_update(
            &self.config,
            &self.link_manager,
            &page,
            &existing,
            &validated,
            &pixel_ids,
        )? {
            update.link_id = Some(Some(new_link_id));
        }

        let updated = self.store.update_block(block_id, update)?;
        self.engine
            .forget_cached_handle(&page.handle, page.tenant_id.as_deref())?;
        Ok(updated)
    }

    /// Deletes a [`BioBlock`] and invalidates its parent page cache.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError`] on storage or cache failure.
    pub fn delete_block(&self, block_id: i64) -> Result<bool, BioPageError> {
        let existing = self.store.find_block_by_id(block_id)?;
        let deleted = self.store.delete_block(block_id)?;
        if deleted
            && let Some(block) = existing
            && let Some(page) = self.store.find_page_by_id(block.bio_page_id)?
        {
            self.engine
                .forget_cached_handle(&page.handle, page.tenant_id.as_deref())?;
        }
        Ok(deleted)
    }

    /// Reorders blocks on `page_id` and invalidates the parent page cache.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError`] on storage or cache failure.
    pub fn reorder_blocks(
        &self,
        page_id: i64,
        ordered_block_ids: &[i64],
    ) -> Result<Vec<BioBlock>, BioPageError> {
        let blocks = self.store.reorder_blocks(page_id, ordered_block_ids)?;
        if let Some(page) = self.store.find_page_by_id(page_id)? {
            self.engine
                .forget_cached_handle(&page.handle, page.tenant_id.as_deref())?;
        }
        Ok(blocks)
    }

    /// Returns currently active and scheduled blocks for `page_id` in display order.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    pub fn active_blocks(
        &self,
        page_id: i64,
        now_unix: Option<i64>,
    ) -> Result<Vec<BioBlock>, BioPageError> {
        let now = now_unix.unwrap_or_else(|| Utc::now().timestamp());
        let blocks = self.store.list_blocks_for_page(page_id)?;
        Ok(blocks
            .into_iter()
            .filter(|b| {
                b.is_active
                    && b.starts_at.is_none_or(|s| s.timestamp() <= now)
                    && b.ends_at.is_none_or(|e| e.timestamp() >= now)
            })
            .collect())
    }

    /// Builds the canonical public URL for `page` (appending `?src=qr` when `qr = true`).
    #[must_use]
    pub fn public_url(&self, page: &BioPage, qr: bool) -> String {
        self.url_builder.public_url(&page.handle, qr, None)
    }

    /// Generates an inline-ready SVG QR code targeting `public_url(page, true)`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::QrGeneration`] if QR generation fails.
    pub fn qr_code_svg(&self, page: &BioPage) -> Result<String, BioPageError> {
        let url = self.public_url(page, true);
        self.qr_generator.svg(&url, page.qr_options.as_ref(), None)
    }

    /// Generates a Base64 SVG Data URI QR code targeting `public_url(page, true)`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::QrGeneration`] if QR generation fails.
    pub fn qr_code_data_uri(&self, page: &BioPage) -> Result<String, BioPageError> {
        let url = self.public_url(page, true);
        self.qr_generator
            .data_uri(&url, page.qr_options.as_ref(), None)
    }

    /// Renders active retargeting pixel snippets attached to `page_id`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] if fetching attached pixels fails.
    pub fn render_pixels(
        &self,
        page_id: i64,
        allow_custom_scripts: Option<bool>,
    ) -> Result<String, BioPageError> {
        let pixels = self.store.find_active_pixels_for_page(page_id)?;
        let allow = allow_custom_scripts.unwrap_or(self.config.pixels.allow_custom_scripts);
        Ok(self.pixel_renderer.render_all(&pixels, allow))
    }

    /// Resolves a published bio page by handle, renders HTML, and produces a [`PendingView`].
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError`] on missing (`404`), draft (`404`), archived (`410`), or render errors.
    pub fn resolve_and_render(
        &self,
        handle: &str,
        tenant_id: Option<&str>,
        ctx: &ViewContext,
    ) -> Result<(BioPageOutcome, PendingView), BioPageError> {
        self.engine
            .render_public_page(handle, tenant_id, Some(&self.link_manager), ctx)
    }

    /// Returns the analytics facade.
    #[must_use]
    pub const fn analytics(&self) -> &BioPageAnalytics {
        &self.analytics
    }

    /// Returns the shared resolution engine.
    #[must_use]
    pub fn resolution(&self) -> &Arc<BioPageResolutionEngine> {
        &self.engine
    }

    /// Returns the composed [`LinkManager`].
    #[must_use]
    pub fn link_manager(&self) -> &Arc<LinkManager> {
        &self.link_manager
    }

    /// Returns the active [`BiopageConfig`].
    #[must_use]
    pub const fn config(&self) -> &BiopageConfig {
        &self.config
    }
}

fn validate_avatar_url(avatar_url: Option<&str>) -> Result<(), BioPageError> {
    if let Some(url) = avatar_url.map(str::trim).filter(|s| !s.is_empty())
        && !SafeUrlValidator::is_safe_url(url, &["http", "https"])
    {
        return Err(BioPageError::InvalidBioPage(
            "Avatar URL must be a valid http or https URL.".to_owned(),
        ));
    }
    Ok(())
}
