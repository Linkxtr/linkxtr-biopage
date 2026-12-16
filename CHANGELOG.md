# Changelog

All notable changes to `linkxtr-biopage` will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-16

### Added
- Full `SPEC.md` domain enums (`BioPageStatus`, `ThemeMode`, `BlockType`, `SocialPlatform`), typed `BioPageError`, and cross-runtime DTOs (`CachedBioPage`, `CachedBioBlock`, `BioPageAnalyticsSummary`, `DailyBioViewsPoint`, `CountryViewsBreakdownRow`, `DeviceViewsBreakdownRow`, `ReferrerBreakdownRow`, `BlockClickBreakdownRow`, `CountryBlockMatrixRow`).
- Strict validators (`HandleValidator`, `ThemeValidator`, `SafeUrlValidator`, `BlockPayloadValidator`, `BlockValidator`) enforcing handle format/reserved blocklist, `#RRGGBB` theme rules, XSS-safe URL schemes, all 7 block contracts, and schedule windows.
- `InMemoryBioPageStore` (bridged with `linkxtr-links` `InMemoryStore`), multi-dialect `BioPageSqlSchema` & `BioPageSqlQueryBuilder` (`Sqlite`, `Mysql`, `MariaDb`, `Postgres`, `SqlServer`), and bundled `SqliteBioPageStore`.
- `BioBlockLinkSynchronizer` composing `linkxtr-links` (`bp-{ulid}` auto short links, pixel & campaign propagation) and `BioPageQrGenerator` composing `linkxtr-qrcode` (SVG & Base64 Data URI).
- Single-`primary_color` Light/Dark/System HTML renderer (`render_biopage_html`), `SocialIconRenderer` (`13` inline SVGs + location pin), OpenGraph metadata, and XSS-safe `PixelScriptRenderer` integration.
- `BioPageResolutionEngine`, `ViewWorker`, `BioPageAnalytics` (all 7 funnel & breakdown queries), `BioPageManager`, Axum `biopage_router`, and `BiopageServiceProvider` for `laravel-rust`.
