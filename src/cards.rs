use crate::{api::Outcome, labels::label};
use reqwest::Url;
use serde_json::{Value, json};

fn field<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or_default()
}

fn trusted_url(raw: &str, host: &str) -> bool {
    Url::parse(raw).is_ok_and(|url| {
        url.scheme() == "https"
            && url.host_str() == Some(host)
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
    })
}

fn card(kind: &str, title: &str, body: &str, sources: &[Value]) -> Value {
    json!({"type":kind,"title":title,"body":body,"sources":sources})
}

fn number(locale: &str, value: f64, precision: usize) -> String {
    let text = format!("{value:.precision$}");
    if matches!(locale, "es" | "de" | "fr" | "it") {
        text.replace('.', ",")
    } else {
        text
    }
}

pub fn gap(locale: &str, key: &str) -> Outcome {
    let reason = match key {
        "unsupported" | "party" | "no_material" | "stale" | "no_forecast" => key,
        _ => "no_source",
    };
    let text = label(locale, reason).to_owned();
    Outcome {
        cards: vec![card("evidence_gap", label(locale, "evidence"), &text, &[])],
        sources: vec![],
        requires_review: false,
        data: json!({"status":"insufficient_evidence","reason":reason}),
        text,
    }
}

mod availability;
mod availability_copy;
mod classification;
mod country;
mod partner;
mod power;
mod procurement;
mod year_comparison;

pub use availability::{availability, availability_gap, supplier_timing_gap};
pub use classification::add_classification;
pub use country::{belgian_source_gap, country_market_gap};
pub use partner::party;
pub use power::power;
pub use procurement::procurement;
pub use year_comparison::year_comparison;

#[cfg(test)]
mod tests;
