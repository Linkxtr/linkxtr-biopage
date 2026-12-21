# linkxtr-biopage

[![Crates.io Version](https://img.shields.io/crates/v/linkxtr-biopage)](https://crates.io/crates/linkxtr-biopage)
[![Crates.io Total Downloads](https://img.shields.io/crates/d/linkxtr-biopage)](https://crates.io/crates/linkxtr-biopage)
[![docs.rs](https://docs.rs/linkxtr-biopage/badge.svg)](https://docs.rs/linkxtr-biopage)
[![Crates.io License](https://img.shields.io/crates/l/linkxtr-biopage)](LICENSE)
[![CI](https://github.com/Linkxtr/linkxtr-biopage/actions/workflows/ci.yml/badge.svg?branch=1.x)](https://github.com/Linkxtr/linkxtr-biopage/actions/workflows/ci.yml)

Headless branded Link-in-Bio pages with tracked short links (`linkxtr-links`), scannable QR codes (`linkxtr-qrcode`), retargeting pixels, and portable funnel analytics for **Rust** and **Laravel for Rust** (`laravel-rust`), engineered with full [`SPEC.md`](https://github.com/Linkxtr/laravel-biopage/blob/1.x/SPEC.md) behavioral parity to [`linkxtr/laravel-biopage`](https://github.com/Linkxtr/laravel-biopage).

- Repository: [`https://github.com/Linkxtr/linkxtr-biopage`](https://github.com/Linkxtr/linkxtr-biopage)
- Documentation: [`https://docs.rs/linkxtr-biopage`](https://docs.rs/linkxtr-biopage)

## Key Features

- `#![forbid(unsafe_code)]` with typed `BioPageError` mapping cleanly to HTTP status codes (`404`, `410`, `422`, `500`)
- **Configurable prefix routing**: `@` default (`/@{handle}`), root `""` (`/{handle}`), or custom path prefixes (`/{prefix}/{handle}`), plus `domain` & `base_url` canonical URL resolution
- **Handle normalization & reserved blocklist**: trims/lowercases handles, enforces `1..=64` chars without `..`, and blocks all 16 reserved handles case-insensitively
- **7 validated block types + XSS-safe URL rules**: `link`, `social` (`13` bundled inline SVG platforms), `contact`, `heading`, `text`, `divider`, and `qr_card`, plus `starts_at`/`ends_at` scheduling windows
- **Short-link composition (`linkxtr-links`)**: auto-creates `bp-{ulid}` tracked short links on `link` blocks, propagates `campaign_id` and retargeting pixels, and renders short-link URLs on public pages
- **Branded QR codes (`linkxtr-qrcode`)**: generates inline SVG and Base64 SVG Data URIs targeting `public_url(page, true)` (`?src=qr`)
- **Single-`primary_color` Light/Dark/System HTML theme**: neutral grayscale CSS custom properties (`--bp-primary`, `--bp-bg`, `--bp-surface`, etc.), OpenGraph metadata, and XSS-safe retargeting pixel injection (`PixelScriptRenderer`)
- **Cache-first resolution & privacy-first view ingestion**: `InMemoryBioPageCache` + automatic invalidation, monthly rotating HMAC-SHA256 `ip_hash`, GeoIP/UA detection, and `ViewWorker`
- **All 5 Laravel SQL dialects + Real SQLite store**: `BioPageSqlSchema` & `BioPageSqlQueryBuilder` for `Sqlite`, `Mysql`, `MariaDb`, `Postgres`, and `SqlServer`, plus `SqliteBioPageStore` and `InMemoryBioPageStore`
- **Portable Funnel Analytics** (`BioPageAnalytics`): `summary`, `views_per_day`, `views_by_country`, `views_by_device`, `top_referrers`, `block_click_breakdown`, and `country_by_block_matrix`
- **HTTP & Laravel for Rust adapters**: `BiopageServiceProvider` (`LARAVEL_BIOPAGE_*` env config) and standalone `biopage_router` for `axum`

---

## Installation

### With Laravel for Rust, SQLite & Axum (default)

```bash
cargo add linkxtr-biopage
```

### Pure-Rust Headless Core (no `laravel-rust`, `rusqlite`, or `axum`)

```bash
cargo add linkxtr-biopage --no-default-features
```

### Feature Flags

| Feature | Default | Description |
| :--- | :---: | :--- |
| `laravel` | Yes | Enables `BiopageServiceProvider`, `LARAVEL_BIOPAGE_*` env loading, `laravel-rust` routes, and `axum` |
| `sqlite` | Yes | Enables `SqliteBioPageStore` backed by bundled `rusqlite` |
| `axum` | Yes | Enables standalone `biopage_router` and `axum::response::IntoResponse` for `BioPageOutcome` |

---

## Quickstart (Headless / In-Memory & SQLite)

```rust
use std::sync::Arc;
use linkxtr_biopage::prelude::*;
use linkxtr_links::config::LinksConfig;
use linkxtr_links::manager::LinkManager;

# fn main() -> Result<(), BioPageError> {
let store = Arc::new(InMemoryBioPageStore::new());
let link_manager = Arc::new(LinkManager::from_config(LinksConfig::default(), store.clone()));
let manager = BioPageManager::from_config(BiopageConfig::default(), store, link_manager);

let mut input = NewBioPage::new("khaled", "Khaled Sadek");
input.bio = Some("Building Linkxtr open source tools.".to_owned());
input.theme = Some(ThemeSettings::new("#10b981", ThemeMode::Dark)?);

let page = manager.create(input, &[])?;
manager.add_block(page.id, NewBioBlock::link("Docs", "https://docs.linkx.tr"))?;
manager.add_block(page.id, NewBioBlock::social(SocialPlatform::GitHub, "https://github.com/Linkxtr"))?;
manager.add_block(page.id, NewBioBlock::qr_card())?;

let (outcome, pending) = manager.resolve_and_render("khaled", None, &ViewContext::default())?;
manager.resolution().ingest_view(&pending)?;

assert!(outcome.html.contains("--bp-primary: #10b981;"));
# Ok(())
# }
```

---

## Laravel for Rust Integration

Register `BiopageServiceProvider` on `Application::configure()` to load `LARAVEL_BIOPAGE_*` settings, bind `BioPageStore` / `BioPageManager` / `ViewWorker`, and mount the public bio page route:

```rust
use std::process::ExitCode;
use laravel::Application;
use linkxtr_biopage::laravel::BiopageServiceProvider;

fn main() -> ExitCode {
    Application::configure()
        .with_providers(|providers| {
            providers.add(BiopageServiceProvider);
        })
        .run()
}
```

### Environment Variables

| Variable | Default | Description |
| :--- | :--- | :--- |
| `LARAVEL_BIOPAGE_ROUTES_ENABLED` | `true` | Auto-register public bio page route |
| `LARAVEL_BIOPAGE_PREFIX` | `@` | Route prefix (`@` -> `/@{handle}`, `""` -> `/{handle}`, or custom) |
| `LARAVEL_BIOPAGE_DOMAIN` | `None` | Optional dedicated bio page domain |
| `LARAVEL_BIOPAGE_BASE_URL` | `None` | Optional external base URL for canonical URLs & QR codes |
| `LARAVEL_BIOPAGE_RESERVED_HANDLES` | `16` defaults | Comma-separated reserved handles blocklist |
| `LARAVEL_BIOPAGE_AUTO_CREATE_SHORT_LINKS` | `true` | Auto-create `bp-{ulid}` short links on `link` blocks |
| `LARAVEL_BIOPAGE_TENANCY_COLUMN` | `tenant_id` | Tenant identifier column name |
| `LARAVEL_BIOPAGE_OWNER_ENABLED` | `false` | Enable polymorphic owner tracking |
| `LARAVEL_BIOPAGE_PRIMARY_COLOR` | `#ff5600` | Default `#RRGGBB` primary accent color |
| `LARAVEL_BIOPAGE_MODE` | `system` | Default theme mode (`light`, `dark`, `system`) |
| `LARAVEL_BIOPAGE_QR_SIZE` | `280` | Default QR size in pixels |
| `LARAVEL_BIOPAGE_QR_MARGIN` | `2` | Default QR margin in modules |
| `LARAVEL_BIOPAGE_QR_ERROR_CORRECTION` | `M` | QR error correction (`L`, `M`, `Q`, `H`) |
| `LARAVEL_BIOPAGE_QR_STYLE` | `square` | QR module style (`square`, `dot`, `round`) |
| `LARAVEL_BIOPAGE_QR_EYE_STYLE` | `square` | QR eye style (`square`, `circle`, `rounded`) |
| `LARAVEL_BIOPAGE_QR_COLOR` | `None` | Optional QR foreground color |
| `LARAVEL_BIOPAGE_QR_BACKGROUND_COLOR` | `#ffffff` | QR background color |
| `LARAVEL_BIOPAGE_ALLOW_CUSTOM_SCRIPTS` | `false` | Allow rendering `PixelProvider::Custom` scripts |
| `LARAVEL_BIOPAGE_CACHE_ENABLED` | `true` | Enable cache-first handle resolution |
| `LARAVEL_BIOPAGE_CACHE_STORE` | `None` | Optional named cache store |
| `LARAVEL_BIOPAGE_CACHE_PREFIX` | `laravel-biopage:handle:` | Cache key prefix |
| `LARAVEL_BIOPAGE_CACHE_TTL` | `86400` | Cache TTL in seconds |
| `LARAVEL_BIOPAGE_QR_QUERY_PARAM` | `src` | Query parameter name for QR attribution |
| `LARAVEL_BIOPAGE_QR_QUERY_VALUE` | `qr` | Query parameter value marking `is_qr_scan = true` |
| `LARAVEL_BIOPAGE_IP_HASH_SALT` | `APP_KEY` / fallback | Base HMAC-SHA256 salt for monthly rotating IP hashes |
| `LARAVEL_BIOPAGE_GEO_DRIVER` | `cloudflare` | GeoIP driver (`cloudflare`, `maxmind`, `null`) |
| `LARAVEL_BIOPAGE_MAXMIND_DATABASE_PATH` | `None` | Path to MaxMind `.mmdb` City database |

---

## License

MIT License — see [LICENSE](LICENSE).
