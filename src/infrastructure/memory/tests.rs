use super::{
    add_archive_card,
    archive::{ArchiveRecord, archived_value},
};
use crate::api::Outcome;
use serde_json::{Value, json};

fn record(url: &str) -> ArchiveRecord {
    let body = json!({
        "schema_version":1, "series":"ods162", "material":"power_market","source":"Elia",
        "title":"Untrusted text","source_url":url, "observed_at":"2026-01-14T01:00:00Z",
        "retrieved_at":"2026-01-15T12:30:00Z","value":-2.34,"unit":"EUR/MWh","quality":"Validated"
    });
    ArchiveRecord {
        source_id: format!("market:power_market:{}", "a".repeat(40)),
        source_url: url.into(),
        body: body.to_string(),
    }
}

#[test]
fn retains_distinct_observation_and_receipt_dates_with_derived_labels() {
    let row = record("https://opendata.elia.be/api/explore/v2.1/catalog/datasets/ods162/records");
    let now = "2026-01-16T00:00:00Z".parse().unwrap();
    let value = archived_value(row, "market", now).unwrap();
    assert_eq!(value["observed_at"], "2026-01-14T01:00:00Z");
    assert_eq!(value["retrieved_at"], "2026-01-15T12:30:00Z");
    assert_eq!(value["value"], -2.34);
    assert_ne!(value["title"], "Untrusted text");
    assert!(value.get("published_at").is_none());
}

#[test]
fn rejects_nonpublisher_origin_cross_topic_and_invalid_source_quality() {
    let now = "2026-01-16T00:00:00Z".parse().unwrap();
    let official = "https://opendata.elia.be/api/explore/v2.1/catalog/datasets/ods162/records";
    assert!(archived_value(record("https://example.org"), "market", now).is_none());
    assert!(archived_value(record(official), "cable", now).is_none());
    let mut row = record(official);
    row.body = row.body.replace("Validated", "DataIssue");
    assert!(archived_value(row, "market", now).is_none());
}

#[test]
fn validates_eurostat_dimensions_and_preserves_imputed_quality() {
    let url = "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/sts_inpp_m?nace_r2=C2444&unit=I21&freq=M&s_adj=NSA&indic_bt=PRC_PRR&geo=EU27_2020";
    let make = |url: &str| {
        let body = json!({"schema_version":1,"material":"cable","series":"C2444",
            "unit":"Index (2021 = 100)","source":"Eurostat","value":152.0,
            "title":"Copper production","source_url":url,"observed_at":"2026-01-01",
            "retrieved_at":"2026-02-02T00:00:00Z","quality":"i","freshness_at_retrieval":"current"});
        ArchiveRecord {
            source_id: format!("market:cable:{}", "1".repeat(40)),
            source_url: url.to_owned(),
            body: body.to_string(),
        }
    };
    let now = "2026-02-03T00:00:00Z".parse().unwrap();
    let accepted = archived_value(make(url), "procurement", now).unwrap();
    assert_eq!(accepted["quality"], "imputed");
    assert_eq!(accepted["freshness_at_retrieval"], "current");
    assert!(archived_value(make(&url.replace("C2444", "C2442")), "cable", now).is_none());
}

fn fixture() -> (Outcome, Value) {
    let url = "https://opendata.elia.be/api/explore/v2.1/catalog/datasets/ods162/records";
    let date = "2026-01-14T01:00:00Z";
    let row = archived_value(
        record(url),
        "market",
        "2026-01-16T00:00:00Z".parse().unwrap(),
    )
    .unwrap();
    let outcome = Outcome {
        text: "Elia".into(),
        cards: vec![],
        sources: vec![json!({"publisher":"Elia",
        "url":url,"date":date,"observed_at":date})],
        requires_review: false,
        data: json!({"status":"provisional","power_market":{"as_of":date,"latest_price":5.0,
        "price_unit":"EUR/MWh"}}),
    };
    (outcome, row)
}

#[test]
fn prefers_a_different_capture_for_same_period_and_preserves_both_references() {
    let (mut outcome, row) = fixture();
    let mut prior = row.clone();
    prior["observed_at"] = json!("2026-01-14T00:45:00Z");
    add_archive_card(&mut outcome, "de", vec![prior, row]);
    assert_eq!(outcome.data["archive"][0]["kind"], "different_capture");
    let archived = &outcome.data["archive"][0];
    assert_eq!(archived["publisher"], "Elia");
    assert_eq!(archived["material"], "power_market");
    assert_eq!(archived["provenance"], "stored_observation");
    assert!(archived["title"].is_string());
    assert!(
        outcome.cards[0]["body"]
            .as_str()
            .unwrap()
            .contains("[Validated]")
    );
    assert_eq!(outcome.sources.len(), 2);
    assert_eq!(
        outcome.cards[0]["sources"][0]["date"],
        "2026-01-14T01:00:00Z"
    );
    assert_eq!(
        outcome.cards[0]["sources"][0]["retrieved_at"],
        "2026-01-15T12:30:00Z"
    );
    assert!(
        outcome.cards[0]["body"]
            .as_str()
            .unwrap()
            .contains("-2,34 EUR/MWh")
    );
}

#[test]
fn skips_duplicate_captures_and_cross_unit_matches_but_labels_stale_prior_periods() {
    let (mut outcome, mut row) = fixture();
    let mut same = row.clone();
    same["value"] = json!(5.0);
    let mut wrong = row.clone();
    wrong["unit"] = json!("GBP/MWh");
    add_archive_card(&mut outcome, "en", vec![same, wrong]);
    assert!(outcome.cards.is_empty());
    row["observed_at"] = json!("2026-01-13T11:15:00Z");
    row["freshness_at_retrieval"] = json!("stale");
    add_archive_card(&mut outcome, "es", vec![row]);
    assert_eq!(outcome.data["archive"][0]["kind"], "prior_period");
    assert!(
        outcome.cards[0]["body"]
            .as_str()
            .unwrap()
            .contains("dato antiguo")
    );
}
