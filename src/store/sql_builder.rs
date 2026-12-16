//! Dialect-accurate parameterized SQL query builder across all 5 Laravel database backends.

use chrono::SecondsFormat;

use linkxtr_links::store::{SqlDialect, SqlParam, SqlStatement};

use crate::config::{BiopageTableNames, LinksTableNames};
use crate::models::NewBioPageView;
use crate::store::ViewAnalyticsFilter;
use crate::store::dialect_types::{bool_lit, quote_ident};

/// Builds portable, dialect-accurate SQL statements for CRUD, view ingestion, and analytics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BioPageSqlQueryBuilder {
    pub(crate) dialect: SqlDialect,
    pub(crate) tables: BiopageTableNames,
    pub(crate) links_tables: LinksTableNames,
    pub(crate) tenancy_column: String,
}

impl BioPageSqlQueryBuilder {
    /// Creates a query builder for `dialect`, table configurations, and `tenancy_column`.
    #[must_use]
    pub fn new(
        dialect: SqlDialect,
        tables: BiopageTableNames,
        links_tables: LinksTableNames,
        tenancy_column: impl Into<String>,
    ) -> Self {
        let col = tenancy_column.into();
        let tenancy_column = if col.trim().is_empty() {
            "tenant_id".to_owned()
        } else {
            col
        };
        Self {
            dialect,
            tables,
            links_tables,
            tenancy_column,
        }
    }

    /// Returns the dialect placeholder for 1-based parameter position `index`.
    #[must_use]
    pub fn placeholder(&self, index: usize) -> String {
        match self.dialect {
            SqlDialect::Sqlite | SqlDialect::Mysql | SqlDialect::MariaDb => "?".to_owned(),
            SqlDialect::Postgres => format!("${index}"),
            SqlDialect::SqlServer => format!("@P{index}"),
        }
    }

    /// Returns the dialect-specific UTC `YYYY-MM-DD` date extraction expression for `qualified_col`.
    #[must_use]
    pub fn date_format_expr(&self, qualified_col: &str) -> String {
        match self.dialect {
            SqlDialect::Sqlite => format!("strftime('%Y-%m-%d', {qualified_col})"),
            SqlDialect::Mysql | SqlDialect::MariaDb => {
                format!("DATE_FORMAT({qualified_col}, '%Y-%m-%d')")
            }
            SqlDialect::Postgres => format!("TO_CHAR({qualified_col}, 'YYYY-MM-DD')"),
            SqlDialect::SqlServer => format!("CONVERT(VARCHAR(10), {qualified_col}, 23)"),
        }
    }

    /// Builds `SELECT` for finding a non-deleted bio page by normalized `handle` and optional tenant.
    #[must_use]
    pub fn find_page_by_handle(&self, handle: &str, tenant_id: Option<&str>) -> SqlStatement {
        let pages = quote_ident(self.dialect, &self.tables.bio_pages);
        let handle_col = quote_ident(self.dialect, "handle");
        let deleted_col = quote_ident(self.dialect, "deleted_at");
        let tenant_col = quote_ident(self.dialect, &self.tenancy_column);

        let mut params = vec![SqlParam::Text(handle.to_owned())];
        let p1 = self.placeholder(1);
        let mut sql =
            format!("SELECT * FROM {pages} WHERE {deleted_col} IS NULL AND {handle_col} = {p1}");

        if let Some(tenant) = tenant_id.filter(|t| !t.is_empty()) {
            params.push(SqlParam::Text(tenant.to_owned()));
            let p2 = self.placeholder(params.len());
            sql.push_str(&format!(" AND {tenant_col} = {p2}"));
        }

        SqlStatement { sql, params }
    }

    /// Builds `SELECT` for active, non-deleted pixels attached to `page_id`.
    #[must_use]
    pub fn find_active_pixels_for_page(&self, page_id: i64) -> SqlStatement {
        let pixels = quote_ident(self.dialect, &self.links_tables.link_pixels);
        let pivot = quote_ident(self.dialect, &self.tables.bio_page_pixel);
        let p_id = quote_ident(self.dialect, "id");
        let pv_pixel = quote_ident(self.dialect, "link_pixel_id");
        let pv_page = quote_ident(self.dialect, "bio_page_id");
        let is_active = quote_ident(self.dialect, "is_active");
        let deleted_at = quote_ident(self.dialect, "deleted_at");
        let p1 = self.placeholder(1);
        let true_lit = bool_lit(self.dialect, true);

        let sql = format!(
            "SELECT p.* FROM {pixels} p \
             INNER JOIN {pivot} bpp ON bpp.{pv_pixel} = p.{p_id} \
             WHERE bpp.{pv_page} = {p1} AND p.{is_active} = {true_lit} AND p.{deleted_at} IS NULL \
             ORDER BY p.{p_id} ASC"
        );

        SqlStatement {
            sql,
            params: vec![SqlParam::Int(page_id)],
        }
    }

    /// Builds `INSERT` into `bio_page_views` for a [`NewBioPageView`].
    #[must_use]
    pub fn insert_view(&self, view: &NewBioPageView) -> SqlStatement {
        let views = quote_ident(self.dialect, &self.tables.bio_page_views);
        let cols = [
            "bio_page_id",
            "campaign_id",
            "tenant_id",
            "ip_hash",
            "country_code",
            "city",
            "device_type",
            "os",
            "browser",
            "referrer_domain",
            "referrer_url",
            "is_robot",
            "is_qr_scan",
            "created_at",
        ];
        let quoted_cols: Vec<String> = cols
            .iter()
            .map(|c| {
                let name = if *c == "tenant_id" {
                    &self.tenancy_column
                } else {
                    *c
                };
                quote_ident(self.dialect, name)
            })
            .collect();
        let placeholders: Vec<String> = (1..=cols.len()).map(|i| self.placeholder(i)).collect();
        let sql = format!(
            "INSERT INTO {views} ({}) VALUES ({})",
            quoted_cols.join(", "),
            placeholders.join(", ")
        );

        let opt_text = |opt: &Option<String>| match opt {
            Some(v) => SqlParam::Text(v.clone()),
            None => SqlParam::Null,
        };
        let params = vec![
            SqlParam::Int(view.bio_page_id),
            view.campaign_id.map_or(SqlParam::Null, SqlParam::Int),
            opt_text(&view.tenant_id),
            SqlParam::Text(view.ip_hash.clone()),
            opt_text(&view.country_code),
            opt_text(&view.city),
            SqlParam::Text(view.device_type.as_str().to_owned()),
            opt_text(&view.os),
            opt_text(&view.browser),
            opt_text(&view.referrer_domain),
            opt_text(&view.referrer_url),
            SqlParam::Bool(view.is_robot),
            SqlParam::Bool(view.is_qr_scan),
            SqlParam::Text(view.created_at.to_rfc3339_opts(SecondsFormat::Micros, true)),
        ];

        SqlStatement { sql, params }
    }

    /// Builds `UPDATE` incrementing `bio_pages.views_count` atomically.
    #[must_use]
    pub fn increment_page_views(&self, page_id: i64) -> SqlStatement {
        let pages = quote_ident(self.dialect, &self.tables.bio_pages);
        let views_col = quote_ident(self.dialect, "views_count");
        let id_col = quote_ident(self.dialect, "id");
        let p1 = self.placeholder(1);
        SqlStatement {
            sql: format!("UPDATE {pages} SET {views_col} = {views_col} + 1 WHERE {id_col} = {p1}"),
            params: vec![SqlParam::Int(page_id)],
        }
    }

    pub(crate) fn append_view_filters(
        &self,
        sql: &mut String,
        params: &mut Vec<SqlParam>,
        filter: &ViewAnalyticsFilter,
        table_alias: Option<&str>,
    ) {
        let qualify = |col: &str| -> String {
            let qc = quote_ident(self.dialect, col);
            match table_alias {
                Some(alias) => format!("{alias}.{qc}"),
                None => qc,
            }
        };

        params.push(SqlParam::Int(filter.bio_page_id));
        let p_page = self.placeholder(params.len());
        sql.push_str(&format!("{} = {p_page}", qualify("bio_page_id")));

        if let Some(from) = filter.from {
            params.push(SqlParam::Text(
                from.to_rfc3339_opts(SecondsFormat::Micros, true),
            ));
            let p = self.placeholder(params.len());
            sql.push_str(&format!(" AND {} >= {p}", qualify("created_at")));
        }

        if let Some(to) = filter.to {
            params.push(SqlParam::Text(
                to.to_rfc3339_opts(SecondsFormat::Micros, true),
            ));
            let p = self.placeholder(params.len());
            sql.push_str(&format!(" AND {} <= {p}", qualify("created_at")));
        }

        if let Some(ref tenant) = filter.tenant_id
            && !tenant.is_empty()
        {
            params.push(SqlParam::Text(tenant.clone()));
            let p = self.placeholder(params.len());
            sql.push_str(&format!(" AND {} = {p}", qualify(&self.tenancy_column)));
        }
    }
}
