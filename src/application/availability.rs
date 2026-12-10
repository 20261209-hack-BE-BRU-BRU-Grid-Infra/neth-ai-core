use super::routing::short_followup;
use crate::{
    State,
    api::{Events, Outcome, Request},
    cards,
    domain::Material,
    infrastructure::leadtime,
    labels,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Timing {
    Market(Material),
    Supplier(Option<Material>),
    Unspecified,
}

pub(super) fn request(req: &Request) -> Option<Timing> {
    let explicit = labels::availability_material(&req.prompt).or(req.material);
    if labels::asks_supplier_lead_time(&req.prompt) {
        return Some(Timing::Supplier(explicit));
    }
    if !labels::asks_lead_time(&req.prompt) {
        return None;
    }
    if let Some(material) = explicit {
        return Some(Timing::Market(material));
    }
    if short_followup(&req.prompt) {
        return req
            .history
            .iter()
            .rev()
            .filter(|turn| turn.role == "user")
            .find_map(|turn| labels::infer(&turn.text).and_then(|(_, material)| material))
            .map(Timing::Market)
            .or(Some(Timing::Unspecified));
    }
    Some(Timing::Unspecified)
}

pub(super) async fn answer(
    state: &State,
    req: &Request,
    timing: Timing,
    events: &Events,
) -> Outcome {
    match timing {
        Timing::Unspecified => cards::gap(&req.locale, "no_material"),
        Timing::Supplier(material) => cards::supplier_timing_gap(&req.locale, material),
        Timing::Market(Material::Line) => cards::availability(&req.locale, Material::Line, &[]),
        Timing::Market(material) => {
            let publishers = if material == Material::Cable {
                "IEA · transmission equipment industry survey"
            } else {
                "IEA and ENTSO-E · published procurement research"
            };
            match events
                .tool("equipment_lead_times", publishers, async {
                    leadtime::fetch(&state.client, material)
                        .await
                        .map_err(str::to_owned)
                })
                .await
            {
                Ok(benchmarks) => cards::availability(&req.locale, material, &benchmarks),
                Err(_) => cards::availability_gap(&req.locale, material),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn input(prompt: &str) -> Request {
        serde_json::from_value(
            serde_json::json!({"request_id":"q","prompt":prompt,"locale":"en",
            "history":[{"role":"user","text":"What is the price of copper cable?"}]}),
        )
        .unwrap()
    }
    #[test]
    fn use_the_equipment_stated_by_the_user() {
        assert_eq!(
            request(&input(
                "What lead time should I allow for high-voltage cables?"
            )),
            Some(Timing::Market(Material::Cable))
        );
        assert!(matches!(
            request(&input(
                "When will my order of high-voltage cables be delivered?"
            )),
            Some(Timing::Supplier(_))
        ));
        assert_eq!(
            request(&input("What about the lead time?")),
            Some(Timing::Market(Material::Cable))
        );
        assert_eq!(
            request(&input(
                "What lead times apply to cables and power transformers?"
            )),
            Some(Timing::Unspecified)
        );
    }
}
