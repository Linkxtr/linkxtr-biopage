//! Cache-first public bio page resolution engine, view enrichment, and async view worker (`SPEC.md` §4).

use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use chrono::{DateTime, Utc};
use http::{HeaderMap, HeaderValue, StatusCode, header};

use linkxtr_links::detectors::{DeviceDetector, GeoDetector};
use linkxtr_links::manager::LinkManager;
use linkxtr_links::privacy::{extract_referrer_domain, hash_ip, is_qr_scan_query};

use crate::cache::{BioPageCache, build_cache_key};
use crate::config::{BiopageConfig, DEFAULT_IP_HASH_SALT};
use crate::error::BioPageError;
use crate::models::{BioPageView, CachedBioPage, NewBioPageView};
use crate::render::{BioPageViewModelBuilder, render_biopage_html};
use crate::store::BioPageStore;
use crate::validators::HandleValidator;

/// Request metadata captured when serving a public bio page (raw IP is hashed and never stored).
#[derive(Debug, Clone, Default)]
pub struct ViewContext {
    /// Transient client IP address (hashed with monthly rotating HMAC-SHA256).
    pub ip_address: Option<String>,
    /// HTTP request headers (checked for GeoIP & `Referer`).
    pub headers: HeaderMap,
    /// Raw `User-Agent` header value.
    pub user_agent: Option<String>,
    /// Raw `Referer` header value.
    pub referrer: Option<String>,
    /// Raw query string without leading `?` (checked for `?src=qr`).
    pub query_string: Option<String>,
    /// Optional application root URL fallback for canonical URLs.
    pub app_url: Option<String>,
    /// Optional explicit UTC timestamp (defaults to `Utc::now()`).
    pub timestamp: Option<DateTime<Utc>>,
}

/// Deferred view analytics payload processed asynchronously after HTTP response generation.
#[derive(Debug, Clone)]
pub struct PendingView {
    /// Target bio page ID.
    pub bio_page_id: i64,
    /// Normalized page handle.
    pub handle: String,
    /// Optional parent campaign ID.
    pub campaign_id: Option<i64>,
    /// Optional tenant ID.
    pub tenant_id: Option<String>,
    /// 64-char hex monthly rotating HMAC-SHA256 IP hash.
    pub ip_hash: String,
    /// Transient IP passed to [`GeoDetector`] and never written to `bio_page_views`.
    pub ip_address: Option<String>,
    /// Raw `User-Agent`.
    pub user_agent: Option<String>,
    /// Request headers for GeoIP resolution.
    pub headers: HeaderMap,
    /// Raw `Referer` URL.
    pub referrer: Option<String>,
    /// Whether `?src=qr` matched.
    pub is_qr_scan: bool,
    /// View UTC timestamp.
    pub viewed_at: DateTime<Utc>,
}

/// Outcome returned by [`BioPageResolutionEngine::render_public_page`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BioPageOutcome {
    /// HTTP status code (`200`).
    pub status: u16,
    /// Rendered HTML document.
    pub html: String,
    /// Resolved [`CachedBioPage`].
    pub page: CachedBioPage,
}

impl BioPageOutcome {
    /// Converts this outcome into a framework-agnostic [`http::Response<String>`].
    #[must_use]
    pub fn into_http_response(self) -> http::Response<String> {
        let mut resp = http::Response::new(self.html);
        *resp.status_mut() = StatusCode::from_u16(self.status).unwrap_or(StatusCode::OK);
        resp.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/html; charset=utf-8"),
        );
        resp
    }
}

/// Asynchronous channel-backed view worker (`std::sync::mpsc` + dedicated worker thread).
#[derive(Debug)]
pub struct ViewWorker {
    tx: Option<mpsc::Sender<PendingView>>,
    handle: Option<JoinHandle<()>>,
}

impl ViewWorker {
    /// Spawns a background worker thread ingesting queued [`PendingView`] events via `engine`.
    #[must_use]
    pub fn spawn(engine: Arc<BioPageResolutionEngine>) -> Self {
        let (tx, rx) = mpsc::channel::<PendingView>();
        let handle = thread::spawn(move || {
            while let Ok(pending) = rx.recv() {
                let _ = engine.ingest_view(&pending);
            }
        });
        Self {
            tx: Some(tx),
            handle: Some(handle),
        }
    }

    /// Enqueues a [`PendingView`] for asynchronous GeoIP/UA enrichment and persistence.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] if the worker channel has closed.
    pub fn dispatch(&self, pending: PendingView) -> Result<(), BioPageError> {
        let tx = self
            .tx
            .as_ref()
            .ok_or_else(|| BioPageError::Storage("view worker channel closed".to_owned()))?;
        tx.send(pending)
            .map_err(|err| BioPageError::Storage(format!("failed to enqueue view: {err}")))
    }
}

impl Drop for ViewWorker {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// Cache-first public bio page resolver, HTML renderer, and view-ingestion engine.
pub struct BioPageResolutionEngine {
    config: BiopageConfig,
    store: Arc<dyn BioPageStore>,
    cache: Arc<dyn BioPageCache>,
    geo: Arc<dyn GeoDetector>,
    device: Arc<dyn DeviceDetector>,
    view_model_builder: BioPageViewModelBuilder,
}

impl std::fmt::Debug for BioPageResolutionEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BioPageResolutionEngine")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl BioPageResolutionEngine {
    /// Creates a [`BioPageResolutionEngine`] from configuration, store, cache, and detectors.
    #[must_use]
    pub fn new(
        config: BiopageConfig,
        store: Arc<dyn BioPageStore>,
        cache: Arc<dyn BioPageCache>,
        geo: Arc<dyn GeoDetector>,
        device: Arc<dyn DeviceDetector>,
    ) -> Self {
        let view_model_builder = BioPageViewModelBuilder::from_config(&config);
        Self {
            config,
            store,
            cache,
            geo,
            device,
            view_model_builder,
        }
    }

    /// Resolves a bio page by handle using cache-first lookup (`SPEC.md` §4.1-2).
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::NotFound`], [`BioPageError::Cache`], or [`BioPageError::Storage`].
    pub fn resolve_by_handle(
        &self,
        handle: &str,
        tenant_id: Option<&str>,
    ) -> Result<CachedBioPage, BioPageError> {
        let normalized = HandleValidator::normalize(handle);
        if normalized.is_empty() {
            return Err(BioPageError::NotFound(normalized));
        }

        let cache_key = build_cache_key(&self.config.cache.prefix, &normalized, tenant_id);
        if self.config.cache.enabled
            && let Some(cached) = self.cache.get(&cache_key)?
        {
            return Ok(cached);
        }

        let loaded = self
            .store
            .load_cached_page(&normalized, tenant_id, &self.config.theme)?
            .ok_or_else(|| BioPageError::NotFound(normalized.clone()))?;

        if self.config.cache.enabled {
            self.cache.put(
                &cache_key,
                loaded.clone(),
                Duration::from_secs(self.config.cache.ttl_seconds),
            )?;
        }

        Ok(loaded)
    }

    /// Resolves a bio page by handle and asserts it is publicly published (`404` draft, `410` archived).
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::NotFound`], [`BioPageError::Archived`], [`BioPageError::Cache`], or [`BioPageError::Storage`].
    pub fn resolve_published_by_handle(
        &self,
        handle: &str,
        tenant_id: Option<&str>,
    ) -> Result<CachedBioPage, BioPageError> {
        let cached = self.resolve_by_handle(handle, tenant_id)?;
        if cached.is_archived() {
            return Err(BioPageError::Archived(cached.handle));
        }
        if !cached.is_published() {
            return Err(BioPageError::NotFound(cached.handle));
        }
        Ok(cached)
    }

    /// Resolves a published page, renders HTML, and prepares a [`PendingView`] for tracking.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError`] if lookup fails or QR rendering fails.
    pub fn render_public_page(
        &self,
        handle: &str,
        tenant_id: Option<&str>,
        link_manager: Option<&LinkManager>,
        ctx: &ViewContext,
    ) -> Result<(BioPageOutcome, PendingView), BioPageError> {
        let cached = self.resolve_published_by_handle(handle, tenant_id)?;
        let now = ctx.timestamp.unwrap_or_else(Utc::now);
        let view_model = self.view_model_builder.build(
            &cached,
            link_manager,
            Some(now.timestamp()),
            ctx.app_url.as_deref(),
        )?;
        let html = render_biopage_html(&view_model);

        let pending = PendingView {
            bio_page_id: cached.id,
            handle: cached.handle.clone(),
            campaign_id: cached.campaign_id,
            tenant_id: cached.tenant_id.clone(),
            ip_hash: self.build_ip_hash(ctx, now),
            ip_address: ctx.ip_address.clone(),
            user_agent: ctx.user_agent.clone(),
            headers: ctx.headers.clone(),
            referrer: ctx.referrer.clone(),
            is_qr_scan: self.is_qr_scan(ctx.query_string.as_deref()),
            viewed_at: now,
        };

        Ok((
            BioPageOutcome {
                status: 200,
                html,
                page: cached,
            },
            pending,
        ))
    }

    /// Enriches a [`PendingView`] with GeoIP & UA detection and persists it atomically.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] on persistence failure.
    pub fn ingest_view(&self, pending: &PendingView) -> Result<BioPageView, BioPageError> {
        let geo = self
            .geo
            .detect(&pending.headers, pending.ip_address.as_deref());
        let device = self
            .device
            .detect(pending.user_agent.as_deref().unwrap_or_default());
        let referrer_domain = extract_referrer_domain(pending.referrer.as_deref());

        let record = NewBioPageView {
            bio_page_id: pending.bio_page_id,
            campaign_id: pending.campaign_id,
            tenant_id: pending.tenant_id.clone(),
            ip_hash: pending.ip_hash.clone(),
            country_code: geo.country_code,
            city: geo.city,
            device_type: device.device_type,
            os: device.os,
            browser: device.browser,
            referrer_domain,
            referrer_url: pending.referrer.clone(),
            is_robot: device.is_robot,
            is_qr_scan: pending.is_qr_scan,
            created_at: pending.viewed_at,
        };

        self.store.record_view(record)
    }

    /// Invalidates cached entries for `handle` (both unscoped and optional tenant-scoped key).
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Cache`] if cache invalidation fails.
    pub fn forget_cached_handle(
        &self,
        handle: &str,
        tenant_id: Option<&str>,
    ) -> Result<(), BioPageError> {
        let normalized = HandleValidator::normalize(handle);
        let base_key = build_cache_key(&self.config.cache.prefix, &normalized, None);
        self.cache.forget(&base_key)?;

        let scoped_key = build_cache_key(&self.config.cache.prefix, &normalized, tenant_id);
        if scoped_key != base_key {
            self.cache.forget(&scoped_key)?;
        }
        Ok(())
    }

    /// Returns `true` when `query_string` carries the configured QR attribution parameter.
    #[must_use]
    pub fn is_qr_scan(&self, query_string: Option<&str>) -> bool {
        is_qr_scan_query(
            query_string,
            &self.config.tracking.qr_query_param,
            &self.config.tracking.qr_query_value,
        )
    }

    /// Computes the monthly rotating HMAC-SHA256 `ip_hash` per `SPEC.md` §4.4.
    #[must_use]
    pub fn build_ip_hash(&self, ctx: &ViewContext, now: DateTime<Utc>) -> String {
        let ip = ctx.ip_address.as_deref().unwrap_or("127.0.0.1");
        let salt = self
            .config
            .privacy
            .ip_hash_salt
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_IP_HASH_SALT);
        hash_ip(ip, Some(salt), now)
    }
}
