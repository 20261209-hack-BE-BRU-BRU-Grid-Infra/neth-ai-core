use super::text::{has, normalized};

mod year_comparison;
pub use year_comparison::asks_year_comparison;

pub fn asks_unsupported_period(prompt: &str) -> bool {
    let text = normalized(prompt);
    let periods = [
        "yesterday",
        "last week",
        "last month",
        "last year",
        "last quarter",
        "last summer",
        "ago",
        "in the past",
        "historical",
        "historically",
        "back then",
        "previous month",
        "ayer",
        "semana pasada",
        "mes pasado",
        "año pasado",
        "trimestre pasado",
        "historico",
        "historica",
        "historicos",
        "historicas",
        "gestern",
        "letzte woche",
        "letzten monat",
        "letztes jahr",
        "letztes quartal",
        "vergangenen",
        "historisch",
        "historische",
        "historischen",
        "damals",
        "hier",
        "la semaine derniere",
        "mois dernier",
        "annee derniere",
        "trimestre dernier",
        "il y a",
        "historique",
        "historiques",
        "ieri",
        "settimana scorsa",
        "mese scorso",
        "anno scorso",
        "trimestre scorso",
        "mesi fa",
        "anni fa",
        "storico",
        "storica",
        "storici",
        "storiche",
    ];
    if has(&text, &periods) {
        return true;
    }
    let calendar = [
        "january",
        "february",
        "march",
        "april",
        "in may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
        "enero",
        "febrero",
        "marzo",
        "abril",
        "mayo",
        "junio",
        "julio",
        "agosto",
        "septiembre",
        "octubre",
        "noviembre",
        "diciembre",
        "januar",
        "februar",
        "marz",
        "im mai",
        "juni",
        "juli",
        "oktober",
        "dezember",
        "janvier",
        "fevrier",
        "en mars",
        "avril",
        "en mai",
        "juin",
        "juillet",
        "aout",
        "septembre",
        "octobre",
        "novembre",
        "decembre",
        "gennaio",
        "febbraio",
        "aprile",
        "maggio",
        "giugno",
        "luglio",
        "settembre",
        "ottobre",
        "dicembre",
    ];
    if has(&text, &calendar) {
        return true;
    }
    let words: Vec<_> = text.split_whitespace().collect();
    if words.windows(3).any(|w| {
        matches!(
            w[0],
            "last"
                | "past"
                | "previous"
                | "hace"
                | "vor"
                | "ultimos"
                | "ultimas"
                | "letzten"
                | "derniers"
                | "dernieres"
                | "ultimi"
        ) && w[1].parse::<u16>().is_ok()
            && matches!(
                w[2],
                "days"
                    | "weeks"
                    | "months"
                    | "years"
                    | "dias"
                    | "meses"
                    | "años"
                    | "tagen"
                    | "wochen"
                    | "monaten"
                    | "jahren"
                    | "jour"
                    | "jours"
                    | "mois"
                    | "giorni"
                    | "mesi"
                    | "anni"
            )
    }) {
        return true;
    }
    words.iter().any(|word| {
        word.len() == 4
            && word
                .parse::<u16>()
                .is_ok_and(|year| (1900..=2199).contains(&year))
    })
}
