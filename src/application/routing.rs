use crate::{
    State,
    api::{Intent, Request, Topic},
    domain::Material,
    infrastructure::models,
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

/// Explicit periods and scenario magnitudes in the request govern every routing provider.
pub(super) fn requested_parameters(req: &Request, mut intent: Intent) -> Intent {
    if matches!(intent.topic, Topic::Procurement | Topic::WebResearch)
        && req.country.is_some()
        && req.research_country.is_none()
        && let Some(material) = labels::named_producer_index(&req.prompt)
        && req.material.is_none_or(|selected| selected == material)
    {
        intent.topic = Topic::Procurement;
        intent.material = Some(material);
    } else if matches!(intent.topic, Topic::Procurement | Topic::PowerMarket)
        && labels::asks_unsupported_period(&req.prompt)
    {
        intent.topic = Topic::WebResearch;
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
    } else if cfg.key.is_empty() {
        Err("No model credential configured".into())
    } else {
        Ok((cfg.key.clone(), false))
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
            public_query: Some("Copper prices last week".into()),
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
    fn research_explicit_period_outside_the_specialist_feed() {
        let actual = requested_parameters(&request("copper price last week"), proposed());
        assert_eq!(actual.topic, Topic::WebResearch);
    }

    #[test]
    fn typed_and_transcribed_german_index_requests_use_the_same_series() {
        for prompt in [
            "Show the recent copper price index for Germany. What does it mean for cable buyers?",
            "Show the recent copper price index for Germany and what does it mean for cable buyers?",
            "Chart the historical copper price index for Germany.",
            "For Germany’s Eurostat copper producer price index, compare the most recent published month with the immediately previous month. State both month names and index values, then the percentage change. Explain what the change means for a cable buyer.",
        ] {
            let mut req = request(prompt);
            req.country = Some(serde_json::from_value(serde_json::json!("DE")).unwrap());
            req.explicit_market = true;
            for topic in [Topic::WebResearch, Topic::Procurement] {
                let mut routed = proposed();
                routed.topic = topic;
                routed.material = None;
                let resolved = requested_parameters(&req, routed);
                assert_eq!((resolved.topic, resolved.material), (Topic::Procurement, Some(Material::Cable)));
                assert_eq!(req.curated_country().eurostat_geo(), "DE");
            }
        }
    }

    #[test]
    fn explicit_web_scope_and_unmonitored_measurements_keep_their_research_route() {
        for (prompt, market) in [
            ("Search the web for news about the German copper price index.", None),
            ("Show the LME copper price index for Germany.", None),
            ("Show the coffee price index for Germany. What does it mean for cable buyers?", None),
            ("Show the copper price index for Germany and France.", None),
            ("Show the German copper price index last week.", None),
            ("Show the recent copper price index for Brazil.", Some("BR")),
        ] {
            let mut req = request(prompt);
            req.research_country = market.map(str::to_owned);
            if market.is_none() {
                req.country = Some(serde_json::from_value(serde_json::json!("DE")).unwrap());
            }
            let mut routed = proposed();
            routed.topic = Topic::WebResearch;
            assert_eq!(requested_parameters(&req, routed).topic, Topic::WebResearch, "{prompt}");
        }
        // With no resolved geography the EU default would misrepresent another market.
        let mut unresolved = proposed();
        unresolved.topic = Topic::WebResearch;
        assert_eq!(requested_parameters(
            &request("Show the recent copper price index for Brazil."), unresolved
        ).topic, Topic::WebResearch);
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
