//! Real SQLite persistence backend powered by `rusqlite` (`bundled`) and [`BioPageSqlSchema`].

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use uuid::Uuid;

use linkxtr_links::models::PixelPayload;
use linkxtr_links::store::{SqlDialect, SqlSchema as LinksSqlSchema};

use crate::config::{BiopageConfig, BiopageTableNames, LinksTableNames, ThemeDefaults};
use crate::error::BioPageError;
use crate::models::{
    BioBlock, BioBlockUpdate, BioPage, BioPageAnalyticsSummary, BioPageUpdate, BioPageView,
    BlockClickBreakdownRow, CachedBioBlock, CachedBioPage, CountryBlockMatrixRow,
    CountryViewsBreakdownRow, DailyBioViewsPoint, DeviceViewsBreakdownRow, NewBioBlock, NewBioPage,
    NewBioPageView, ReferrerBreakdownRow,
};
use crate::store::sqlite_rows::{
    decode_block, decode_page, decode_pixel_payload, fmt_dt, map_sqlite_err, to_rusqlite_values,
};
use crate::store::{BioPageSqlQueryBuilder, BioPageSqlSchema, BioPageStore, ViewAnalyticsFilter};

/// Thread-safe SQLite implementation of [`BioPageStore`] backed by `rusqlite`.
pub struct SqliteBioPageStore {
    pub(crate) conn: Mutex<Connection>,
    pub(crate) tables: BiopageTableNames,
    pub(crate) links_tables: LinksTableNames,
    pub(crate) tenancy_column: String,
    pub(crate) qb: BioPageSqlQueryBuilder,
}

impl std::fmt::Debug for SqliteBioPageStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SqliteBioPageStore")
            .field("tables", &self.tables)
            .field("tenancy_column", &self.tenancy_column)
            .finish_non_exhaustive()
    }
}

impl SqliteBioPageStore {
    /// Opens an in-memory SQLite database and runs both `linkxtr-links` and `linkxtr-biopage` schemas.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] if SQLite initialization or migration fails.
    pub fn in_memory() -> Result<Self, BioPageError> {
        let conn =
            Connection::open_in_memory().map_err(|e| BioPageError::Storage(e.to_string()))?;
        Self::from_connection(conn, &BiopageConfig::default())
    }

    /// Opens or creates a file-backed SQLite database and runs migrations.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] if opening or migrating the database fails.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, BioPageError> {
        Self::open_with_config(path, &BiopageConfig::default())
    }

    /// Opens or creates a file-backed SQLite database using custom `config` table/tenancy names.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Storage`] if opening or migrating the database fails.
    pub fn open_with_config(
        path: impl AsRef<Path>,
        config: &BiopageConfig,
    ) -> Result<Self, BioPageError> {
        let conn = Connection::open(path).map_err(|e| BioPageError::Storage(e.to_string()))?;
        Self::from_connection(conn, config)
    }

    fn from_connection(conn: Connection, config: &BiopageConfig) -> Result<Self, BioPageError> {
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;")
            .map_err(|e| BioPageError::Storage(e.to_string()))?;

        let links_schema = LinksSqlSchema::new(
            SqlDialect::Sqlite,
            config.links_table_names.clone(),
            &config.tenancy.column,
        );
        for stmt in links_schema.up_statements() {
            conn.execute(&stmt, [])
                .map_err(|e| BioPageError::Storage(format!("links migration failed: {e}")))?;
        }

        let schema = BioPageSqlSchema::new(
            SqlDialect::Sqlite,
            config.table_names.clone(),
            config.links_table_names.clone(),
            &config.tenancy.column,
        );
        for stmt in schema.up_statements() {
            conn.execute(&stmt, [])
                .map_err(|e| BioPageError::Storage(format!("biopage migration failed: {e}")))?;
        }

        let qb = BioPageSqlQueryBuilder::new(
            SqlDialect::Sqlite,
            config.table_names.clone(),
            config.links_table_names.clone(),
            &config.tenancy.column,
        );

        Ok(Self {
            conn: Mutex::new(conn),
            tables: config.table_names.clone(),
            links_tables: config.links_table_names.clone(),
            tenancy_column: config.tenancy.column.clone(),
            qb,
        })
    }

    pub(crate) fn lock_conn(&self) -> Result<MutexGuard<'_, Connection>, BioPageError> {
        self.conn
            .lock()
            .map_err(|e| BioPageError::Storage(format!("sqlite mutex poisoned: {e}")))
    }
}

impl BioPageStore for SqliteBioPageStore {
    fn create_page(&self, input: NewBioPage, pixel_ids: &[i64]) -> Result<BioPage, BioPageError> {
        let mut conn = self.lock_conn()?;
        let tx = conn
            .transaction()
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        let uuid = Uuid::new_v4().to_string();
        let now = fmt_dt(Utc::now());
        let theme_json = input
            .theme
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        let qr_json = input
            .qr_options
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| BioPageError::Storage(e.to_string()))?;

        let sql = format!(
            "INSERT INTO \"{}\" (uuid, \"{}\", owner_type, owner_id, campaign_id, handle, display_name, bio, avatar_url, seo_title, seo_description, theme, qr_options, status, views_count, created_by, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?, ?)",
            self.tables.bio_pages, self.tenancy_column
        );
        tx.execute(
            &sql,
            params![
                uuid,
                input.tenant_id,
                input.owner_type,
                input.owner_id,
                input.campaign_id,
                input.handle,
                input.display_name,
                input.bio,
                input.avatar_url,
                input.seo_title,
                input.seo_description,
                theme_json,
                qr_json,
                input.status.as_str(),
                input.created_by.and_then(|v| i64::try_from(v).ok()),
                now,
                now,
            ],
        )
        .map_err(|e| map_sqlite_err(e, Some(&input.handle)))?;

        let id = tx.last_insert_rowid();
        if !pixel_ids.is_empty() {
            sync_pivot(&tx, &self.tables.bio_page_pixel, id, pixel_ids, &now)?;
        }
        tx.commit()
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        drop(conn);
        self.find_page_by_id(id)?
            .ok_or_else(|| BioPageError::Storage("inserted bio page missing".to_owned()))
    }

    fn update_page(
        &self,
        id: i64,
        update: BioPageUpdate,
        pixel_ids: Option<&[i64]>,
    ) -> Result<BioPage, BioPageError> {
        let mut page = self
            .find_page_by_id(id)?
            .ok_or_else(|| BioPageError::NotFound(format!("id:{id}")))?;

        let handle_for_err = update.handle.clone();
        if let Some(v) = update.tenant_id {
            page.tenant_id = v;
        }
        if let Some(v) = update.campaign_id {
            page.campaign_id = v;
        }
        if let Some(v) = update.handle {
            page.handle = v;
        }
        if let Some(v) = update.display_name {
            page.display_name = v;
        }
        if let Some(v) = update.bio {
            page.bio = v;
        }
        if let Some(v) = update.avatar_url {
            page.avatar_url = v;
        }
        if let Some(v) = update.seo_title {
            page.seo_title = v;
        }
        if let Some(v) = update.seo_description {
            page.seo_description = v;
        }
        if let Some(v) = update.theme {
            page.theme = v;
        }
        if let Some(v) = update.qr_options {
            page.qr_options = v;
        }
        if let Some(v) = update.status {
            page.status = v;
        }

        let now = fmt_dt(Utc::now());
        let theme_json = page
            .theme
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        let qr_json = page
            .qr_options
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| BioPageError::Storage(e.to_string()))?;

        let mut conn = self.lock_conn()?;
        let tx = conn
            .transaction()
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        let sql = format!(
            "UPDATE \"{}\" SET \"{}\" = ?, campaign_id = ?, handle = ?, display_name = ?, bio = ?, avatar_url = ?, seo_title = ?, seo_description = ?, theme = ?, qr_options = ?, status = ?, updated_at = ? \
             WHERE id = ? AND deleted_at IS NULL",
            self.tables.bio_pages, self.tenancy_column
        );
        tx.execute(
            &sql,
            params![
                page.tenant_id,
                page.campaign_id,
                page.handle,
                page.display_name,
                page.bio,
                page.avatar_url,
                page.seo_title,
                page.seo_description,
                theme_json,
                qr_json,
                page.status.as_str(),
                now,
                id,
            ],
        )
        .map_err(|e| map_sqlite_err(e, handle_for_err.as_deref()))?;

        if let Some(ids) = pixel_ids {
            sync_pivot(&tx, &self.tables.bio_page_pixel, id, ids, &now)?;
        }
        tx.commit()
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        drop(conn);
        self.find_page_by_id(id)?
            .ok_or_else(|| BioPageError::NotFound(format!("id:{id}")))
    }

    fn soft_delete_page(&self, id: i64) -> Result<bool, BioPageError> {
        let conn = self.lock_conn()?;
        let now = fmt_dt(Utc::now());
        let sql = format!(
            "UPDATE \"{}\" SET deleted_at = ?, updated_at = ? WHERE id = ? AND deleted_at IS NULL",
            self.tables.bio_pages
        );
        let affected = conn
            .execute(&sql, params![now, now, id])
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        Ok(affected > 0)
    }

    fn find_page_by_id(&self, id: i64) -> Result<Option<BioPage>, BioPageError> {
        let conn = self.lock_conn()?;
        let sql = format!(
            "SELECT * FROM \"{}\" WHERE id = ? AND deleted_at IS NULL",
            self.tables.bio_pages
        );
        conn.query_row(&sql, [id], |row| decode_page(row, &self.tenancy_column))
            .optional()
            .map_err(|e| BioPageError::Storage(e.to_string()))
    }

    fn find_page_by_handle(
        &self,
        handle: &str,
        tenant_id: Option<&str>,
    ) -> Result<Option<BioPage>, BioPageError> {
        let conn = self.lock_conn()?;
        let stmt = self.qb.find_page_by_handle(handle, tenant_id);
        let values = to_rusqlite_values(&stmt.params)?;
        conn.query_row(&stmt.sql, params_from_iter(values), |row| {
            decode_page(row, &self.tenancy_column)
        })
        .optional()
        .map_err(|e| BioPageError::Storage(e.to_string()))
    }

    fn sync_pixels(&self, page_id: i64, pixel_ids: &[i64]) -> Result<(), BioPageError> {
        if self.find_page_by_id(page_id)?.is_none() {
            return Err(BioPageError::NotFound(format!("id:{page_id}")));
        }
        let mut conn = self.lock_conn()?;
        let tx = conn
            .transaction()
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        let now = fmt_dt(Utc::now());
        sync_pivot(&tx, &self.tables.bio_page_pixel, page_id, pixel_ids, &now)?;
        tx.commit()
            .map_err(|e| BioPageError::Storage(e.to_string()))
    }

    fn list_pixel_ids_for_page(&self, page_id: i64) -> Result<Vec<i64>, BioPageError> {
        let conn = self.lock_conn()?;
        let sql = format!(
            "SELECT link_pixel_id FROM \"{}\" WHERE bio_page_id = ? ORDER BY id ASC",
            self.tables.bio_page_pixel
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([page_id], |row| row.get::<_, i64>(0))
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| BioPageError::Storage(e.to_string()))
    }

    fn find_active_pixels_for_page(&self, page_id: i64) -> Result<Vec<PixelPayload>, BioPageError> {
        let conn = self.lock_conn()?;
        let stmt = self.qb.find_active_pixels_for_page(page_id);
        let values = to_rusqlite_values(&stmt.params)?;
        let mut prepared = conn
            .prepare(&stmt.sql)
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        let rows = prepared
            .query_map(params_from_iter(values), decode_pixel_payload)
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| BioPageError::Storage(e.to_string()))
    }

    fn add_block(&self, page_id: i64, input: NewBioBlock) -> Result<BioBlock, BioPageError> {
        if self.find_page_by_id(page_id)?.is_none() {
            return Err(BioPageError::NotFound(format!("id:{page_id}")));
        }
        let conn = self.lock_conn()?;
        let sort_order: i64 = match input.sort_order {
            Some(order) => i64::from(order),
            None => {
                let max_sql = format!(
                    "SELECT COALESCE(MAX(sort_order), -1) FROM \"{}\" WHERE bio_page_id = ?",
                    self.tables.bio_blocks
                );
                conn.query_row(&max_sql, [page_id], |r| r.get::<_, i64>(0))
                    .map_err(|e| BioPageError::Storage(e.to_string()))?
                    + 1
            }
        };

        let uuid = Uuid::new_v4().to_string();
        let now = fmt_dt(Utc::now());
        let payload_json = input
            .payload
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| BioPageError::Storage(e.to_string()))?;

        let sql = format!(
            "INSERT INTO \"{}\" (uuid, bio_page_id, link_id, type, label, url, payload, sort_order, is_active, starts_at, ends_at, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            self.tables.bio_blocks
        );
        conn.execute(
            &sql,
            params![
                uuid,
                page_id,
                input.link_id,
                input.block_type.as_str(),
                input.label,
                input.url,
                payload_json,
                sort_order,
                i64::from(input.is_active),
                input.starts_at.map(fmt_dt),
                input.ends_at.map(fmt_dt),
                now,
                now,
            ],
        )
        .map_err(|e| BioPageError::Storage(e.to_string()))?;
        let id = conn.last_insert_rowid();
        drop(conn);
        self.find_block_by_id(id)?
            .ok_or_else(|| BioPageError::Storage("inserted bio block missing".to_owned()))
    }

    fn update_block(
        &self,
        block_id: i64,
        update: BioBlockUpdate,
    ) -> Result<BioBlock, BioPageError> {
        let mut block = self
            .find_block_by_id(block_id)?
            .ok_or_else(|| BioPageError::NotFound(format!("block:{block_id}")))?;
        if let Some(v) = update.block_type {
            block.block_type = v;
        }
        if let Some(v) = update.link_id {
            block.link_id = v;
        }
        if let Some(v) = update.label {
            block.label = v;
        }
        if let Some(v) = update.url {
            block.url = v;
        }
        if let Some(v) = update.payload {
            block.payload = v;
        }
        if let Some(v) = update.sort_order {
            block.sort_order = v;
        }
        if let Some(v) = update.is_active {
            block.is_active = v;
        }
        if let Some(v) = update.starts_at {
            block.starts_at = v;
        }
        if let Some(v) = update.ends_at {
            block.ends_at = v;
        }

        let now = fmt_dt(Utc::now());
        let payload_json = block
            .payload
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        let conn = self.lock_conn()?;
        let sql = format!(
            "UPDATE \"{}\" SET link_id = ?, type = ?, label = ?, url = ?, payload = ?, sort_order = ?, is_active = ?, starts_at = ?, ends_at = ?, updated_at = ? WHERE id = ?",
            self.tables.bio_blocks
        );
        conn.execute(
            &sql,
            params![
                block.link_id,
                block.block_type.as_str(),
                block.label,
                block.url,
                payload_json,
                i64::from(block.sort_order),
                i64::from(block.is_active),
                block.starts_at.map(fmt_dt),
                block.ends_at.map(fmt_dt),
                now,
                block_id,
            ],
        )
        .map_err(|e| BioPageError::Storage(e.to_string()))?;
        drop(conn);
        self.find_block_by_id(block_id)?
            .ok_or_else(|| BioPageError::NotFound(format!("block:{block_id}")))
    }

    fn delete_block(&self, block_id: i64) -> Result<bool, BioPageError> {
        let conn = self.lock_conn()?;
        let sql = format!("DELETE FROM \"{}\" WHERE id = ?", self.tables.bio_blocks);
        let affected = conn
            .execute(&sql, [block_id])
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        Ok(affected > 0)
    }

    fn find_block_by_id(&self, block_id: i64) -> Result<Option<BioBlock>, BioPageError> {
        let conn = self.lock_conn()?;
        let sql = format!("SELECT * FROM \"{}\" WHERE id = ?", self.tables.bio_blocks);
        conn.query_row(&sql, [block_id], decode_block)
            .optional()
            .map_err(|e| BioPageError::Storage(e.to_string()))
    }

    fn list_blocks_for_page(&self, page_id: i64) -> Result<Vec<BioBlock>, BioPageError> {
        let conn = self.lock_conn()?;
        let sql = format!(
            "SELECT * FROM \"{}\" WHERE bio_page_id = ? ORDER BY sort_order ASC, id ASC",
            self.tables.bio_blocks
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([page_id], decode_block)
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| BioPageError::Storage(e.to_string()))
    }

    fn reorder_blocks(
        &self,
        page_id: i64,
        ordered_block_ids: &[i64],
    ) -> Result<Vec<BioBlock>, BioPageError> {
        let existing = self.list_blocks_for_page(page_id)?;
        let mut conn = self.lock_conn()?;
        let tx = conn
            .transaction()
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        let now = fmt_dt(Utc::now());
        let upd_sql = format!(
            "UPDATE \"{}\" SET sort_order = ?, updated_at = ? WHERE id = ? AND bio_page_id = ?",
            self.tables.bio_blocks
        );

        let existing_ids: HashSet<i64> = existing.iter().map(|b| b.id).collect();
        let mut seen = HashSet::new();
        let mut pos = 0_i64;
        for &bid in ordered_block_ids {
            if existing_ids.contains(&bid) && seen.insert(bid) {
                tx.execute(&upd_sql, params![pos, now, bid, page_id])
                    .map_err(|e| BioPageError::Storage(e.to_string()))?;
                pos += 1;
            }
        }
        for block in existing {
            if !seen.contains(&block.id) {
                tx.execute(&upd_sql, params![pos, now, block.id, page_id])
                    .map_err(|e| BioPageError::Storage(e.to_string()))?;
                pos += 1;
            }
        }
        tx.commit()
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        drop(conn);
        self.list_blocks_for_page(page_id)
    }

    fn load_cached_page(
        &self,
        handle: &str,
        tenant_id: Option<&str>,
        theme_defaults: &ThemeDefaults,
    ) -> Result<Option<CachedBioPage>, BioPageError> {
        let Some(page) = self.find_page_by_handle(handle, tenant_id)? else {
            return Ok(None);
        };
        let blocks = self.list_blocks_for_page(page.id)?;
        let conn = self.lock_conn()?;
        let slug_sql = format!(
            "SELECT slug FROM \"{}\" WHERE id = ? AND deleted_at IS NULL",
            self.links_tables.links
        );
        let mut cached_blocks = Vec::with_capacity(blocks.len());
        for block in blocks {
            let link_slug = match block.link_id {
                Some(lid) => conn
                    .query_row(&slug_sql, [lid], |r| r.get::<_, String>(0))
                    .optional()
                    .map_err(|e| BioPageError::Storage(e.to_string()))?,
                None => None,
            };
            cached_blocks.push(CachedBioBlock {
                id: block.id,
                uuid: block.uuid,
                block_type: block.block_type,
                label: block.label,
                url: block.url,
                link_slug,
                payload: block.payload,
                sort_order: block.sort_order,
                is_active: block.is_active,
                starts_at_timestamp: block.starts_at.map(|d| d.timestamp()),
                ends_at_timestamp: block.ends_at.map(|d| d.timestamp()),
            });
        }
        drop(conn);
        let pixels = self.find_active_pixels_for_page(page.id)?;
        Ok(Some(page.to_cached_page(
            cached_blocks,
            pixels,
            theme_defaults,
        )))
    }

    fn record_view(&self, view: NewBioPageView) -> Result<BioPageView, BioPageError> {
        let mut conn = self.lock_conn()?;
        let tx = conn
            .transaction()
            .map_err(|e| BioPageError::Storage(e.to_string()))?;

        let ins_stmt = self.qb.insert_view(&view);
        let ins_vals = to_rusqlite_values(&ins_stmt.params)?;
        tx.execute(&ins_stmt.sql, params_from_iter(ins_vals))
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        let id = tx.last_insert_rowid();

        let inc_stmt = self.qb.increment_page_views(view.bio_page_id);
        let inc_vals = to_rusqlite_values(&inc_stmt.params)?;
        tx.execute(&inc_stmt.sql, params_from_iter(inc_vals))
            .map_err(|e| BioPageError::Storage(e.to_string()))?;

        tx.commit()
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
        Ok(BioPageView {
            id,
            bio_page_id: view.bio_page_id,
            campaign_id: view.campaign_id,
            tenant_id: view.tenant_id,
            ip_hash: view.ip_hash,
            country_code: view.country_code,
            city: view.city,
            device_type: view.device_type,
            os: view.os,
            browser: view.browser,
            referrer_domain: view.referrer_domain,
            referrer_url: view.referrer_url,
            is_robot: view.is_robot,
            is_qr_scan: view.is_qr_scan,
            created_at: view.created_at,
        })
    }

    fn analytics_summary(
        &self,
        page: &BioPage,
        filter: &ViewAnalyticsFilter,
    ) -> Result<BioPageAnalyticsSummary, BioPageError> {
        self.sqlite_analytics_summary(page, filter)
    }

    fn views_per_day(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<DailyBioViewsPoint>, BioPageError> {
        self.sqlite_views_per_day(filter)
    }

    fn views_by_country(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<CountryViewsBreakdownRow>, BioPageError> {
        self.sqlite_views_by_country(filter)
    }

    fn views_by_device(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<DeviceViewsBreakdownRow>, BioPageError> {
        self.sqlite_views_by_device(filter)
    }

    fn top_referrers(
        &self,
        filter: &ViewAnalyticsFilter,
        limit: usize,
    ) -> Result<Vec<ReferrerBreakdownRow>, BioPageError> {
        self.sqlite_top_referrers(filter, limit)
    }

    fn block_click_breakdown(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<BlockClickBreakdownRow>, BioPageError> {
        self.sqlite_block_click_breakdown(filter)
    }

    fn country_by_block_matrix(
        &self,
        filter: &ViewAnalyticsFilter,
    ) -> Result<Vec<CountryBlockMatrixRow>, BioPageError> {
        self.sqlite_country_by_block_matrix(filter)
    }
}

fn sync_pivot(
    tx: &rusqlite::Transaction<'_>,
    pivot_table: &str,
    page_id: i64,
    pixel_ids: &[i64],
    now: &str,
) -> Result<(), BioPageError> {
    let del_sql = format!("DELETE FROM \"{pivot_table}\" WHERE bio_page_id = ?");
    tx.execute(&del_sql, [page_id])
        .map_err(|e| BioPageError::Storage(e.to_string()))?;

    let ins_sql = format!(
        "INSERT OR IGNORE INTO \"{pivot_table}\" (bio_page_id, link_pixel_id, created_at, updated_at) VALUES (?, ?, ?, ?)"
    );
    for &pixel_id in pixel_ids {
        tx.execute(&ins_sql, params![page_id, pixel_id, now, now])
            .map_err(|e| BioPageError::Storage(e.to_string()))?;
    }
    Ok(())
}
