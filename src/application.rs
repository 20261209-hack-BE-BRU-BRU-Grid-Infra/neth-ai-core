mod availability;
mod routing;
use crate::{
    State,
    api::{Events, Intent, Outcome, Request, Topic},
    cards,
    domain::{self, Material},
    infrastructure::{briefing, elia, kev, memory, models, party, sources, web_search},
};
use routing::{credential, requested_parameters, short_followup, year_comparison_material};
use serde_json::json;

fn material_slug(material: Material) -> &'static str {
    match material {
        Material::Cable => "cable",
        Material::Line => "line",
        Material::Substation => "substation",
    }
}

async fn procure(
    state: &State,
    req: &Request,
    intent: &Intent,
    comparison: Option<Material>,
    events: &Events,
) -> Outcome {
    let Some(material) = comparison.or(req.material).or(intent.material) else {
        return cards::gap(&req.locale, "no_material");
    };
    let sector = sources::Sector::from(material);
    let country = req.curated_country();
    let result = events
        .tool(
            "eurostat_series",
            "Eurostat · sts_inpp_m",
            sources::fetch_localized(
                &state.client,
                &sector,
                &state.config.eurostat,
                &req.locale,
                country,
            ),
        )
        .await;
    let Ok(Some(series)) = result else {
        if country.is_eu() {
            return cards::gap(&req.locale, "no_source");
        }
        return cards::country_market_gap(
            &req.locale,
            country,
            material,
            sources::series_url(&state.config.eurostat, &sector, &req.locale, country).ok(),
            sources::source_language(&req.locale),
        );
    };
    if comparison.is_some() {
        return cards::year_comparison(
            &req.locale,
            material,
            series,
            chrono::Utc::now().date_naive(),
        );
    }
    let horizon = req.horizon_months.or(intent.horizon_months).unwrap_or(3);
    let shock = req.shock_pct.or(intent.shock_pct).unwrap_or(0.0);
    let analysis = events
        .tool(
            "historical_scenarios",
            "Monthly reference periods and historical changes",
            async {
                domain::analyze(
                    &series.observations,
                    chrono::Utc::now().date_naive(),
                    horizon,
                    shock,
                )
                .map_err(|e| e.to_string())
            },
        )
        .await;
    match analysis {
        Ok(value) => cards::procurement(&req.locale, material, series, value),
        Err(_) => cards::gap(&req.locale, "no_forecast"),
    }
}

async fn named_party(state: &State, req: &Request, events: &Events) -> Outcome {
    let query = if party::supports(&req.prompt) {
        Some(req.prompt.as_str())
    } else if short_followup(&req.prompt) {
        req.history
            .iter()
            .rev()
            .filter(|t| t.role == "user" && party::supports(&t.text))
            .map(|t| t.text.as_str())
            .next()
    } else {
        None
    };
    let Some(query) = query else {
        return cards::gap(&req.locale, "party");
    };
    match events
        .tool(
            "publisher_releases",
            "ENGIE Belgium · FR / NL",
            party::fetch(&state.client, query, &req.locale),
        )
        .await
    {
        Ok(value) => cards::party(&req.locale, value),
        Err(_) => cards::gap(&req.locale, "no_source"),
    }
}

pub async fn run(state: &State, req: &Request, events: &Events) -> Result<Outcome, &'static str> {
    let cfg = &state.config;
    let country = req.curated_country();
    if cfg.provider.is_empty() {
        return Err("model_unavailable");
    }
    let label = format!("{} · {}", cfg.provider, cfg.model);
    let auth = credential(state).await.map_err(|_| "model_unavailable")?;
    let routed = events
        .tool("model_intent", &label, models::classify(state, req, &auth))
        .await
        .map_err(|_| "model_failed")?;
    let intent = requested_parameters(req, routed);
    if let Some(query) = intent.public_query.as_deref()
        && (intent.topic == Topic::WebResearch
            || req.research_country.is_some()
            || (matches!(intent.topic, Topic::PowerMarket | Topic::Party)
                && !country.includes_belgium()))
    {
        let searched = events
            .tool(
                "web_search",
                "Search public market sources",
                web_search::research(
                    state,
                    &auth,
                    query,
                    &req.locale,
                    req.explicit_market.then(|| req.market()),
                ),
            )
            .await;
        let mut outcome = match searched {
            Ok(mut answer) => {
                answer.data["answer_model"] = json!(label);
                answer
            }
            Err(_) => cards::gap(&req.locale, "no_source"),
        };
        outcome.data["intent_model"] = json!(label);
        return Ok(outcome);
    }
    let (topic, timing, comparison) = if req.research_country.is_some() {
        (intent.topic, None, None)
    } else if let Some(material) = year_comparison_material(req) {
        (Topic::Procurement, None, Some(material))
    } else {
        (intent.topic, availability::request(req), None)
    };
    let mut outcome = match (timing, topic) {
        (Some(request), _) => availability::answer(state, req, request, events).await,
        (None, Topic::Procurement) => procure(state, req, &intent, comparison, events).await,
        (None, Topic::PowerMarket) if !country.includes_belgium() => {
            cards::belgian_source_gap(&req.locale, country, "Elia")
        }
        (None, Topic::Party) if !country.includes_belgium() => {
            cards::belgian_source_gap(&req.locale, country, "ENGIE Belgium")
        }
        (None, Topic::PowerMarket) => match events
            .tool(
                "elia_settlements",
                "Elia Open Data · ods162",
                elia::fetch(&state.client, &state.config.elia),
            )
            .await
        {
            Ok(value) => cards::power(&req.locale, value),
            Err(_) => cards::gap(&req.locale, "no_source"),
        },
        (None, Topic::Party) => named_party(state, req, events).await,
        (None, Topic::Conversation) => Outcome {
            text: String::new(),
            cards: vec![],
            sources: vec![],
            requires_review: false,
            data: json!({"status": "conversation"}),
        },
        (None, Topic::Unsupported | Topic::WebResearch) => cards::gap(&req.locale, "unsupported"),
    };
    if timing.is_none() && matches!(topic, Topic::PowerMarket | Topic::Party) {
        outcome.data["source_country"] = json!("BE");
    }
    let material = comparison.or(req.material).or(intent.material);
    if let Some(base) = &state.config.storage
        && timing.is_none()
        && country.is_eu()
        && matches!(topic, Topic::Procurement | Topic::PowerMarket)
    {
        let topic = material
            .map(material_slug)
            .unwrap_or(if topic == Topic::PowerMarket {
                "power_market"
            } else {
                "procurement"
            });
        let query = format!("{} public market observations", topic);
        if let Ok(records) = events
            .tool(
                "evidence_archive",
                "Find previously recorded public observations",
                memory::search(
                    &state.client,
                    base,
                    &state.config.storage_token,
                    &query,
                    topic,
                ),
            )
            .await
        {
            memory::add_archive_card(&mut outcome, &req.locale, records);
        }
    }
    if let Some(base) = &state.config.kev
        && outcome.data["partner"]["claims"].is_array()
    {
        if let Ok(decisions) = events
            .tool(
                "kev_decisions",
                "Classify dated publisher evidence for human review",
                kev::classify(&state.client, base, &outcome.data["partner"]),
            )
            .await
        {
            cards::add_classification(&mut outcome, &req.locale, decisions);
        }
    }
    let reply = events
        .tool(
            "model_answer",
            &label,
            briefing::generate(state, req, &auth, &outcome),
        )
        .await
        .map_err(|_| "model_failed")?;
    if outcome.cards.len() > 1 {
        outcome.cards = reply
            .order
            .iter()
            .map(|&index| outcome.cards[index].clone())
            .collect();
        outcome.data["briefing_selection"] = json!({"model":cfg.model,"prioritized":reply.order});
    }
    outcome.text = reply.text;
    outcome.data["intent_model"] = json!(label);
    outcome.data["answer_model"] = json!(label);
    Ok(outcome)
}
