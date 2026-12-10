use super::{card, country::national_sector, gap, number, trusted_url};
use crate::{
    api::Outcome,
    domain::{Analysis, EvidenceStatus, Material},
    infrastructure::sources::MarketSeries,
    labels::label,
};
use serde_json::json;

fn market_quality(locale: &str, quality: Option<&str>) -> String {
    match quality {
        Some("i") => label(locale, "source_imputed").to_owned(),
        Some("e") => label(locale, "source_estimated").to_owned(),
        Some("p") => label(locale, "source_provisional").to_owned(),
        Some(other) => format!("{} ({other})", label(locale, "quality")),
        None => String::new(),
    }
}

pub fn procurement(
    locale: &str,
    material: Material,
    series: MarketSeries,
    analysis: Analysis,
) -> Outcome {
    if series.publisher != "Eurostat" || !trusted_url(&series.url, "ec.europa.eu") {
        return gap(locale, "no_source");
    }
    let l = |key| label(locale, key);
    let fmt = |value| number(locale, value, 2);
    let (equipment, sector) = match material {
        Material::Cable => ("cable", "copper_sector"),
        Material::Line => ("line", "aluminium_sector"),
        Material::Substation => ("substation", "equipment_sector"),
    };
    let sector_title = if series.country.is_eu() {
        l(sector).to_owned()
    } else {
        format!(
            "{} · {}",
            series.country.code(),
            national_sector(locale, material)
        )
    };
    let quality = market_quality(locale, series.quality.as_deref());
    let month = analysis
        .latest
        .date
        .get(..7)
        .unwrap_or(&analysis.latest.date);
    let sources = vec![
        json!({"label":series.title,"publisher":series.publisher,"url":series.url,
        "date":analysis.latest.date,"observed_at":analysis.latest.date,"period":"month",
        "language":series.source_language,"dataset_label":series.dataset_label,
        "country":series.country.code(),"geo":series.country.eurostat_geo()}),
    ];
    let mut reading = format!(
        "{} · Eurostat · {month} · {} (2021 = 100).",
        sector_title,
        fmt(analysis.latest.value)
    );
    if !quality.is_empty() {
        reading.push_str(&format!(" {quality}."));
    }
    let mut text = format!("{} · {reading} {}", l(equipment), l("proxy_note"));
    let mut cards = vec![card("observation", l("observation"), &text, &sources)];
    let requires_review =
        analysis.status == EvidenceStatus::Available && analysis.forecast.is_some();
    if let Some(f) = &analysis.forecast {
        let outlook = format!(
            "{} {} · {} {} · {} {}–{} (2021 = 100) · {} {}. {}",
            l("forecast"),
            analysis.target_month,
            l("baseline"),
            fmt(f.baseline),
            l("low_high"),
            fmt(f.historical_low),
            fmt(f.historical_high),
            l("comparison_count"),
            analysis.comparison_count,
            l("forecast_note")
        );
        cards.push(card("forecast", l("forecast"), &outlook, &sources));
        text.push_str(&format!(" {outlook}"));
        if f.shock_pct != 0.0 {
            let scenario = format!(
                "{} {}% · {} {} (2021 = 100). {}",
                l("what_if"),
                fmt(f.shock_pct),
                l("scenario"),
                fmt(f.what_if_value),
                l("what_if_note")
            );
            cards.push(card("scenario", l("what_if"), &scenario, &sources));
            text.push_str(&format!(" {scenario}"));
        }
        cards.push(card("recommendation", l("review"), l("quote"), &sources));
        text.push_str(&format!(" {}", l("quote")));
    } else {
        let limit = l(if analysis.status == EvidenceStatus::StaleSource {
            "stale"
        } else {
            "no_forecast"
        });
        let detail = format!(
            "{limit} {} {}. {} {}.",
            l("age_days"),
            analysis.age_days,
            l("comparison_count"),
            analysis.comparison_count
        );
        cards.push(card("evidence_gap", l("forecast"), &detail, &sources));
        text.push_str(&format!(" {detail}"));
    }
    Outcome {
        text,
        cards,
        sources,
        requires_review,
        data: json!({
            "status":analysis.status,"material":material,"unit":series.unit,"quality":series.quality,
            "analysis":analysis,"history":series.observations,
            "source_metadata":{"country":series.country.code(),"geo":series.country.eurostat_geo(),
                "url":series.url,"language":series.source_language,"dataset_label":series.dataset_label}
        }),
    }
}
