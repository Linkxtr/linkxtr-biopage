//! Thread-safe in-memory [`BioPageStore`] + [`LinkStore`] bridge for tests and ephemeral usage.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, RwLock};

use chrono::Utc;
use uuid::Uuid;

use linkxtr_links::error::LinkError;
use linkxtr_links::models::{
    CampaignFunnelSummary, CountryLinkMatrixRow, DailyClicksPoint, Link, LinkCampaign, LinkClick,
    LinkPixel, LinkUpdate, NewLink, NewLinkCampaign, NewLinkClick, NewLinkPixel, PixelPayload,
};
use linkxtr_links::store::{AnalyticsFilter, InMemoryStore, LinkStore};

use crate::config::ThemeDefaults;
use crate::error::BioPageError;
use crate::models::{
    BioBlock, BioBlockUpdate, BioPage, BioPageUpdate, BioPageView, CachedBioBlock, CachedBioPage,
    NewBioBlock, NewBioPage, NewBioPageView,
};
use crate::store::BioPageStore;

#[derive(Debug, Default)]
pub(crate) struct MemoryBiopageState {
    pub(crate) next_page_id: i64,
    pub(crate) next_block_id: i64,
    pub(crate) next_view_id: i64,
    pub(crate) pages: BTreeMap<i64, BioPage>,
    pub(crate) blocks: BTreeMap<i64, BioBlock>,
    pub(crate) page_pixels: HashMap<i64, Vec<i64>>,
    pub(crate) views: Vec<BioPageView>,
    pub(crate) pixels: BTreeMap<i64, LinkPixel>,
    pub(crate) clicks: Vec<LinkClick>,
}

/// Thread-safe in-memory store implementing both [`BioPageStore`] and [`LinkStore`].
#[derive(Debug, Default)]
pub struct InMemoryBioPageStore {
    pub(crate) links: Arc<InMemoryStore>,
    pub(crate) state: RwLock<MemoryBiopageState>,
}

impl InMemoryBioPageStore {
    /// Creates a new [`InMemoryBioPageStore`] backed by a fresh [`InMemoryStore`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            links: Arc::new(InMemoryStore::new()),
            state: RwLock::new(MemoryBiopageState::default()),
        }
    }

    /// Returns a reference to the underlying [`InMemoryStore`].
    #[must_use]
    pub const fn link_store(&self) -> &Arc<InMemoryStore> {
        &self.links
    }
}

impl BioPageStore for InMemoryBioPageStore {
    fn create_page(&self, input: NewBioPage, pixel_ids: &[i64]) -> Result<BioPage, BioPageError> {
        let mut state = self
            .state
            .write()
            .map_err(|e| BioPageError::Storage(format!("write lock poisoned: {e}")))?;

        if state.pages.values().any(|p| p.handle == input.handle) {
            return Err(BioPageError::DuplicateHandle(input.handle));
        }

        state.next_page_id += 1;
        let id = state.next_page_id;
        let now = Utc::now();
        let page = BioPage {
            id,
            uuid: Uuid::new_v4().to_string(),
            tenant_id: input.tenant_id,
            owner_type: input.owner_type,
            owner_id: input.owner_id,
            campaign_id: input.campaign_id,
            handle: input.handle,
            display_name: input.display_name,
            bio: input.bio,
            avatar_url: input.avatar_url,
            seo_title: input.seo_title,
            seo_description: input.seo_description,
            theme: input.theme,
            qr_options: input.qr_options,
            status: input.status,
            views_count: 0,
            created_by: input.created_by,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        state.pages.insert(id, page.clone());
        if !pixel_ids.is_empty() {
            state.page_pixels.insert(id, dedup_ids(pixel_ids));
        }
        Ok(page)
    }

    fn update_page(
        &self,
        id: i64,
        update: BioPageUpdate,
        pixel_ids: Option<&[i64]>,
    ) -> Result<BioPage, BioPageError> {
        let mut state = self
            .state
            .write()
            .map_err(|e| BioPageError::Storage(format!("write lock poisoned: {e}")))?;

        if let Some(ref handle) = update.handle
            && state
                .pages
                .values()
                .any(|p| p.id != id && p.handle == *handle)
        {
            return Err(BioPageError::DuplicateHandle(handle.clone()));
        }

        let page = state
            .pages
            .get_mut(&id)
            .filter(|p| p.deleted_at.is_none())
            .ok_or_else(|| BioPageError::NotFound(format!("id:{id}")))?;

        apply_page_update(page, update);
        let updated = page.clone();

        if let Some(ids) = pixel_ids {
            state.page_pixels.insert(id, dedup_ids(ids));
        }
        Ok(updated)
    }

    fn soft_delete_page(&self, id: i64) -> Result<bool, BioPageError> {
        let mut state = self
            .state
            .write()
            .map_err(|e| BioPageError::Storage(format!("write lock poisoned: {e}")))?;
        let Some(page) = state.pages.get_mut(&id) else {
            return Ok(false);
        };
        if page.deleted_at.is_some() {
            return Ok(false);
        }
        let now = Utc::now();
        page.deleted_at = Some(now);
        page.updated_at = now;
        Ok(true)
    }

    fn find_page_by_id(&self, id: i64) -> Result<Option<BioPage>, BioPageError> {
        let state = self
            .state
            .read()
            .map_err(|e| BioPageError::Storage(format!("read lock poisoned: {e}")))?;
        Ok(state
            .pages
            .get(&id)
            .filter(|p| p.deleted_at.is_none())
            .cloned())
    }

    fn find_page_by_handle(
        &self,
        handle: &str,
        tenant_id: Option<&str>,
    ) -> Result<Option<BioPage>, BioPageError> {
        let state = self
            .state
            .read()
            .map_err(|e| BioPageError::Storage(format!("read lock poisoned: {e}")))?;
        let scoped = tenant_id.filter(|t| !t.is_empty());
        Ok(state
            .pages
            .values()
            .find(|p| {
                p.deleted_at.is_none()
                    && p.handle == handle
                    && scoped.is_none_or(|t| p.tenant_id.as_deref() == Some(t))
            })
            .cloned())
    }

    fn sync_pixels(&self, page_id: i64, pixel_ids: &[i64]) -> Result<(), BioPageError> {
        let mut state = self
            .state
            .write()
            .map_err(|e| BioPageError::Storage(format!("write lock poisoned: {e}")))?;
        if !state
            .pages
            .get(&page_id)
            .is_some_and(|p| p.deleted_at.is_none())
        {
            return Err(BioPageError::NotFound(format!("id:{page_id}")));
        }
        state.page_pixels.insert(page_id, dedup_ids(pixel_ids));
        Ok(())
    }

    fn list_pixel_ids_for_page(&self, page_id: i64) -> Result<Vec<i64>, BioPageError> {
        let state = self
            .state
            .read()
            .map_err(|e| BioPageError::Storage(format!("read lock poisoned: {e}")))?;
        Ok(state.page_pixels.get(&page_id).cloned().unwrap_or_default())
    }

    fn find_active_pixels_for_page(&self, page_id: i64) -> Result<Vec<PixelPayload>, BioPageError> {
        let state = self
            .state
            .read()
            .map_err(|e| BioPageError::Storage(format!("read lock poisoned: {e}")))?;
        let ids = state.page_pixels.get(&page_id).cloned().unwrap_or_default();
        let mut result = Vec::new();
        for pid in ids {
            if let Some(pixel) = state.pixels.get(&pid)
                && pixel.is_active
                && pixel.deleted_at.is_none()
            {
                result.push(pixel.to_payload());
            }
        }
        Ok(result)
    }

    fn add_block(&self, page_id: i64, input: NewBioBlock) -> Result<BioBlock, BioPageError> {
        let mut state = self
            .state
            .write()
            .map_err(|e| BioPageError::Storage(format!("write lock poisoned: {e}")))?;
        if !state
            .pages
            .get(&page_id)
            .is_some_and(|p| p.deleted_at.is_none())
        {
            return Err(BioPageError::NotFound(format!("id:{page_id}")));
        }

        let sort_order = input.sort_order.unwrap_or_else(|| {
            state
                .blocks
                .values()
                .filter(|b| b.bio_page_id == page_id)
                .map(|b| b.sort_order + 1)
                .max()
                .unwrap_or(0)
        });

        state.next_block_id += 1;
        let id = state.next_block_id;
        let now = Utc::now();
        let block = BioBlock {
            id,
            uuid: Uuid::new_v4().to_string(),
            bio_page_id: page_id,
            link_id: input.link_id,
            block_type: input.block_type,
            label: input.label,
            url: input.url,
            payload: input.payload,
            sort_order,
            is_active: input.is_active,
            starts_at: input.starts_at,
            ends_at: input.ends_at,
            created_at: now,
            updated_at: now,
        };
        state.blocks.insert(id, block.clone());
        Ok(block)
    }

    fn update_block(
        &self,
        block_id: i64,
        update: BioBlockUpdate,
    ) -> Result<BioBlock, BioPageError> {
        let mut state = self
            .state
            .write()
            .map_err(|e| BioPageError::Storage(format!("write lock poisoned: {e}")))?;
        let block = state
            .blocks
            .get_mut(&block_id)
            .ok_or_else(|| BioPageError::NotFound(format!("block:{block_id}")))?;
        apply_block_update(block, update);
        Ok(block.clone())
    }

    fn delete_block(&self, block_id: i64) -> Result<bool, BioPageError> {
        let mut state = self
            .state
            .write()
            .map_err(|e| BioPageError::Storage(format!("write lock poisoned: {e}")))?;
        Ok(state.blocks.remove(&block_id).is_some())
    }

    fn find_block_by_id(&self, block_id: i64) -> Result<Option<BioBlock>, BioPageError> {
        let state = self
            .state
            .read()
            .map_err(|e| BioPageError::Storage(format!("read lock poisoned: {e}")))?;
        Ok(state.blocks.get(&block_id).cloned())
    }

    fn list_blocks_for_page(&self, page_id: i64) -> Result<Vec<BioBlock>, BioPageError> {
        let state = self
            .state
            .read()
            .map_err(|e| BioPageError::Storage(format!("read lock poisoned: {e}")))?;
        let mut blocks: Vec<BioBlock> = state
            .blocks
            .values()
            .filter(|b| b.bio_page_id == page_id)
            .cloned()
            .collect();
        blocks.sort_by_key(|b| (b.sort_order, b.id));
        Ok(blocks)
    }

    fn reorder_blocks(
        &self,
        page_id: i64,
        ordered_block_ids: &[i64],
    ) -> Result<Vec<BioBlock>, BioPageError> {
        let mut state = self
            .state
            .write()
            .map_err(|e| BioPageError::Storage(format!("write lock poisoned: {e}")))?;
        let mut pos = 0_u32;
        let mut seen = HashSet::new();
        let now = Utc::now();

        for &bid in ordered_block_ids {
            if let Some(block) = state.blocks.get_mut(&bid)
                && block.bio_page_id == page_id
                && seen.insert(bid)
            {
                block.sort_order = pos;
                block.updated_at = now;
                pos += 1;
            }
        }

        let mut remaining: Vec<i64> = state
            .blocks
            .values()
            .filter(|b| b.bio_page_id == page_id && !seen.contains(&b.id))
            .map(|b| (b.sort_order, b.id))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|(_, id)| id)
            .collect();
        remaining.sort_unstable();
        for bid in remaining {
            if let Some(block) = state.blocks.get_mut(&bid) {
                block.sort_order = pos;
                block.updated_at = now;
                pos += 1;
            }
        }
        drop(state);
        self.list_blocks_for_page(page_id)
    }

    fn load_cached_page(
        &self,
        handle: &str,
        tenant_id: Option<&str>,
        theme_defaults: &ThemeDefaults,
    ) -> Result<Option<CachedBioPage>, BioPageError> {
        let Some(page) = self.find_page_by_handle(handle, tenant_id)? else {
            return Ok(None);
        };
        let blocks = self.list_blocks_for_page(page.id)?;
        let mut cached_blocks = Vec::with_capacity(blocks.len());
        for block in blocks {
            let link_slug = match block.link_id {
                Some(lid) => self.links.find_link_by_id(lid)?.map(|l| l.slug),
                None => None,
            };
            cached_blocks.push(CachedBioBlock {
                id: block.id,
                uuid: block.uuid,
                block_type: block.block_type,
                label: block.label,
                url: block.url,
                link_slug,
                payload: block.payload,
                sort_order: block.sort_order,
                is_active: block.is_active,
                starts_at_timestamp: block.starts_at.map(|d| d.timestamp()),
                ends_at_timestamp: block.ends_at.map(|d| d.timestamp()),
            });
        }
        let pixels = self.find_active_pixels_for_page(page.id)?;
        Ok(Some(page.to_cached_page(
            cached_blocks,
            pixels,
            theme_defaults,
        )))
    }

    fn record_view(&self, view: NewBioPageView) -> Result<BioPageView, BioPageError> {
        let mut state = self
            .state
            .write()
            .map_err(|e| BioPageError::Storage(format!("write lock poisoned: {e}")))?;
        state.next_view_id += 1;
        let id = state.next_view_id;
        let persisted = BioPageView {
            id,
            bio_page_id: view.bio_page_id,
            campaign_id: view.campaign_id,
            tenant_id: view.tenant_id,
            ip_hash: view.ip_hash,
            country_code: view.country_code,
            city: view.city,
            device_type: view.device_type,
            os: view.os,
            browser: view.browser,
            referrer_domain: view.referrer_domain,
            referrer_url: view.referrer_url,
            is_robot: view.is_robot,
            is_qr_scan: view.is_qr_scan,
            created_at: view.created_at,
        };
        state.views.push(persisted.clone());
        if let Some(page) = state.pages.get_mut(&view.bio_page_id) {
            page.views_count += 1;
        }
        Ok(persisted)
    }

    fn analytics_summary(
        &self,
        page: &BioPage,
        filter: &crate::store::ViewAnalyticsFilter,
    ) -> Result<crate::models::BioPageAnalyticsSummary, BioPageError> {
        self.compute_summary(page, filter)
    }

    fn views_per_day(
        &self,
        filter: &crate::store::ViewAnalyticsFilter,
    ) -> Result<Vec<crate::models::DailyBioViewsPoint>, BioPageError> {
        self.compute_views_per_day(filter)
    }

    fn views_by_country(
        &self,
        filter: &crate::store::ViewAnalyticsFilter,
    ) -> Result<Vec<crate::models::CountryViewsBreakdownRow>, BioPageError> {
        self.compute_views_by_country(filter)
    }

    fn views_by_device(
        &self,
        filter: &crate::store::ViewAnalyticsFilter,
    ) -> Result<Vec<crate::models::DeviceViewsBreakdownRow>, BioPageError> {
        self.compute_views_by_device(filter)
    }

    fn top_referrers(
        &self,
        filter: &crate::store::ViewAnalyticsFilter,
        limit: usize,
    ) -> Result<Vec<crate::models::ReferrerBreakdownRow>, BioPageError> {
        self.compute_top_referrers(filter, limit)
    }

    fn block_click_breakdown(
        &self,
        filter: &crate::store::ViewAnalyticsFilter,
    ) -> Result<Vec<crate::models::BlockClickBreakdownRow>, BioPageError> {
        self.compute_block_click_breakdown(filter)
    }

    fn country_by_block_matrix(
        &self,
        filter: &crate::store::ViewAnalyticsFilter,
    ) -> Result<Vec<crate::models::CountryBlockMatrixRow>, BioPageError> {
        self.compute_country_by_block_matrix(filter)
    }
}

impl LinkStore for InMemoryBioPageStore {
    fn create_campaign(&self, input: NewLinkCampaign) -> Result<LinkCampaign, LinkError> {
        self.links.create_campaign(input)
    }

    fn find_campaign_by_id(&self, id: i64) -> Result<Option<LinkCampaign>, LinkError> {
        self.links.find_campaign_by_id(id)
    }

    fn create_link(&self, input: NewLink, pixel_ids: &[i64]) -> Result<Link, LinkError> {
        self.links.create_link(input, pixel_ids)
    }

    fn update_link(
        &self,
        id: i64,
        update: LinkUpdate,
        pixel_ids: Option<&[i64]>,
    ) -> Result<Link, LinkError> {
        self.links.update_link(id, update, pixel_ids)
    }

    fn soft_delete_link(&self, id: i64) -> Result<bool, LinkError> {
        self.links.soft_delete_link(id)
    }

    fn find_link_by_slug(
        &self,
        slug: &str,
        tenant_id: Option<&str>,
    ) -> Result<Option<Link>, LinkError> {
        self.links.find_link_by_slug(slug, tenant_id)
    }

    fn find_link_by_id(&self, id: i64) -> Result<Option<Link>, LinkError> {
        self.links.find_link_by_id(id)
    }

    fn create_pixel(&self, input: NewLinkPixel) -> Result<LinkPixel, LinkError> {
        let pixel = self.links.create_pixel(input)?;
        if let Ok(mut guard) = self.state.write() {
            guard.pixels.insert(pixel.id, pixel.clone());
        }
        Ok(pixel)
    }

    fn attach_pixels(&self, link_id: i64, pixel_ids: &[i64]) -> Result<(), LinkError> {
        self.links.attach_pixels(link_id, pixel_ids)
    }

    fn find_active_pixels_for_link(&self, link_id: i64) -> Result<Vec<LinkPixel>, LinkError> {
        self.links.find_active_pixels_for_link(link_id)
    }

    fn record_click(&self, click: NewLinkClick) -> Result<LinkClick, LinkError> {
        let recorded = self.links.record_click(click)?;
        if let Ok(mut guard) = self.state.write() {
            guard.clicks.push(recorded.clone());
        }
        Ok(recorded)
    }

    fn clicks_per_day(&self, filter: &AnalyticsFilter) -> Result<Vec<DailyClicksPoint>, LinkError> {
        self.links.clicks_per_day(filter)
    }

    fn country_by_link_matrix(
        &self,
        filter: &AnalyticsFilter,
    ) -> Result<Vec<CountryLinkMatrixRow>, LinkError> {
        self.links.country_by_link_matrix(filter)
    }

    fn campaign_funnel_comparison(
        &self,
        filter: &AnalyticsFilter,
    ) -> Result<Vec<CampaignFunnelSummary>, LinkError> {
        self.links.campaign_funnel_comparison(filter)
    }
}

fn dedup_ids(ids: &[i64]) -> Vec<i64> {
    let mut seen = HashSet::new();
    ids.iter().copied().filter(|id| seen.insert(*id)).collect()
}

fn apply_page_update(page: &mut BioPage, update: BioPageUpdate) {
    if let Some(tenant_id) = update.tenant_id {
        page.tenant_id = tenant_id;
    }
    if let Some(campaign_id) = update.campaign_id {
        page.campaign_id = campaign_id;
    }
    if let Some(handle) = update.handle {
        page.handle = handle;
    }
    if let Some(display_name) = update.display_name {
        page.display_name = display_name;
    }
    if let Some(bio) = update.bio {
        page.bio = bio;
    }
    if let Some(avatar_url) = update.avatar_url {
        page.avatar_url = avatar_url;
    }
    if let Some(seo_title) = update.seo_title {
        page.seo_title = seo_title;
    }
    if let Some(seo_description) = update.seo_description {
        page.seo_description = seo_description;
    }
    if let Some(theme) = update.theme {
        page.theme = theme;
    }
    if let Some(qr_options) = update.qr_options {
        page.qr_options = qr_options;
    }
    if let Some(status) = update.status {
        page.status = status;
    }
    page.updated_at = Utc::now();
}

fn apply_block_update(block: &mut BioBlock, update: BioBlockUpdate) {
    if let Some(block_type) = update.block_type {
        block.block_type = block_type;
    }
    if let Some(link_id) = update.link_id {
        block.link_id = link_id;
    }
    if let Some(label) = update.label {
        block.label = label;
    }
    if let Some(url) = update.url {
        block.url = url;
    }
    if let Some(payload) = update.payload {
        block.payload = payload;
    }
    if let Some(sort_order) = update.sort_order {
        block.sort_order = sort_order;
    }
    if let Some(is_active) = update.is_active {
        block.is_active = is_active;
    }
    if let Some(starts_at) = update.starts_at {
        block.starts_at = starts_at;
    }
    if let Some(ends_at) = update.ends_at {
        block.ends_at = ends_at;
    }
    block.updated_at = Utc::now();
}
