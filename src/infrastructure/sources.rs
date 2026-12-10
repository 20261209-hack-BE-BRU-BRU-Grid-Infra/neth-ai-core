mod dataset;

use crate::domain::{Material, Observation};
use reqwest::{Client, Url};
use std::time::Duration;

const DATASET_PATH: &str = "/eurostat/api/dissemination/statistics/1.0/data/sts_inpp_m";
const WINDOW: usize = 60;
const MAX_BYTES: usize = 128 * 1024;

pub struct MarketSeries {
    pub title: String,
    pub dataset_label: String,
    pub source_language: String,
    pub publisher: String,
    pub url: String,
    pub unit: String,
    pub quality: Option<String>,
    pub observations: Vec<Observation>,
}

struct Sector {
    code: &'static str,
}

impl From<Material> for Sector {
    fn from(material: Material) -> Self {
        match material {
            Material::Cable => Self { code: "C2444" },
            Material::Line => Self { code: "C2442" },
            Material::Substation => Self { code: "C2711" },
        }
    }
}

fn dimensions(code: &str) -> [(&str, &str); 6] {
    [
        ("freq", "M"),
        ("indic_bt", "PRC_PRR"),
        ("nace_r2", code),
        ("s_adj", "NSA"),
        ("unit", "I21"),
        ("geo", "EU27_2020"),
    ]
}

fn source_language(locale: &str) -> &'static str {
    match locale {
        "de" => "de",
        "fr" => "fr",
        _ => "en",
    }
}

fn query_url(base: &Url, code: &str, language: &str) -> Result<Url, String> {
    if base.scheme() != "https"
        || base.host_str() != Some("ec.europa.eu")
        || base.path() != DATASET_PATH
        || base.port().is_some()
        || !base.username().is_empty()
        || base.password().is_some()
        || base.query().is_some()
        || base.fragment().is_some()
    {
        return Err(
            "The configured endpoint must be the official Eurostat producer-price dataset.".into(),
        );
    }
    let mut url = base.clone();
    url.query_pairs_mut()
        .extend_pairs(dimensions(code))
        .append_pair("lang", language)
        .append_pair("lastTimePeriod", &WINDOW.to_string());
    Ok(url)
}

/// The caller supplies a client with redirects disabled. Only this one configured
/// dataset and the predefined material filters are reachable through this adapter.
pub async fn fetch(
    client: &Client,
    material: Material,
    dataset_url: &Url,
) -> Result<MarketSeries, String> {
    fetch_localized(client, material, dataset_url, "en").await
}

pub async fn fetch_localized(
    client: &Client,
    material: Material,
    dataset_url: &Url,
    locale: &str,
) -> Result<MarketSeries, String> {
    let sector = Sector::from(material);
    let language = source_language(locale);
    let url = query_url(dataset_url, sector.code, language)?;
    let mut response = client
        .get(url.clone())
        .timeout(Duration::from_secs(8))
        .send()
        .await
        .map_err(|_| "Eurostat could not be reached before the request deadline.")?;
    if !response.status().is_success() || response.url() != &url {
        return Err(format!(
            "Eurostat did not return the requested dataset (HTTP {}).",
            response.status()
        ));
    }
    if response
        .content_length()
        .is_some_and(|n| n > MAX_BYTES as u64)
    {
        return Err("Eurostat response exceeded the dataset size limit.".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Eurostat response was interrupted.")?
    {
        if chunk.len() > MAX_BYTES - bytes.len() {
            return Err("Eurostat response exceeded the dataset size limit.".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    dataset::decode(&bytes, &sector, url, language)
}
