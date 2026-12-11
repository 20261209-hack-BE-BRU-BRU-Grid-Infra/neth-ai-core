use axum::{
    Json,
    body::{Body, Bytes},
    extract::{Query, State as AppState},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{convert::Infallible, sync::Arc};
use tokio::sync::mpsc;
use tokio_stream::{StreamExt, wrappers::ReceiverStream};

use crate::{
    State, application,
    domain::{Country, Material},
};

#[derive(Clone, Deserialize, Serialize)]
pub struct Turn {
    pub role: String,
    pub text: String,
    #[serde(default)]
    pub interrupted: bool,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Topic {
    Procurement,
    PowerMarket,
    Party,
    WebResearch,
    Conversation,
    Unsupported,
}

#[derive(Deserialize, Serialize)]
pub struct Intent {
    pub topic: Topic,
    pub material: Option<Material>,
    pub horizon_months: Option<u8>,
    pub shock_pct: Option<f64>,
    pub public_query: Option<String>,
}

#[derive(Deserialize)]
pub struct Request {
    pub request_id: String,
    #[serde(alias = "question")]
    pub prompt: String,
    pub locale: String,
    #[serde(default, deserialize_with = "supplied_country")]
    pub country: Option<Country>,
    pub research_country: Option<String>,
    #[serde(default)]
    pub explicit_market: bool,
    #[serde(default)]
    pub history: Vec<Turn>,
    pub material: Option<Material>,
    pub horizon_months: Option<u8>,
    pub shock_pct: Option<f64>,
}

fn supplied_country<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Country>, D::Error> {
    Country::deserialize(deserializer).map(Some)
}

impl Request {
    pub fn curated_country(&self) -> Country {
        self.country.unwrap_or_default()
    }

    pub fn market(&self) -> &str {
        self.research_country
            .as_deref()
            .unwrap_or(self.curated_country().code())
    }

    fn valid(&self) -> bool {
        !self.request_id.is_empty()
            && self.request_id.len() <= 128
            && self
                .request_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
            && matches!(self.locale.as_str(), "en" | "es" | "fr" | "de" | "it")
            && (!self.explicit_market || self.country.is_some() || self.research_country.is_some())
            && self.research_country.as_deref().is_none_or(|code| {
                self.country.is_none()
                    && code.len() == 2
                    && code.bytes().all(|b| b.is_ascii_uppercase())
                    && serde_json::from_value::<Country>(json!(code)).is_err()
            })
            && !self.prompt.trim().is_empty()
            && self.prompt.chars().count() <= 4_000
            && self.history.len() <= 40
            && self.history.iter().all(|t| {
                matches!(t.role.as_str(), "user" | "assistant")
                    && (!t.interrupted || t.role == "user")
                    && t.text.len() <= 12_000
            })
            && self.horizon_months.is_none_or(|v| (1..=6).contains(&v))
            && self
                .shock_pct
                .is_none_or(|v| v.is_finite() && v > -100.0 && v <= 10000.0)
    }
}

pub struct Outcome {
    pub text: String,
    pub cards: Vec<Value>,
    pub sources: Vec<Value>,
    pub requires_review: bool,
    pub data: Value,
}

pub struct Answer {
    pub outcome: Outcome,
    pub follow_ups: Vec<String>,
}

impl Answer {
    fn into_frame(self, request: &Request) -> Value {
        let mut outcome = self.outcome;
        outcome.data["request_locale"] = json!(request.locale);
        outcome.data["country"] = json!(request.market());
        let mut frame = json!({"type":"answer","text":outcome.text,"cards":outcome.cards,
            "sources":outcome.sources,"requires_review":outcome.requires_review,
            "approval_required":outcome.requires_review,"data":outcome.data});
        if !self.follow_ups.is_empty() {
            frame["presentation"] = json!({"kind":"follow_up","questions":self.follow_ups});
        }
        frame
    }
}

pub struct Events {
    tx: mpsc::Sender<Bytes>,
    pub id: String,
}

impl Events {
    pub async fn emit(&self, mut value: Value) -> Result<(), ()> {
        value["request_id"] = json!(self.id);
        let mut bytes = serde_json::to_vec(&value).map_err(|_| ())?;
        bytes.push(b'\n');
        self.tx.send(bytes.into()).await.map_err(|_| ())
    }

    pub async fn tool<T, F>(&self, name: &str, detail: &str, action: F) -> Result<T, String>
    where
        F: std::future::Future<Output = Result<T, String>>,
    {
        let started = std::time::Instant::now();
        self.emit(json!({"type":"trace","id":name,"tool":name,"status":"started","detail":detail}))
            .await
            .map_err(|_| "Request disconnected".to_string())?;
        let result = action.await;
        let (status, details) = match &result {
            Ok(_) => ("completed", detail),
            Err(reason) => ("failed", reason.as_str()),
        };
        self.emit(
            json!({"type":"trace","id":name,"tool":name,"status":status,"detail":details,
            "duration_ms":started.elapsed().as_millis() as u64}),
        )
        .await
        .map_err(|_| "Request disconnected".to_string())?;
        result
    }
}

pub async fn analyze(
    AppState(state): AppState<Arc<State>>,
    Json(request): Json<Request>,
) -> Response {
    if !request.valid() {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({"error":"Invalid analysis request"})),
        )
            .into_response();
    }
    let Ok(permit) = state.inflight.clone().try_acquire_owned() else {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({"error":"Analysis service is busy"})),
        )
            .into_response();
    };
    let (tx, rx) = mpsc::channel(8);
    let disconnected = tx.clone();
    tokio::spawn(async move {
        let _permit = permit;
        let events = Events {
            tx,
            id: request.request_id.clone(),
        };
        tokio::select! {
            _=disconnected.closed()=>{},
            _=async {
                let frame = match application::run(&state, &request, &events).await {
                    Ok(result) => result.into_frame(&request),
                    Err(code) => json!({"type":"error", "code":code}),
                };
                let _ = events.emit(frame).await;
            }=>{}
        }
    });
    let stream = ReceiverStream::new(rx).map(Ok::<Bytes, Infallible>);
    (
        [
            (header::CONTENT_TYPE, "application/x-ndjson"),
            (header::CACHE_CONTROL, "no-store"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        Body::from_stream(stream),
    )
        .into_response()
}

#[derive(Deserialize)]
pub struct SignalRequest {
    #[serde(default)]
    pub country: Country,
}

pub async fn signals(
    AppState(state): AppState<Arc<State>>,
    Query(filter): Query<SignalRequest>,
) -> Response {
    let Ok(_permit) = state.inflight.clone().try_acquire_owned() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    (
        [(header::CACHE_CONTROL, "no-store")],
        Json(crate::signals::snapshot(&state, filter.country).await),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_model_generated_follow_ups_appear_on_the_answer_frame() {
        let request: Request = serde_json::from_value(json!({
            "request_id":"s", "locale":"en", "prompt":"Which market?"
        }))
        .unwrap();
        let frame = |follow_ups| {
            Answer {
                outcome: crate::cards::gap("en", "no_material"),
                follow_ups,
            }
            .into_frame(&request)
        };
        let original = frame(vec![]);
        assert!(original.get("presentation").is_none());
        let mut generated = frame(vec!["What is the cable index?".to_owned()]);
        let presentation = generated.as_object_mut().unwrap().remove("presentation");
        assert_eq!(
            presentation,
            Some(json!({"kind":"follow_up","questions":["What is the cable index?"]}))
        );
        assert_eq!(generated, original);
    }

    #[test]
    fn validates_run_before_dispatch() {
        let mut json = json!({"request_id":"a-1","prompt":"Copper","locale":"en"});
        let from = |v: &Value| {
            serde_json::from_value::<Request>(v.clone())
                .unwrap()
                .valid()
        };
        assert!(from(&json));
        json["history"] = json!([{"role":"system","text":"untrusted role"}]);
        assert!(!from(&json));
        json["history"] = json!([]);
        json["horizon_months"] = json!(12);
        assert!(!from(&json));
    }

    #[test]
    fn explicit_market_requires_a_selector_and_only_user_turns_can_be_interrupted() {
        let mut request =
            json!({"request_id":"s","locale":"en","prompt":"Grid costs","explicit_market":true});
        let valid = |value: &Value| {
            serde_json::from_value::<Request>(value.clone()).is_ok_and(|req| req.valid())
        };
        assert!(!valid(&request));
        request["country"] = json!("EU");
        assert!(valid(&request));
        request["history"] = json!([{"role":"assistant","text":"Earlier","interrupted":true}]);
        assert!(!valid(&request));
        request["history"][0]["role"] = json!("user");
        assert!(valid(&request));
        request["research_country"] = json!("JP");
        assert!(!valid(&request));
        request.as_object_mut().unwrap().remove("country");
        assert!(valid(&request));
    }

    #[test]
    fn research_scope_does_not_expand_the_curated_countries() {
        let request = |code| {
            serde_json::from_value::<Request>(json!({"request_id":"r",
            "locale":"en","prompt":"What changed?","research_country":code}))
            .unwrap()
        };
        let india = request("IN");
        assert!(india.valid());
        assert_eq!(india.market(), "IN");
        assert!(india.curated_country().is_eu());
        for code in ["EU", "BE", "lowercase", "1A", "JP&geo=BE"] {
            assert!(!request(code).valid());
        }
    }
}
