//! Multi-dialect SQL DDL schema generator (`Sqlite`, `Mysql`, `MariaDb`, `Postgres`, `SqlServer`)
//! matching `SPEC.md` §1 and `create_laravel_biopage_tables.php.stub`.

pub use linkxtr_links::store::SqlDialect;

use crate::config::{BiopageTableNames, LinksTableNames};
use crate::store::dialect_types::{
    bigint_type, bool_lit, bool_type, char_type, create_index, create_prefix, int_type, json_type,
    pk_col, quote_ident, text_type, timestamp_type, varchar,
};

/// Generates dialect-accurate 4-table BioPage DDL migrations (`up` & `down`) matching `SPEC.md` §1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BioPageSqlSchema {
    dialect: SqlDialect,
    tables: BiopageTableNames,
    links_tables: LinksTableNames,
    tenancy_column: String,
}

impl BioPageSqlSchema {
    /// Creates a schema generator for `dialect` using configurable table and tenancy names.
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

    /// Returns ordered DDL statements (`CREATE TABLE` + `CREATE INDEX`) for all 4 BioPage tables.
    #[must_use]
    pub fn up_statements(&self) -> Vec<String> {
        let mut stmts = Vec::new();
        self.push_bio_pages_ddl(&mut stmts);
        self.push_bio_blocks_ddl(&mut stmts);
        self.push_bio_page_pixel_ddl(&mut stmts);
        self.push_bio_page_views_ddl(&mut stmts);
        stmts
    }

    /// Joins [`Self::up_statements`] into a single SQL migration script.
    #[must_use]
    pub fn up_sql(&self) -> String {
        self.up_statements().join(";\n\n") + ";"
    }

    /// Returns ordered `DROP TABLE` statements in reverse foreign-key order.
    #[must_use]
    pub fn down_statements(&self) -> Vec<String> {
        let if_exists = !matches!(self.dialect, SqlDialect::SqlServer);
        [
            &self.tables.bio_page_views,
            &self.tables.bio_page_pixel,
            &self.tables.bio_blocks,
            &self.tables.bio_pages,
        ]
        .into_iter()
        .map(|tbl| {
            let qt = quote_ident(self.dialect, tbl);
            if if_exists {
                format!("DROP TABLE IF EXISTS {qt}")
            } else {
                format!("IF OBJECT_ID('{tbl}', 'U') IS NOT NULL DROP TABLE {qt}")
            }
        })
        .collect()
    }

    /// Joins [`Self::down_statements`] into a single rollback script.
    #[must_use]
    pub fn down_sql(&self) -> String {
        self.down_statements().join(";\n") + ";"
    }

    fn push_bio_pages_ddl(&self, out: &mut Vec<String>) {
        let d = self.dialect;
        let t = &self.tables.bio_pages;
        let qt_camp = quote_ident(d, &self.links_tables.link_campaigns);
        let q_id = quote_ident(d, "id");
        let tenant = quote_ident(d, &self.tenancy_column);

        out.push(format!(
            "{} (\n  {q_id} {},\n  {} {} NOT NULL UNIQUE,\n  {tenant} {} NULL,\n  {} {} NULL,\n  {} {} NULL,\n  {} {} NULL REFERENCES {qt_camp}({q_id}) ON DELETE SET NULL,\n  {} {} NOT NULL UNIQUE,\n  {} {} NOT NULL,\n  {} {} NULL,\n  {} {} NULL,\n  {} {} NULL,\n  {} {} NULL,\n  {} {} NULL,\n  {} {} NULL,\n  {} {} NOT NULL DEFAULT 'published',\n  {} {} NOT NULL DEFAULT 0,\n  {} {} NULL,\n  {} {} NULL,\n  {} {} NULL,\n  {} {} NULL\n)",
            create_prefix(d, t),
            pk_col(d),
            quote_ident(d, "uuid"), char_type(d, 36),
            varchar(d, 64),
            quote_ident(d, "owner_type"), varchar(d, 255),
            quote_ident(d, "owner_id"), varchar(d, 64),
            quote_ident(d, "campaign_id"), bigint_type(d),
            quote_ident(d, "handle"), varchar(d, 64),
            quote_ident(d, "display_name"), varchar(d, 150),
            quote_ident(d, "bio"), text_type(d),
            quote_ident(d, "avatar_url"), text_type(d),
            quote_ident(d, "seo_title"), varchar(d, 160),
            quote_ident(d, "seo_description"), varchar(d, 320),
            quote_ident(d, "theme"), json_type(d),
            quote_ident(d, "qr_options"), json_type(d),
            quote_ident(d, "status"), varchar(d, 20),
            quote_ident(d, "views_count"), bigint_type(d),
            quote_ident(d, "created_by"), bigint_type(d),
            quote_ident(d, "created_at"), timestamp_type(d),
            quote_ident(d, "updated_at"), timestamp_type(d),
            quote_ident(d, "deleted_at"), timestamp_type(d),
        ));
        out.push(create_index(
            d,
            "idx_bio_pages_tenant",
            t,
            &[&self.tenancy_column],
            false,
        ));
        out.push(create_index(
            d,
            "idx_bio_pages_status",
            t,
            &["status"],
            false,
        ));
        out.push(create_index(
            d,
            "idx_bio_pages_created_by",
            t,
            &["created_by"],
            false,
        ));
        out.push(create_index(
            d,
            "idx_bio_pages_owner",
            t,
            &["owner_type", "owner_id"],
            false,
        ));
    }

    fn push_bio_blocks_ddl(&self, out: &mut Vec<String>) {
        let d = self.dialect;
        let t = &self.tables.bio_blocks;
        let qt_pages = quote_ident(d, &self.tables.bio_pages);
        let qt_links = quote_ident(d, &self.links_tables.links);
        let q_id = quote_ident(d, "id");

        out.push(format!(
            "{} (\n  {q_id} {},\n  {} {} NOT NULL UNIQUE,\n  {} {} NOT NULL REFERENCES {qt_pages}({q_id}) ON DELETE CASCADE,\n  {} {} NULL REFERENCES {qt_links}({q_id}) ON DELETE SET NULL,\n  {} {} NOT NULL,\n  {} {} NULL,\n  {} {} NULL,\n  {} {} NULL,\n  {} {} NOT NULL DEFAULT 0,\n  {} {} NOT NULL DEFAULT {},\n  {} {} NULL,\n  {} {} NULL,\n  {} {} NULL,\n  {} {} NULL\n)",
            create_prefix(d, t),
            pk_col(d),
            quote_ident(d, "uuid"), char_type(d, 36),
            quote_ident(d, "bio_page_id"), bigint_type(d),
            quote_ident(d, "link_id"), bigint_type(d),
            quote_ident(d, "type"), varchar(d, 32),
            quote_ident(d, "label"), varchar(d, 255),
            quote_ident(d, "url"), text_type(d),
            quote_ident(d, "payload"), json_type(d),
            quote_ident(d, "sort_order"), int_type(d),
            quote_ident(d, "is_active"), bool_type(d), bool_lit(d, true),
            quote_ident(d, "starts_at"), timestamp_type(d),
            quote_ident(d, "ends_at"), timestamp_type(d),
            quote_ident(d, "created_at"), timestamp_type(d),
            quote_ident(d, "updated_at"), timestamp_type(d),
        ));
        out.push(create_index(d, "idx_bio_blocks_type", t, &["type"], false));
        out.push(create_index(
            d,
            "idx_bio_blocks_page_sort",
            t,
            &["bio_page_id", "sort_order"],
            false,
        ));
    }

    fn push_bio_page_pixel_ddl(&self, out: &mut Vec<String>) {
        let d = self.dialect;
        let t = &self.tables.bio_page_pixel;
        let qt_pages = quote_ident(d, &self.tables.bio_pages);
        let qt_pixels = quote_ident(d, &self.links_tables.link_pixels);
        let q_id = quote_ident(d, "id");

        out.push(format!(
            "{} (\n  {q_id} {},\n  {} {} NOT NULL REFERENCES {qt_pages}({q_id}) ON DELETE CASCADE,\n  {} {} NOT NULL REFERENCES {qt_pixels}({q_id}) ON DELETE CASCADE,\n  {} {} NULL,\n  {} {} NULL\n)",
            create_prefix(d, t),
            pk_col(d),
            quote_ident(d, "bio_page_id"), bigint_type(d),
            quote_ident(d, "link_pixel_id"), bigint_type(d),
            quote_ident(d, "created_at"), timestamp_type(d),
            quote_ident(d, "updated_at"), timestamp_type(d),
        ));
        out.push(create_index(
            d,
            "uq_bio_page_pixel",
            t,
            &["bio_page_id", "link_pixel_id"],
            true,
        ));
    }

    fn push_bio_page_views_ddl(&self, out: &mut Vec<String>) {
        let d = self.dialect;
        let t = &self.tables.bio_page_views;
        let qt_pages = quote_ident(d, &self.tables.bio_pages);
        let qt_camp = quote_ident(d, &self.links_tables.link_campaigns);
        let q_id = quote_ident(d, "id");
        let tenant = quote_ident(d, &self.tenancy_column);
        let camp_fk = if matches!(d, SqlDialect::SqlServer) {
            "NO ACTION"
        } else {
            "SET NULL"
        };

        out.push(format!(
            "{} (\n  {q_id} {},\n  {} {} NOT NULL REFERENCES {qt_pages}({q_id}) ON DELETE CASCADE,\n  {} {} NULL REFERENCES {qt_camp}({q_id}) ON DELETE {camp_fk},\n  {tenant} {} NULL,\n  {} {} NOT NULL,\n  {} {} NULL,\n  {} {} NULL,\n  {} {} NOT NULL DEFAULT 'other',\n  {} {} NULL,\n  {} {} NULL,\n  {} {} NULL,\n  {} {} NULL,\n  {} {} NOT NULL DEFAULT {},\n  {} {} NOT NULL DEFAULT {},\n  {} {} NOT NULL\n)",
            create_prefix(d, t),
            pk_col(d),
            quote_ident(d, "bio_page_id"), bigint_type(d),
            quote_ident(d, "campaign_id"), bigint_type(d),
            varchar(d, 64),
            quote_ident(d, "ip_hash"), char_type(d, 64),
            quote_ident(d, "country_code"), char_type(d, 2),
            quote_ident(d, "city"), varchar(d, 100),
            quote_ident(d, "device_type"), varchar(d, 20),
            quote_ident(d, "os"), varchar(d, 50),
            quote_ident(d, "browser"), varchar(d, 50),
            quote_ident(d, "referrer_domain"), varchar(d, 255),
            quote_ident(d, "referrer_url"), text_type(d),
            quote_ident(d, "is_robot"), bool_type(d), bool_lit(d, false),
            quote_ident(d, "is_qr_scan"), bool_type(d), bool_lit(d, false),
            quote_ident(d, "created_at"), timestamp_type(d),
        ));
        out.push(create_index(
            d,
            "idx_bp_views_tenant",
            t,
            &[&self.tenancy_column],
            false,
        ));
        out.push(create_index(
            d,
            "idx_bp_views_created_at",
            t,
            &["created_at"],
            false,
        ));
        out.push(create_index(
            d,
            "idx_bp_views_page_time",
            t,
            &["bio_page_id", "created_at"],
            false,
        ));
        out.push(create_index(
            d,
            "idx_bp_views_page_country",
            t,
            &["bio_page_id", "country_code"],
            false,
        ));
        out.push(create_index(
            d,
            "idx_bp_views_page_device",
            t,
            &["bio_page_id", "device_type"],
            false,
        ));
    }
}
