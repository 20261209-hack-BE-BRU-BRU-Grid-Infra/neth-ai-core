use super::{card, country::national_sector, gap, number};
use crate::{
    api::Outcome,
    domain::{Material, Observation},
    infrastructure::sources::{self, MarketSeries, Sector},
    labels::label,
};
use chrono::{Datelike, Months, NaiveDate};
use reqwest::Url;
use serde_json::{Value, json};

mod copy;
#[cfg(test)]
mod tests;

// The comparison must use the same country, sector, unit and adjustment in both months.
fn matches_series(series: &MarketSeries, material: Material, locale: &str) -> bool {
    let Ok(url) = Url::parse(&series.url) else {
        return false;
    };
    let mut base = url.clone();
    base.set_query(None);
    series.publisher == "Eurostat"
        && series.unit == "Index (2021 = 100)"
        && series.source_language == sources::source_language(locale)
        && sources::series_url(&base, &Sector::from(material), locale, series.country)
            .is_ok_and(|expected| expected == url)
}

fn reading(locale: &str, series: &MarketSeries, period: &str, value: f64) -> String {
    let mut text = format!("{period} · {}", number(locale, value, 2));
    if let Some(flag) = series.quality_by_month.get(period) {
        text.push_str(&format!(" ({} · {flag})", series.source_language));
    }
    text
}

fn comparison(
    locale: &str,
    series: &MarketSeries,
    latest: &Observation,
    previous_date: NaiveDate,
) -> (String, bool) {
    let words = copy::copy(locale);
    let period = previous_date.format("%Y-%m").to_string();
    let date = previous_date.to_string();
    let prior = series.observations.iter().find(|row| row.date == date);
    if let Some(prior) = prior.filter(|row| row.value.is_finite() && row.value > 0.0) {
        let points = latest.value - prior.value;
        let percent = points / prior.value * 100.0;
        if percent.is_finite() {
            return (
                format!(
                    "{}. {} · {}% ({} {}).",
                    reading(locale, series, &period, prior.value),
                    words.change,
                    number(locale, percent, 2),
                    number(locale, points, 2),
                    words.points
                ),
                true,
            );
        }
    }
    (format!("{period} · {}", words.unavailable), false)
}

fn source(series: &MarketSeries, date: &str) -> Value {
    json!({"label":series.title,"publisher":series.publisher,"url":series.url,
        "date":date,"observed_at":date,"period":"month","language":series.source_language,
        "dataset_label":series.dataset_label,"country":series.country.code(),"geo":series.country.eurostat_geo()})
}

pub fn year_comparison(
    locale: &str,
    material: Material,
    series: MarketSeries,
    as_of: NaiveDate,
) -> Outcome {
    if !matches_series(&series, material, locale) {
        return gap(locale, "no_source");
    }
    let Some(latest) = series.observations.last() else {
        return gap(locale, "no_source");
    };
    let Ok(date) = NaiveDate::parse_from_str(&latest.date, "%Y-%m-%d") else {
        return gap(locale, "no_source");
    };
    if date > as_of || date.day() != 1 || !latest.value.is_finite() || latest.value <= 0.0 {
        return gap(locale, "no_source");
    }
    let Some(prior) = date.checked_sub_months(Months::new(12)) else {
        return gap(locale, "no_source");
    };
    let (comparison, has_pair) = comparison(locale, &series, latest, prior);
    comparison_cards(locale, material, &series, latest, &comparison, has_pair)
}

fn comparison_cards(
    locale: &str,
    material: Material,
    series: &MarketSeries,
    latest: &Observation,
    comparison: &str,
    has_pair: bool,
) -> Outcome {
    let words = copy::copy(locale);
    let heading = national_sector(locale, material);
    let current = reading(locale, series, &latest.date[..7], latest.value);
    let measured = format!(
        "{} · {heading} · Eurostat (2021 = 100). {current}. {comparison}",
        series.country.code()
    );
    let equipment = match material {
        Material::Cable => "cable",
        Material::Line => "line",
        Material::Substation => "substation",
    };
    let buyer = format!(
        "{} · {} {}",
        label(locale, equipment),
        words.qualifier,
        words.buyer
    );
    let sources = vec![source(series, &latest.date)];
    let cards = vec![
        card("observation", words.title, &measured, &sources),
        card("discussion", label(locale, "contact"), &buyer, &sources),
    ];
    Outcome {
        text: format!("{measured} {buyer}"),
        cards,
        sources,
        requires_review: false,
        data: json!({
            "status":if has_pair { "available" } else { "insufficient_history" },
            "country":series.country.code(),"material":material,"unit":series.unit,
            "history":series.observations,"quality":series.quality,
            "source_metadata":{"country":series.country.code(),"geo":series.country.eurostat_geo(),
                "url":series.url,"language":series.source_language,"dataset_label":series.dataset_label}
        }),
    }
}
