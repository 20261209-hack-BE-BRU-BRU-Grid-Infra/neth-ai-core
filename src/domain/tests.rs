use super::*;

fn day(value: &str) -> NaiveDate {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").unwrap()
}

fn monthly(count: usize) -> Vec<Observation> {
    let first = month_number(day("2024-01-01"));
    (0..count)
        .map(|i| Observation {
            date: month_start(first + i as i32).unwrap().to_string(),
            value: 100.0 + i as f64,
        })
        .collect()
}

#[test]
fn matches_calendar_lead_from_lagged_observation_and_shock_is_separate() {
    let result = analyze(&monthly(34), day("2026-12-10"), 1, 25.0).unwrap();
    assert_eq!(
        (
            result.target_month.as_str(),
            result.lead_from_observation_months
        ),
        ("2027-01", 3)
    );
    assert_eq!((result.age_days, result.comparison_count), (40, 31));
    let forecast = result.forecast.unwrap();
    assert_eq!((forecast.baseline, forecast.what_if_value), (133.0, 166.25));
    assert_eq!(forecast.benchmark_median_absolute_error, 3.0);
    assert!(forecast.historical_low > forecast.baseline);
}

#[test]
fn invalid_dates_duplicates_reverse_order_and_nonpositive_values_rejected() {
    let as_of = day("2024-12-10");
    let mut rows = monthly(2);
    rows[1].date = "2024-01-10".into();
    assert_eq!(
        analyze(&rows, as_of, 1, 0.0).unwrap_err(),
        DomainError::InvalidOrder
    );
    rows[1].date = "2023-12-01".into();
    assert_eq!(
        analyze(&rows, as_of, 1, 0.0).unwrap_err(),
        DomainError::InvalidOrder
    );
    for invalid in ["2025-01-01", "2024-02-31", "2024-2-01"] {
        rows[1].date = invalid.into();
        assert_eq!(
            analyze(&rows, as_of, 1, 0.0).unwrap_err(),
            DomainError::InvalidDate
        );
    }
    rows[1].date = "2024-02-01".into();
    for invalid in [0.0, -10.0, f64::NAN, f64::INFINITY] {
        rows[1].value = invalid;
        assert_eq!(
            analyze(&rows, as_of, 1, 0.0).unwrap_err(),
            DomainError::InvalidValue
        );
    }
}

#[test]
fn sample_count_ignores_missing_months_and_abstains_for_sparse_evidence() {
    let mut rows = monthly(14);
    rows.remove(6);
    let result = analyze(&rows, day("2025-02-20"), 1, 0.0).unwrap();
    assert_eq!(result.comparison_count, 11);
    assert_eq!(result.status, EvidenceStatus::InsufficientHistory);
    assert!(result.forecast.is_none());
}

#[test]
fn stale_cutoff_accounts_for_month_length_and_leap_years() {
    let rows = monthly(14);
    let cutoff = analyze(&rows, day("2025-05-29"), 1, 0.0).unwrap();
    assert_eq!(cutoff.age_days, 90);
    assert_ne!(cutoff.status, EvidenceStatus::StaleSource);
    let stale = analyze(&rows, day("2025-05-30"), 1, -5.0).unwrap();
    assert_eq!(stale.status, EvidenceStatus::StaleSource);
    assert!(stale.forecast.is_none());
    assert_eq!(
        analyze(&monthly(2), day("2024-03-01"), 1, 0.0)
            .unwrap()
            .age_days,
        1
    );
}

#[test]
fn lookback_counts_only_in_window_pairs_and_checks_scenario_inputs() {
    let rows = monthly(84);
    let as_of = day("2030-12-10");
    let result = analyze(&rows, as_of, 12, 0.0).unwrap();
    assert_eq!(result.comparison_count, 48);
    assert_eq!(
        result.forecast.unwrap().benchmark_median_absolute_error,
        12.0
    );
    assert_eq!(
        analyze(&rows, as_of, 0, 0.0).unwrap_err(),
        DomainError::InvalidHorizon
    );
    assert_eq!(
        analyze(&rows, as_of, 13, 0.0).unwrap_err(),
        DomainError::InvalidHorizon
    );
    assert_eq!(
        analyze(&rows, as_of, 1, -100.0).unwrap_err(),
        DomainError::InvalidShock
    );
    assert_eq!(
        analyze(&rows, as_of, 1, f64::NAN).unwrap_err(),
        DomainError::InvalidShock
    );
    assert_eq!(
        analyze(&rows, as_of, 1, f64::MAX).unwrap_err(),
        DomainError::OutsideRange
    );
    assert_eq!(analyze(&[], as_of, 1, 0.0).unwrap_err(), DomainError::Empty);
}
