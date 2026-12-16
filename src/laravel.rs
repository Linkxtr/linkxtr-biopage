//! Laravel for Rust integration: [`BiopageServiceProvider`] and public bio page routes.

use std::path::PathBuf;
use std::sync::Arc;

use laravel::config::{Config, Env};
use laravel::container::{Inject, Registrar};
use laravel::foundation::ServiceProvider;
use laravel::http::{IntoResponse, Request, Response, StatusCode, header};
use laravel::routing::Params;

use linkxtr_links::config::{GeoDriver, LinksConfig};
use linkxtr_links::engine::ClickWorker;
use linkxtr_links::manager::LinkManager;
use linkxtr_links::store::LinkStore;

use crate::config::BiopageConfig;
use crate::engine::{BioPageOutcome, ViewContext, ViewWorker};
use crate::enums::ThemeMode;
use crate::error::BioPageError;
use crate::manager::BioPageManager;
use crate::store::BioPageStore;
use crate::url_builder::BioPageUrlBuilder;

/// Alias for [`BiopageServiceProvider`].
pub type BioPageServiceProvider = BiopageServiceProvider;

/// Laravel for Rust service provider configuring [`BiopageConfig`], [`BioPageStore`],
/// [`BioPageManager`], [`ViewWorker`], and optional public bio page routes.
#[derive(Debug, Default, Clone, Copy)]
pub struct BiopageServiceProvider;

impl ServiceProvider for BiopageServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let mut cfg = BiopageConfig::default();
        apply_routing_env(&mut cfg, env);
        apply_theme_and_qr_env(&mut cfg, env);
        apply_cache_and_tracking_env(&mut cfg, env);
        config.set(cfg);
    }

    fn register(&self, app: &mut Registrar) {
        let biopage_cfg = app.config().section::<BiopageConfig>().clone();
        let links_cfg = app
            .config()
            .get::<LinksConfig>()
            .cloned()
            .unwrap_or_default();

        register_stores(app, &biopage_cfg);

        app.singleton(move |app| {
            let cfg = links_cfg.clone();
            async move {
                let store: Arc<dyn LinkStore> = app.resolve().await?;
                Ok(LinkManager::from_config(cfg, store))
            }
        });

        app.singleton(|app| async move {
            let mgr: Arc<LinkManager> = app.resolve().await?;
            Ok(ClickWorker::spawn(Arc::clone(mgr.redirection())))
        });

        app.singleton(|app| async move {
            let cfg = app.config().section::<BiopageConfig>().clone();
            let store: Arc<dyn BioPageStore> = app.resolve().await?;
            let link_mgr: Arc<LinkManager> = app.resolve().await?;
            Ok(BioPageManager::from_config(cfg, store, link_mgr))
        });

        app.singleton(|app| async move {
            let mgr: Arc<BioPageManager> = app.resolve().await?;
            Ok(ViewWorker::spawn(Arc::clone(mgr.resolution())))
        });

        if biopage_cfg.routes_enabled {
            let route_path = BioPageUrlBuilder::from_config(&biopage_cfg).route_path();
            app.routing().web(move |route| {
                route.get(&route_path, show_handler);
            });
        }
    }
}

#[cfg(feature = "sqlite")]
fn register_stores(app: &mut Registrar, cfg: &BiopageConfig) {
    let shared_uri = format!(
        "file:laravel_biopage_{}?mode=memory&cache=shared",
        uuid::Uuid::new_v4().simple()
    );
    let keeper = crate::store::SqliteBioPageStore::open_with_config(&shared_uri, cfg).ok();
    let uri_for_links = shared_uri.clone();
    let uri_for_pages = shared_uri;

    app.singleton_as::<dyn LinkStore, _, _>(move |_app| {
        let uri = uri_for_links.clone();
        async move {
            let store = linkxtr_links::store::SqliteLinkStore::open(&uri)
                .map_err(|err| laravel::Error::msg(err.to_string()))?;
            let trait_obj: Arc<dyn LinkStore> = Arc::new(store);
            Ok(trait_obj)
        }
    });

    app.singleton_as::<dyn BioPageStore, _, _>(move |app| {
        let keeper_opt = keeper.as_ref();
        let _ = keeper_opt;
        let uri = uri_for_pages.clone();
        async move {
            let cfg = app.config().section::<BiopageConfig>().clone();
            let store = crate::store::SqliteBioPageStore::open_with_config(&uri, &cfg)
                .map_err(|err| laravel::Error::msg(err.to_string()))?;
            let trait_obj: Arc<dyn BioPageStore> = Arc::new(store);
            Ok(trait_obj)
        }
    });
}

#[cfg(not(feature = "sqlite"))]
fn register_stores(app: &mut Registrar, _cfg: &BiopageConfig) {
    let shared = Arc::new(crate::store::InMemoryBioPageStore::new());
    let links_handle: Arc<dyn LinkStore> = shared.clone();
    let pages_handle: Arc<dyn BioPageStore> = shared;

    app.singleton_as::<dyn LinkStore, _, _>(move |_app| {
        let handle = Arc::clone(&links_handle);
        async move { Ok(handle) }
    });
    app.singleton_as::<dyn BioPageStore, _, _>(move |_app| {
        let handle = Arc::clone(&pages_handle);
        async move { Ok(handle) }
    });
}

impl IntoResponse for BioPageOutcome {
    fn into_response(self) -> Response {
        Response::new(self.html)
            .with_status(StatusCode::from_u16(self.status).unwrap_or(StatusCode::OK))
            .with_header(header::CONTENT_TYPE, "text/html; charset=utf-8")
    }
}

async fn show_handler(
    Params(handle): Params<String>,
    manager: Inject<BioPageManager>,
    worker: Inject<ViewWorker>,
    request: Request,
) -> laravel::Result<Response> {
    let ctx = ViewContext {
        ip_address: Some(request.ip().to_string()),
        headers: request.headers().clone(),
        user_agent: request.header(header::USER_AGENT).map(str::to_owned),
        referrer: request.header(header::REFERER).map(str::to_owned),
        query_string: request.uri().query().map(str::to_owned),
        app_url: None,
        timestamp: None,
    };

    let (outcome, pending) = manager
        .resolve_and_render(&handle, None, &ctx)
        .map_err(map_biopage_error)?;

    if worker.dispatch(pending.clone()).is_err() {
        let _ = manager.resolution().ingest_view(&pending);
    }

    Ok(outcome.into_response())
}

fn map_biopage_error(err: BioPageError) -> laravel::Error {
    laravel::abort_with(
        StatusCode::from_u16(err.http_status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        err.to_string(),
    )
}

fn apply_routing_env(cfg: &mut BiopageConfig, env: &Env) {
    if let Some(enabled) = env.get::<bool>("LARAVEL_BIOPAGE_ROUTES_ENABLED") {
        cfg.routes_enabled = enabled;
    }
    if let Some(prefix) = env.get::<String>("LARAVEL_BIOPAGE_PREFIX") {
        cfg.prefix = prefix;
    }
    if let Some(domain) = non_empty_env(env, "LARAVEL_BIOPAGE_DOMAIN") {
        cfg.domain = Some(domain);
    }
    if let Some(base_url) = non_empty_env(env, "LARAVEL_BIOPAGE_BASE_URL") {
        cfg.base_url = Some(base_url);
    }
    if let Some(reserved) = non_empty_env(env, "LARAVEL_BIOPAGE_RESERVED_HANDLES") {
        cfg.reserved_handles = reserved
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
    }
    if let Some(auto) = env.get::<bool>("LARAVEL_BIOPAGE_AUTO_CREATE_SHORT_LINKS") {
        cfg.auto_create_short_links = auto;
    }
    if let Some(col) = non_empty_env(env, "LARAVEL_BIOPAGE_TENANCY_COLUMN") {
        cfg.tenancy.column = col;
    }
    if let Some(owner) = env.get::<bool>("LARAVEL_BIOPAGE_OWNER_ENABLED") {
        cfg.tenancy.owner_enabled = owner;
    }
}

fn apply_theme_and_qr_env(cfg: &mut BiopageConfig, env: &Env) {
    if let Some(color) = non_empty_env(env, "LARAVEL_BIOPAGE_PRIMARY_COLOR") {
        cfg.theme.primary_color = color;
    }
    if let Some(raw_mode) = non_empty_env(env, "LARAVEL_BIOPAGE_MODE")
        && let Ok(mode) = raw_mode.parse::<ThemeMode>()
    {
        cfg.theme.mode = mode;
    }
    if let Some(size) = env.get::<u32>("LARAVEL_BIOPAGE_QR_SIZE") {
        cfg.qr.size = size;
    }
    if let Some(margin) = env.get::<u32>("LARAVEL_BIOPAGE_QR_MARGIN") {
        cfg.qr.margin = margin;
    }
    if let Some(ec) = non_empty_env(env, "LARAVEL_BIOPAGE_QR_ERROR_CORRECTION") {
        cfg.qr.error_correction = ec;
    }
    if let Some(style) = non_empty_env(env, "LARAVEL_BIOPAGE_QR_STYLE") {
        cfg.qr.style = style;
    }
    if let Some(eye) = non_empty_env(env, "LARAVEL_BIOPAGE_QR_EYE_STYLE") {
        cfg.qr.eye_style = eye;
    }
    if let Some(color) = non_empty_env(env, "LARAVEL_BIOPAGE_QR_COLOR") {
        cfg.qr.color = Some(color);
    }
    if let Some(bg) = non_empty_env(env, "LARAVEL_BIOPAGE_QR_BACKGROUND_COLOR") {
        cfg.qr.background_color = Some(bg);
    }
    if let Some(allow_custom) = env.get::<bool>("LARAVEL_BIOPAGE_ALLOW_CUSTOM_SCRIPTS") {
        cfg.pixels.allow_custom_scripts = allow_custom;
    }
}

fn apply_cache_and_tracking_env(cfg: &mut BiopageConfig, env: &Env) {
    if let Some(enabled) = env.get::<bool>("LARAVEL_BIOPAGE_CACHE_ENABLED") {
        cfg.cache.enabled = enabled;
    }
    if let Some(store) = non_empty_env(env, "LARAVEL_BIOPAGE_CACHE_STORE") {
        cfg.cache.store = Some(store);
    }
    if let Some(prefix) = non_empty_env(env, "LARAVEL_BIOPAGE_CACHE_PREFIX") {
        cfg.cache.prefix = prefix;
    }
    if let Some(ttl) = env.get::<u64>("LARAVEL_BIOPAGE_CACHE_TTL") {
        cfg.cache.ttl_seconds = ttl;
    }
    if let Some(param) = non_empty_env(env, "LARAVEL_BIOPAGE_QR_QUERY_PARAM") {
        cfg.tracking.qr_query_param = param;
    }
    if let Some(val) = non_empty_env(env, "LARAVEL_BIOPAGE_QR_QUERY_VALUE") {
        cfg.tracking.qr_query_value = val;
    }
    cfg.privacy.ip_hash_salt = non_empty_env(env, "LARAVEL_BIOPAGE_IP_HASH_SALT")
        .or_else(|| non_empty_env(env, "APP_KEY"));
    if let Some(raw_driver) = non_empty_env(env, "LARAVEL_BIOPAGE_GEO_DRIVER")
        && let Ok(driver) = raw_driver.parse::<GeoDriver>()
    {
        cfg.geo.driver = driver;
    }
    if let Some(path) = non_empty_env(env, "LARAVEL_BIOPAGE_MAXMIND_DATABASE_PATH") {
        cfg.geo.maxmind_database_path = Some(PathBuf::from(path));
    }
}

fn non_empty_env(env: &Env, key: &str) -> Option<String> {
    env.get::<String>(key).filter(|s| !s.trim().is_empty())
}
