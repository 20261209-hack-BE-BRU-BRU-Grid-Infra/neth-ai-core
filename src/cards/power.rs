use super::{card, field, gap, number, trusted_url};
use crate::{api::Outcome, labels::label};
use serde_json::{Value, json};

pub fn power(locale: &str, snapshot: Value) -> Outcome {
    let l = |key| label(locale, key);
    let date = field(&snapshot, "as_of");
    let url = field(&snapshot, "source_url");
    let status = field(&snapshot, "status");
    if !trusted_url(url, "opendata.elia.be")
        || field(&snapshot, "publisher") != "Elia"
        || chrono::DateTime::parse_from_rfc3339(date).is_err()
    {
        return gap(locale, "no_source");
    }
    let sources = vec![
        json!({"label":"Elia Open Data · ods162","publisher":"Elia","url":url,
        "date":date,"observed_at":date,"period":"PT15M","country":"BE","geo":"BE"}),
    ];
    let reading = snapshot["latest_price"].as_f64().map_or_else(
        || l("withheld").to_owned(),
        |v| format!("{} {} EUR/MWh.", l("actual"), number(locale, v, 3)),
    );
    let quality = field(&snapshot, "latest_quality");
    let mut text = format!(
        "{} · Elia · {date} · {reading} {} ({quality}).",
        l("power_market"),
        l("quality")
    );
    if status == "stale" {
        text.push_str(&format!(" {}", l("stale_power")));
    }
    text.push_str(&format!(" {}", l("power_note")));
    let mut cards = vec![card("observation", l("power_market"), &text, &sources)];
    let range = &snapshot["price_range"];
    if let (Some(low), Some(high), Some(count), Some(total)) = (
        range["minimum"].as_f64(),
        range["maximum"].as_f64(),
        range["included_count"].as_u64(),
        range["reported_count"].as_u64(),
    ) {
        let detail = format!(
            "{} {}–{} EUR/MWh. {} {count}/{total}.",
            l("minimum_maximum"),
            number(locale, low, 3),
            number(locale, high, 3),
            l("periods")
        );
        cards.push(card("observation", l("range"), &detail, &sources));
    }
    Outcome {
        text,
        cards,
        sources,
        requires_review: false,
        data: json!({"status":status,"power_market":snapshot}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn withheld_and_measured_readings_join_the_quality_sentence_once() {
        let mut snapshot = json!({
            "publisher":"Elia","source_url":"https://opendata.elia.be/data",
            "as_of":"2026-12-10T16:30:00Z"
        });
        for locale in ["en", "es", "de", "fr", "it"] {
            let quality = label(locale, "quality");
            snapshot["latest_price"] = Value::Null;
            snapshot["latest_quality"] = json!("DataIssue");
            let withheld = power(locale, snapshot.clone());
            let expected = format!("{} {quality} (DataIssue).", label(locale, "withheld"));
            assert!(withheld.text.contains(&expected), "{locale}");
            assert_eq!(withheld.cards[0]["body"], withheld.text);

            snapshot["latest_price"] = json!(-31.125);
            snapshot["latest_quality"] = json!("NotValidated");
            let measured = power(locale, snapshot.clone());
            let price = if locale == "en" { "-31.125" } else { "-31,125" };
            assert!(
                measured
                    .text
                    .contains(&format!("{price} EUR/MWh. {quality} (NotValidated).")),
                "{locale}"
            );
            assert_eq!(measured.cards[0]["body"], measured.text);
        }
    }
}
