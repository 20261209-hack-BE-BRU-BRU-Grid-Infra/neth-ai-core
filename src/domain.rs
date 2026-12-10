mod country;
pub use country::Country;

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

const LOOKBACK_MONTHS: i32 = 60;
const MIN_COMPARISONS: usize = 12;
const MAX_AGE_DAYS: i64 = 90;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Material {
    Cable,
    Line,
    Substation,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Observation {
    pub date: String,
    pub value: f64,
}

#[derive(Debug, Error, PartialEq)]
pub enum DomainError {
    #[error("The source returned no observations.")]
    Empty,
    #[error("Monthly observations must have valid ISO dates no later than the analysis date.")]
    InvalidDate,
    #[error("A monthly observation must be unique and chronologically ordered.")]
    InvalidOrder,
    #[error("Proxy observations must have finite, positive values.")]
    InvalidValue,
    #[error("The horizon must be between 1 and 12 months.")]
    InvalidHorizon,
    #[error("The scenario change must be finite and greater than -100 percent.")]
    InvalidShock,
    #[error("A forecast or scenario value exceeds the representable range.")]
    OutsideRange,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceStatus {
    Available,
    StaleSource,
    InsufficientHistory,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Recommendation {
    RefreshMarketEvidence,
    CollectComparableHistory,
    RequestComparableSupplierQuotes,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AvailabilityEvidence {
    SupplierLeadTimeAndStockUnknown,
}

#[derive(Debug, Serialize)]
pub struct Analysis {
    pub status: EvidenceStatus,
    pub as_of: String,
    pub latest: Observation,
    pub observation_count: usize,
    /// Days since the end of the latest observed reference month.
    pub age_days: i64,
    pub horizon_months: u8,
    pub target_month: String,
    pub lead_from_observation_months: i32,
    pub lookback_months: i32,
    pub comparison_count: usize,
    pub minimum_comparisons: usize,
    pub maximum_age_days: i64,
    pub forecast: Option<Forecast>,
    pub recommendation: Recommendation,
    pub availability_evidence: AvailabilityEvidence,
}

#[derive(Debug, Serialize)]
pub struct Forecast {
    pub baseline: f64,
    /// Empirical 10th and 90th percentile historical scenarios, in source units.
    pub historical_low: f64,
    pub historical_high: f64,
    pub shock_pct: f64,
    pub what_if_value: f64,
    /// Median absolute error of the last-observation benchmark across matched periods.
    pub benchmark_median_absolute_error: f64,
}

fn month_number(date: NaiveDate) -> i32 {
    date.year() * 12 + date.month0() as i32
}

fn month_start(number: i32) -> Result<NaiveDate, DomainError> {
    NaiveDate::from_ymd_opt(number.div_euclid(12), number.rem_euclid(12) as u32 + 1, 1)
        .ok_or(DomainError::InvalidDate)
}

fn observations_by_month(
    observations: &[Observation],
    as_of: NaiveDate,
) -> Result<BTreeMap<i32, f64>, DomainError> {
    let mut months = BTreeMap::new();
    for obs in observations {
        let date = NaiveDate::parse_from_str(&obs.date, "%Y-%m-%d")
            .map_err(|_| DomainError::InvalidDate)?;
        if date > as_of || date.format("%Y-%m-%d").to_string() != obs.date {
            return Err(DomainError::InvalidDate);
        }
        if !obs.value.is_finite() || obs.value <= 0.0 {
            return Err(DomainError::InvalidValue);
        }
        let month = month_number(date);
        if months
            .last_key_value()
            .is_some_and(|(&last, _)| last >= month)
        {
            return Err(DomainError::InvalidOrder);
        }
        months.insert(month, obs.value);
    }
    Ok(months)
}

fn quantile(sample: &mut [f64], percentile: f64) -> f64 {
    sample.sort_unstable_by(f64::total_cmp);
    let index = (sample.len() - 1) as f64 * percentile;
    let lower = sample[index.floor() as usize];
    lower + (sample[index.ceil() as usize] - lower) * index.fract()
}

fn historical_changes(
    months: &BTreeMap<i32, f64>,
    last_month: i32,
    lead: i32,
) -> (Vec<f64>, Vec<f64>) {
    let first_month = last_month - LOOKBACK_MONTHS + 1;
    let mut ratios = Vec::new();
    let mut errors = Vec::new();
    for (&end_month, &end) in months.range(first_month + lead..) {
        if let Some(&start) = months.get(&(end_month - lead)) {
            ratios.push(end / start);
            errors.push((end - start).abs());
        }
    }
    (ratios, errors)
}

fn scenario(
    baseline: f64,
    shock_pct: f64,
    ratios: &mut [f64],
    errors: &mut [f64],
) -> Result<Forecast, DomainError> {
    if ratios
        .iter()
        .any(|ratio| !ratio.is_finite() || *ratio <= 0.0)
    {
        return Err(DomainError::OutsideRange);
    }
    let historical_low = baseline * quantile(ratios, 0.1);
    let historical_high = baseline * quantile(ratios, 0.9);
    let what_if_value = baseline * (1.0 + shock_pct / 100.0);
    if [historical_low, historical_high, what_if_value]
        .iter()
        .any(|v| !v.is_finite() || *v <= 0.0)
    {
        return Err(DomainError::OutsideRange);
    }
    Ok(Forecast {
        baseline,
        historical_low,
        historical_high,
        shock_pct,
        what_if_value,
        benchmark_median_absolute_error: quantile(errors, 0.5),
    })
}

/// Returns a last-observation benchmark and descriptive scenarios in the original proxy units.
/// Index levels cannot establish delivered prices, availability, inventory or procurement authority.
pub fn analyze(
    observations: &[Observation],
    as_of: NaiveDate,
    horizon_months: u8,
    shock_pct: f64,
) -> Result<Analysis, DomainError> {
    if !(1..=12).contains(&horizon_months) {
        return Err(DomainError::InvalidHorizon);
    }
    if !shock_pct.is_finite() || shock_pct <= -100.0 {
        return Err(DomainError::InvalidShock);
    }
    let latest = observations.last().ok_or(DomainError::Empty)?;
    let months = observations_by_month(observations, as_of)?;
    let (&last_month, _) = months.last_key_value().ok_or(DomainError::Empty)?;
    let period_end = month_start(last_month + 1)?
        .pred_opt()
        .ok_or(DomainError::InvalidDate)?;
    let age_days = (as_of - period_end).num_days().max(0);
    let target = month_number(as_of) + i32::from(horizon_months);
    let lead = target - last_month;
    let (mut ratios, mut errors) = historical_changes(&months, last_month, lead);
    let comparison_count = ratios.len();

    let (status, recommendation, forecast) = if age_days > MAX_AGE_DAYS {
        (
            EvidenceStatus::StaleSource,
            Recommendation::RefreshMarketEvidence,
            None,
        )
    } else if comparison_count < MIN_COMPARISONS {
        (
            EvidenceStatus::InsufficientHistory,
            Recommendation::CollectComparableHistory,
            None,
        )
    } else {
        let forecast = scenario(latest.value, shock_pct, &mut ratios, &mut errors)?;
        (
            EvidenceStatus::Available,
            Recommendation::RequestComparableSupplierQuotes,
            Some(forecast),
        )
    };
    Ok(Analysis {
        status,
        as_of: as_of.to_string(),
        latest: latest.clone(),
        observation_count: observations.len(),
        age_days,
        horizon_months,
        target_month: month_start(target)?.format("%Y-%m").to_string(),
        lead_from_observation_months: lead,
        lookback_months: LOOKBACK_MONTHS,
        comparison_count,
        minimum_comparisons: MIN_COMPARISONS,
        maximum_age_days: MAX_AGE_DAYS,
        forecast,
        recommendation,
        availability_evidence: AvailabilityEvidence::SupplierLeadTimeAndStockUnknown,
    })
}

#[cfg(test)]
mod tests;
