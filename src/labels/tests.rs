use super::*;
use crate::{api::Topic, domain::Material};

#[test]
fn reads_only_supplied_months_and_directed_percentage_changes() {
    for (question, expected) in [
        (
            "3-month outlook if prices fall by 5%",
            (Some(3), Some(-5.0)),
        ),
        (
            "¿Y si el cobre sube un 2,5 % en 4 meses?",
            (Some(4), Some(2.5)),
        ),
        (
            "Wenn der Preis in 2 Monaten um 4 Prozent sinkt?",
            (Some(2), Some(-4.0)),
        ),
        (
            "Le trimestre prochain avec une hausse de 4,2 pour cent ?",
            (Some(3), Some(4.2)),
        ),
        (
            "Il prossimo mese con una variazione del −2,5 per cento",
            (Some(1), Some(-2.5)),
        ),
        ("Next quarter with a +2% adjustment", (Some(3), Some(2.0))),
        ("How much is cable today?", (None, None)),
        ("Compare index values of 101 and 104", (None, None)),
    ] {
        assert_eq!(scenario_inputs(question), Ok(expected), "{question}");
    }
}

#[test]
fn rejects_ambiguous_ranges_and_conflicting_direction() {
    for question in [
        "2 or 4 months",
        "7 months",
        "0 months",
        "-3 months",
        "2.5 months",
        "next quarter or next month",
        "what if 15%",
        "up by -4%",
        "down by +1%",
        "a rise or fall of 4%",
        "-100%",
        "+10001%",
        "up by 3–5%",
        "up 1,000.50%",
        "compare +2% and +3%",
    ] {
        assert!(scenario_inputs(question).is_err(), "{question}");
    }
}

#[test]
fn named_dates_and_past_intervals_require_historical_retrieval() {
    for question in [
        "power prices on 2025-11-23",
        "le prix hier",
        "ayer",
        "im Oktober",
        "ultimo prezzo di giugno",
        "for the past 5 weeks",
        "vor 2 Monaten",
    ] {
        assert!(asks_unsupported_period(question), "{question}");
    }
    for question in [
        "what is the current price?",
        "jusqu’au trimestre prochain",
        "cables in 3 months",
        "en 6 meses",
    ] {
        assert!(!asks_unsupported_period(question), "{question}");
    }
}

#[test]
fn uses_complete_localizations_in_supported_languages() {
    for key in [
        "procurement",
        "power_market",
        "observation",
        "forecast",
        "what_if",
        "review",
        "unknown",
        "price_index",
        "evidence",
        "qualified",
        "range",
        "month",
        "field_months",
        "source",
        "baseline",
        "as_of",
        "low_high",
        "comparison_count",
        "age_days",
        "quality",
        "actual",
        "scenario",
        "contact",
        "cable",
        "line",
        "substation",
        "relative_period",
        "published",
        "minimum_maximum",
        "periods",
        "source_imputed",
        "source_estimated",
        "source_provisional",
        "copper_sector",
        "aluminium_sector",
        "equipment_sector",
        "proxy_note",
        "withheld",
        "stale_power",
        "quote",
        "forecast_note",
        "what_if_note",
        "no_forecast",
        "stale",
        "no_source",
        "party",
        "unsupported",
        "power_note",
        "no_material",
    ] {
        for locale in ["en", "es", "de", "fr", "it"] {
            assert_ne!(label(locale, key), "—", "{key}/{locale}");
            assert!(!label(locale, key).is_empty(), "{key}/{locale}");
        }
    }
    assert_eq!(label("fr-BE", "range"), "Fourchette historique");
    assert_eq!(label("unrecognized", "range"), "Historical range");
    assert_eq!(label("en", "invalid"), "—");
}

#[test]
fn recognizes_whole_words_and_qualified_requests() {
    assert!(matches!(
        infer("¿Precio de los cables?"),
        Some((Topic::Procurement, Some(Material::Cable)))
    ));
    assert!(matches!(
        infer("Wie ist die Verfügbarkeit von Transformatoren?"),
        Some((Topic::Procurement, Some(Material::Substation)))
    ));
    assert!(matches!(
        infer("Prix de l’aluminium"),
        Some((Topic::Procurement, Some(Material::Line)))
    ));
    assert!(matches!(
        infer("Prezzo di sbilanciamento"),
        Some((Topic::PowerMarket, None))
    ));
    assert!(matches!(
        infer("Prepare a meeting with a BSP"),
        Some((Topic::Party, None))
    ));
    assert!(matches!(
        infer("@substation"),
        Some((Topic::Procurement, Some(Material::Substation)))
    ));
    assert!(matches!(
        infer(
            "Welche Marktsignale sollte ich für folgendes Material beobachten? Leistungstransformatoren"
        ),
        Some((Topic::Procurement, Some(Material::Substation)))
    ));
    assert!(matches!(
        infer("Assess the supply risks for copper"),
        Some((Topic::Procurement, Some(Material::Cable)))
    ));
    assert!(matches!(
        infer("Tell me about @cable"),
        Some((Topic::Procurement, Some(Material::Cable)))
    ));
    for question in [
        "Why did markets rally?",
        "récâblage réseau",
        "What's the best HDMI cable price?",
        "Write a short story",
        "What did they say online?",
    ] {
        assert!(infer(question).is_none(), "{question}");
    }
}
