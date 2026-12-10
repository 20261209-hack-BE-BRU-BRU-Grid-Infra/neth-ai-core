use crate::{
    State,
    api::{Intent, Request, Topic},
    domain::Material,
    infrastructure::{models, party},
    labels,
};

pub(super) fn short_followup(prompt: &str) -> bool {
    let text = prompt.trim().to_lowercase();
    [
        "what about",
        "and next",
        "and for",
        "what if",
        "compare",
        "how does this",
        "et pour",
        "et si",
        "und wenn",
        "und bei",
        "y si",
        "y para",
        "e se",
        "e per",
    ]
    .iter()
    .any(|phrase| text.starts_with(phrase))
}

/// A monthly producer-price comparison requires an identified material series.
pub(super) fn year_comparison_material(req: &Request) -> Option<Material> {
    if !labels::asks_year_comparison(&req.prompt) {
        return None;
    }
    labels::producer_index_material(&req.prompt, req.material)
}

pub(super) fn fallback(req: &Request) -> Intent {
    let mut route = labels::infer(&req.prompt);
    if party::supports(&req.prompt) {
        route = Some((Topic::Party, None))
    }
    if route.is_none() && short_followup(&req.prompt) {
        route = req
            .history
            .iter()
            .rev()
            .filter(|t| t.role == "user")
            .find_map(|t| {
                if party::supports(&t.text) {
                    Some((Topic::Party, None))
                } else {
                    labels::infer(&t.text)
                }
            });
    }
    let (mut topic, material) = route.unwrap_or((Topic::Unsupported, None));
    if req.material.is_some() && route.is_none() {
        topic = Topic::Procurement
    }
    requested_parameters(
        req,
        Intent {
            topic,
            material,
            horizon_months: None,
            shock_pct: None,
        },
    )
}

/// Explicit periods and scenario magnitudes in the request govern every routing provider.
pub(super) fn requested_parameters(req: &Request, mut intent: Intent) -> Intent {
    if matches!(intent.topic, Topic::Procurement | Topic::PowerMarket)
        && labels::asks_unsupported_period(&req.prompt)
    {
        intent.topic = Topic::Unsupported;
    }
    if intent.topic == Topic::Procurement {
        match labels::scenario_inputs(&req.prompt) {
            Ok((months, shock)) => {
                intent.horizon_months = req.horizon_months.or(months).or(intent.horizon_months);
                intent.shock_pct = req.shock_pct.or(shock).or(intent.shock_pct);
            }
            Err(()) => intent.topic = Topic::Unsupported,
        }
    }
    intent
}

pub(super) async fn credential(state: &State) -> Result<(String, bool), String> {
    let cfg = &state.config;
    if cfg.provider == "azure" && cfg.key.is_empty() {
        let token = models::azure_identity_token_for(
            &state.identity_client,
            &cfg.identity_endpoint,
            &cfg.identity_header,
            cfg.identity_client.as_deref(),
        )
        .await?;
        Ok((token, true))
    } else {
        Ok((cfg.key.clone(), false))
    }
}

pub(super) async fn classify(
    state: &State,
    req: &Request,
    auth: &(String, bool),
) -> Result<Intent, String> {
    let cfg = &state.config;
    if cfg.provider == "azure" {
        if auth.1 {
            models::classify_on_azure_with_token(
                &state.client,
                &cfg.azure_base,
                &auth.0,
                &cfg.model,
                &req.prompt,
                &req.history,
                &req.locale,
            )
            .await
        } else {
            models::classify_on_azure(
                &state.client,
                &cfg.azure_base,
                &auth.0,
                &cfg.model,
                &req.prompt,
                &req.history,
                &req.locale,
            )
            .await
        }
    } else {
        models::classify(
            &state.client,
            &cfg.provider,
            &auth.0,
            &cfg.model,
            &req.prompt,
            &req.history,
            &req.locale,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(prompt: &str) -> Request {
        serde_json::from_value(serde_json::json!({
            "request_id":"check","locale":"en","prompt":prompt
        }))
        .unwrap()
    }
    fn proposed() -> Intent {
        Intent {
            topic: Topic::Procurement,
            material: Some(Material::Cable),
            horizon_months: Some(1),
            shock_pct: Some(99.0),
        }
    }
    #[test]
    fn a_model_cannot_override_the_explicit_scenario() {
        let actual =
            requested_parameters(&request("Copper prices fall 5% in 3 months"), proposed());
        assert_eq!(actual.shock_pct, Some(-5.0));
        assert_eq!(actual.horizon_months, Some(3));
    }
    #[test]
    fn reject_unsupported_explicit_period_even_when_model_routes_to_a_live_source() {
        let actual = requested_parameters(&request("copper price last week"), proposed());
        assert_eq!(actual.topic, Topic::Unsupported);
    }

    #[test]
    fn annual_comparisons_require_a_procurement_series() {
        assert_eq!(
            year_comparison_material(&request(
                "Compare the copper price index to the same month last year and discuss the cable delivery schedule."
            )),
            Some(Material::Cable)
        );
        for prompt in [
            "Compare the electricity market price with the same month last year.",
            "Compare the price of coffee with the same month last year.",
            "How much did the copper price rise last year?",
        ] {
            assert_eq!(year_comparison_material(&request(prompt)), None, "{prompt}");
        }
        let mut scoped = request("Compare the producer price index year over year.");
        scoped.material = Some(Material::Substation);
        assert_eq!(year_comparison_material(&scoped), scoped.material);
        for prompt in [
            "Compare the USB cable price index with the same month last year.",
            "Compare the balancing price index with the same month last year.",
        ] {
            let mut unrelated = request(prompt);
            unrelated.material = Some(Material::Cable);
            assert_eq!(year_comparison_material(&unrelated), None, "{prompt}");
        }
        for prompt in [
            "Comparez l’indice du cuivre au même mois de l’année dernière.",
            "Vergleiche den Preisindex für Kupfer mit dem Vorjahresmonat.",
            "Confronta l’indice del rame con lo stesso mese dell’anno scorso.",
        ] {
            assert_eq!(
                year_comparison_material(&request(prompt)),
                Some(Material::Cable)
            );
        }
    }
}
