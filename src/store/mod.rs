//! Persistence trait, in-memory store, multi-dialect SQL schema/query builders, and SQLite store.

mod dialect_types;
pub mod memory;
mod memory_analytics;
mod sql_analytics_builder;
pub mod sql_builder;
pub mod sql_dialect;
#[cfg(feature = "sqlite")]
pub mod sqlite;
#[cfg(feature = "sqlite")]
mod sqlite_analytics;
#[cfg(feature = "sqlite")]
mod sqlite_rows;

use chrono::{DateTime, Utc};

use linkxtr_links::models::PixelPayload;

use crate::config::ThemeDefaults;
use crate::error::BioPageError;
use crate::models::{
    BioBlock, BioBlockUpdate, BioPage, BioPageAnalyticsSummary, BioPageUpdate, BioPageView,
    BlockClickBreakdownRow, CachedBioPage, CountryBlockMatrixRow, CountryViewsBreakdownRow,
    DailyBioViewsPoint, DeviceViewsBreakdownRow, NewBioBlock, NewBioPage, NewBioPageView,
    ReferrerBreakdownRow,
};

pub use linkxtr_links::store::{SqlParam, SqlStatement};
pub use memory::InMemoryBioPageStore;
pub use sql_builder::BioPageSqlQueryBuilder;
pub use sql_dialect::{BioPageSqlSchema, SqlDialect};
#[cfg(feature = "sqlite")]
pub use sqlite::SqliteBioPageStore;

/// Query filters shared across [`BioPageStore`] analytics methods.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ViewAnalyticsFilter {
    /// Target bio page primary key.
    pub bio_page_id: i64,
    /// Inclusive lower bound on `created_at`.
    pub from: Option<DateTime<Utc>>,
    /// Inclusive upper bound on `created_at`.
    pub to: Option<DateTime<Utc>>,
    /// Optional multi-tenant scope filter.
    pub tenant_id: Option<String>,
}

/// Abstract persistence backend for bio pages, blocks, pixel pivots, views, and analytics.
pub trait BioPageStore: Send + Sync {
    /// Creates a new [`BioPage`] and attaches `pixel_ids` in `bio_page_pixel`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::DuplicateHandle`] on handle collision or [`BioPageError::Storage`] on failure.
    fn create_page(&self, input: NewBioPage, pixel_ids: &[i64]) -> Result<BioPage, BioPageError>;

    /// Updates an existing [`BioPage`] and optionally replaces attached `pixel_ids`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::NotFound`], [`BioPageError::DuplicateHandle`], or [`BioPageError::Storage`].
    fn update_page(
        &self,
        id: i64,
        update: BioPageUpdate,
        pixel_ids: Option<&[i64]>,
    ) -> Result<BioPage, BioPageError>;

    /// Soft-deletes a bio page by setting `deleted_at`. Returns `true` if a row was deleted.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    fn soft_delete_page(&self, id: i64) -> Result<bool, BioPageError>;

    /// Finds a non-soft-deleted bio page by primary key.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    fn find_page_by_id(&self, id: i64) -> Result<Option<BioPage>, BioPageError>;

    /// Finds a non-soft-deleted bio page by normalized `handle` and optional `tenant_id`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    fn find_page_by_handle(
        &self,
        handle: &str,
        tenant_id: Option<&str>,
    ) -> Result<Option<BioPage>, BioPageError>;

    /// Replaces attached pixels for `page_id` in `bio_page_pixel`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::NotFound`] or [`BioPageError::Storage`].
    fn sync_pixels(&self, page_id: i64, pixel_ids: &[i64]) -> Result<(), BioPageError>;

    /// Returns attached pixel IDs for `page_id`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    fn list_pixel_ids_for_page(&self, page_id: i64) -> Result<Vec<i64>, BioPageError>;

    /// Lists active, non-deleted retargeting [`PixelPayload`]s attached to `page_id`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    fn find_active_pixels_for_page(&self, page_id: i64) -> Result<Vec<PixelPayload>, BioPageError>;

    /// Appends or inserts a [`BioBlock`] for `page_id`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::NotFound`] or [`BioPageError::Storage`].
    fn add_block(&self, page_id: i64, input: NewBioBlock) -> Result<BioBlock, BioPageError>;

    /// Updates an existing [`BioBlock`].
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::NotFound`] or [`BioPageError::Storage`].
    fn update_block(&self, block_id: i64, update: BioBlockUpdate)
    -> Result<BioBlock, BioPageError>;

    /// Deletes a [`BioBlock`] by primary key.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    fn delete_block(&self, block_id: i64) -> Result<bool, BioPageError>;

    /// Finds a [`BioBlock`] by primary key.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    fn find_block_by_id(&self, block_id: i64) -> Result<Option<BioBlock>, BioPageError>;

    /// Lists all [`BioBlock`]s belonging to `page_id` ordered by `(sort_order ASC, id ASC)`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    fn list_blocks_for_page(&self, page_id: i64) -> Result<Vec<BioBlock>, BioPageError>;

    /// Reorders blocks on `page_id` sequentially (`0..`) matching `ordered_block_ids` first.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    fn reorder_blocks(
        &self,
        page_id: i64,
        ordered_block_ids: &[i64],
    ) -> Result<Vec<BioBlock>, BioPageError>;

    /// Loads a full [`CachedBioPage`] projection (blocks + link slugs + active pixels) from storage.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    fn load_cached_page(
        &self,
        handle: &str,
        tenant_id: Option<&str>,
        theme_defaults: &ThemeDefaults,
    ) -> Result<Option<CachedBioPage>, BioPageError>;

    /// Atomically persists a [`BioPageView`] and increments `bio_pages.views_count`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    fn record_view(&self, view: NewBioPageView) -> Result<BioPageView, BioPageError>;

    /// Computes high-level view, visitor, QR, bot, block-click, and CTR summary.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    fn analytics_summary(
        &self,
        page: &BioPage,
        filter: &ViewAnalyticsFilter,
    ) -> Result<BioPageAnalyticsSummary, BioPageError>;

    /// Aggregates views, unique visitors, and QR scans grouped by UTC date (`YYYY-MM-DD`).
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    fn views_per_day(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<DailyBioViewsPoint>, BioPageError>;

    /// Aggregates views and unique visitors grouped by country code (`UNKNOWN` when null/empty).
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    fn views_by_country(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<CountryViewsBreakdownRow>, BioPageError>;

    /// Aggregates views and unique visitors grouped by `device_type`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    fn views_by_device(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<DeviceViewsBreakdownRow>, BioPageError>;

    /// Aggregates top referrer domains (`DIRECT` when null/empty) up to `limit`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    fn top_referrers(
        &self,
        filter: &ViewAnalyticsFilter,
        limit: usize,
    ) -> Result<Vec<ReferrerBreakdownRow>, BioPageError>;

    /// Aggregates tracked short-link click metrics per `link` / linked block.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    fn block_click_breakdown(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<BlockClickBreakdownRow>, BioPageError>;

    /// Aggregates country × bio-block click matrix rows joining `link_clicks`, `links`, and `bio_blocks`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on backend failure.
    fn country_by_block_matrix(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<CountryBlockMatrixRow>, BioPageError>;
}
