use std::time::Duration;

use chrono::{DateTime, SecondsFormat, Timelike, Utc};
use reqwest::{Client, Url};
use serde::Deserialize;
use serde_json::{Value, json};

// The allowlist is intentionally independent of the endpoint supplied by configuration.
const HOST: &str = "opendata.elia.be";
const LIVE_PATH: &str = "/api/explore/v2.1/catalog/datasets/ods162/records";
const ARCHIVE_PATH: &str = "/api/explore/v2.1/catalog/datasets/ods134/records";
const SELECT: &str = "datetime,imbalanceprice,systemimbalance,qualitystatus,resolutioncode";
const WINDOW: usize = 4;
const BODY_LIMIT: usize = 32_768;

#[derive(Deserialize)]
struct Record {
    datetime: DateTime<Utc>,
    resolutioncode: String,
    qualitystatus: Option<String>,
    imbalanceprice: Option<f64>,
    systemimbalance: Option<f64>,
}

impl Record {
    fn quality(&self) -> &'static str {
        match self.qualitystatus.as_deref() {
            Some("NotValidated") => "NotValidated",
            Some("Validated") => "Validated",
            Some("DataIssue") => "DataIssue",
            _ => "Unknown",
        }
    }

    fn comparable_price(&self) -> Option<f64> {
        match self.quality() {
            "NotValidated" | "Validated" => self.imbalanceprice,
            _ => None,
        }
    }
}

#[derive(Deserialize)]
struct Records {
    results: Vec<Record>,
}

fn approved_endpoint(input: &str) -> Result<Url, String> {
    let url = Url::parse(input).map_err(|_| "Invalid Elia endpoint URL")?;
    if url.scheme() != "https"
        || url.host_str() != Some(HOST)
        || url.path() != LIVE_PATH
        || url.port().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("Elia endpoint must identify the approved public ods162 records API".into());
    }
    Ok(url)
}

fn window_link(endpoint: &Url, path: &str, first: DateTime<Utc>, last: DateTime<Utc>) -> Url {
    let iso = |time: DateTime<Utc>| time.to_rfc3339_opts(SecondsFormat::Secs, true);
    let range = format!(
        "datetime >= date'{}' and datetime <= date'{}'",
        iso(first),
        iso(last)
    );
    let mut url = endpoint.clone();
    url.set_path(path);
    url.query_pairs_mut()
        .append_pair("where", &range)
        .append_pair("select", SELECT)
        .append_pair("order_by", "datetime desc")
        .append_pair("limit", "4");
    url
}

fn summarize(
    mut records: Vec<Record>,
    retrieved_at: DateTime<Utc>,
    endpoint: &Url,
) -> Result<Value, String> {
    if records.is_empty() || records.len() > WINDOW {
        return Err("Elia did not return one to four settlement intervals".into());
    }
    records.sort_unstable_by_key(|row| row.datetime);
    if records
        .windows(2)
        .any(|rows| rows[0].datetime == rows[1].datetime)
        || records.iter().any(|row| {
            row.datetime > retrieved_at
                || row.resolutioncode != "PT15M"
                || row.datetime.minute() % 15 != 0
                || row.datetime.second() != 0
                || row.datetime.nanosecond() != 0
        })
    {
        return Err("Elia returned conflicting or invalid quarter-hour timestamps".into());
    }
    let first = records[0].datetime;
    let latest = &records[records.len() - 1];
    let prices: Vec<f64> = records
        .iter()
        .filter_map(Record::comparable_price)
        .collect();
    let age = (retrieved_at - latest.datetime).num_minutes();
    let status = if age > 120 {
        "stale"
    } else if latest.comparable_price().is_none() {
        "latest_price_withheld"
    } else if latest.quality() == "NotValidated" {
        "provisional"
    } else {
        "validated"
    };
    let samples: Vec<Value> = records
        .iter()
        .map(|row| {
            json!({
                "interval_start": row.datetime,
                "quality": row.quality(),
                "published_price": row.imbalanceprice,
                "published_system_imbalance": row.systemimbalance,
                "price_in_summary": row.comparable_price().is_some()
            })
        })
        .collect();
    Ok(json!({
        "dataset": "ods162",
        "publisher": "Elia",
        "metric": "belgian_imbalance_settlement_price",
        "price_unit": "EUR/MWh",
        "system_imbalance_unit": "MW",
        "resolution": "PT15M",
        "as_of": latest.datetime,
        "retrieved_at": retrieved_at,
        "status": status,
        "age_minutes": age,
        "latest_quality": latest.quality(),
        "latest_price": latest.comparable_price(),
        "price_range": {
            "minimum": prices.iter().copied().reduce(f64::min),
            "maximum": prices.iter().copied().reduce(f64::max),
            "included_count": prices.len(),
            "reported_count": records.len()
        },
        "observations": samples,
        "source_url": window_link(endpoint, LIVE_PATH, first, latest.datetime).as_str(),
        "archive_url": window_link(endpoint, ARCHIVE_PATH, first, latest.datetime).as_str(),
        "scope": "Belgian quarter-hour imbalance settlement. A market signal for BRP discussions. Equipment costs, supplier performance and contract prices require other evidence."
    }))
}

pub async fn fetch(client: &Client, endpoint: &str) -> Result<Value, String> {
    let url = approved_endpoint(endpoint)?;
    let mut response = client
        .get(url.clone())
        .query(&[
            ("select", SELECT),
            ("order_by", "datetime desc"),
            ("limit", "4"),
        ])
        .timeout(Duration::from_secs(8))
        .send()
        .await
        .map_err(|_| "Elia Open Data could not be reached")?;
    if !response.status().is_success() {
        return Err(format!(
            "Elia Open Data returned HTTP {}",
            response.status().as_u16()
        ));
    }
    if response
        .content_length()
        .is_some_and(|size| size > BODY_LIMIT as u64)
    {
        return Err("Elia response exceeds the public snapshot size limit".into());
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Elia response could not be read")?
    {
        if chunk.len() > BODY_LIMIT - body.len() {
            return Err("Elia response exceeds the public snapshot size limit".into());
        }
        body.extend_from_slice(&chunk);
    }
    let records: Records =
        serde_json::from_slice(&body).map_err(|_| "Elia returned unrecognised settlement data")?;
    summarize(records.results, Utc::now(), &url)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(at: &str, price: Option<f64>, quality: &str) -> Record {
        Record {
            datetime: at.parse().unwrap(),
            imbalanceprice: price,
            systemimbalance: Some(-3.0),
            resolutioncode: "PT15M".into(),
            qualitystatus: Some(quality.into()),
        }
    }

    fn summarize_at(rows: Vec<Record>) -> Result<Value, String> {
        let endpoint = approved_endpoint(&format!("https://{HOST}{LIVE_PATH}"))?;
        summarize(rows, "2026-12-10T16:52:00Z".parse().unwrap(), &endpoint)
    }

    #[test]
    fn provisional_and_negative_observations_are_preserved_and_dated() {
        let snapshot = summarize_at(vec![
            row("2026-12-10T16:30:00Z", Some(-20.0), "NotValidated"),
            row("2026-12-10T16:15:00Z", Some(10.0), "Validated"),
        ])
        .unwrap();
        assert_eq!(snapshot["price_range"]["minimum"], -20.0);
        assert_eq!(snapshot["price_range"]["maximum"], 10.0);
        assert_eq!(snapshot["status"], "provisional");
        let citation = Url::parse(snapshot["archive_url"].as_str().unwrap()).unwrap();
        assert_eq!(citation.path(), ARCHIVE_PATH);
        assert!(citation.query_pairs().any(|(key, value)| key == "where"
            && value == "datetime >= date'2026-12-10T16:15:00Z' and datetime <= date'2026-12-10T16:30:00Z'"));
    }

    #[test]
    fn flagged_latest_price_is_visible_only_as_an_excluded_publisher_value() {
        let snapshot = summarize_at(vec![
            row("2026-12-10T16:30:00Z", Some(8.0), "DataIssue"),
            row("2026-12-10T16:15:00Z", None, "NotValidated"),
        ])
        .unwrap();
        assert_eq!(snapshot["status"], "latest_price_withheld");
        assert!(snapshot["latest_price"].is_null());
        assert!(snapshot["price_range"]["maximum"].is_null());
        assert_eq!(snapshot["price_range"]["included_count"], 0);
        assert_eq!(snapshot["observations"][1]["published_price"], 8.0);
    }

    #[test]
    fn stale_empty_duplicate_future_and_unsupported_endpoint_cases() {
        let observation = || row("2026-12-09T16:30:00Z", Some(0.0), "Validated");
        assert_eq!(
            summarize_at(vec![observation()]).unwrap()["status"],
            "stale"
        );
        assert!(summarize_at(vec![]).is_err());
        assert!(summarize_at(vec![observation(), observation()]).is_err());
        assert!(summarize_at(vec![row("2026-12-10T17:00:00Z", Some(1.0), "Validated")]).is_err());
        assert!(approved_endpoint(&format!("https://unapproved.example{LIVE_PATH}")).is_err());
    }
}
