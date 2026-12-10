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
    let valid =
        json!({"topic":"procurement","material":"line","horizon_months":3,"shock_pct":-5.0});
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
