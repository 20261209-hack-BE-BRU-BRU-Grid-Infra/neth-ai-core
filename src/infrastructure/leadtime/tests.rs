use super::*;

#[test]
fn benchmark_metadata_keeps_survey_year_and_publication_separate() {
    let normal = Benchmark::iea(
        Scope::GlobalTransmissionCable,
        Bounds::Range {
            lower: 24,
            upper: 36,
        },
    );
    assert_eq!(normal.study_year, 2024);
    assert_eq!(normal.published_at, "2025-02-25");
    assert_eq!(normal.source_unit, "years");
    assert_eq!(normal.verification_url, IEA_GRID_REPORT);
    assert_eq!(normal.evidence_sha256, publication::IEA_PDF_SHA256);
    assert_ne!(normal.url, normal.verification_url);
    let european = serde_json::to_value(Benchmark::entsoe()).unwrap();
    assert_eq!(european["scope"], "european_transformer_245_to_420_kv");
    assert_eq!(
        european["months"],
        serde_json::json!({"kind":"at_least","lower":36})
    );
    assert_eq!(european["source_unit"], "months");
    assert!(european["url"].as_str().unwrap().ends_with("#page=16"));
}

#[tokio::test]
async fn overhead_line_has_no_quantitative_procurement_benchmark() {
    let records = fetch(&Client::new(), Material::Line).await.unwrap();
    assert!(records.is_empty());
}
