use super::{card, field, trusted_url};
use crate::api::Outcome;
use serde_json::Value;
use std::collections::BTreeSet;

struct Copy {
    title: &'static str,
    themes: [&'static str; 3],
    review: &'static str,
}

fn copy(locale: &str) -> Copy {
    match locale {
        "es" => Copy {
            title: "Clasificación temática de KEV",
            themes: [
                "presión sobre los costes",
                "limitación de la oferta",
                "otro tema o evidencia insuficiente",
            ],
            review: "Una persona debe contrastar esta interpretación con el comunicado citado. Toda decisión de compra requiere una aprobación independiente.",
        },
        "de" => Copy {
            title: "Thematische Einstufung durch KEV",
            themes: [
                "Kostendruck",
                "Angebotsengpass",
                "anderes Thema oder unzureichende Belege",
            ],
            review: "Die Einstufung muss anhand der zitierten Mitteilung geprüft werden. Kaufentscheidungen erfordern eine gesonderte Freigabe.",
        },
        "fr" => Copy {
            title: "Classement thématique par KEV",
            themes: [
                "pression sur les coûts",
                "contrainte d’approvisionnement",
                "autre thème ou éléments insuffisants",
            ],
            review: "Une personne doit vérifier cette interprétation dans le communiqué cité. Toute décision d’achat exige une autorisation distincte.",
        },
        "it" => Copy {
            title: "Classificazione tematica di KEV",
            themes: [
                "pressione sui costi",
                "vincolo di approvvigionamento",
                "altro tema o elementi insufficienti",
            ],
            review: "Una persona deve verificare questa interpretazione nel comunicato citato. Ogni decisione di acquisto richiede un’autorizzazione separata.",
        },
        _ => Copy {
            title: "KEV thematic classification",
            themes: [
                "cost pressure",
                "supply constraint",
                "another theme or insufficient evidence",
            ],
            review: "A reviewer must check this interpretation against the cited statement. Purchasing decisions require separate authorization.",
        },
    }
}

fn theme<'a>(copy: &'a Copy, label: &str) -> Option<&'a str> {
    let index = match label {
        "cost_pressure" => 0,
        "supply_constraint" => 1,
        "other" => 2,
        _ => return None,
    };
    Some(copy.themes[index])
}

// The decision adapter verified hashes and model scores. Relate the returned event
// to the same publisher edition that the user can open from this answer.
fn source<'a>(outcome: &'a Outcome, decision: &Value) -> Option<&'a Value> {
    let id = field(decision, "source_id");
    let date = field(decision, "published_at");
    let url = field(decision, "url");
    let passage = field(decision, "passage_sha256");
    if id.is_empty()
        || date.is_empty()
        || passage.is_empty()
        || !trusted_url(url, "corporate.press.engie.be")
    {
        return None;
    }
    let claim = outcome.data["partner"]["claims"]
        .as_array()?
        .iter()
        .find(|claim| field(claim, "id") == id && field(claim, "published_at") == date)?;
    let edition = claim["evidence"].as_array()?.iter().find(|edition| {
        field(edition, "url") == url
            && field(edition, "date") == date
            && field(edition, "published_at") == date
            && field(edition, "passage_sha256") == passage
    })?;
    outcome.sources.iter().find(|entry| *entry == edition)
}

/// Attach a whole verified batch once, preserving the existing answer when any
/// returned event cannot be associated with its exact visible citation.
pub fn add_classification(outcome: &mut Outcome, locale: &str, verified: Value) {
    if outcome.data.get("decision_model").is_some() || verified["review_required"] != true {
        return;
    }
    let Some(decisions) = verified["decisions"]
        .as_array()
        .filter(|rows| (1..=6).contains(&rows.len()))
    else {
        return;
    };
    let copy = copy(locale);
    let mut cards = Vec::with_capacity(decisions.len());
    let mut summary = String::new();
    let mut ids = BTreeSet::new();
    for decision in decisions {
        if !ids.insert(field(decision, "source_id")) {
            return;
        }
        let (Some(citation), Some(theme)) = (
            source(outcome, decision),
            theme(&copy, field(decision, "label")),
        ) else {
            return;
        };
        let body = format!(
            "{} · {} · {} — {theme}. {}",
            field(citation, "publisher"),
            field(citation, "published_at"),
            copy.title,
            copy.review
        );
        cards.push(card(
            "decision_model",
            copy.title,
            &body,
            std::slice::from_ref(citation),
        ));
        summary.push(' ');
        summary.push_str(&body);
    }
    outcome.cards.extend(cards);
    outcome.text.push_str(&summary);
    outcome.data["decision_model"] = verified;
    outcome.requires_review = true;
}
