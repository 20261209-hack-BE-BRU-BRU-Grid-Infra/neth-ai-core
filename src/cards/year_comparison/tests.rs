use super::*;

fn series(locale: &str, rows: &[(&str, f64)]) -> MarketSeries {
    let country = serde_json::from_value(json!("DE")).unwrap();
    let dataset = Url::parse(
        "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/sts_inpp_m",
    )
    .unwrap();
    let url = sources::series_url(&dataset, &Sector::from(Material::Cable), locale, country);
    MarketSeries {
        country,
        title: "Germany · copper".into(),
        dataset_label: "Producer prices in industry".into(),
        source_language: sources::source_language(locale).into(),
        publisher: "Eurostat".into(),
        url: url.unwrap().to_string(),
        unit: "Index (2021 = 100)".into(),
        quality: None,
        quality_by_month: Default::default(),
        observations: rows
            .iter()
            .map(|(month, value)| Observation {
                date: format!("{month}-01"),
                value: *value,
            })
            .collect(),
    }
}

fn as_of() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 10).unwrap()
}

#[test]
fn published_pair_includes_units_citation_flags_and_supplier_questions() {
    for locale in ["en", "de", "es", "fr", "it"] {
        let rows = [("2025-09", 177.9), ("2025-10", 120.0), ("2026-10", 138.0)];
        let mut series = series(locale, &rows);
        series.quality_by_month = [
            ("2025-10".into(), "estimated".into()),
            ("2026-10".into(), "provisional".into()),
        ]
        .into();
        let out = year_comparison(locale, Material::Cable, series, as_of());
        let words = copy::copy(locale);
        assert_eq!(out.data["status"], "available");
        assert_eq!(out.data["country"], "DE");
        assert_eq!(out.cards[0]["sources"], json!(out.sources));
        assert_eq!(out.sources[0]["date"], "2026-10-01");
        let body = out.cards[0]["body"].as_str().unwrap();
        assert!(body.contains(&format!("2025-10 · {}", number(locale, 120.0, 2))));
        assert!(body.contains(&format!("2026-10 · {}", number(locale, 138.0, 2))));
        assert!(body.contains(&format!("{}%", number(locale, 15.0, 2))));
        assert!(body.contains(&format!("{} {}", number(locale, 18.0, 2), words.points)));
        assert!(body.contains("estimated") && body.contains("provisional"));
        assert!(body.contains("2021 = 100"));
        assert!(!body.contains("177"));
        assert!(out.text.contains(label(locale, "cable")));
        assert!(out.text.contains(words.buyer) && out.text.contains(words.qualifier));
    }
}

#[test]
fn missing_exact_month_never_substitutes_a_neighbor() {
    let rows = [("2025-09", 170.0), ("2025-11", 115.0), ("2026-10", 137.0)];
    let out = year_comparison("en", Material::Cable, series("en", &rows), as_of());
    assert_eq!(out.data["status"], "insufficient_history");
    assert!(out.text.contains("2025-10"));
    assert!(out.text.contains(copy::copy("en").unavailable));
    assert!(out.text.contains("137.00"));
    assert!(!out.text.contains('%') && !out.text.contains("170.00"));
}

#[test]
fn rejects_mismatched_evidence_and_future_observations() {
    let rows = [("2025-10", 100.0), ("2026-10", 95.0)];
    let out = year_comparison("en", Material::Line, series("en", &rows), as_of());
    assert!(out.sources.is_empty());
    let future = [("2027-01", 182.0)];
    let out = year_comparison("en", Material::Cable, series("en", &future), as_of());
    assert_eq!(out.data["reason"], "no_source");
    let out = year_comparison("en", Material::Cable, series("en", &rows), as_of());
    assert!(out.text.contains("-5.00% (-5.00 index points)"));
}
