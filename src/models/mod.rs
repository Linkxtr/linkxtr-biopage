//! Persistent domain entities, cacheable projections, and analytics DTOs (`SPEC.md` §1 & §7).

/// Analytics aggregation DTOs (`SPEC.md` §7).
pub mod analytics;
/// Bio block entities and creation/update inputs.
pub mod block;
/// Cacheable projection DTOs (`CachedBioPage`, `CachedBioBlock`).
pub mod dtos;
/// Bio page entities and creation/update inputs.
pub mod page;
/// Bio page view event entities and insertion payloads.
pub mod view;

pub use analytics::{
    BioPageAnalyticsSummary, BlockClickBreakdownRow, CountryBlockMatrixRow,
    CountryViewsBreakdownRow, DailyBioViewsPoint, DeviceViewsBreakdownRow, ReferrerBreakdownRow,
};
pub use block::{BioBlock, BioBlockUpdate, NewBioBlock};
pub use dtos::{CachedBioBlock, CachedBioPage};
pub use page::{BioPage, BioPageUpdate, NewBioPage};
pub use view::{BioPageView, NewBioPageView};
