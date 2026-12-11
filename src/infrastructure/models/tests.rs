use super::identity::identity_url;
use super::*;

#[test]
fn endpoints_restrict_both_credentials_to_their_issuers() {
    assert!(azure_responses_url("https://public-data.openai.azure.com/openai/v1/").is_ok());
    assert!(azure_responses_url("https://public-data.openai.azure.com.example.test").is_err());
    assert!(azure_responses_url("https://other.test/public-data.openai.azure.com").is_err());
    assert!(azure_responses_url("https://user@public-data.openai.azure.com").is_err());
    assert!(identity_url("http://127.0.0.1:1234/msi/token", None).is_ok());
    assert!(identity_url("http://localhost:12356/msi/token", None).is_ok());
    assert!(identity_url("http://localhost.example.com:12356/msi/token", None).is_err());
    assert!(identity_url("http://example.test/msi/token", None).is_err());
    assert!(
        identity_url(
            "http://169.254.169.254/metadata/identity/oauth2/token",
            None
        )
        .is_err()
    );
    assert!(
        identity_url(
            "http://127.0.0.1:1234/msi/token",
            Some("principal&resource=other")
        )
        .is_err()
    );
}

#[test]
fn rejects_incomplete_or_refused_provider_output() {
    assert!(responses_text(&json!({"status":"incomplete","output":[]})).is_none());
    let refusal = json!({"status":"completed","output":[{"type":"message","content":[{"type":"refusal","refusal":"declined"}]}]});
    assert!(responses_text(&refusal).is_none());
}

#[test]
fn limits_model_to_known_tools_and_valid_scenarios() {
    let valid = json!({"topic":"procurement","material":"line","horizon_months":3,"shock_pct":-5.0,
            "public_query":"EU aluminium price index"});
    assert!(parse_intent(&valid.to_string()).is_ok());
    for (field, value) in [
        ("topic", json!("run")),
        ("material", json!("coal")),
        ("horizon_months", json!(0)),
        ("shock_pct", json!(-100)),
        ("url", json!("other")),
    ] {
        let mut invalid = valid.clone();
        invalid[field] = value;
        assert!(parse_intent(&invalid.to_string()).is_err());
    }
}

#[test]
fn conversational_routing_and_generation_share_bounded_history() {
    let req: Request = serde_json::from_value(json!({
        "request_id":"chat-1","locale":"en","country":"BE","prompt":"What was my project called?",
        "history":[{"role":"user","text":"Call this project Juniper."},{"role":"assistant","text":"Understood."}]
    })).unwrap();
    let data = input(&req);
    assert_eq!(data["turns"][0]["text"], "Call this project Juniper.");
    assert_eq!(data["turns"][1]["role"], "assistant");
    assert_eq!(
        data["turns"][2],
        json!({"role":"user","text":req.prompt,"current":true})
    );
    assert_eq!(data["country"], "BE");
    assert!(
        parse_intent(
            r#"{"topic":"conversation","material":null,"horizon_months":null,"shock_pct":null,"public_query":null}"#
        )
        .is_ok()
    );
    assert!(
        parse_intent(
            r#"{"topic":"conversation","material":"cable","horizon_months":null,"shock_pct":null,"public_query":null}"#
        )
        .is_ok_and(|intent| intent.material.is_none())
    );
}

#[test]
fn current_steer_follows_the_superseded_turn_in_the_private_model_input() {
    let req: Request = serde_json::from_value(json!({
        "request_id":"steer","locale":"en","research_country":"JP","explicit_market":true,
        "prompt":"Search the web for battery storage auctions in Japan. What is new there?",
        "history":[{"role":"user","text":"Search for battery storage news in India.","interrupted":true}]
    })).unwrap();
    let data = input(&req);
    assert_eq!(data["country"], "JP");
    assert_eq!(data["explicit_market"], true);
    assert_eq!(data["turns"][0]["interrupted"], true);
    assert_eq!(
        data["turns"][1],
        json!({"role":"user","text":req.prompt,"current":true})
    );
}

#[test]
fn web_research_requires_a_bounded_public_query_independent_of_the_transcript() {
    let mut intent = json!({"topic":"web_research","material":null,"horizon_months":null,"shock_pct":null,
        "public_query":"¿Qué ha publicado el Banco de Japón sobre tipos de interés?"});
    assert!(parse_intent(&intent.to_string()).is_ok());
    for invalid in [
        json!(null),
        json!(""),
        json!("two\nlines"),
        json!("name@internal.example"),
        json!("https://private.example/notes"),
        json!("x".repeat(513)),
    ] {
        intent["public_query"] = invalid;
        assert!(parse_intent(&intent.to_string()).is_err());
    }
    intent["topic"] = json!("conversation");
    intent["public_query"] = json!("a private meeting");
    assert!(
        parse_intent(&intent.to_string())
            .unwrap()
            .public_query
            .is_none()
    );
}

#[test]
fn web_research_about_grid_materials_uses_the_public_query_without_a_feed_filter() {
    let mut reply = json!({"topic":"web_research","material":"cable","horizon_months":null,"shock_pct":null,
        "public_query":"Producción de cobre en Chile; ¿qué significa para la compra de cables?"});
    let intent = parse_intent(&reply.to_string()).unwrap();
    assert_eq!(intent.topic, crate::api::Topic::WebResearch);
    assert!(intent.material.is_none());
    assert!(intent.public_query.unwrap().contains("Chile"));
    reply["material"] = json!("substation");
    reply["public_query"] =
        json!("Latest Bank of Japan rate decision and implications for imported grid transformers");
    reply["horizon_months"] = json!(12);
    reply["shock_pct"] = json!(1.25);
    let intent = parse_intent(&reply.to_string()).unwrap();
    assert_eq!(intent.topic, crate::api::Topic::WebResearch);
    assert!(
        intent.material.is_none() && intent.horizon_months.is_none() && intent.shock_pct.is_none()
    );
    reply["horizon_months"] = json!("untrusted filter");
    assert!(parse_intent(&reply.to_string()).is_err());
}
