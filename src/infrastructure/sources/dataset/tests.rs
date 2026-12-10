use super::super::series_url;
use super::*;
use crate::domain::Material;
use serde_json::json;

fn sample() -> (Dataset, Sector, Url) {
    let sector = Sector::from(Material::Cable);
    let url = Url::parse(
        "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/sts_inpp_m",
    )
    .unwrap();
    let mut axes = serde_json::Map::new();
    for (axis, value) in dimensions(sector.code, Country::default()) {
        axes.insert(axis.into(), json!({"category":{"index":{(value):0},"label":{(value):format!("published {value}")}}}));
    }
    axes.insert(
        "time".into(),
        json!({"category":{"index":{"2024-11":0,"2024-12":1,"2025-01":2}}}),
    );
    let dataset = serde_json::from_value(json!({
        "class":"dataset","source":"ESTAT","label":"Producer prices in industry, total - monthly data",
        "extension":{"lang":"EN","status":{"label":{"i":"imputed by Eurostat"}}},
        "id":["freq","indic_bt","nace_r2","s_adj","unit","geo","time"],
        "size":[1,1,1,1,1,1,3],"dimension":axes,"value":{"0":99.1,"1":100.2},"status":{"1":"i"}
    }))
    .unwrap();
    (dataset, sector, url)
}

#[test]
fn missing_month_is_omitted_and_latest_imputation_remains_visible() {
    let (dataset, sector, url) = sample();
    let output = market_series(dataset, &sector, url, "en", Country::default())
        .unwrap()
        .unwrap();
    assert_eq!(output.observations.len(), 2);
    assert_eq!(output.observations[1].date, "2024-12-01");
    assert_eq!(output.observations[1].value, 100.2);
    assert!(output.title.contains("imputed"));
}

#[test]
fn retains_status_labels_and_unlabelled_codes_only_for_observed_months() {
    let (mut dataset, sector, url) = sample();
    dataset.status.insert(0, "p".into());
    dataset.status.insert(2, "i".into());
    let series = market_series(dataset, &sector, url, "en", Country::default())
        .unwrap()
        .unwrap();
    assert_eq!(series.quality.as_deref(), Some("i"));
    assert_eq!(
        series.quality_by_month,
        BTreeMap::from([
            ("2024-11".into(), "p".into()),
            ("2024-12".into(), "imputed by Eurostat".into()),
        ])
    );
}

#[test]
fn wrong_unit_duplicate_period_index_and_untrusted_data_origin_are_rejected() {
    let (mut dataset, sector, mut url) = sample();
    dataset.dimension.remove("unit");
    assert!(market_series(dataset, &sector, url.clone(), "en", Country::default()).is_err());
    let (mut dataset, _, _) = sample();
    dataset
        .dimension
        .get_mut("time")
        .unwrap()
        .category
        .index
        .insert("2024-12".into(), 0);
    assert!(market_series(dataset, &sector, url.clone(), "en", Country::default()).is_err());
    url.set_host(Some("example.com")).unwrap();
    assert!(series_url(&url, &sector, "en", Country::default()).is_err());
}

#[test]
fn localized_publisher_labels_and_declared_language_survive() {
    let (mut dataset, sector, url) = sample();
    dataset.extension.lang = "DE".into();
    dataset.label = "Erzeugerpreise in der Industrie - monatliche Daten".into();
    dataset
        .dimension
        .get_mut("nace_r2")
        .unwrap()
        .category
        .label
        .insert(
            "C2444".into(),
            "Erzeugung und erste Bearbeitung von Kupfer".into(),
        );
    let result = market_series(dataset, &sector, url, "de", Country::default())
        .unwrap()
        .unwrap();
    assert_eq!(result.source_language, "de");
    assert_eq!(
        result.dataset_label,
        "Erzeugerpreise in der Industrie - monatliche Daten"
    );
    assert!(result.title.contains("Bearbeitung von Kupfer"));
}

#[test]
fn mismatched_language_and_absent_publisher_labels_are_rejected() {
    let (dataset, sector, url) = sample();
    assert!(market_series(dataset, &sector, url.clone(), "fr", Country::default()).is_err());
    let (mut dataset, _, _) = sample();
    dataset.label = " ".into();
    assert!(market_series(dataset, &sector, url.clone(), "en", Country::default()).is_err());
    let (mut dataset, _, _) = sample();
    dataset
        .dimension
        .get_mut("unit")
        .unwrap()
        .category
        .label
        .clear();
    assert!(market_series(dataset, &sector, url, "en", Country::default()).is_err());
}

#[test]
fn only_available_publisher_languages_are_requested() {
    for (locale, expected) in [
        ("en", "en"),
        ("de", "de"),
        ("fr", "fr"),
        ("es", "en"),
        ("it", "en"),
    ] {
        let (_, sector, base) = sample();
        let url = series_url(&base, &sector, locale, Country::default()).unwrap();
        assert!(url.query_pairs().any(|(k, v)| k == "lang" && v == expected));
    }
}

#[test]
fn national_series_rejects_aggregate_fallback_and_accepts_verified_empty_data() {
    let country: Country = serde_json::from_value(json!("GR")).unwrap();
    let (dataset, sector, base) = sample();
    let url = series_url(&base, &sector, "en", country).unwrap();
    assert!(
        url.query_pairs()
            .any(|(name, value)| name == "geo" && value == "EL")
    );
    assert!(market_series(dataset, &sector, url.clone(), "en", country).is_err());
    let (mut dataset, sector, _) = sample();
    let geo = &mut dataset.dimension.get_mut("geo").unwrap().category;
    geo.index = BTreeMap::from([("EL".into(), 0)]);
    geo.label = BTreeMap::from([("EL".into(), "Greece".into())]);
    dataset.value.clear();
    assert!(
        market_series(dataset, &sector, url, "en", country)
            .unwrap()
            .is_none()
    );
}
