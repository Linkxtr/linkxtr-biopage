use linkxtr_biopage::prelude::*;

#[test]
fn sql_schema_generates_valid_ddl_across_all_five_dialects() {
    let tables = BiopageTableNames::default();
    let links_tables = LinksTableNames::default();

    for dialect in [
        SqlDialect::Sqlite,
        SqlDialect::Mysql,
        SqlDialect::MariaDb,
        SqlDialect::Postgres,
        SqlDialect::SqlServer,
    ] {
        let schema =
            BioPageSqlSchema::new(dialect, tables.clone(), links_tables.clone(), "tenant_id");
        let up = schema.up_sql();
        let down = schema.down_sql();

        assert!(up.contains("bio_pages"));
        assert!(up.contains("bio_blocks"));
        assert!(up.contains("bio_page_pixel"));
        assert!(up.contains("bio_page_views"));
        assert!(up.contains("idx_bp_views_page_time"));
        assert!(down.contains("bio_page_views"));
        assert!(down.contains("bio_pages"));

        match dialect {
            SqlDialect::Postgres => assert!(up.contains("JSONB")),
            SqlDialect::SqlServer => {
                assert!(up.contains("ON DELETE NO ACTION"));
                assert!(up.contains("NVARCHAR(MAX)"));
            }
            SqlDialect::Mysql | SqlDialect::MariaDb => assert!(up.contains("TINYINT(1)")),
            SqlDialect::Sqlite => assert!(up.contains("INTEGER PRIMARY KEY AUTOINCREMENT")),
        }
    }
}

#[test]
fn sql_query_builder_formats_placeholders_dates_and_limits_per_dialect() {
    let filter = ViewAnalyticsFilter {
        bio_page_id: 7,
        from: None,
        to: None,
        tenant_id: Some("acme".to_owned()),
    };

    let pg = BioPageSqlQueryBuilder::new(
        SqlDialect::Postgres,
        BiopageTableNames::default(),
        LinksTableNames::default(),
        "tenant_id",
    );
    let pg_daily = pg.views_per_day(&filter);
    assert!(pg_daily.sql.contains("TO_CHAR"));
    assert!(pg_daily.sql.contains("$1"));
    assert!(pg_daily.sql.contains("$2"));

    let mssql = BioPageSqlQueryBuilder::new(
        SqlDialect::SqlServer,
        BiopageTableNames::default(),
        LinksTableNames::default(),
        "tenant_id",
    );
    let mssql_ref = mssql.top_referrers(&filter, 5);
    assert!(mssql_ref.sql.contains("TOP 5"));
    assert!(mssql_ref.sql.contains("@P1"));
    let mssql_daily = mssql.views_per_day(&filter);
    assert!(mssql_daily.sql.contains("CONVERT(VARCHAR(10)"));
}

#[cfg(feature = "sqlite")]
#[test]
fn sqlite_store_shares_db_with_sqlite_link_store_for_full_funnel() {
    use std::sync::Arc;

    use chrono::{TimeZone, Utc};
    use http::{HeaderMap, HeaderValue};
    use linkxtr_links::config::LinksConfig;
    use linkxtr_links::engine::ClickContext;
    use linkxtr_links::enums::PixelProvider;
    use linkxtr_links::manager::LinkManager;
    use linkxtr_links::models::NewLinkPixel;
    use linkxtr_links::store::SqliteLinkStore;
    use uuid::Uuid;

    let db_path =
        std::env::temp_dir().join(format!("linkxtr_biopage_test_{}.sqlite", Uuid::new_v4()));
    let link_store = Arc::new(SqliteLinkStore::open(&db_path).unwrap());
    let bio_store = Arc::new(SqliteBioPageStore::open(&db_path).unwrap());

    let link_mgr = Arc::new(LinkManager::from_config(LinksConfig::default(), link_store));
    let bio_mgr =
        BioPageManager::from_config(BiopageConfig::default(), bio_store, Arc::clone(&link_mgr));

    let pixel = link_mgr
        .create_pixel(NewLinkPixel::new("Meta", PixelProvider::Meta, "112233"))
        .unwrap();
    let page = bio_mgr
        .create(NewBioPage::new("sqlite-user", "SQLite User"), &[pixel.id])
        .unwrap();
    let block = bio_mgr
        .add_block(page.id, NewBioBlock::link("Website", "https://linkx.tr"))
        .unwrap();
    assert!(block.link_id.is_some());

    let mut headers = HeaderMap::new();
    headers.insert("cf-ipcountry", HeaderValue::from_static("DE"));
    let ts = Utc.with_ymd_and_hms(2026, 12, 16, 15, 0, 0).unwrap();

    let (outcome, pending) = bio_mgr
        .resolve_and_render(
            "sqlite-user",
            None,
            &ViewContext {
                ip_address: Some("203.0.113.5".to_owned()),
                headers: headers.clone(),
                query_string: Some("src=qr".to_owned()),
                referrer: Some("https://github.com/Linkxtr".to_owned()),
                timestamp: Some(ts),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(outcome.html.contains("112233"));
    bio_mgr.resolution().ingest_view(&pending).unwrap();

    let cached = bio_mgr
        .resolution()
        .resolve_by_handle("sqlite-user", None)
        .unwrap();
    let slug = cached.blocks[0].link_slug.as_deref().unwrap();
    let (_, click) = link_mgr
        .resolve(
            slug,
            None,
            &ClickContext {
                ip_address: Some("203.0.113.5".to_owned()),
                headers,
                timestamp: Some(ts),
                ..Default::default()
            },
        )
        .unwrap();
    link_mgr
        .redirection()
        .ingest_click(&click.unwrap())
        .unwrap();

    let persisted_page = bio_mgr
        .find_by_handle("sqlite-user", None)
        .unwrap()
        .unwrap();
    assert_eq!(persisted_page.views_count, 1);

    let summary = bio_mgr
        .analytics()
        .summary(&persisted_page, None, None, None)
        .unwrap();
    assert_eq!(summary.total_views, 1);
    assert_eq!(summary.total_block_clicks, 1);
    assert_eq!(summary.click_through_rate, 100.0);

    let matrix = bio_mgr
        .analytics()
        .country_by_block_matrix(&persisted_page, None, None, None)
        .unwrap();
    assert_eq!(matrix.len(), 1);
    assert_eq!(matrix[0].country_code, "DE");
    assert_eq!(matrix[0].link_slug.as_deref(), Some(slug));

    let _ = std::fs::remove_file(&db_path);
}
