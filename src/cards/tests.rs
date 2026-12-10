use super::*;

#[test]
fn gaps_never_fabricate_sources_or_require_approval() {
    let out = gap("es", "no_material");
    assert!(!out.requires_review);
    assert!(out.sources.is_empty());
    assert_eq!(out.cards[0]["type"], "evidence_gap");
    assert!(out.text.contains("cables"));
}

#[test]
fn flagged_latest_interval_has_no_numeric_reading() {
    let out = power(
        "fr",
        json!({"publisher":"Elia","source_url":"https://opendata.elia.be/data",
        "as_of":"2026-12-10T16:30:00Z","status":"latest_price_withheld","latest_quality":"DataIssue",
        "latest_price":null,"price_range":{"minimum":null,"maximum":null,"included_count":0,"reported_count":1}}),
    );
    assert_eq!(out.cards.len(), 1);
    assert!(!out.text.contains("0 EUR/MWh"));
    assert!(out.text.contains("DataIssue"));
    assert!(out.sources[0].get("published_at").is_none());
}

#[test]
fn unofficial_origin_cannot_become_a_card_citation() {
    assert!(!trusted_url(
        "https://opendata.elia.be.invalid/data",
        "opendata.elia.be"
    ));
    assert!(!trusted_url(
        "https://name@opendata.elia.be/data",
        "opendata.elia.be"
    ));
}

#[test]
fn dated_company_qualification_is_retained_in_visible_card_bodies() {
    let limitation =
        "The release describes past operations. Current availability requires confirmation.";
    let edition = json!({"label":"Example","url":"https://corporate.press.engie.be/example",
        "published_at":"2025-11-14","date":"2025-11-14","publisher":"ENGIE Belgium"});
    let evidence = json!({"claims":[{"claim":"A dated statement.","published_at":"2025-11-14",
        "evidence":[edition]}],"publisher":"ENGIE Belgium","title":"Partner briefing",
        "discussion":"Ask for an updated source.","limitation":limitation,"body":limitation});
    let out = party("en", evidence);
    let discussion = out
        .cards
        .iter()
        .find(|card| card["type"] == "discussion")
        .unwrap();
    assert!(discussion["body"].as_str().unwrap().contains(limitation));
    assert_eq!(discussion["sources"][0]["date"], "2025-11-14");
}

fn classified_release(locale: &str) -> (Outcome, Value) {
    let edition = json!({"label":"Press release", "url":"https://corporate.press.engie.be/example",
        "published_at":"2025-11-14","date":"2025-11-14","publisher":"ENGIE Belgium", "passage_sha256":"a".repeat(64)});
    let claim = json!({"id":"release","published_at":"2025-11-14","claim":"Dated statement.",
        "evidence":[edition]});
    let outcome = party(
        locale,
        json!({"claims":[claim],"publisher":"ENGIE Belgium","title":"Briefing","body":"Dated statement."}),
    );
    let verified = json!({"model":"kev","review_required":true,"decisions":[{
        "source_id":"release","published_at":"2025-11-14","url":"https://corporate.press.engie.be/example",
        "passage_sha256":"a".repeat(64), "label":"other"
    }]});
    (outcome, verified)
}

#[test]
fn classification_is_localized_and_uses_the_exact_original_citation_once() {
    for (locale, title) in [
        ("en", "KEV thematic classification"),
        ("es", "Clasificación temática de KEV"),
        ("de", "Thematische Einstufung durch KEV"),
        ("fr", "Classement thématique par KEV"),
        ("it", "Classificazione tematica di KEV"),
    ] {
        let (mut out, verified) = classified_release(locale);
        add_classification(&mut out, locale, verified.clone());
        add_classification(&mut out, locale, verified.clone());
        assert!(out.requires_review);
        let cards: Vec<_> = out
            .cards
            .iter()
            .filter(|c| c["type"] == "decision_model")
            .collect();
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0]["title"], title);
        assert_eq!(cards[0]["sources"][0], out.sources[0]);
        assert_eq!(out.data["decision_model"], verified);
    }
}

#[test]
fn invalid_decisions_leave_all_cards_and_review_state_untouched() {
    for (key, value) in [
        ("url", "https://corporate.press.engie.be/other"),
        ("published_at", "2025-11-15"),
        ("label", "unknown"),
        ("source_id", "not-this-event"),
        ("passage_sha256", "wrong"),
    ] {
        let (mut out, mut v) = classified_release("en");
        v["decisions"][0][key] = json!(value);
        add_classification(&mut out, "en", v);
        assert_eq!(out.cards.len(), 1);
        assert!(!out.requires_review);
        assert!(out.data.get("decision_model").is_none());
    }
    let (mut out, mut v) = classified_release("en");
    let first = v["decisions"][0].clone();
    v["decisions"].as_array_mut().unwrap().push(first);
    add_classification(&mut out, "en", v);
    assert!(!out.requires_review);
    assert_eq!(out.cards.len(), 1);
}
