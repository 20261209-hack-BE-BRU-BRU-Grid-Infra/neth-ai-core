use super::{
    asks_unsupported_period, asks_year_comparison,
    text::{has, normalized},
};
use crate::domain::Material;

const LOOKUP: &[&str] = &[
    "show ", "chart ", "plot ", "give me ", "what is ", "what s ", "compare ", "for ",
    "muestra ", "muestrame ", "cual es ", "compara ", "zeige ", "wie hoch ", "vergleiche ",
    "montre ", "montrez ", "quel est ", "comparez ", "mostra ", "qual e ", "confronta ",
];

const OTHER_RESEARCH: &[&str] = &[
    "news", "headlines", "articles", "web", "internet", "google", "regulation", "regulations",
    "tariff", "tariffs", "announcements", "spot", "futures", "lme", "comex", "consumer",
    "noticias", "titulares", "regulacion", "aranceles", "nachrichten", "schlagzeilen",
    "regulierung", "zolle", "actualites", "presse", "reglementation", "notizie", "stampa",
    "normativa", "dazi", "versus", "vs",
    "press", "trade policy", "legislation", "do not", "don t", "instead",
    "no muestres", "nicht", "ne montre pas", "non mostrare",
];

const SERIES: &[(Material, &[&str])] = &[
    (Material::Cable, &[
        "copper price index", "copper producer price index", "price index for copper",
        "price index of copper", "copper ppi", "ppi for copper", "indice de precios del cobre",
        "indice de precios de produccion del cobre", "preisindex fur kupfer", "kupferpreisindex",
        "indice des prix du cuivre", "indice dei prezzi del rame",
    ]),
    (Material::Line, &[
        "aluminium price index", "aluminum price index", "aluminium producer price index",
        "aluminum producer price index", "price index for aluminium", "price index for aluminum",
        "aluminium ppi", "aluminum ppi", "indice de precios del aluminio", "aluminiumpreisindex",
        "preisindex fur aluminium", "indice des prix de l aluminium", "indice dei prezzi dell alluminio",
    ]),
    (Material::Substation, &[
        "transformer producer price index", "producer price index for transformers",
        "transformer ppi", "indice de precios de produccion de transformadores",
        "erzeugerpreisindex fur transformatoren", "indice des prix a la production des transformateurs",
        "indice dei prezzi alla produzione dei trasformatori",
    ]),
];

fn supported_period(text: &str) -> bool {
    if asks_year_comparison(text) {
        return true;
    }
    // Relative to the latest publication, the previous month is a specific month in our feed.
    if has(text, &["most recent published month", "latest published month", "latest reading"])
        && ["immediately previous month", "previous calendar month", "previous month"]
            .iter().any(|phrase| {
                let phrase = format!(" {phrase} ");
                text.contains(&phrase) && !asks_unsupported_period(&text.replace(&phrase, " "))
            })
    {
        return true;
    }
    !has(text, &["compare", "compara", "vergleiche", "comparez", "confronta"])
        && !asks_unsupported_period(&text.replace(" historical ", " "))
}

/// Match the requested index in the main question. A buyer mentioned in a later
/// clause cannot turn a different commodity's index into an equipment benchmark.
pub fn named_producer_index(prompt: &str) -> Option<Material> {
    let primary = normalized(prompt.split(['.', '?', '!', ';']).next()?);
    let subject = [
        " and what does ", " and explain ", " and cite ", " and discuss the implications ",
    ]
    .iter()
    .filter_map(|suffix| primary.find(*suffix))
    .min()
    .map_or(primary.as_str(), |end| &primary[..=end]);
    if !LOOKUP.iter().any(|prefix| subject.trim_start().starts_with(*prefix))
        || has(subject, &["and", "or", "y", "o", "und", "oder", "et", "ou", "e", "oppure"])
    {
        return None;
    }
    let mut matches = SERIES.iter().filter(|(_, names)| has(subject, names));
    let (material, _) = matches.next()?;
    let text = normalized(prompt);
    (matches.next().is_none() && !has(&text, OTHER_RESEARCH) && supported_period(&text))
        .then_some(*material)
}
