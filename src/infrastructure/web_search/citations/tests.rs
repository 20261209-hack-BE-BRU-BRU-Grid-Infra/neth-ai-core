use super::parse_response;
use serde_json::{Value, json};

const RETRIEVED: &str = "2026-12-11T09:30:00Z";
const MARKET: &str = "https://www.elia.be/en/grid-data";
const STATISTICS: &str = "https://ec.europa.eu/eurostat/";

fn citation(start: usize, end: usize, url: &str) -> Value {
    json!({
        "type": "url_citation", "start_index": start, "end_index": end,
        "title": "Market release", "url": url
    })
}

fn at(text: &str, span: &str, url: &str) -> Value {
    let offset = text.find(span).expect("fixture is missing the cited text");
    let start = text[..offset].chars().count();
    citation(start, start + span.chars().count(), url)
}

fn response(text: &str, annotations: Vec<Value>) -> Value {
    json!({"status":"completed","output":[
        {"type":"web_search_call","id":"ws_1","status":"completed","action":{"type":"search"}},
        {"type":"message","id":"msg_1","role":"assistant","status":"completed","content":[
            {"type":"output_text","text":text,"annotations":annotations}
        ]}
    ]})
}

#[test]
fn replaces_hosted_markdown_spans_after_multibyte_text() {
    let markup = "[Operator](https://www.elia.be/en/grid-data)";
    let text = format!("Révision 📊. {markup} Fin.");
    let body = response(&text, vec![at(&text, markup, MARKET)]);
    let (answer, sources) = parse_response(&body, RETRIEVED).unwrap();
    assert_eq!(answer, "Révision 📊. [1] Fin.");
    assert_eq!(
        sources,
        [
            json!({"url":MARKET,"label":"Market release","publisher":"www.elia.be","retrieved_at":RETRIEVED})
        ]
    );
}

#[test]
fn preserves_cited_prose_and_numbers_distinct_links_by_first_appearance() {
    let text = "First measure. Second measure. Third measure.";
    let annotations = vec![
        at(text, "Third measure.", MARKET),
        at(text, "Second measure.", STATISTICS),
        at(text, "First measure.", MARKET),
    ];
    let (answer, sources) = parse_response(&response(text, annotations), RETRIEVED).unwrap();
    let words_and_markers = [
        "First measure.",
        "[1]",
        "Second measure.",
        "[2]",
        "Third measure.",
        "[1]",
    ];
    assert_eq!(
        answer.split_whitespace().collect::<String>(),
        words_and_markers.join("").replace(' ', "")
    );
    assert_eq!(sources.len(), 2);
    assert_eq!(sources[0]["url"], MARKET);
    assert_eq!(sources[1]["url"], STATISTICS);
}

#[test]
fn requires_completed_search_and_assistant_output_with_annotated_sources() {
    let text = "Public data.";
    let valid = response(text, vec![at(text, text, MARKET)]);
    for (field, invalid) in [
        ("/status", "incomplete"),
        ("/output/0/type", "reasoning"),
        ("/output/0/status", "failed"),
        ("/output/0/action/type", "open_page"),
        ("/output/1/role", "user"),
        ("/output/1/status", "incomplete"),
        ("/output/1/content/0/type", "refusal"),
        ("/output/1/content/0/annotations/0/type", "file_citation"),
    ] {
        let mut body = valid.clone();
        *body.pointer_mut(field).unwrap() = json!(invalid);
        assert!(parse_response(&body, RETRIEVED).is_err(), "{field}");
    }
    let mut no_annotations = response(text, vec![]);
    no_annotations["output"][0]["action"]["sources"] = json!([{"url": MARKET}]);
    assert!(parse_response(&no_annotations, RETRIEVED).is_err());
}

#[test]
fn rejects_ranges_that_cannot_be_applied_to_the_displayed_unicode_text() {
    let text = "é📊abc";
    for annotations in [
        vec![citation(0, text.len(), MARKET)],
        vec![citation(4, 2, MARKET)],
        vec![citation(0, 3, MARKET), citation(2, 4, STATISTICS)],
    ] {
        assert!(parse_response(&response(text, annotations), RETRIEVED).is_err());
    }
}

#[test]
fn only_provider_annotations_can_create_clickable_references() {
    let text = "See table [1]. Published observations.";
    let body = response(text, vec![at(text, "Published observations.", MARKET)]);
    let (answer, sources) = parse_response(&body, RETRIEVED).unwrap();
    assert_eq!(answer.matches("[1]").count(), 1);
    assert!(answer.starts_with("See table (1). Published observations."));
    assert_eq!(sources.len(), 1);
}

#[test]
fn rejects_unsafe_publisher_links_and_hidden_control_characters() {
    for url in [
        "http://www.elia.be/",
        "https://127.0.0.1/",
        "https://[::1]/",
        "https://market.localhost/",
        "https://operator.internal/",
        "https://fileserver/",
        "https://guest@www.elia.be/",
        "https://www.elia.be:8443/",
        "https://www.elia.be/\nrelease",
    ] {
        let body = response("Data", vec![citation(0, 4, url)]);
        assert!(parse_response(&body, RETRIEVED).is_err(), "{url:?}");
    }
    let mut annotated = citation(0, 4, MARKET);
    annotated["title"] = json!("release\u{202e} title");
    assert!(parse_response(&response("Data", vec![annotated]), RETRIEVED).is_err());
}

#[test]
fn bounds_distinct_sources_and_spoken_answer_length() {
    let text = "ABCDEFGHI";
    let annotations = (0..9)
        .map(|i| citation(i, i + 1, &format!("{MARKET}/{i}")))
        .collect();
    assert!(parse_response(&response(text, annotations), RETRIEVED).is_err());
    let overlong = "a".repeat(4001);
    let body = response(&overlong, vec![citation(0, 1, MARKET)]);
    assert!(parse_response(&body, RETRIEVED).is_err());
}
