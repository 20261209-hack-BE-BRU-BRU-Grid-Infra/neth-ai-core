use super::{asks_unsupported_period, has, normalized};

const ANNUAL_COMPARISONS: &[&str] = &[
    "same month last year",
    "same month of last year",
    "same month a year earlier",
    "same month the previous year",
    "same month of the previous year",
    "same month a year ago",
    "year on year",
    "year over year",
    "yoy",
    "mismo mes del año pasado",
    "mismo mes del año anterior",
    "mismo mes de hace un año",
    "interanual",
    "vorjahresmonat",
    "im vorjahresvergleich",
    "gegenuber dem vorjahr",
    "gleichen monat des vorjahres",
    "gleichen monat des letzten jahres",
    "meme mois l an dernier",
    "meme mois de l an dernier",
    "meme mois de l annee derniere",
    "meme mois de l annee precedente",
    "glissement annuel",
    "sur un an",
    "stesso mese dello scorso anno",
    "stesso mese dell anno scorso",
    "stesso mese dell anno precedente",
    "stesso mese di un anno fa",
    "su base annua",
];

const PRICE_TERMS: &[&str] = &[
    "price",
    "prices",
    "index",
    "ppi",
    "precio",
    "precios",
    "indice",
    "preis",
    "preise",
    "preisindex",
    "erzeugerpreis",
    "erzeugerpreise",
    "erzeugerpreisindex",
    "prix",
    "indices",
    "prezzo",
    "prezzi",
];

// These questions have a different reference period than the latest published monthly index.
const OTHER_TARGETS: &[&str] = &[
    "forecast",
    "predict",
    "projected",
    "projection",
    "next year",
    "next month",
    "today",
    "this month",
    "annual average",
    "quarter",
    "spot price",
    "do not compare",
    "don t compare",
    "without comparing",
    "no compares",
    "sin comparar",
    "nicht vergleichen",
    "ohne vergleich",
    "ne comparez pas",
    "sans comparer",
    "non confrontare",
    "senza confrontare",
    "prevision",
    "pronostico",
    "pronostica",
    "proximo año",
    "proximo mes",
    "hoy",
    "este mes",
    "promedio anual",
    "trimestre",
    "prognose",
    "vorhersage",
    "nachstes jahr",
    "nachsten monat",
    "heute",
    "diesen monat",
    "jahresdurchschnitt",
    "quartal",
    "prevu",
    "prevoir",
    "an prochain",
    "mois prochain",
    "aujourd hui",
    "ce mois",
    "moyenne annuelle",
    "previsione",
    "prevedi",
    "prossimo anno",
    "prossimo mese",
    "oggi",
    "questo mese",
    "media annua",
];

/// Recognize the latest published price index compared with its own prior-year month.
pub fn asks_year_comparison(prompt: &str) -> bool {
    let text = normalized(prompt);
    if !has(&text, PRICE_TERMS) || has(&text, OTHER_TARGETS) {
        return false;
    }
    // Keep existing exclusions for fixed dates or other historical periods in the question.
    ANNUAL_COMPARISONS.iter().any(|phrase| {
        let phrase = format!(" {phrase} ");
        text.contains(&phrase) && !asks_unsupported_period(&text.replace(&phrase, " "))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_latest_price_comparisons_in_supported_languages() {
        for prompt in [
            "Compare the latest German copper price index with the same month last year.",
            "What was the year-over-year change in the producer price index?",
            "Compara el índice de precios del cobre con el mismo mes del año pasado.",
            "Wie hat sich der Erzeugerpreisindex gegenüber dem Vorjahresmonat verändert?",
            "Comparez l’indice du cuivre au même mois de l’année dernière.",
            "Qual è la variazione dell’indice rispetto allo stesso mese dell’anno precedente?",
        ] {
            assert!(asks_year_comparison(prompt), "{prompt}");
        }
    }

    #[test]
    fn leaves_different_periods_measures_and_forecasts_to_their_own_routes() {
        for prompt in [
            "What was the price last year?",
            "Compare a transformer delivery schedule with the same month last year.",
            "Compare September's price index with the same month last year.",
            "What was the copper price index year-over-year in 2020?",
            "Forecast next month's year-over-year copper price change.",
            "Compare today's spot price with the same month last year.",
            "Compare our annual average price year over year.",
            "Don't compare the copper price year over year. I only need the delivery schedule.",
            "Compara el precio de este mes con el mismo mes del año pasado.",
        ] {
            assert!(!asks_year_comparison(prompt), "{prompt}");
        }
    }
}
