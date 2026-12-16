//! Cross-database portable analytics facade for bio page views and block click funnels (`SPEC.md` §7).

use std::sync::Arc;

use chrono::{DateTime, Utc};

use crate::error::BioPageError;
use crate::models::{
    BioPage, BioPageAnalyticsSummary, BlockClickBreakdownRow, CountryBlockMatrixRow,
    CountryViewsBreakdownRow, DailyBioViewsPoint, DeviceViewsBreakdownRow, ReferrerBreakdownRow,
};
use crate::store::{BioPageStore, ViewAnalyticsFilter};

/// Typed analytics service querying [`BioPageStore`] for view metrics and short-link click funnels.
#[derive(Clone)]
pub struct BioPageAnalytics {
    store: Arc<dyn BioPageStore>,
}

impl std::fmt::Debug for BioPageAnalytics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BioPageAnalytics").finish_non_exhaustive()
    }
}

impl BioPageAnalytics {
    /// Creates a [`BioPageAnalytics`] facade backed by `store`.
    #[must_use]
    pub fn new(store: Arc<dyn BioPageStore>) -> Self {
        Self { store }
    }

    /// Computes high-level view, visitor, QR, bot, block-click, and CTR summary for `page`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] if the backing store query fails.
    pub fn summary(
        &self,
        page: &BioPage,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        tenant_id: Option<&str>,
    ) -> Result<BioPageAnalyticsSummary, BioPageError> {
        let filter = build_filter(page.id, from, to, tenant_id);
        self.store.analytics_summary(page, &filter)
    }

    /// Aggregates views, unique visitors, and QR scans grouped by UTC date (`YYYY-MM-DD`).
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] if the backing store query fails.
    pub fn views_per_day(
        &self,
        page: &BioPage,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        tenant_id: Option<&str>,
    ) -> Result<Vec<DailyBioViewsPoint>, BioPageError> {
        let filter = build_filter(page.id, from, to, tenant_id);
        self.store.views_per_day(&filter)
    }

    /// Aggregates views and unique visitors by country code (`"UNKNOWN"` when null/empty).
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] if the backing store query fails.
    pub fn views_by_country(
        &self,
        page: &BioPage,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        tenant_id: Option<&str>,
    ) -> Result<Vec<CountryViewsBreakdownRow>, BioPageError> {
        let filter = build_filter(page.id, from, to, tenant_id);
        self.store.views_by_country(&filter)
    }

    /// Aggregates views and unique visitors by device type.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] if the backing store query fails.
    pub fn views_by_device(
        &self,
        page: &BioPage,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        tenant_id: Option<&str>,
    ) -> Result<Vec<DeviceViewsBreakdownRow>, BioPageError> {
        let filter = build_filter(page.id, from, to, tenant_id);
        self.store.views_by_device(&filter)
    }

    /// Aggregates top referrer domains (`"DIRECT"` when null/empty) up to `limit` (default `10`).
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] if the backing store query fails.
    pub fn top_referrers(
        &self,
        page: &BioPage,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        tenant_id: Option<&str>,
        limit: Option<usize>,
    ) -> Result<Vec<ReferrerBreakdownRow>, BioPageError> {
        let filter = build_filter(page.id, from, to, tenant_id);
        self.store.top_referrers(&filter, limit.unwrap_or(10))
    }

    /// Aggregates per-block short-link click metrics ordered by `(sort_order ASC, id ASC)`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] if the backing store query fails.
    pub fn block_click_breakdown(
        &self,
        page: &BioPage,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        tenant_id: Option<&str>,
    ) -> Result<Vec<BlockClickBreakdownRow>, BioPageError> {
        let filter = build_filter(page.id, from, to, tenant_id);
        self.store.block_click_breakdown(&filter)
    }

    /// Aggregates country × bio-block click matrix rows joining `link_clicks`, `links`, and `bio_blocks`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] if the backing store query fails.
    pub fn country_by_block_matrix(
        &self,
        page: &BioPage,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        tenant_id: Option<&str>,
    ) -> Result<Vec<CountryBlockMatrixRow>, BioPageError> {
        let filter = build_filter(page.id, from, to, tenant_id);
        self.store.country_by_block_matrix(&filter)
    }
}

fn build_filter(
    bio_page_id: i64,
    from: Option<DateTime<Utc>>,
    to: Option<DateTime<Utc>>,
    tenant_id: Option<&str>,
) -> ViewAnalyticsFilter {
    ViewAnalyticsFilter {
        bio_page_id,
        from,
        to,
        tenant_id: tenant_id.map(str::to_owned),
    }
}
