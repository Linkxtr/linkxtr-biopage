use std::collections::HashMap;

use chrono::SecondsFormat;
use rusqlite::{OptionalExtension, params_from_iter};

use linkxtr_links::store::SqlParam;

use crate::enums::BlockType;
use crate::error::BioPageError;
use crate::models::{
    BioPage, BioPageAnalyticsSummary, BlockClickBreakdownRow, CountryBlockMatrixRow,
    CountryViewsBreakdownRow, DailyBioViewsPoint, DeviceViewsBreakdownRow, ReferrerBreakdownRow,
};
use crate::store::memory_analytics::round_ctr;
use crate::store::sqlite::SqliteBioPageStore;
use crate::store::sqlite_rows::{decode_block, to_rusqlite_values};
use crate::store::{BioPageStore, ViewAnalyticsFilter};

impl SqliteBioPageStore {
    pub(crate) fn sqlite_analytics_summary(
        &self,
        page: &BioPage,
        filter: &ViewAnalyticsFilter,
    ) -> Result<BioPageAnalyticsSummary, BioPageError> {
        let (total_views, unique_visitors, qr_scans, bot_views) =
            self.sqlite_view_summary_counts(filter)?;

        let blocks = self.list_blocks_for_page(filter.bio_page_id)?;
        let link_ids: Vec<i64> = blocks.into_iter().filter_map(|b| b.link_id).collect();
        let total_block_clicks = self.sqlite_total_clicks_for_links(&link_ids, filter)?;

        Ok(BioPageAnalyticsSummary {
            bio_page_id: page.id,
            handle: page.handle.clone(),
            total_views,
            unique_visitors,
            qr_scans,
            human_views: total_views.saturating_sub(bot_views),
            bot_views,
            total_block_clicks,
            click_through_rate: round_ctr(total_block_clicks, total_views),
        })
    }

    pub(crate) fn sqlite_views_per_day(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<DailyBioViewsPoint>, BioPageError> {
        let conn = self.lock_conn()?;
        let stmt = self.qb.views_per_day(filter);
        let values = to_rusqlite_values(&stmt.params)?;
        let mut prepared = conn
            .prepare(&stmt.sql)
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        let rows = prepared
            .query_map(params_from_iter(values), |row| {
                Ok(DailyBioViewsPoint {
                    date: row.get("day")?,
                    total_views: u64::try_from(row.get::<_, i64>("total_views")?).unwrap_or(0),
                    unique_visitors: u64::try_from(row.get::<_, i64>("unique_visitors")?)
                        .unwrap_or(0),
                    qr_scans: u64::try_from(row.get::<_, i64>("qr_scans")?).unwrap_or(0),
                })
            })
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| BioPageError::Storage(e.to_string()))
    }

    pub(crate) fn sqlite_views_by_country(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<CountryViewsBreakdownRow>, BioPageError> {
        let stmt = self.qb.views_by_country(filter);
        let rows = self.run_grouped_view_query(&stmt)?;
        Ok(rows
            .into_iter()
            .map(
                |(raw, total_views, unique_visitors)| CountryViewsBreakdownRow {
                    country_code: raw
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "UNKNOWN".to_owned()),
                    total_views,
                    unique_visitors,
                },
            )
            .collect())
    }

    pub(crate) fn sqlite_views_by_device(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<DeviceViewsBreakdownRow>, BioPageError> {
        let stmt = self.qb.views_by_device(filter);
        let rows = self.run_grouped_view_query(&stmt)?;
        Ok(rows
            .into_iter()
            .map(
                |(raw, total_views, unique_visitors)| DeviceViewsBreakdownRow {
                    device_type: raw.unwrap_or_else(|| "other".to_owned()),
                    total_views,
                    unique_visitors,
                },
            )
            .collect())
    }

    pub(crate) fn sqlite_top_referrers(
        &self,
        filter: &ViewAnalyticsFilter,
        limit: usize,
    ) -> Result<Vec<ReferrerBreakdownRow>, BioPageError> {
        let stmt = self.qb.top_referrers(filter, limit);
        let rows = self.run_grouped_view_query(&stmt)?;
        Ok(rows
            .into_iter()
            .map(|(raw, total_views, unique_visitors)| ReferrerBreakdownRow {
                referrer_domain: raw
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "DIRECT".to_owned()),
                total_views,
                unique_visitors,
            })
            .collect())
    }

    pub(crate) fn sqlite_block_click_breakdown(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<BlockClickBreakdownRow>, BioPageError> {
        let (total_views, _, _, _) = self.sqlite_view_summary_counts(filter)?;
        let conn = self.lock_conn()?;

        let blocks_sql = format!(
            "SELECT * FROM \"{}\" WHERE bio_page_id = ? AND (type = 'link' OR link_id IS NOT NULL) ORDER BY sort_order ASC, id ASC",
            self.tables.bio_blocks
        );
        let mut prepared = conn
            .prepare(&blocks_sql)
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        let blocks: Vec<_> = prepared
            .query_map([filter.bio_page_id], decode_block)
            .map_err(|e| BioPageError::Storage(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| BioPageError::Storage(e.to_string()))?;

        let link_ids: Vec<i64> = blocks.iter().filter_map(|b| b.link_id).collect();
        let slug_sql = format!(
            "SELECT slug FROM \"{}\" WHERE id = ? AND deleted_at IS NULL",
            self.links_tables.links
        );
        drop(prepared);
        let click_stats = self.query_click_stats_by_link(&conn, &link_ids, filter)?;

        let mut rows = Vec::with_capacity(blocks.len());
        for block in blocks {
            let link_slug = match block.link_id {
                Some(lid) => conn
                    .query_row(&slug_sql, [lid], |r| r.get::<_, String>(0))
                    .optional()
                    .map_err(|e| BioPageError::Storage(e.to_string()))?,
                None => None,
            };
            let stats = block
                .link_id
                .and_then(|lid| click_stats.get(&lid))
                .copied()
                .unwrap_or((0, 0, 0));
            rows.push(BlockClickBreakdownRow {
                block_id: block.id,
                block_uuid: block.uuid,
                block_type: block.block_type.as_str().to_owned(),
                label: block.label,
                url: block.url,
                link_id: block.link_id,
                link_slug,
                total_clicks: stats.0,
                unique_visitors: stats.1,
                qr_scans: stats.2,
                ctr_percentage: round_ctr(stats.0, total_views),
            });
        }
        let _ = BlockType::Link;
        Ok(rows)
    }

    pub(crate) fn sqlite_country_by_block_matrix(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<CountryBlockMatrixRow>, BioPageError> {
        let conn = self.lock_conn()?;
        let stmt = self.qb.country_by_block_matrix(filter);
        let values = to_rusqlite_values(&stmt.params)?;
        let mut prepared = conn
            .prepare(&stmt.sql)
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        let rows = prepared
            .query_map(params_from_iter(values), |row| {
                let raw_country: Option<String> = row.get("country_code")?;
                Ok(CountryBlockMatrixRow {
                    country_code: raw_country
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "UNKNOWN".to_owned()),
                    block_id: row.get("block_id")?,
                    label: row.get("label")?,
                    link_slug: row.get("link_slug")?,
                    total_clicks: u64::try_from(row.get::<_, i64>("total_clicks")?).unwrap_or(0),
                    unique_visitors: u64::try_from(row.get::<_, i64>("unique_visitors")?)
                        .unwrap_or(0),
                })
            })
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| BioPageError::Storage(e.to_string()))
    }

    fn sqlite_view_summary_counts(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<(u64, u64, u64, u64), BioPageError> {
        let conn = self.lock_conn()?;
        let mut params = Vec::new();
        let mut where_sql = String::new();
        self.qb
            .append_view_filters(&mut where_sql, &mut params, filter, None);

        let sql = format!(
            "SELECT COUNT(*) AS total_views, \
                    COUNT(DISTINCT ip_hash) AS unique_visitors, \
                    COALESCE(SUM(CASE WHEN is_qr_scan = 1 THEN 1 ELSE 0 END), 0) AS qr_scans, \
                    COALESCE(SUM(CASE WHEN is_robot = 1 THEN 1 ELSE 0 END), 0) AS bot_views \
             FROM \"{}\" WHERE {where_sql}",
            self.tables.bio_page_views
        );
        let values = to_rusqlite_values(&params)?;
        conn.query_row(&sql, params_from_iter(values), |row| {
            Ok((
                u64::try_from(row.get::<_, i64>("total_views")?).unwrap_or(0),
                u64::try_from(row.get::<_, i64>("unique_visitors")?).unwrap_or(0),
                u64::try_from(row.get::<_, i64>("qr_scans")?).unwrap_or(0),
                u64::try_from(row.get::<_, i64>("bot_views")?).unwrap_or(0),
            ))
        })
        .map_err(|e| BioPageError::Storage(e.to_string()))
    }

    fn sqlite_total_clicks_for_links(
        &self,
        link_ids: &[i64],
        filter: &ViewAnalyticsFilter,
    ) -> Result<u64, BioPageError> {
        if link_ids.is_empty() {
            return Ok(0);
        }
        let conn = self.lock_conn()?;
        let stats = self.query_click_stats_by_link(&conn, link_ids, filter)?;
        Ok(stats.values().map(|s| s.0).sum())
    }

    fn query_click_stats_by_link(
        &self,
        conn: &rusqlite::Connection,
        link_ids: &[i64],
        filter: &ViewAnalyticsFilter,
    ) -> Result<HashMap<i64, (u64, u64, u64)>, BioPageError> {
        if link_ids.is_empty() {
            return Ok(HashMap::new());
        }

        let placeholders: Vec<&str> = link_ids.iter().map(|_| "?").collect();
        let mut params: Vec<SqlParam> = link_ids.iter().copied().map(SqlParam::Int).collect();
        let mut sql = format!(
            "SELECT link_id, COUNT(*) AS total_clicks, COUNT(DISTINCT ip_hash) AS unique_visitors, \
                    COALESCE(SUM(CASE WHEN is_qr_scan = 1 THEN 1 ELSE 0 END), 0) AS qr_scans \
             FROM \"{}\" WHERE link_id IN ({})",
            self.links_tables.link_clicks,
            placeholders.join(", ")
        );
        append_click_filters(&mut sql, &mut params, filter, &self.tenancy_column);
        sql.push_str(" GROUP BY link_id");

        let values = to_rusqlite_values(&params)?;
        let mut prepared = conn
            .prepare(&sql)
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        let rows = prepared
            .query_map(params_from_iter(values), |row| {
                Ok((
                    row.get::<_, i64>("link_id")?,
                    (
                        u64::try_from(row.get::<_, i64>("total_clicks")?).unwrap_or(0),
                        u64::try_from(row.get::<_, i64>("unique_visitors")?).unwrap_or(0),
                        u64::try_from(row.get::<_, i64>("qr_scans")?).unwrap_or(0),
                    ),
                ))
            })
            .map_err(|e| BioPageError::Storage(e.to_string()))?;

        let mut map = HashMap::new();
        for row in rows {
            let (lid, stats) = row.map_err(|e| BioPageError::Storage(e.to_string()))?;
            map.insert(lid, stats);
        }
        Ok(map)
    }

    fn run_grouped_view_query(
        &self,
        stmt: &linkxtr_links::store::SqlStatement,
    ) -> Result<Vec<(Option<String>, u64, u64)>, BioPageError> {
        let conn = self.lock_conn()?;
        let values = to_rusqlite_values(&stmt.params)?;
        let mut prepared = conn
            .prepare(&stmt.sql)
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        let rows = prepared
            .query_map(params_from_iter(values), |row| {
                Ok((
                    row.get::<_, Option<String>>("group_key")?,
                    u64::try_from(row.get::<_, i64>("total_views")?).unwrap_or(0),
                    u64::try_from(row.get::<_, i64>("unique_visitors")?).unwrap_or(0),
                ))
            })
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| BioPageError::Storage(e.to_string()))
    }
}

fn append_click_filters(
    sql: &mut String,
    params: &mut Vec<SqlParam>,
    filter: &ViewAnalyticsFilter,
    tenancy_column: &str,
) {
    if let Some(from) = filter.from {
        params.push(SqlParam::Text(
            from.to_rfc3339_opts(SecondsFormat::Micros, true),
        ));
        sql.push_str(" AND created_at >= ?");
    }
    if let Some(to) = filter.to {
        params.push(SqlParam::Text(
            to.to_rfc3339_opts(SecondsFormat::Micros, true),
        ));
        sql.push_str(" AND created_at <= ?");
    }
    if let Some(ref tenant) = filter.tenant_id
        && !tenant.is_empty()
    {
        params.push(SqlParam::Text(tenant.clone()));
        sql.push_str(&format!(" AND \"{tenancy_column}\" = ?"));
    }
}
