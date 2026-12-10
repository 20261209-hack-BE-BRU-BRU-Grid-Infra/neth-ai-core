use chrono::NaiveDate;
use reqwest::{Client, Url};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

const MAX_RESPONSE: usize = 32_768;
const LABELS: [&str; 3] = ["cost_pressure", "supply_constraint", "other"];

// Alphabetical field order is part of KEV's compact UTF-8 JSON fingerprint contract.
#[derive(Serialize)]
struct Evidence<'a> {
    id: &'a str,
    published_at: &'a str,
    text: &'a str,
    title: &'a str,
    url: &'a str,
}

struct VerifiedClaim<'a> {
    evidence: Evidence<'a>,
    passage_sha256: &'a str,
}

fn field<'a>(obj: &'a Value, name: &str, limit: usize) -> Result<&'a str, String> {
    obj[name]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.chars().count() <= limit)
        .ok_or_else(|| format!("Invalid verified event field {name}"))
}

fn is_digest(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

fn claims(partner: &Value) -> Result<Vec<VerifiedClaim<'_>>, String> {
    let events = partner["claims"]
        .as_array()
        .filter(|a| (1..=6).contains(&a.len()))
        .ok_or("Decision classification requires one to six verified events")?;
    let mut ids = BTreeSet::new();
    events
        .iter()
        .map(|event| {
            let id = field(event, "id", 128)?;
            let date = field(event, "published_at", 10)?;
            let source = event["evidence"]
                .get(0)
                .ok_or("Event has no verified publisher edition")?;
            let hash = field(source, "passage_sha256", 64)?;
            let url = field(source, "url", 2048)?;
            if !ids.insert(id)
                || NaiveDate::parse_from_str(date, "%Y-%m-%d")
                    .ok()
                    .is_none_or(|d| d.to_string() != date)
                || source["published_at"].as_str() != Some(date)
                || !is_digest(hash, 64)
                || Url::parse(url).ok().is_none_or(|u| {
                    u.scheme() != "https"
                        || u.host().is_none()
                        || !u.username().is_empty()
                        || u.password().is_some()
                })
            {
                return Err(
                    "Unverified event identity, publication date, passage hash, or source URL"
                        .into(),
                );
            }
            let evidence = Evidence {
                id,
                published_at: date,
                text: field(event, "claim", 2000)?,
                title: field(source, "label", 240)?,
                url,
            };
            Ok(VerifiedClaim {
                evidence,
                passage_sha256: hash,
            })
        })
        .collect()
}

#[derive(Deserialize)]
struct Reply {
    version: u8,
    model: String,
    revision: String,
    base_revision: String,
    policy: String,
    review_required: bool,
    decisions: Vec<Decision>,
}

#[derive(Deserialize)]
struct Decision {
    source_id: String,
    url: String,
    published_at: String,
    sha256: String,
    label: String,
    probabilities: BTreeMap<String, f64>,
}

fn verify_reply(reply: Reply, input: &[VerifiedClaim]) -> Result<Value, String> {
    if reply.version != 1
        || !reply.review_required
        || reply.model.trim().is_empty()
        || reply.model.len() > 128
        || !is_digest(&reply.revision, 40)
        || !is_digest(&reply.base_revision, 40)
        || reply.policy != "procurement-signal-v1"
        || reply.decisions.len() != input.len()
    {
        return Err("Invalid decision model identity, review policy, or batch size".into());
    }
    let mut received = BTreeMap::new();
    for item in reply.decisions {
        if received.insert(item.source_id.clone(), item).is_some() {
            return Err("Duplicate classified event".into());
        }
    }
    let mut out = Vec::new();
    for source in input {
        let evidence = &source.evidence;
        let d = received
            .remove(evidence.id)
            .ok_or("Decision response omitted an event")?;
        let wire =
            serde_json::to_vec(&evidence).map_err(|_| "Unable to verify event fingerprint")?;
        if d.url != evidence.url
            || d.published_at != evidence.published_at
            || d.sha256 != format!("{:x}", Sha256::digest(&wire))
        {
            return Err("Decision response does not match the submitted source".into());
        }
        let p = &d.probabilities;
        if !LABELS.contains(&d.label.as_str())
            || p.len() != 3
            || !LABELS
                .iter()
                .all(|k| p.get(*k).is_some_and(|v| (0.0..=1.0).contains(v)))
            || (p.values().sum::<f64>() - 1.0).abs() > 0.0002
            || p.values().any(|&v| v > p[&d.label])
        {
            return Err("Invalid decision label or probability distribution".into());
        }
        out.push(json!({"source_id":evidence.id,"title":evidence.title,"url":d.url,"published_at":d.published_at,
            "text":evidence.text,"sha256":d.sha256,"passage_sha256":source.passage_sha256,"label":d.label,"probabilities":d.probabilities}));
    }
    Ok(
        json!({"version":reply.version,"model":reply.model,"revision":reply.revision,"base_revision":reply.base_revision,
        "policy":reply.policy,"decisions":out,"review_required":true}),
    )
}

pub async fn classify(client: &Client, base: &Url, partner: &Value) -> Result<Value, String> {
    let input = claims(partner)?;
    let payload: Vec<_> = input.iter().map(|c| &c.evidence).collect();
    let url = base
        .join("v1/decisions")
        .map_err(|_| "Invalid decision service origin")?;
    let mut response = client
        .post(url.clone())
        .json(&json!({"version":1,"evidence":payload}))
        .timeout(Duration::from_secs(45))
        .send()
        .await
        .map_err(|_| "Decision service unavailable")?;
    if !response.status().is_success() || response.url() != &url {
        return Err(format!(
            "Decision service HTTP {}",
            response.status().as_u16()
        ));
    }
    if response
        .content_length()
        .is_some_and(|n| n > MAX_RESPONSE as u64)
    {
        return Err("Decision response exceeds limit".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Incomplete decision response")?
    {
        if chunk.len() > MAX_RESPONSE - bytes.len() {
            return Err("Decision response exceeds limit".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    verify_reply(
        serde_json::from_slice(&bytes).map_err(|_| "Invalid decision response")?,
        &input,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn partner() -> Value {
        let event = json!({"id":"operation","published_at":"2025-11-14","claim":"ENGIE a annoncé 200 MW.",
            "evidence":[{"label":"Première étape","url":"https://example.org/report","published_at":"2025-11-14","passage_sha256":"a".repeat(64)},
                {"label":"Vertaling","url":"https://example.org/nl","published_at":"2025-11-14","passage_sha256":"b".repeat(64)}]});
        json!({"body":"This contains other events and must never be classified.","claims":[event]})
    }

    fn reply() -> Value {
        json!({"version":1,"model":"fixture-model","revision":"a".repeat(40),"base_revision":"b".repeat(40),"review_required":true,
            "policy":"procurement-signal-v1","decisions":[{"source_id":"operation","published_at":"2025-11-14","url":"https://example.org/report",
            "sha256":"cd63b612a6d0a6d69c25ac05174c15802bc207ee14dcbb08cfe3ed131e797074","label":"other","probabilities":{"cost_pressure":0.1,"supply_constraint":0.2,"other":0.7}}]})
    }

    #[test]
    fn classifies_one_localized_claim_per_event_and_preserves_both_hashes() {
        let p = partner();
        let c = claims(&p).unwrap();
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].evidence.text, "ENGIE a annoncé 200 MW.");
        let verified = verify_reply(serde_json::from_value(reply()).unwrap(), &c).unwrap();
        assert_eq!(verified["decisions"][0]["passage_sha256"], "a".repeat(64));
        assert_eq!(
            verified["decisions"][0]["sha256"],
            reply()["decisions"][0]["sha256"]
        );
    }

    #[test]
    fn rejects_misattribution_and_invalid_scores() {
        let p = partner();
        let c = claims(&p).unwrap();
        for (k, v) in [
            ("source_id", json!("another")),
            ("url", json!("https://example.org/other")),
            ("sha256", json!("0".repeat(64))),
            ("published_at", json!("2026-01-26")),
            ("label", json!("cost_pressure")),
            ("probabilities", json!({"other":1.0})),
        ] {
            let mut r = reply();
            r["decisions"][0][k] = v;
            assert!(verify_reply(serde_json::from_value(r).unwrap(), &c).is_err());
        }
    }

    #[test]
    fn rejects_duplicate_ids_and_mismatched_edition_dates() {
        let mut p = partner();
        let e = p["claims"][0].clone();
        p["claims"].as_array_mut().unwrap().push(e);
        assert!(claims(&p).is_err());
        let mut p = partner();
        p["claims"][0]["evidence"][0]["published_at"] = json!("2026-01-26");
        assert!(claims(&p).is_err());
    }
}
