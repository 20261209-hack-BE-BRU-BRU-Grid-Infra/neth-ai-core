use reqwest::Url;
use std::{env, net::SocketAddr};

pub const OPENAI_RESPONSES_URL: &str = "https://api.openai.com/v1/responses";
pub const GEMINI_MODELS_URL: &str = "https://generativelanguage.googleapis.com/v1beta/models";
pub const IEA_GRID_SUMMARY: &str =
    "https://www.iea.org/reports/building-the-future-transmission-grid/executive-summary";
pub const IEA_GRID_REPORT: &str = "https://iea.blob.core.windows.net/assets/744ff0bb-905a-4f9f-83e3-2d04ce99e09c/BuildingtheFutureTransmissionGrid.pdf";
pub const ENTSOE_SUPPLY_REPORT: &str = "https://eepublicdownloads.blob.core.windows.net/public-cdn-container/clean-documents/Publications/Position%20papers%20and%20reports/2026/entso-e_report_investment_supply_chain_assessment_2026_261030.pdf";
pub const ENGIE_NEWSROOM: &str = "https://corporate.press.engie.be";

pub struct Config {
    pub listen: SocketAddr,
    pub eurostat: Url,
    pub elia: String,
    pub provider: String,
    pub model: String,
    pub key: String,
    pub azure_base: String,
    pub identity_endpoint: String,
    pub identity_header: String,
    pub identity_client: Option<String>,
    pub kev: Option<Url>,
    pub storage: Option<Url>,
    pub storage_token: String,
}

fn optional(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.trim().is_empty())
}

fn internal_url(name: &str) -> Result<Option<Url>, String> {
    optional(name)
        .map(|raw| {
            let url = Url::parse(&raw).map_err(|_| format!("Invalid {name} origin"))?;
            if !matches!(url.scheme(), "https" | "http")
                || url.host_str().is_none()
                || url.path() != "/"
                || url.query().is_some()
                || url.fragment().is_some()
                || !url.username().is_empty()
                || url.password().is_some()
            {
                return Err(format!("{name} must be an HTTP service origin"));
            }
            Ok(url)
        })
        .transpose()
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let provider = optional("MODEL_PROVIDER").unwrap_or_default();
        let (model, key) = match provider.as_str() {
            "" => (String::new(), String::new()),
            "azure" => (
                optional("OPENAI_MODEL").unwrap_or_else(|| "gpt-6.2-sol".into()),
                optional("AZURE_OPENAI_API_KEY").unwrap_or_default(),
            ),
            "openai" => (
                optional("OPENAI_MODEL").unwrap_or_else(|| "gpt-6.2-sol".into()),
                optional("OPENAI_API_KEY").unwrap_or_default(),
            ),
            "gemini" => (
                optional("GEMINI_MODEL").unwrap_or_else(|| "gemini-3.8-flash".into()),
                optional("GEMINI_API_KEY").unwrap_or_default(),
            ),
            _ => return Err("MODEL_PROVIDER must be azure, openai, gemini or empty".into()),
        };
        Ok(Self {
            listen: optional("CORE_LISTEN_ADDR")
                .unwrap_or_else(|| "0.0.0.0:8080".into())
                .parse()
                .map_err(|_| "Invalid core listen address")?,
            eurostat: Url::parse(&optional("EUROSTAT_DATASET_URL").unwrap_or_else(|| {
                "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/sts_inpp_m"
                    .into()
            }))
            .map_err(|_| "Invalid Eurostat URL")?,
            elia: optional("ELIA_DATASET_URL").unwrap_or_else(|| {
                "https://opendata.elia.be/api/explore/v2.1/catalog/datasets/ods162/records".into()
            }),
            provider,
            model,
            key,
            azure_base: optional("OPENAI_API_BASE_URL").unwrap_or_default(),
            identity_endpoint: optional("IDENTITY_ENDPOINT").unwrap_or_default(),
            identity_header: optional("IDENTITY_HEADER").unwrap_or_default(),
            identity_client: optional("AZURE_CLIENT_ID"),
            kev: internal_url("KEV_BASE_URL")?,
            storage: internal_url("NETH_STORAGE_URL")?,
            storage_token: optional("NETH_EVIDENCE_READ_TOKEN").unwrap_or_default(),
        })
    }
}
