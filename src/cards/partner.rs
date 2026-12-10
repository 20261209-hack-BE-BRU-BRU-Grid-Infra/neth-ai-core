use super::{card, field, gap, trusted_url};
use crate::{api::Outcome, labels::label};
use serde_json::{Value, json};

pub fn party(locale: &str, evidence: Value) -> Outcome {
    let Some(claims) = evidence["claims"].as_array() else {
        return gap(locale, "party");
    };
    let mut sources = Vec::new();
    let mut cards = Vec::new();
    for claim in claims {
        let date = field(claim, "published_at");
        let Some(editions) = claim["evidence"].as_array() else {
            return gap(locale, "party");
        };
        if editions.is_empty()
            || chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err()
            || editions.iter().any(|edition| {
                !trusted_url(field(edition, "url"), "corporate.press.engie.be")
                    || field(edition, "published_at") != date
                    || field(edition, "date") != date
                    || field(edition, "publisher").trim().is_empty()
            })
        {
            return gap(locale, "party");
        }
        let title = format!(
            "{} · {} {date}",
            field(&editions[0], "publisher"),
            label(locale, "published")
        );
        cards.push(card("observation", &title, field(claim, "claim"), editions));
        sources.extend(editions.iter().cloned());
    }
    if cards.is_empty() {
        return gap(locale, "party");
    }
    let discussion = [
        field(&evidence, "discussion"),
        field(&evidence, "limitation"),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" ");
    if !discussion.is_empty() {
        cards.push(card(
            "discussion",
            field(&evidence, "title"),
            &discussion,
            &sources,
        ));
    }
    let text = format!(
        "{} · {}. {}",
        field(&evidence, "publisher"),
        field(&evidence, "title"),
        field(&evidence, "body")
    );
    Outcome {
        text,
        cards,
        sources,
        requires_review: false,
        data: json!({"status":"available","partner":evidence}),
    }
}
