mod publication;

use crate::config::{ENTSOE_SUPPLY_REPORT, IEA_GRID_REPORT, IEA_GRID_SUMMARY};
use crate::domain::Material;
use chrono::Utc;
use reqwest::Client;
use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    GlobalTransmissionCable,
    GlobalDirectCurrentCable,
    GlobalLargePowerTransformer,
    #[serde(rename = "european_transformer_245_to_420_kv")]
    EuropeanTransformer245To420Kv,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Bounds {
    Range { lower: u16, upper: u16 },
    MoreThan { lower: u16 },
    UpTo { upper: u16 },
    AtLeast { lower: u16 },
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Benchmark {
    pub scope: Scope,
    pub months: Bounds,
    pub source_unit: &'static str,
    pub publisher: &'static str,
    pub title: &'static str,
    pub url: String,
    pub published_at: &'static str,
    pub study_year: u16,
    pub verification_url: &'static str,
    pub evidence_sha256: &'static str,
    pub verified_at: String,
}

impl Benchmark {
    // The IEA's global 2024 industry survey reports the figures in years.
    // Preserve the source inequality when converting to a common time unit.
    fn iea(scope: Scope, months: Bounds) -> Self {
        Self {
            scope,
            months,
            source_unit: "years",
            publisher: "IEA",
            title: "Building the Future Transmission Grid",
            url: IEA_GRID_SUMMARY.to_owned(),
            published_at: "2025-02-25",
            study_year: 2024,
            verification_url: IEA_GRID_REPORT,
            evidence_sha256: publication::IEA_PDF_SHA256,
            verified_at: Utc::now().to_rfc3339(),
        }
    }

    fn entsoe() -> Self {
        Self {
            scope: Scope::EuropeanTransformer245To420Kv,
            months: Bounds::AtLeast { lower: 36 },
            source_unit: "months",
            publisher: "ENTSO-E",
            title: "The Transmission Grid Investment and Supply Chain Assessment Report 2026",
            url: format!("{ENTSOE_SUPPLY_REPORT}#page=16"),
            published_at: "2026-11-03",
            study_year: 2026,
            verification_url: ENTSOE_SUPPLY_REPORT,
            evidence_sha256: publication::ENTSOE_PDF_SHA256,
            verified_at: Utc::now().to_rfc3339(),
        }
    }
}

/// A result contains independently verified public benchmarks only. A quantitative
/// lead time for overhead conductors is outside both reviewed source passages.
pub async fn fetch(client: &Client, material: Material) -> Result<Vec<Benchmark>, &'static str> {
    match material {
        Material::Line => Ok(Vec::new()),
        Material::Cable => {
            publication::iea(client).await?;
            Ok(vec![
                Benchmark::iea(
                    Scope::GlobalTransmissionCable,
                    Bounds::Range {
                        lower: 24,
                        upper: 36,
                    },
                ),
                Benchmark::iea(
                    Scope::GlobalDirectCurrentCable,
                    Bounds::MoreThan { lower: 60 },
                ),
            ])
        }
        Material::Substation => {
            let (europe, global) =
                tokio::join!(publication::entsoe(client), publication::iea(client));
            let mut evidence = Vec::with_capacity(2);
            if europe.is_ok() {
                evidence.push(Benchmark::entsoe());
            }
            if global.is_ok() {
                evidence.push(Benchmark::iea(
                    Scope::GlobalLargePowerTransformer,
                    Bounds::UpTo { upper: 48 },
                ));
            }
            if evidence.is_empty() {
                return Err("lead_time_sources_unverified");
            }
            Ok(evidence)
        }
    }
}

#[cfg(test)]
mod tests;
