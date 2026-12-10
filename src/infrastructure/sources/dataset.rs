use super::{MarketSeries, Sector, WINDOW, dimensions};
use crate::domain::{Country, Observation};
use reqwest::Url;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Dataset {
    class: String,
    label: String,
    extension: Extension,
    source: String,
    id: Vec<String>,
    size: Vec<usize>,
    dimension: BTreeMap<String, Dimension>,
    value: BTreeMap<usize, f64>,
    #[serde(default)]
    status: BTreeMap<usize, String>,
}

#[derive(Deserialize)]
struct Extension {
    lang: String,
    #[serde(default)]
    status: StatusLabels,
}

#[derive(Default, Deserialize)]
struct StatusLabels {
    #[serde(default)]
    label: BTreeMap<String, String>,
}

impl Dataset {
    fn status_at(&self, index: usize) -> Option<(&str, &str)> {
        let code = self.status.get(&index).filter(|code| !code.is_empty())?;
        let label = self
            .extension
            .status
            .label
            .get(code)
            .filter(|label| !label.trim().is_empty())
            .unwrap_or(code);
        Some((code, label))
    }
}

#[derive(Deserialize)]
struct Dimension {
    category: Category,
}

#[derive(Deserialize)]
struct Category {
    index: BTreeMap<String, usize>,
    #[serde(default)]
    label: BTreeMap<String, String>,
}

pub(super) fn decode(
    bytes: &[u8],
    sector: &Sector,
    url: Url,
    language: &str,
    country: Country,
) -> Result<Option<MarketSeries>, String> {
    let dataset =
        serde_json::from_slice(bytes).map_err(|_| "Eurostat returned an unreadable dataset.")?;
    market_series(dataset, sector, url, language, country)
}

fn valid_period(period: &str) -> bool {
    let bytes = period.as_bytes();
    bytes.len() == 7
        && bytes[4] == b'-'
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && matches!(
            &bytes[5..],
            b"01"
                | b"02"
                | b"03"
                | b"04"
                | b"05"
                | b"06"
                | b"07"
                | b"08"
                | b"09"
                | b"10"
                | b"11"
                | b"12"
        )
}

fn category_label<'a>(dataset: &'a Dataset, axis: &str, code: &str) -> Result<&'a str, String> {
    dataset
        .dimension
        .get(axis)
        .and_then(|dimension| dimension.category.label.get(code))
        .map(String::as_str)
        .filter(|label| !label.trim().is_empty())
        .ok_or_else(|| format!("Eurostat omitted the {axis} category label."))
}

fn market_series(
    dataset: Dataset,
    sector: &Sector,
    url: Url,
    language: &str,
    country: Country,
) -> Result<Option<MarketSeries>, String> {
    if !dataset.extension.lang.eq_ignore_ascii_case(language) || dataset.label.trim().is_empty() {
        return Err("Eurostat returned missing or unexpected localized metadata.".into());
    }
    let selected = dimensions(sector.code, country);
    let expected = selected.iter().map(|&(name, _)| name).chain(["time"]);
    if dataset.class != "dataset"
        || dataset.source != "ESTAT"
        || !dataset.id.iter().map(String::as_str).eq(expected)
        || dataset.size.len() != 7
        || dataset.size[..6] != [1; 6]
        || dataset.size[6] > WINDOW
    {
        return Err("Eurostat returned a different source, shape or frequency.".into());
    }
    for (name, value) in selected {
        let index = dataset.dimension.get(name).map(|d| &d.category.index);
        if !index.is_some_and(|items| items.len() == 1 && items.get(value) == Some(&0)) {
            return Err(format!("Eurostat returned a different {name} dimension."));
        }
    }
    let periods = &dataset
        .dimension
        .get("time")
        .ok_or("Eurostat omitted the time dimension.")?
        .category
        .index;
    if periods.len() != dataset.size[6] || dataset.value.keys().any(|index| *index >= periods.len())
    {
        return Err("Eurostat returned inconsistent time indexes.".into());
    }
    let mut used = vec![false; periods.len()];
    let mut observations = Vec::new();
    let mut quality_by_month = BTreeMap::new();
    let mut latest_status = None;
    // Period keys are chronological in this map. Missing observations have no
    // value entry in JSON-stat; a future or unpublished month is never filled.
    for (period, &index) in periods {
        if !valid_period(period) || index >= used.len() || used[index] {
            return Err("Eurostat returned an invalid or duplicate monthly index.".into());
        }
        used[index] = true;
        if let Some(&value) = dataset.value.get(&index) {
            if !value.is_finite() || value <= 0.0 {
                return Err("Eurostat returned an invalid producer-price index.".into());
            }
            observations.push(Observation {
                date: format!("{period}-01"),
                value,
            });
            latest_status = dataset.status_at(index);
            if let Some((_, label)) = latest_status {
                quality_by_month.insert(period.clone(), label.to_owned());
            }
        }
    }
    if observations.is_empty() {
        return Ok(None);
    }
    let sector_label = category_label(&dataset, "nace_r2", sector.code)?;
    let geo_label = category_label(&dataset, "geo", country.eurostat_geo())?;
    category_label(&dataset, "unit", "I21")?;
    let mut title = format!("{geo_label} · {sector_label}");
    if let Some((_, label)) = latest_status {
        title.push_str(&format!(" ({label})"));
    }
    let quality = latest_status.map(|(code, _)| code.to_owned());
    Ok(Some(MarketSeries {
        country,
        title,
        dataset_label: dataset.label,
        source_language: dataset.extension.lang.to_ascii_lowercase(),
        publisher: "Eurostat".into(),
        url: url.to_string(),
        // The archive uses a stable unit identity across all source languages.
        unit: "Index (2021 = 100)".into(),
        quality,
        quality_by_month,
        observations,
    }))
}

#[cfg(test)]
mod tests;
