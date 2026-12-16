use chrono::{DateTime, SecondsFormat, Utc};
use rusqlite::{Error as SqlError, Row, types::Value as RusqliteValue};
use serde_json::Value;

use linkxtr_links::enums::PixelProvider;
use linkxtr_links::models::PixelPayload;
use linkxtr_links::store::SqlParam;

use crate::enums::{BioPageStatus, BlockType};
use crate::error::BioPageError;
use crate::models::{BioBlock, BioPage};
use crate::validators::ThemeSettings;

pub(crate) fn fmt_dt(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::Micros, true)
}

pub(crate) fn parse_dt(raw: &str) -> Result<DateTime<Utc>, SqlError> {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|err| {
            SqlError::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(err))
        })
}

pub(crate) fn parse_opt_dt(raw: Option<String>) -> Result<Option<DateTime<Utc>>, SqlError> {
    raw.map(|s| parse_dt(&s)).transpose()
}

pub(crate) fn decode_page(row: &Row<'_>, tenancy_column: &str) -> Result<BioPage, SqlError> {
    let status_str: String = row.get("status")?;
    let status = status_str.parse::<BioPageStatus>().map_err(|err| {
        SqlError::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(err))
    })?;

    let theme_raw: Option<String> = row.get("theme")?;
    let theme: Option<ThemeSettings> = theme_raw
        .filter(|s| !s.is_empty())
        .map(|s| {
            serde_json::from_str(&s).map_err(|err| {
                SqlError::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(err))
            })
        })
        .transpose()?;

    let qr_raw: Option<String> = row.get("qr_options")?;
    let qr_options: Option<Value> = qr_raw
        .filter(|s| !s.is_empty())
        .map(|s| {
            serde_json::from_str(&s).map_err(|err| {
                SqlError::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(err))
            })
        })
        .transpose()?;

    let created_raw: String = row.get("created_at")?;
    let updated_raw: String = row.get("updated_at")?;
    let deleted_raw: Option<String> = row.get("deleted_at")?;
    let views_count = u64::try_from(row.get::<_, i64>("views_count")?).unwrap_or(0);
    let created_by = row
        .get::<_, Option<i64>>("created_by")?
        .and_then(|v| u64::try_from(v).ok());

    Ok(BioPage {
        id: row.get("id")?,
        uuid: row.get("uuid")?,
        tenant_id: row.get(tenancy_column)?,
        owner_type: row.get("owner_type")?,
        owner_id: row.get("owner_id")?,
        campaign_id: row.get("campaign_id")?,
        handle: row.get("handle")?,
        display_name: row.get("display_name")?,
        bio: row.get("bio")?,
        avatar_url: row.get("avatar_url")?,
        seo_title: row.get("seo_title")?,
        seo_description: row.get("seo_description")?,
        theme,
        qr_options,
        status,
        views_count,
        created_by,
        created_at: parse_dt(&created_raw)?,
        updated_at: parse_dt(&updated_raw)?,
        deleted_at: parse_opt_dt(deleted_raw)?,
    })
}

pub(crate) fn decode_block(row: &Row<'_>) -> Result<BioBlock, SqlError> {
    let type_str: String = row.get("type")?;
    let block_type = type_str.parse::<BlockType>().map_err(|err| {
        SqlError::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(err))
    })?;
    let payload_raw: Option<String> = row.get("payload")?;
    let payload: Option<Value> = payload_raw
        .filter(|s| !s.is_empty())
        .map(|s| {
            serde_json::from_str(&s).map_err(|err| {
                SqlError::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(err))
            })
        })
        .transpose()?;

    let starts_raw: Option<String> = row.get("starts_at")?;
    let ends_raw: Option<String> = row.get("ends_at")?;
    let created_raw: String = row.get("created_at")?;
    let updated_raw: String = row.get("updated_at")?;

    Ok(BioBlock {
        id: row.get("id")?,
        uuid: row.get("uuid")?,
        bio_page_id: row.get("bio_page_id")?,
        link_id: row.get("link_id")?,
        block_type,
        label: row.get("label")?,
        url: row.get("url")?,
        payload,
        sort_order: u32::try_from(row.get::<_, i64>("sort_order")?).unwrap_or(0),
        is_active: row.get::<_, i64>("is_active")? != 0,
        starts_at: parse_opt_dt(starts_raw)?,
        ends_at: parse_opt_dt(ends_raw)?,
        created_at: parse_dt(&created_raw)?,
        updated_at: parse_dt(&updated_raw)?,
    })
}

pub(crate) fn decode_pixel_payload(row: &Row<'_>) -> Result<PixelPayload, SqlError> {
    let provider_str: String = row.get("provider")?;
    let provider = provider_str.parse::<PixelProvider>().map_err(|err| {
        SqlError::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(err))
    })?;
    Ok(PixelPayload {
        provider,
        pixel_id: row.get("pixel_id")?,
        custom_script: row.get("custom_script")?,
    })
}

pub(crate) fn to_rusqlite_values(params: &[SqlParam]) -> Result<Vec<RusqliteValue>, BioPageError> {
    params
        .iter()
        .map(|p| match p {
            SqlParam::Null => Ok(RusqliteValue::Null),
            SqlParam::Int(v) => Ok(RusqliteValue::Integer(*v)),
            SqlParam::UInt(v) => i64::try_from(*v).map(RusqliteValue::Integer).map_err(|_| {
                BioPageError::Storage(format!("integer out of SQLite i64 range: {v}"))
            }),
            SqlParam::Bool(b) => Ok(RusqliteValue::Integer(i64::from(*b))),
            SqlParam::Text(s) => Ok(RusqliteValue::Text(s.clone())),
        })
        .collect()
}

pub(crate) fn map_sqlite_err(err: SqlError, handle: Option<&str>) -> BioPageError {
    if let SqlError::SqliteFailure(code, _) = &err
        && code.extended_code.get() == 2067
        && let Some(h) = handle
    {
        return BioPageError::DuplicateHandle(h.to_owned());
    }
    BioPageError::Storage(err.to_string())
}
