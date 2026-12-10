pub(super) fn lookup(key: &str) -> &'static str {
    match key {
        "procurement" => "Procurement outlook",
        "power_market" => "Belgian balancing market",
        "observation" => "Latest observation",
        "forecast" => "Price-index outlook",
        "what_if" => "What-if scenario",
        "review" => "Procurement review",
        "unknown" => "Unknown",
        "price_index" => "Producer price index",
        "evidence" => "Source evidence",
        "qualified" => "Provisional observation",
        "range" => "Historical range",
        "month" => "Reference month",
        "field_months" => "Months",
        "source" => "Source",
        "baseline" => "Unchanged baseline",
        "as_of" => "Analysis date",
        "low_high" => "Lower and upper historical scenarios",
        "comparison_count" => "Comparable historical periods",
        "age_days" => "Days since the reference month ended",
        "quality" => "Source quality status",
        "actual" => "Observed value",
        "scenario" => "Scenario value",
        "contact" => "Supplier follow-up",
        "cable" => "High-voltage cable",
        "line" => "Overhead transmission line",
        "substation" => "Substation equipment",
        "relative_period" => "Forecast horizon (months)",
        "published" => "Published",
        "minimum_maximum" => "Observed minimum and maximum",
        "periods" => "Observed intervals",
        "source_imputed" => "Imputed by the publisher",
        "source_estimated" => "Estimated by the publisher",
        "source_provisional" => "Marked provisional by the publisher",
        "copper_sector" => "EU-27 producer price index for copper production",
        "aluminium_sector" => "EU-27 producer price index for aluminium production",
        "equipment_sector" => {
            "EU-27 producer price index for electric motors, generators and transformers"
        }
        "proxy_note" => {
            "This sector index tracks changes in producer prices. Delivered equipment prices, stock levels and supplier lead times require separate evidence."
        }
        "withheld" => {
            "The source provides no usable price for the latest quarter-hour. The value may be missing or flagged for quality."
        }
        "stale_power" => {
            "The latest available settlement interval is more than two hours old. Check for newer readings before using the price."
        }
        "quote" => {
            "Before buying or reserving stock, request a dated supplier quote and delivery lead time for the required specification and quantity."
        }
        "forecast_note" => {
            "The baseline holds the latest index constant. The historical scenarios apply the 10th and 90th percentiles of past percentage changes over matching horizons. Source units are preserved."
        }
        "what_if_note" => {
            "This scenario applies the specified percentage change to the baseline. It measures sensitivity to that assumption."
        }
        "no_forecast" => {
            "The source history has too few comparable periods to estimate a range for this horizon."
        }
        "stale" => {
            "The latest reference month is too old for a current forecast. Check for a newer release."
        }
        "no_source" => {
            "The requested public source could not be verified for this answer. Please retry the lookup."
        }
        "party" => {
            "I do not have a dated public statement from this organisation supporting the requested claim. Ask the organisation for its published position before the meeting."
        }
        "unsupported" => {
            "I can check Belgian balancing data or EU producer price indices for grid materials. Which observation would help you?"
        }
        "power_note" => {
            "The latest settlement readings may be provisional. Use these imbalance prices for balancing-market discussions."
        }
        "no_material" => {
            "Should I check high-voltage cables, overhead transmission lines or substation equipment?"
        }
        _ => "—",
    }
}
