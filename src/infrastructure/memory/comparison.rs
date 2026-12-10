use super::archive::{RESULT_LIMIT, dataset_url, eurostat_filters, record_id_matches};
use crate::api::Outcome;
use chrono::{DateTime, NaiveDate, Utc};
use serde_json::{Value, json};

struct Reading<'a> {
    material: &'a str,
    series: &'static str,
    publisher: &'static str,
    date: &'a str,
    value: f64,
    unit: &'a str,
    stale: bool,
    quality: Option<&'a str>,
}

fn live_reading(data: &Value) -> Option<Reading<'_>> {
    let status = data["status"].as_str()?;
    if let Some(material) = data["material"].as_str() {
        let series = match material {
            "cable" => "C2444",
            "line" => "C2442",
            "substation" => "C2711",
            _ => return None,
        };
        let latest = &data["analysis"]["latest"];
        return Some(Reading {
            material,
            series,
            publisher: "Eurostat",
            date: latest["date"].as_str()?,
            value: latest["value"].as_f64()?,
            unit: data["unit"].as_str()?,
            stale: status == "stale_source",
            quality: data["quality"].as_str(),
        });
    }
    let snapshot = &data["power_market"];
    Some(Reading {
        material: "power_market",
        series: "ods162",
        publisher: "Elia",
        date: snapshot["as_of"].as_str()?,
        value: snapshot["latest_price"].as_f64()?,
        unit: snapshot["price_unit"].as_str()?,
        stale: status == "stale",
        quality: snapshot["latest_quality"].as_str(),
    })
}

fn reference_time(material: &str, date: &str) -> Option<DateTime<Utc>> {
    if material == "power_market" {
        return DateTime::parse_from_rfc3339(date).ok().map(|v| v.to_utc());
    }
    NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .ok()?
        .and_hms_opt(0, 0, 0)
        .map(|v| v.and_utc())
}

struct ComparisonCopy {
    prior: &'static str,
    revision: &'static str,
    archived: &'static str,
    live: &'static str,
    captured: &'static str,
    stale: &'static str,
}

fn comparison_copy(locale: &str) -> ComparisonCopy {
    let (prior, revision, archived, live, captured, stale) = match locale {
        "es" => (
            "Comparación con un período anterior",
            "Valores registrados para el mismo período",
            "Archivo",
            "Consulta actual",
            "capturado",
            "dato antiguo",
        ),
        "de" => (
            "Vergleich mit einer früheren Periode",
            "Gespeicherte Werte für denselben Zeitraum",
            "Archiv",
            "Aktuelle Abfrage",
            "erfasst",
            "veralteter Wert",
        ),
        "fr" => (
            "Comparaison avec une période antérieure",
            "Valeurs relevées pour la même période",
            "Archive",
            "Consultation actuelle",
            "enregistré",
            "donnée ancienne",
        ),
        "it" => (
            "Confronto con un periodo precedente",
            "Valori registrati per lo stesso periodo",
            "Archivio",
            "Consultazione attuale",
            "acquisito",
            "dato non aggiornato",
        ),
        _ => (
            "Earlier period comparison",
            "Different readings captured for the same period",
            "Archive",
            "Current lookup",
            "captured",
            "stale observation",
        ),
    };
    ComparisonCopy {
        prior,
        revision,
        archived,
        live,
        captured,
        stale,
    }
}

fn number_string(number: f64, locale: &str) -> String {
    let formatted = number.to_string();
    if matches!(locale, "es" | "de" | "fr" | "it") {
        formatted.replace('.', ",")
    } else {
        formatted
    }
}

fn quality_mark(locale: &str, flag: Option<&str>) -> String {
    let label = |key| crate::labels::label(locale, key);
    let marker = match flag {
        None | Some("") => return String::new(),
        Some("imputed" | "i") => label("source_imputed"),
        Some("estimated" | "e") => label("source_estimated"),
        Some("provisional" | "p") => label("source_provisional"),
        Some("NotValidated") => "NotValidated",
        Some("Validated") => "Validated",
        Some(_) => label("quality"),
    };
    format!(" [{marker}]")
}

fn approved_series_url(raw: &str, live: &Reading<'_>) -> bool {
    dataset_url(raw).is_some_and(|url| {
        if live.material == "power_market" {
            url.host_str() == Some("opendata.elia.be")
                && url.path() == "/api/explore/v2.1/catalog/datasets/ods162/records"
        } else {
            url.host_str() == Some("ec.europa.eu")
                && url.path() == "/eurostat/api/dissemination/statistics/1.0/data/sts_inpp_m"
                && eurostat_filters(&url, live.series)
        }
    })
}

/// Attach the most recent distinct comparable capture returned by the archive.
/// A same-period revision takes precedence over comparison with an older period.
pub fn add_archive_card(outcome: &mut Outcome, locale: &str, records: Vec<Value>) {
    let Some(live) = live_reading(&outcome.data) else {
        return;
    };
    let Some(live_time) = reference_time(live.material, live.date) else {
        return;
    };
    let Some(live_source) = outcome
        .sources
        .iter()
        .find(|s| {
            s["publisher"] == live.publisher
                && s["observed_at"] == live.date
                && s["url"]
                    .as_str()
                    .is_some_and(|u| approved_series_url(u, &live))
        })
        .cloned()
    else {
        return;
    };
    let now = Utc::now();
    let candidate = records
        .into_iter()
        .take(RESULT_LIMIT)
        .filter_map(|row| {
            if row["provenance"] != "stored_observation"
                || row["series"] != live.series
                || row["material"] != live.material
                || row["unit"] != live.unit
                || row["publisher"] != live.publisher
                || !record_id_matches(row["source_id"].as_str()?, live.material)
                || !approved_series_url(row["url"].as_str()?, &live)
            {
                return None;
            }
            let time = reference_time(live.material, row["observed_at"].as_str()?)?;
            let receipt = DateTime::parse_from_rfc3339(row["retrieved_at"].as_str()?)
                .ok()?
                .to_utc();
            let value = row["value"].as_f64()?;
            if !value.is_finite()
                || time > live_time
                || receipt < time
                || receipt > now
                || (time == live_time && value == live.value)
            {
                return None;
            }
            Some(((time, receipt), row))
        })
        .max_by_key(|(key, _)| *key);
    let Some(((time, receipt), mut row)) = candidate else {
        return;
    };
    let copy = comparison_copy(locale);
    let revision = time == live_time;
    let title = if revision { copy.revision } else { copy.prior };
    let stale_mark = |stale| {
        if stale {
            format!(" ({})", copy.stale)
        } else {
            String::new()
        }
    };
    let archived_date = row["observed_at"].as_str().unwrap_or_default();
    let unit = if live.publisher == "Eurostat" {
        "(2021 = 100)"
    } else {
        live.unit
    };
    let body = format!(
        "{} · {} · {} {}{}{} ({} {}). {} · {} · {} {}{}{}.",
        copy.archived,
        archived_date,
        number_string(row["value"].as_f64().unwrap_or_default(), locale),
        unit,
        quality_mark(locale, row["quality"].as_str()),
        stale_mark(row["freshness_at_retrieval"] == "stale"),
        copy.captured,
        receipt.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true),
        copy.live,
        live.date,
        number_string(live.value, locale),
        unit,
        quality_mark(locale, live.quality),
        stale_mark(live.stale)
    );
    let source = json!({"label":format!("{} · {}",live.publisher,copy.archived),"publisher":live.publisher,
        "url":row["url"],"date":archived_date,"observed_at":archived_date,"retrieved_at":row["retrieved_at"],
        "source_id":row["source_id"],"provenance":"stored_observation"});
    outcome.cards.push(
        json!({"type":"comparison","title":title,"body":body,"sources":[source,live_source]}),
    );
    outcome.sources.push(source);
    row["kind"] = json!(if revision {
        "different_capture"
    } else {
        "prior_period"
    });
    outcome.data["archive"] = Value::Array(vec![row]);
}
