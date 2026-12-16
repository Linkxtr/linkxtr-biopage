//! Standalone Axum HTTP adapter (`biopage_router`) and `IntoResponse` conversion.

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;

use crate::engine::{BioPageOutcome, ViewContext, ViewWorker};
use crate::error::BioPageError;
use crate::manager::BioPageManager;
use crate::url_builder::BioPageUrlBuilder;

/// Shared state passed to [`biopage_router`].
#[derive(Debug, Clone)]
pub struct BiopageRouterState {
    /// Bio page manager handling resolution, rendering, and configuration.
    pub manager: Arc<BioPageManager>,
    /// Asynchronous view worker recording views off the hot render path.
    pub worker: Arc<ViewWorker>,
}

impl BiopageRouterState {
    /// Creates a [`BiopageRouterState`] and spawns a background [`ViewWorker`].
    #[must_use]
    pub fn new(manager: Arc<BioPageManager>) -> Self {
        let worker = Arc::new(ViewWorker::spawn(Arc::clone(manager.resolution())));
        Self { manager, worker }
    }
}

impl IntoResponse for BioPageOutcome {
    fn into_response(self) -> Response {
        self.into_http_response().map(Body::from)
    }
}

/// Builds an [`axum::Router`] mounting `GET /@{handle}`, `GET /{handle}`, or `GET /{prefix}/{handle}`.
pub fn biopage_router(state: BiopageRouterState) -> Router {
    let route_path = BioPageUrlBuilder::from_config(state.manager.config()).route_path();
    Router::new()
        .route(&route_path, get(axum_show_handler))
        .with_state(state)
}

async fn axum_show_handler(
    Path(handle): Path<String>,
    State(state): State<BiopageRouterState>,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    let ctx = build_view_context(&headers, &uri);
    match state.manager.resolve_and_render(&handle, None, &ctx) {
        Ok((outcome, pending)) => {
            if state.worker.dispatch(pending.clone()).is_err() {
                let _ = state.manager.resolution().ingest_view(&pending);
            }
            outcome.into_response()
        }
        Err(err) => biopage_error_response(&err),
    }
}

fn build_view_context(headers: &HeaderMap, uri: &Uri) -> ViewContext {
    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let referrer = headers
        .get(header::REFERER)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let ip_address = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|raw| raw.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    ViewContext {
        ip_address,
        headers: headers.clone(),
        user_agent,
        referrer,
        query_string: uri.query().map(str::to_owned),
        app_url: None,
        timestamp: None,
    }
}

fn biopage_error_response(err: &BioPageError) -> Response {
    let status =
        StatusCode::from_u16(err.http_status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut resp = Response::new(Body::from(err.to_string()));
    *resp.status_mut() = status;
    resp
}
