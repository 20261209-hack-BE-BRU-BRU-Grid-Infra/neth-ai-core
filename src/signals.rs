use crate::State;
use crate::domain::{self, Country, EvidenceStatus, Material};
use crate::infrastructure::{
    elia,
    sources::{self, Sector},
};
use chrono::{NaiveDate, Utc};
use serde_json::{Value, json};

struct Feed {
    status: Value,
    signal: Option<Value>,
}

fn eurostat_feed(
    country: Country,
    material: Value,
    url: Option<&str>,
    result: Result<Option<sources::MarketSeries>, String>,
    as_of: NaiveDate,
) -> Feed {
    let mut status = json!({
        "source":"Eurostat", "country":country, "geo":country.eurostat_geo(),
        "material":material, "status":"unavailable", "value_available":false,
    });
    if let Some(url) = url {
        status["url"] = json!(url);
    }
    let series = match result {
        Ok(Some(series)) if series.country == country => series,
        Ok(None) => {
            status["status"] = json!("ok");
            return Feed {
                status,
                signal: None,
            };
        }
        _ => {
            return Feed {
                status,
                signal: None,
            };
        }
    };
    // Reuse the procurement analysis's calendar-month age and validity rules.
    let analysis = match domain::analyze(&series.observations, as_of, 1, 0.0) {
        Ok(analysis) => analysis,
        Err(_) => {
            return Feed {
                status,
                signal: None,
            };
        }
    };
    let freshness = if analysis.status == EvidenceStatus::StaleSource {
        "stale"
    } else {
        "current"
    };

    status["status"] = json!("ok");
    status["value_available"] = json!(true);
    status["freshness"] = json!(freshness);
    Feed {
        status,
        signal: Some(json!({
            "title":series.title, "source":series.publisher, "url":series.url,
            "observed_at":analysis.latest.date, "material":material, "value":analysis.latest.value,
            "unit":series.unit, "quality":series.quality, "freshness":freshness,
            "language":series.source_language, "dataset_label":series.dataset_label,
            "country":country, "geo":country.eurostat_geo(), "history":series.observations,
        })),
    }
}

fn missing_elia(status: &str) -> Feed {
    Feed {
        status: json!({"source":"Elia","material":"power_market","country":"BE",
            "geo":"BE","status":status,"value_available":false}),
        signal: None,
    }
}

fn elia_feed(result: Result<Value, String>) -> Feed {
    let sample = match result {
        Ok(sample) => sample,
        Err(_) => return missing_elia("unavailable"),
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
            "quality":sample["latest_quality"], "freshness":freshness, "country":"BE", "geo":"BE",
        })
    });
    let status = json!({
        "source":"Elia", "material":"power_market", "status":"ok", "freshness":freshness,
        "quality":sample["latest_quality"], "observed_at":sample["as_of"],
        "value_available":signal.is_some(), "country":"BE", "geo":"BE", "url":sample["source_url"],
    });
    Feed { status, signal }
}

pub async fn snapshot(state: &State, country: Country) -> Value {
    let today = Utc::now().date_naive();
    let fetch = |sector: Sector, material: Value| async move {
        let base = &state.config.eurostat;
        let url = sources::series_url(base, &sector, "en", country).ok();
        let result = sources::fetch_localized(&state.client, &sector, base, "en", country).await;
        eurostat_feed(
            country,
            material,
            url.as_ref().map(|u| u.as_str()),
            result,
            today,
        )
    };
    let (cable, line, substation, manufacturing, power) = tokio::join!(
        fetch(Material::Cable.into(), json!(Material::Cable)),
        fetch(Material::Line.into(), json!(Material::Line)),
        fetch(Material::Substation.into(), json!(Material::Substation)),
        async {
            if country.is_eu() {
                None
            } else {
                Some(fetch(Sector::MANUFACTURING, json!("manufacturing")).await)
            }
        },
        async {
            if country.includes_belgium() {
                elia_feed(elia::fetch(&state.client, &state.config.elia).await)
            } else {
                missing_elia("out_of_scope")
            }
        },
    );
    let mut feeds = vec![cable, line, substation, power];
    feeds.extend(manufacturing);
    json!({
        "country":country, "retrieved_at":Utc::now(),
        "source_status":feeds.iter().map(|feed| &feed.status).collect::<Vec<_>>(),
        "signals":feeds.iter().filter_map(|feed| feed.signal.as_ref()).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Observation;

    #[test]
    fn a_publisher_gap_and_a_request_failure_keep_their_distinct_status_and_geography() {
        let greece: Country = serde_json::from_value(json!("GR")).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 12, 10).unwrap();
        for (retrieval, expected) in [(Ok(None), "ok"), (Err("offline".into()), "unavailable")] {
            let feed = eurostat_feed(
                greece,
                json!("line"),
                Some("publisher query"),
                retrieval,
                today,
            );
            assert!(feed.signal.is_none());
            assert_eq!(feed.status["status"], expected);
            assert_eq!(feed.status["value_available"], false);
            assert_eq!(feed.status["country"], "GR");
            assert_eq!(feed.status["geo"], "EL");
            assert_eq!(feed.status["url"], "publisher query");
        }
        let unrelated = missing_elia("out_of_scope");
        assert!(unrelated.signal.is_none());
        assert_eq!(unrelated.status["status"], "out_of_scope");
        assert_eq!(unrelated.status["country"], "BE");
        assert_eq!(unrelated.status["geo"], "BE");
    }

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
            country: Country::default(),
            title: "EU-27 copper production index".into(),
            dataset_label: "Industrial producer prices - monthly data".into(),
            source_language: "en".into(),
            publisher: "Eurostat".into(),
            url: "cited dataset".into(),
            unit: "Index (2021 = 100)".into(),
            quality: Some("i".into()),
            quality_by_month: Default::default(),
            observations: vec![Observation {
                date: "2026-01-01".into(),
                value: 120.0,
            }],
        };
        let feed = eurostat_feed(
            Country::default(),
            json!(Material::Cable),
            Some("cited dataset"),
            Ok(Some(sample)),
            NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
        );
        let signal = feed.signal.unwrap();
        assert_eq!(feed.status["value_available"], true);
        assert_eq!(signal["country"], "EU");
        assert_eq!(signal["geo"], "EU27_2020");
        assert_eq!(signal["freshness"], "stale");
        assert_eq!(signal["quality"], "i");
        assert_eq!(signal["observed_at"], "2026-01-01");
        assert!(signal.get("published_at").is_none());
    }
}
