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
        "date":date,"observed_at":date,"period":"PT15M"}),
    ];
    let reading = snapshot["latest_price"].as_f64().map_or_else(
        || l("withheld").to_owned(),
        |v| format!("{} {} EUR/MWh", l("actual"), number(locale, v, 3)),
    );
    let quality = field(&snapshot, "latest_quality");
    let mut text = format!(
        "{} · Elia · {date} · {reading}. {} ({quality}).",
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
