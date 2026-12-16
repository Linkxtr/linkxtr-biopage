use chrono::SecondsFormat;

use linkxtr_links::store::{SqlDialect, SqlParam, SqlStatement};

use crate::store::ViewAnalyticsFilter;
use crate::store::dialect_types::{bool_lit, quote_ident};
use crate::store::sql_builder::BioPageSqlQueryBuilder;

impl BioPageSqlQueryBuilder {
    /// Builds `views_per_day` grouped by UTC date (`YYYY-MM-DD`) ascending.
    #[must_use]
    pub fn views_per_day(&self, filter: &ViewAnalyticsFilter) -> SqlStatement {
        let views = quote_ident(self.dialect, &self.tables.bio_page_views);
        let created = quote_ident(self.dialect, "created_at");
        let ip_hash = quote_ident(self.dialect, "ip_hash");
        let is_qr = quote_ident(self.dialect, "is_qr_scan");
        let day_expr = self.date_format_expr(&created);
        let true_lit = bool_lit(self.dialect, true);

        let mut params = Vec::new();
        let mut where_sql = String::new();
        self.append_view_filters(&mut where_sql, &mut params, filter, None);

        let sql = format!(
            "SELECT {day_expr} AS day, \
                    COUNT(*) AS total_views, \
                    COUNT(DISTINCT {ip_hash}) AS unique_visitors, \
                    SUM(CASE WHEN {is_qr} = {true_lit} THEN 1 ELSE 0 END) AS qr_scans \
             FROM {views} WHERE {where_sql} \
             GROUP BY {day_expr} ORDER BY day ASC"
        );
        SqlStatement { sql, params }
    }

    /// Builds `views_by_country` sorted by `total_views DESC, country_code ASC`.
    #[must_use]
    pub fn views_by_country(&self, filter: &ViewAnalyticsFilter) -> SqlStatement {
        self.grouped_view_breakdown(filter, "country_code", None)
    }

    /// Builds `views_by_device` sorted by `total_views DESC, device_type ASC`.
    #[must_use]
    pub fn views_by_device(&self, filter: &ViewAnalyticsFilter) -> SqlStatement {
        self.grouped_view_breakdown(filter, "device_type", None)
    }

    /// Builds `top_referrers` sorted by `total_views DESC, referrer_domain ASC` limited to `limit`.
    #[must_use]
    pub fn top_referrers(&self, filter: &ViewAnalyticsFilter, limit: usize) -> SqlStatement {
        self.grouped_view_breakdown(filter, "referrer_domain", Some(limit))
    }

    /// Builds `country_by_block_matrix` joining `link_clicks` -> `links` -> `bio_blocks`.
    #[must_use]
    pub fn country_by_block_matrix(&self, filter: &ViewAnalyticsFilter) -> SqlStatement {
        let clicks = quote_ident(self.dialect, &self.links_tables.link_clicks);
        let links = quote_ident(self.dialect, &self.links_tables.links);
        let blocks = quote_ident(self.dialect, &self.tables.bio_blocks);

        let c_country = quote_ident(self.dialect, "country_code");
        let c_link_id = quote_ident(self.dialect, "link_id");
        let c_ip_hash = quote_ident(self.dialect, "ip_hash");
        let c_created = quote_ident(self.dialect, "created_at");
        let c_tenant = quote_ident(self.dialect, &self.tenancy_column);
        let l_id = quote_ident(self.dialect, "id");
        let l_slug = quote_ident(self.dialect, "slug");
        let b_id = quote_ident(self.dialect, "id");
        let b_page_id = quote_ident(self.dialect, "bio_page_id");
        let b_link_id = quote_ident(self.dialect, "link_id");
        let b_label = quote_ident(self.dialect, "label");

        let mut params = vec![SqlParam::Int(filter.bio_page_id)];
        let p_page = self.placeholder(1);
        let mut where_sql = format!("bb.{b_page_id} = {p_page}");

        if let Some(from) = filter.from {
            params.push(SqlParam::Text(
                from.to_rfc3339_opts(SecondsFormat::Micros, true),
            ));
            let p = self.placeholder(params.len());
            where_sql.push_str(&format!(" AND lc.{c_created} >= {p}"));
        }
        if let Some(to) = filter.to {
            params.push(SqlParam::Text(
                to.to_rfc3339_opts(SecondsFormat::Micros, true),
            ));
            let p = self.placeholder(params.len());
            where_sql.push_str(&format!(" AND lc.{c_created} <= {p}"));
        }
        if let Some(ref tenant) = filter.tenant_id
            && !tenant.is_empty()
        {
            params.push(SqlParam::Text(tenant.clone()));
            let p = self.placeholder(params.len());
            where_sql.push_str(&format!(" AND lc.{c_tenant} = {p}"));
        }

        let sql = format!(
            "SELECT lc.{c_country} AS country_code, \
                    bb.{b_id} AS block_id, \
                    bb.{b_label} AS label, \
                    l.{l_slug} AS link_slug, \
                    COUNT(*) AS total_clicks, \
                    COUNT(DISTINCT lc.{c_ip_hash}) AS unique_visitors \
             FROM {clicks} lc \
             INNER JOIN {links} l ON l.{l_id} = lc.{c_link_id} \
             INNER JOIN {blocks} bb ON bb.{b_link_id} = l.{l_id} \
             WHERE {where_sql} \
             GROUP BY lc.{c_country}, bb.{b_id}, bb.{b_label}, l.{l_slug} \
             ORDER BY total_clicks DESC, block_id ASC, lc.{c_country} ASC"
        );
        SqlStatement { sql, params }
    }

    fn grouped_view_breakdown(
        &self,
        filter: &ViewAnalyticsFilter,
        column: &str,
        limit: Option<usize>,
    ) -> SqlStatement {
        let views = quote_ident(self.dialect, &self.tables.bio_page_views);
        let col = quote_ident(self.dialect, column);
        let ip_hash = quote_ident(self.dialect, "ip_hash");

        let mut params = Vec::new();
        let mut where_sql = String::new();
        self.append_view_filters(&mut where_sql, &mut params, filter, None);

        let top_clause = match (self.dialect, limit) {
            (SqlDialect::SqlServer, Some(n)) => format!("TOP {n} "),
            _ => String::new(),
        };
        let limit_clause = match (self.dialect, limit) {
            (SqlDialect::SqlServer, _) | (_, None) => String::new(),
            (_, Some(n)) => {
                params.push(SqlParam::Int(i64::try_from(n).unwrap_or(10)));
                format!(" LIMIT {}", self.placeholder(params.len()))
            }
        };

        let sql = format!(
            "SELECT {top_clause}{col} AS group_key, \
                    COUNT(*) AS total_views, \
                    COUNT(DISTINCT {ip_hash}) AS unique_visitors \
             FROM {views} WHERE {where_sql} \
             GROUP BY {col} \
             ORDER BY total_views DESC, {col} ASC{limit_clause}"
        );
        SqlStatement { sql, params }
    }
}
