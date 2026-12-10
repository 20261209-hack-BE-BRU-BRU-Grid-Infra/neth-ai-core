use super::availability_copy::{Text, text};
use super::{card, trusted_url};
use crate::{
    api::Outcome,
    domain::Material,
    infrastructure::leadtime::{Benchmark, Bounds, Scope},
    labels::label,
};
use serde_json::{Value, json};

fn empty(locale: &str, material: Option<Material>, reason: &str, body: &str) -> Outcome {
    Outcome {
        text: body.to_owned(),
        cards: vec![card("evidence_gap", text(locale).heading, body, &[])],
        sources: vec![],
        requires_review: false,
        data: json!({"status":"insufficient_evidence","material":material,"reason":reason}),
    }
}

pub fn availability_gap(locale: &str, material: Material) -> Outcome {
    empty(
        locale,
        Some(material),
        "source_unavailable",
        text(locale).source_failure,
    )
}

pub fn supplier_timing_gap(locale: &str, material: Option<Material>) -> Outcome {
    empty(
        locale,
        material,
        "supplier_timing_unverified",
        text(locale).supplier,
    )
}

// Display the number in the unit used in the source. Normalization to months
// stays visible in the machine-readable benchmark.
fn duration(copy: &Text, source_unit: &str, bounds: &Bounds) -> Option<String> {
    let (divisor, unit) = match source_unit {
        "years" => (12u16, copy.years),
        "months" => (1u16, copy.months),
        _ => return None,
    };
    let n = |v: u16| (v > 0 && v % divisor == 0).then_some(v / divisor);
    match bounds {
        Bounds::Range { lower, upper } if lower <= upper => {
            Some(format!("{}–{} {unit}", n(*lower)?, n(*upper)?))
        }
        Bounds::MoreThan { lower } => Some(format!("{} {} {unit}", copy.more_than, n(*lower)?)),
        Bounds::UpTo { upper } => Some(format!("{} {} {unit}", copy.up_to, n(*upper)?)),
        Bounds::AtLeast { lower } => Some(format!("{} {} {unit}", copy.at_least, n(*lower)?)),
        _ => None,
    }
}

fn scope(material: Material, row: &Benchmark) -> Option<usize> {
    let (index, host) = match (material, &row.scope) {
        (Material::Cable, Scope::GlobalTransmissionCable) => (0, "www.iea.org"),
        (Material::Cable, Scope::GlobalDirectCurrentCable) => (1, "www.iea.org"),
        (Material::Substation, Scope::GlobalLargePowerTransformer) => (2, "www.iea.org"),
        (Material::Substation, Scope::EuropeanTransformer245To420Kv) => {
            (3, "eepublicdownloads.blob.core.windows.net")
        }
        _ => return None,
    };
    trusted_url(&row.url, host).then_some(index)
}

pub fn availability(locale: &str, material: Material, benchmarks: &[Benchmark]) -> Outcome {
    let copy = text(locale);
    if benchmarks.is_empty() {
        return empty(
            locale,
            Some(material),
            "no_availability_benchmark",
            copy.unsupported,
        );
    }
    let mut sources: Vec<Value> = Vec::new();
    let mut cards = Vec::new();
    let mut sentences = Vec::new();
    let mut seen = [false; 4];
    for row in benchmarks {
        let (Some(index), Some(time)) = (
            scope(material, row),
            duration(&copy, row.source_unit, &row.months),
        ) else {
            return availability_gap(locale, material);
        };
        if seen[index] {
            return availability_gap(locale, material);
        }
        seen[index] = true;
        let source = json!({"publisher":row.publisher,"label":row.title,"url":row.url,
            "date":row.published_at,"published_at":row.published_at,"language":"en"});
        let measured = match row.scope {
            Scope::GlobalTransmissionCable | Scope::EuropeanTransformer245To420Kv => {
                format!("{} {time}", copy.typical)
            }
            _ => time,
        };
        let mut fact = format!(
            "{} · {measured}. {} {} · {} · {} {}.",
            copy.scopes[index],
            copy.study,
            row.study_year,
            row.publisher,
            label(locale, "published"),
            row.published_at
        );
        if matches!(row.scope, Scope::GlobalTransmissionCable) {
            fact.push(' ');
            fact.push_str(copy.report_scope);
        }
        cards.push(card(
            "observation",
            copy.heading,
            &fact,
            std::slice::from_ref(&source),
        ));
        sentences.push(fact);
        if !sources.contains(&source) {
            sources.push(source);
        }
    }
    let follow_up = format!("{} {}", copy.qualification, label(locale, "quote"));
    cards.push(card(
        "recommendation",
        label(locale, "review"),
        &follow_up,
        &sources,
    ));
    sentences.push(follow_up);
    Outcome {
        text: sentences.join(" "),
        cards,
        sources,
        requires_review: true,
        data: json!({"status":"historical_benchmark","material":material,
            "availability":{"supplier_stock":null,"supplier_lead_time":null,"benchmarks":benchmarks}}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localizes_reported_units_and_preserves_threshold_direction() {
        for (locale, core, dc, europe) in [
            ("en", "2–3 years", "more than 5 years", "at least 36 months"),
            ("es", "2–3 años", "más de 5 años", "al menos 36 meses"),
            (
                "de",
                "2–3 Jahre",
                "mehr als 5 Jahre",
                "mindestens 36 Monate",
            ),
            ("fr", "2–3 ans", "plus de 5 ans", "au moins 36 mois"),
            ("it", "2–3 anni", "oltre 5 anni", "almeno 36 mesi"),
        ] {
            let copy = text(locale);
            assert_eq!(
                duration(
                    &copy,
                    "years",
                    &Bounds::Range {
                        lower: 24,
                        upper: 36
                    }
                )
                .unwrap(),
                core
            );
            assert_eq!(
                duration(&copy, "years", &Bounds::MoreThan { lower: 60 }).unwrap(),
                dc
            );
            assert_eq!(
                duration(&copy, "months", &Bounds::AtLeast { lower: 36 }).unwrap(),
                europe
            );
        }
        assert_eq!(
            duration(&text("en"), "years", &Bounds::UpTo { upper: 48 }).unwrap(),
            "up to 4 years"
        );
        assert!(duration(&text("en"), "years", &Bounds::AtLeast { lower: 35 }).is_none());
    }

    #[test]
    fn two_cable_scopes_share_one_citation_and_keep_study_and_publication_dates_distinct() {
        let regular = Benchmark {
            scope: Scope::GlobalTransmissionCable,
            months: Bounds::Range {
                lower: 24,
                upper: 36,
            },
            source_unit: "years",
            publisher: "IEA",
            title: "Survey",
            url: "https://www.iea.org/reports/example".into(),
            published_at: "2025-02-25",
            study_year: 2024,
            verification_url: crate::config::IEA_GRID_REPORT,
            evidence_sha256: "fixture",
            verified_at: "2026-12-10T17:00:00Z".into(),
        };
        let dc = Benchmark {
            scope: Scope::GlobalDirectCurrentCable,
            months: Bounds::MoreThan { lower: 60 },
            ..regular.clone()
        };
        let result = availability("en", Material::Cable, &[regular, dc]);
        assert!(result.requires_review);
        assert_eq!(result.sources.len(), 1);
        assert_eq!(result.sources[0]["published_at"], "2025-02-25");
        assert!(result.text.contains("typically 2–3 years"));
        assert!(result.text.contains("transmission lines above 66 kV"));
        assert!(
            result.cards[0]["body"]
                .as_str()
                .unwrap()
                .contains("Study 2024")
        );
        assert!(
            result.cards[1]["body"]
                .as_str()
                .unwrap()
                .contains("more than 5 years")
        );
        assert!(result.data["availability"]["supplier_lead_time"].is_null());
        assert_eq!(result.cards[2]["type"], "recommendation");
    }

    #[test]
    fn keeps_supplier_commitments_separate_from_unsupported_market_benchmarks() {
        let vendor = supplier_timing_gap("en", Some(Material::Cable));
        let overhead = availability("fr", Material::Line, &[]);
        let failure = availability_gap("de", Material::Substation);
        for result in [&vendor, &overhead, &failure] {
            assert!(result.sources.is_empty());
            assert!(!result.requires_review);
            assert_eq!(result.cards[0]["type"], "evidence_gap");
        }
        assert_eq!(vendor.data["reason"], "supplier_timing_unverified");
        assert_eq!(overhead.data["reason"], "no_availability_benchmark");
        assert_eq!(failure.data["reason"], "source_unavailable");
    }
}
