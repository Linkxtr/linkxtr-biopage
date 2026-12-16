use std::collections::{BTreeMap, HashMap, HashSet};

use linkxtr_links::models::LinkClick;
use linkxtr_links::store::LinkStore;

use crate::enums::BlockType;
use crate::error::BioPageError;
use crate::models::{
    BioPage, BioPageAnalyticsSummary, BioPageView, BlockClickBreakdownRow, CountryBlockMatrixRow,
    CountryViewsBreakdownRow, DailyBioViewsPoint, DeviceViewsBreakdownRow, ReferrerBreakdownRow,
};
use crate::store::ViewAnalyticsFilter;
use crate::store::memory::{InMemoryBioPageStore, MemoryBiopageState};

impl InMemoryBioPageStore {
    pub(crate) fn compute_summary(
        &self,
        page: &BioPage,
        filter: &ViewAnalyticsFilter,
    ) -> Result<BioPageAnalyticsSummary, BioPageError> {
        let state = self
            .state
            .read()
            .map_err(|e| BioPageError::Storage(format!("read lock poisoned: {e}")))?;

        let views = filtered_views(&state, filter);
        let mut visitors = HashSet::new();
        let mut qr_scans = 0_u64;
        let mut bot_views = 0_u64;
        for v in &views {
            visitors.insert(v.ip_hash.as_str());
            if v.is_qr_scan {
                qr_scans += 1;
            }
            if v.is_robot {
                bot_views += 1;
            }
        }

        let link_ids = page_link_ids(&state, filter.bio_page_id);
        let total_clicks = filtered_clicks(&state, &link_ids, filter).len() as u64;
        let total_views = views.len() as u64;

        Ok(BioPageAnalyticsSummary {
            bio_page_id: page.id,
            handle: page.handle.clone(),
            total_views,
            unique_visitors: visitors.len() as u64,
            qr_scans,
            human_views: total_views.saturating_sub(bot_views),
            bot_views,
            total_block_clicks: total_clicks,
            click_through_rate: round_ctr(total_clicks, total_views),
        })
    }

    pub(crate) fn compute_views_per_day(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<DailyBioViewsPoint>, BioPageError> {
        let state = self
            .state
            .read()
            .map_err(|e| BioPageError::Storage(format!("read lock poisoned: {e}")))?;
        let mut grouped: BTreeMap<String, (u64, HashSet<String>, u64)> = BTreeMap::new();

        for view in filtered_views(&state, filter) {
            let day = view.created_at.format("%Y-%m-%d").to_string();
            let entry = grouped.entry(day).or_default();
            entry.0 += 1;
            entry.1.insert(view.ip_hash.clone());
            if view.is_qr_scan {
                entry.2 += 1;
            }
        }

        Ok(grouped
            .into_iter()
            .map(|(date, (total, visitors, qr))| DailyBioViewsPoint {
                date,
                total_views: total,
                unique_visitors: visitors.len() as u64,
                qr_scans: qr,
            })
            .collect())
    }

    pub(crate) fn compute_views_by_country(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<CountryViewsBreakdownRow>, BioPageError> {
        let rows = self.grouped_breakdown(filter, |v| {
            v.country_code
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or("UNKNOWN")
                .to_owned()
        })?;
        Ok(rows
            .into_iter()
            .map(
                |(country_code, total_views, unique_visitors)| CountryViewsBreakdownRow {
                    country_code,
                    total_views,
                    unique_visitors,
                },
            )
            .collect())
    }

    pub(crate) fn compute_views_by_device(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<DeviceViewsBreakdownRow>, BioPageError> {
        let rows = self.grouped_breakdown(filter, |v| v.device_type.as_str().to_owned())?;
        Ok(rows
            .into_iter()
            .map(
                |(device_type, total_views, unique_visitors)| DeviceViewsBreakdownRow {
                    device_type,
                    total_views,
                    unique_visitors,
                },
            )
            .collect())
    }

    pub(crate) fn compute_top_referrers(
        &self,
        filter: &ViewAnalyticsFilter,
        limit: usize,
    ) -> Result<Vec<ReferrerBreakdownRow>, BioPageError> {
        let mut rows = self.grouped_breakdown(filter, |v| {
            v.referrer_domain
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or("DIRECT")
                .to_owned()
        })?;
        rows.truncate(limit);
        Ok(rows
            .into_iter()
            .map(
                |(referrer_domain, total_views, unique_visitors)| ReferrerBreakdownRow {
                    referrer_domain,
                    total_views,
                    unique_visitors,
                },
            )
            .collect())
    }

    pub(crate) fn compute_block_click_breakdown(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<BlockClickBreakdownRow>, BioPageError> {
        let state = self
            .state
            .read()
            .map_err(|e| BioPageError::Storage(format!("read lock poisoned: {e}")))?;

        let total_views = filtered_views(&state, filter).len() as u64;
        let mut blocks: Vec<_> = state
            .blocks
            .values()
            .filter(|b| {
                b.bio_page_id == filter.bio_page_id
                    && (b.block_type == BlockType::Link || b.link_id.is_some())
            })
            .collect();
        blocks.sort_by_key(|b| (b.sort_order, b.id));

        let link_ids: HashSet<i64> = blocks.iter().filter_map(|b| b.link_id).collect();
        let mut per_link: HashMap<i64, (u64, HashSet<String>, u64)> = HashMap::new();
        for click in filtered_clicks(&state, &link_ids, filter) {
            let entry = per_link.entry(click.link_id).or_default();
            entry.0 += 1;
            entry.1.insert(click.ip_hash.clone());
            if click.is_qr_scan {
                entry.2 += 1;
            }
        }

        let mut rows = Vec::with_capacity(blocks.len());
        for block in blocks {
            let link_slug = match block.link_id {
                Some(lid) => self.links.find_link_by_id(lid)?.map(|l| l.slug),
                None => None,
            };
            let stats = block.link_id.and_then(|lid| per_link.get(&lid));
            let total_clicks = stats.map_or(0, |s| s.0);
            rows.push(BlockClickBreakdownRow {
                block_id: block.id,
                block_uuid: block.uuid.clone(),
                block_type: block.block_type.as_str().to_owned(),
                label: block.label.clone(),
                url: block.url.clone(),
                link_id: block.link_id,
                link_slug,
                total_clicks,
                unique_visitors: stats.map_or(0, |s| s.1.len() as u64),
                qr_scans: stats.map_or(0, |s| s.2),
                ctr_percentage: round_ctr(total_clicks, total_views),
            });
        }
        Ok(rows)
    }

    pub(crate) fn compute_country_by_block_matrix(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<CountryBlockMatrixRow>, BioPageError> {
        let state = self
            .state
            .read()
            .map_err(|e| BioPageError::Storage(format!("read lock poisoned: {e}")))?;

        let blocks_by_link: HashMap<i64, (i64, Option<String>, Option<String>)> = state
            .blocks
            .values()
            .filter(|b| b.bio_page_id == filter.bio_page_id)
            .filter_map(|b| {
                b.link_id.map(|lid| {
                    let slug = self
                        .links
                        .find_link_by_id(lid)
                        .ok()
                        .flatten()
                        .map(|l| l.slug);
                    (lid, (b.id, b.label.clone(), slug))
                })
            })
            .collect();

        struct MatrixEntry {
            label: Option<String>,
            link_slug: Option<String>,
            total_clicks: u64,
            visitors: HashSet<String>,
        }

        let link_ids: HashSet<i64> = blocks_by_link.keys().copied().collect();
        let mut grouped: HashMap<(String, i64), MatrixEntry> = HashMap::new();

        for click in filtered_clicks(&state, &link_ids, filter) {
            if let Some((block_id, label, slug)) = blocks_by_link.get(&click.link_id) {
                let country = click
                    .country_code
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("UNKNOWN")
                    .to_owned();
                let entry = grouped
                    .entry((country, *block_id))
                    .or_insert_with(|| MatrixEntry {
                        label: label.clone(),
                        link_slug: slug.clone(),
                        total_clicks: 0,
                        visitors: HashSet::new(),
                    });
                entry.total_clicks += 1;
                entry.visitors.insert(click.ip_hash.clone());
            }
        }

        let mut rows: Vec<CountryBlockMatrixRow> = grouped
            .into_iter()
            .map(|((country_code, block_id), entry)| CountryBlockMatrixRow {
                country_code,
                block_id,
                label: entry.label,
                link_slug: entry.link_slug,
                total_clicks: entry.total_clicks,
                unique_visitors: entry.visitors.len() as u64,
            })
            .collect();
        rows.sort_by(|a, b| {
            b.total_clicks
                .cmp(&a.total_clicks)
                .then_with(|| a.block_id.cmp(&b.block_id))
                .then_with(|| a.country_code.cmp(&b.country_code))
        });
        Ok(rows)
    }

    fn grouped_breakdown<F>(
        &self,
        filter: &ViewAnalyticsFilter,
        key_fn: F,
    ) -> Result<Vec<(String, u64, u64)>, BioPageError>
    where
        F: Fn(&BioPageView) -> String,
    {
        let state = self
            .state
            .read()
            .map_err(|e| BioPageError::Storage(format!("read lock poisoned: {e}")))?;

        let mut grouped: HashMap<String, (u64, HashSet<String>)> = HashMap::new();
        for view in filtered_views(&state, filter) {
            let key = key_fn(view);
            let entry = grouped.entry(key).or_default();
            entry.0 += 1;
            entry.1.insert(view.ip_hash.clone());
        }

        let mut rows: Vec<(String, u64, u64)> = grouped
            .into_iter()
            .map(|(k, (total, visitors))| (k, total, visitors.len() as u64))
            .collect();
        rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        Ok(rows)
    }
}

fn filtered_views<'a>(
    state: &'a MemoryBiopageState,
    filter: &ViewAnalyticsFilter,
) -> Vec<&'a BioPageView> {
    let scoped = filter.tenant_id.as_deref().filter(|t| !t.is_empty());
    state
        .views
        .iter()
        .filter(|v| {
            v.bio_page_id == filter.bio_page_id
                && filter.from.is_none_or(|from| v.created_at >= from)
                && filter.to.is_none_or(|to| v.created_at <= to)
                && scoped.is_none_or(|t| v.tenant_id.as_deref() == Some(t))
        })
        .collect()
}

fn page_link_ids(state: &MemoryBiopageState, page_id: i64) -> HashSet<i64> {
    state
        .blocks
        .values()
        .filter(|b| b.bio_page_id == page_id)
        .filter_map(|b| b.link_id)
        .collect()
}

fn filtered_clicks<'a>(
    state: &'a MemoryBiopageState,
    link_ids: &HashSet<i64>,
    filter: &ViewAnalyticsFilter,
) -> Vec<&'a LinkClick> {
    if link_ids.is_empty() {
        return Vec::new();
    }
    let scoped = filter.tenant_id.as_deref().filter(|t| !t.is_empty());
    state
        .clicks
        .iter()
        .filter(|c| {
            link_ids.contains(&c.link_id)
                && filter.from.is_none_or(|from| c.created_at >= from)
                && filter.to.is_none_or(|to| c.created_at <= to)
                && scoped.is_none_or(|t| c.tenant_id.as_deref() == Some(t))
        })
        .collect()
}

pub(crate) fn round_ctr(clicks: u64, views: u64) -> f64 {
    if views == 0 {
        return 0.0;
    }
    let raw = (clicks as f64 / views as f64) * 100.0;
    (raw * 100.0).round() / 100.0
}
