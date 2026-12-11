mod availability;
mod de;
mod en;
mod es;
mod fr;
mod it;
mod period;
mod producer_index;
mod routing;
mod scenario;
mod text;

pub use availability::{asks_lead_time, asks_supplier_lead_time, availability_material};
pub use period::{asks_unsupported_period, asks_year_comparison};
pub use producer_index::named_producer_index;
pub use routing::{infer, producer_index_material};
pub use scenario::scenario_inputs;

pub fn label(locale: &str, key: &str) -> &'static str {
    match locale.split(['-', '_']).next().unwrap_or("en") {
        "es" => es::lookup(key),
        "de" => de::lookup(key),
        "fr" => fr::lookup(key),
        "it" => it::lookup(key),
        _ => en::lookup(key),
    }
}

#[cfg(test)]
mod tests;
