use crate::State;
use crate::domain::{self, EvidenceStatus, Material};
use crate::infrastructure::{elia, sources};
use chrono::{NaiveDate, Utc};
use serde_json::{Value, json};

struct Feed {
    status: Value,
    signal: Option<Value>,
}

fn unavailable(source: &str, material: Value) -> Feed {
    Feed {
        status: json!({"source":source,"material":material,"status":"unavailable"}),
        signal: None,
    }
}

fn eurostat_feed(
    material: Material,
    result: Result<sources::MarketSeries, String>,
    as_of: NaiveDate,
) -> Feed {
    let series = match result {
        Ok(series) => series,
        Err(_) => return unavailable("Eurostat", json!(material)),
    };
    // Reuse the procurement analysis's calendar-month age and validity rules.
    let analysis = match domain::analyze(&series.observations, as_of, 1, 0.0) {
        Ok(analysis) => analysis,
        Err(_) => return unavailable("Eurostat", json!(material)),
    };
    let freshness = if analysis.status == EvidenceStatus::StaleSource {
        "stale"
    } else {
        "current"
    };

    Feed {
        status: json!({"source":series.publisher,"material":material,"status":"ok","freshness":freshness}),
        signal: Some(json!({
            "title":series.title, "source":series.publisher, "url":series.url,
            "observed_at":analysis.latest.date, "material":material, "value":analysis.latest.value,
            "unit":series.unit, "quality":series.quality, "freshness":freshness,
            "language":series.source_language, "dataset_label":series.dataset_label,
        })),
    }
}

fn elia_feed(result: Result<Value, String>) -> Feed {
    let sample = match result {
        Ok(sample) => sample,
        Err(_) => return unavailable("Elia", json!("power_market")),
    };
    let freshness = if sample["status"] == "stale" {
        "stale"
    } else {
        "current"
    };
    // The Elia adapter withholds the latest price when the publisher flags a data issue.
    let signal = sample["latest_price"].as_f64().map(|value| {
        json!({
            "title":"Belgian quarter-hour imbalance settlement price", "source":"Elia",
            "url":sample["source_url"], "observed_at":sample["as_of"],
            "material":"power_market", "value":value, "unit":sample["price_unit"],
            "quality":sample["latest_quality"], "freshness":freshness,
        })
    });
    let status = json!({
        "source":"Elia", "material":"power_market", "status":"ok", "freshness":freshness,
        "quality":sample["latest_quality"], "observed_at":sample["as_of"],
        "value_available":signal.is_some(),
    });
    Feed { status, signal }
}

pub async fn snapshot(state: &State) -> Value {
    let fetch = |material| sources::fetch(&state.client, material, &state.config.eurostat);
    let (cable, line, substation, power) = tokio::join!(
        fetch(Material::Cable),
        fetch(Material::Line),
        fetch(Material::Substation),
        elia::fetch(&state.client, &state.config.elia),
    );
    let retrieved_at = Utc::now();
    let today = retrieved_at.date_naive();
    let feeds = [
        eurostat_feed(Material::Cable, cable, today),
        eurostat_feed(Material::Line, line, today),
        eurostat_feed(Material::Substation, substation, today),
        elia_feed(power),
    ];
    json!({
        "retrieved_at":retrieved_at,
        "source_status":feeds.iter().map(|feed| &feed.status).collect::<Vec<_>>(),
        "signals":feeds.iter().filter_map(|feed| feed.signal.as_ref()).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Observation;

    #[test]
    fn missing_or_flagged_prices_remain_absent_even_on_successful_retrieval() {
        let feed = elia_feed(Ok(json!({
            "status":"latest_price_withheld", "latest_quality":"DataIssue",
            "latest_price":null, "as_of":"2026-12-10T14:00:00Z",
        })));
        assert!(feed.signal.is_none());
        assert_eq!(feed.status["quality"], "DataIssue");
        assert_eq!(feed.status["status"], "ok");
        assert_eq!(feed.status["value_available"], false);
        assert_eq!(
            elia_feed(Err("offline".into())).status["status"],
            "unavailable"
        );
    }

    #[test]
    fn stale_provisional_price_preserves_negative_sign_and_measurement_time() {
        let feed = elia_feed(Ok(json!({
            "status":"stale", "latest_quality":"NotValidated", "latest_price":-31.2,
            "price_unit":"EUR/MWh", "as_of":"2026-12-09T06:00:00Z", "source_url":"cited dataset",
        })));
        let signal = feed.signal.unwrap();
        assert_eq!(signal["freshness"], "stale");
        assert_eq!(signal["quality"], "NotValidated");
        assert_eq!(signal["observed_at"], "2026-12-09T06:00:00Z");
        assert_eq!(signal["value"], -31.2);
    }

    #[test]
    fn old_imputed_monthly_observation_keeps_publisher_flag_and_reference_date() {
        let sample = sources::MarketSeries {
            title: "EU-27 copper production index".into(),
            dataset_label: "Industrial producer prices - monthly data".into(),
            source_language: "en".into(),
            publisher: "Eurostat".into(),
            url: "cited dataset".into(),
            unit: "Index (2021 = 100)".into(),
            quality: Some("i".into()),
            observations: vec![Observation {
                date: "2026-01-01".into(),
                value: 120.0,
            }],
        };
        let feed = eurostat_feed(
            Material::Cable,
            Ok(sample),
            NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
        );
        let signal = feed.signal.unwrap();
        assert_eq!(signal["freshness"], "stale");
        assert_eq!(signal["quality"], "i");
        assert_eq!(signal["observed_at"], "2026-01-01");
        assert!(signal.get("published_at").is_none());
    }
}
