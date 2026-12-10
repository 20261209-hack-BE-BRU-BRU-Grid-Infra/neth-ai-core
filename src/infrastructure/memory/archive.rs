use chrono::{DateTime, Datelike, NaiveDate, Utc};
use reqwest::{Client, Url};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashSet, time::Duration};

pub(super) const RESULT_LIMIT: usize = 8;
const RESPONSE_LIMIT: usize = 128 * 1024;

#[derive(Deserialize)]
struct SearchResults {
    matches: Vec<ArchiveRecord>,
}

#[derive(Deserialize)]
pub(super) struct ArchiveRecord {
    pub(super) source_id: String,
    pub(super) source_url: String,
    pub(super) body: String,
}

#[derive(Deserialize)]
struct Observation {
    schema_version: u8,
    source: String,
    title: String,
    source_url: String,
    series: String,
    material: String,
    observed_at: String,
    retrieved_at: DateTime<Utc>,
    value: f64,
    unit: String,
    quality: Option<String>,
    freshness_at_retrieval: Option<String>,
}

fn storage_path(base: &Url) -> Result<Url, String> {
    let host = base.host_str().unwrap_or_default();
    let cloud = base.scheme() == "https"
        && base.port().is_none()
        && host.starts_with("neth-back-db.internal.")
        && host.ends_with(".azurecontainerapps.io");
    let compose = host == "neth-back-db" && matches!(base.scheme(), "http" | "https");
    if !(cloud || compose)
        || base.path() != "/"
        || base.query().is_some()
        || base.fragment().is_some()
        || !base.username().is_empty()
        || base.password().is_some()
    {
        return Err("Archive origin does not identify the private storage service.".into());
    }
    base.join("/internal/evidence/search")
        .map_err(|_| "Invalid archive origin.".into())
}

pub(super) fn record_id_matches(id: &str, material: &str) -> bool {
    let prefix = format!("market:{material}:");
    id.strip_prefix(&prefix)
        .is_some_and(|digest| digest.len() == 40 && digest.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub(super) fn dataset_url(source: &str) -> Option<Url> {
    let url = Url::parse(source).ok()?;
    (source.len() <= 2048
        && url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none())
    .then_some(url)
}

pub(super) fn eurostat_filters(url: &Url, sector: &str) -> bool {
    let filters = [
        ("nace_r2", sector),
        ("unit", "I21"),
        ("freq", "M"),
        ("s_adj", "NSA"),
        ("indic_bt", "PRC_PRR"),
        ("geo", "EU27_2020"),
    ];
    filters.iter().all(|(field, value)| {
        let mut matches = url.query_pairs().filter(|(key, _)| key == *field);
        matches.next().is_some_and(|(_, actual)| actual == *value) && matches.next().is_none()
    })
}

fn validate_observation(value: &Observation, url: &Url) -> Option<(&'static str, &'static str)> {
    if value.material == "power_market" {
        let instant = DateTime::parse_from_rfc3339(&value.observed_at).ok()?;
        return (value.series == "ods162"
            && value.source == "Elia"
            && value.unit == "EUR/MWh"
            && url.host_str() == Some("opendata.elia.be")
            && url.path() == "/api/explore/v2.1/catalog/datasets/ods162/records"
            && matches!(value.quality.as_deref(), Some("Validated" | "NotValidated"))
            && instant <= value.retrieved_at)
            .then_some(("Elia", "Belgian quarter-hour imbalance settlement"));
    }
    let (sector, title) = match value.material.as_str() {
        "cable" => ("C2444", "EU-27 producer prices · Copper production"),
        "line" => ("C2442", "EU-27 producer prices · Aluminium production"),
        "substation" => (
            "C2711",
            "EU-27 producer prices · Electrical equipment manufacturing",
        ),
        _ => return None,
    };
    let period = NaiveDate::parse_from_str(&value.observed_at, "%Y-%m-%d").ok()?;
    (value.series == sector
        && value.source == "Eurostat"
        && value.unit == "Index (2021 = 100)"
        && value.value > 0.0
        && url.host_str() == Some("ec.europa.eu")
        && url.path() == "/eurostat/api/dissemination/statistics/1.0/data/sts_inpp_m"
        && eurostat_filters(url, sector)
        && period.day() == 1
        && period.format("%Y-%m-%d").to_string() == value.observed_at
        && period <= value.retrieved_at.date_naive())
    .then_some(("Eurostat", title))
}

pub(super) fn archived_value(
    record: ArchiveRecord,
    topic: &str,
    now: DateTime<Utc>,
) -> Option<Value> {
    if record.body.len() > 8192 {
        return None;
    }
    let obs: Observation = serde_json::from_str(&record.body).ok()?;
    let in_scope = topic == "market"
        || topic == obs.material
        || (topic == "procurement" && obs.material != "power_market");
    if !in_scope
        || obs.schema_version != 1
        || obs.retrieved_at > now
        || !obs.value.is_finite()
        || record.source_url != obs.source_url
        || !record_id_matches(&record.source_id, &obs.material)
    {
        return None;
    }
    let url = dataset_url(&obs.source_url)?;
    let (publisher, title) = validate_observation(&obs, &url)?;
    // Derive labels from the known adapter vocabulary. Untrusted title/body prose
    // and score do not enter the model's context through the archive.
    let quality = if publisher == "Elia" {
        obs.quality.as_deref()
    } else if obs.quality.as_deref() == Some("i")
        || obs.title.ends_with("(latest value imputed by Eurostat)")
    {
        Some("imputed")
    } else if obs.quality.as_deref() == Some("p")
        || obs.title.ends_with("(latest value provisional)")
    {
        Some("provisional")
    } else if obs.quality.as_deref() == Some("e") || obs.title.ends_with("(latest value estimated)")
    {
        Some("estimated")
    } else if obs.quality.as_ref().is_some_and(|q| !q.is_empty())
        || obs
            .title
            .ends_with("(latest value carries a Eurostat quality flag)")
    {
        Some("flagged")
    } else {
        None
    };
    let freshness = obs
        .freshness_at_retrieval
        .as_deref()
        .filter(|state| matches!(*state, "current" | "stale"));
    Some(json!({
        "source_id": record.source_id, "publisher": publisher, "title": title,
        "material": obs.material, "series": obs.series, "url": url.as_str(),
        "observed_at": obs.observed_at, "retrieved_at": obs.retrieved_at,
        "value": obs.value, "unit": obs.unit, "quality": quality, "freshness_at_retrieval": freshness,
        "provenance": "stored_observation"
    }))
}

/// Search the scheduler's shared, public observation archive. Client redirects
/// must be disabled at construction so bearer credentials stay on the private origin.
pub async fn search(
    client: &Client,
    base: &Url,
    token: &str,
    query: &str,
    topic: &str,
) -> Result<Vec<Value>, String> {
    let endpoint = storage_path(base)?;
    if token.is_empty() || query.trim().is_empty() || query.chars().count() > 2048 {
        return Err(
            "Archive lookup needs a bounded query and configured service credential.".into(),
        );
    }
    let scope = match topic {
        "procurement" | "market" => "market",
        "power_market" | "cable" | "line" | "substation" => topic,
        _ => return Err("Unsupported archive topic.".into()),
    };
    let body = json!({"owner":"system:market","query":query,"topics":[scope],"limit":RESULT_LIMIT});
    let mut response = client
        .post(endpoint.clone())
        .bearer_auth(token)
        .json(&body)
        .timeout(Duration::from_secs(5))
        .send()
        .await
        .map_err(|_| "The observation archive could not be reached.")?;
    if response.url() != &endpoint || !response.status().is_success() {
        return Err(format!(
            "The observation archive returned HTTP {}.",
            response.status()
        ));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Archive transfer interrupted.")?
    {
        if chunk.len() > RESPONSE_LIMIT - bytes.len() {
            return Err("The observation archive exceeded the response limit.".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    let results: SearchResults = serde_json::from_slice(&bytes)
        .map_err(|_| "The observation archive returned invalid records.")?;
    if results.matches.len() > RESULT_LIMIT {
        return Err("The observation archive returned too many records.".into());
    }
    let now = Utc::now();
    let mut seen = HashSet::new();
    Ok(results
        .matches
        .into_iter()
        .filter(|record| seen.insert(record.source_id.clone()))
        .filter_map(|record| archived_value(record, topic, now))
        .collect())
}
