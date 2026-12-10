mod availability;
mod routing;
use crate::{
    State,
    api::{Events, Intent, Outcome, Request, Topic},
    cards,
    domain::{self, Material},
    infrastructure::{briefing, elia, kev, memory, party, sources},
};
use routing::{
    classify, credential, fallback, requested_parameters, short_followup, year_comparison_material,
};
use serde_json::{Value, json};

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
    let result = events
        .tool(
            "eurostat_series",
            "Eurostat · sts_inpp_m",
            sources::fetch_localized(
                &state.client,
                &sector,
                &state.config.eurostat,
                &req.locale,
                req.country,
            ),
        )
        .await;
    let Ok(Some(series)) = result else {
        if req.country.is_eu() {
            return cards::gap(&req.locale, "no_source");
        }
        return cards::country_market_gap(
            &req.locale,
            req.country,
            material,
            sources::series_url(&state.config.eurostat, &sector, &req.locale, req.country).ok(),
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

pub async fn run(state: &State, req: &Request, events: &Events) -> Outcome {
    let mut model_used = None;
    let mut credential_used = None;
    let model = if state.config.provider.is_empty() {
        None
    } else {
        let label = format!("{} · {}", state.config.provider, state.config.model);
        let result = events
            .tool("model_intent", &label, async {
                let auth = credential(state).await?;
                let intent = classify(state, req, &auth).await?;
                credential_used = Some(auth);
                Ok(intent)
            })
            .await
            .ok();
        if result.is_some() {
            model_used = Some(label)
        }
        result
    };
    let intent = match model {
        Some(intent) => requested_parameters(req, intent),
        None => events
            .tool(
                "locale_router",
                "Classify the question using supported market terms",
                async { Ok(fallback(req)) },
            )
            .await
            .unwrap_or_else(|_| fallback(req)),
    };
    let comparison = year_comparison_material(req);
    let (topic, timing) = if comparison.is_some() {
        (Topic::Procurement, None)
    } else {
        (intent.topic, availability::request(req))
    };
    let mut outcome = match (timing, topic) {
        (Some(request), _) => availability::answer(state, req, request, events).await,
        (None, Topic::Procurement) => procure(state, req, &intent, comparison, events).await,
        (None, Topic::PowerMarket) if !req.country.includes_belgium() => {
            cards::belgian_source_gap(&req.locale, req.country, "Elia")
        }
        (None, Topic::Party) if !req.country.includes_belgium() => {
            cards::belgian_source_gap(&req.locale, req.country, "ENGIE Belgium")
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
        (None, Topic::Unsupported) => cards::gap(&req.locale, "unsupported"),
    };
    if timing.is_none() && matches!(topic, Topic::PowerMarket | Topic::Party) {
        outcome.data["source_country"] = json!("BE");
    }
    let material = comparison.or(req.material).or(intent.material);
    if let Some(base) = &state.config.storage
        && timing.is_none()
        && req.country.is_eu()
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
    if let Some(auth) = credential_used
        && matches!(state.config.provider.as_str(), "azure" | "openai")
        && outcome.cards.len() > 1
    {
        let cfg = &state.config;
        if let Ok(order) = events
            .tool(
                "briefing_selection",
                "Prioritize verified evidence for the requested briefing",
                briefing::rank(
                    &state.client,
                    &cfg.provider,
                    &cfg.azure_base,
                    &auth.0,
                    auth.1,
                    &cfg.model,
                    &req.prompt,
                    &req.locale,
                    &outcome.cards,
                ),
            )
            .await
        {
            // Append all remaining evidence and qualifications in their original order.
            let mut prioritized = order.clone();
            for index in 0..outcome.cards.len() {
                if !prioritized.contains(&index) {
                    prioritized.push(index)
                }
            }
            let cards: Vec<_> = prioritized
                .iter()
                .filter_map(|idx| outcome.cards.get(*idx).cloned())
                .collect();
            if cards.len() == outcome.cards.len() {
                outcome.text = cards
                    .iter()
                    .filter_map(|card| card["body"].as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                outcome.cards = cards;
                outcome.data["briefing_selection"] = json!({"model":cfg.model,"prioritized":order});
            }
        }
    }
    outcome.data["intent_model"] = model_used.map(Value::String).unwrap_or(Value::Null);
    outcome
}
