use super::text::{has, normalized};
use crate::{api::Topic, domain::Material};

const PARTY: &[&str] = &[
    "partner meeting",
    "meeting with",
    "market party",
    "public position",
    "consultation response",
    "bsp",
    "balancing service provider",
    "reunion con",
    "postura de",
    "respuesta a la consulta",
    "gesprach mit",
    "treffen mit",
    "stellungnahme",
    "marktteilnehmer",
    "reunion avec",
    "rendez vous avec",
    "prise de position",
    "reponse a la consultation",
    "incontro con",
    "posizione pubblica",
    "risposta alla consultazione",
];
const POWER: &[&str] = &[
    "balancing",
    "imbalance",
    "imbalanceprice",
    "ods162",
    "electricity market",
    "power market",
    "mercado electrico",
    "desvio",
    "desvios",
    "mercado de balance",
    "mercado de ajuste",
    "regelenergie",
    "regelenergiemarkt",
    "ausgleichsenergie",
    "ausgleichsenergiepreis",
    "strommarkt",
    "equilibrage",
    "desequilibre",
    "marche de l electricite",
    "marche de l energie",
    "bilanciamento",
    "sbilanciamento",
    "mercato elettrico",
];
const PROCUREMENT: &[&str] = &[
    "procurement",
    "grid materials",
    "producer price index",
    "lead time",
    "tender",
    "sourcing",
    "eurostat",
    "aprovisionamiento",
    "contratacion de materiales",
    "compras de materiales",
    "licitacion",
    "plazo de entrega",
    "beschaffung",
    "einkauf",
    "ausschreibung",
    "lieferzeit",
    "approvisionnement",
    "achats de materiaux",
    "appel d offres",
    "delai de livraison",
    "approvvigionamento",
    "acquisti di materiali",
    "gara d appalto",
    "tempi di consegna",
];
const PRICE_OR_GRID: &[&str] = &[
    "price",
    "prices",
    "cost",
    "costs",
    "stock",
    "availability",
    "forecast",
    "outlook",
    "grid",
    "high voltage",
    "supply risks",
    "market signals",
    "lead times",
    "delivery times",
    "market trends",
    "supply risk",
    "precio",
    "precios",
    "coste",
    "costes",
    "plazo",
    "disponibilidad",
    "prevision",
    "alta tension",
    "senales de mercado",
    "señales de mercado",
    "riesgos de suministro",
    "plazos de entrega",
    "preis",
    "preise",
    "kosten",
    "verfugbarkeit",
    "prognose",
    "hochspannung",
    "versorgungsrisiken",
    "lieferzeiten",
    "preisentwicklung",
    "marktsignale",
    "prix",
    "cout",
    "couts",
    "disponibilite",
    "prevision",
    "haute tension",
    "signaux du marche",
    "delais de livraison",
    "prezzo",
    "prezzi",
    "costo",
    "costi",
    "disponibilita",
    "previsione",
    "alta tensione",
    "rischi di fornitura",
    "segnali di mercato",
];
const CABLE: &[&str] = &[
    "cable",
    "cables",
    "copper",
    "cobre",
    "kupfer",
    "cuivre",
    "rame",
    "kabel",
    "cavo",
    "cavi",
    "hochspannungskabel",
];
const LINE: &[&str] = &[
    "overhead line",
    "overhead lines",
    "transmission line",
    "transmission lines",
    "aluminium",
    "aluminum",
    "aluminio",
    "alluminio",
    "linea aerea",
    "lineas aereas",
    "linea de transmision",
    "lineas de transmision",
    "freileitung",
    "freileitungen",
    "ligne aerienne",
    "lignes aeriennes",
    "ligne de transport",
    "linee aeree",
    "linea di trasmissione",
];
const SUBSTATION: &[&str] = &[
    "substation",
    "substations",
    "transformer",
    "transformers",
    "subestacion",
    "subestaciones",
    "transformador",
    "transformadores",
    "umspannwerk",
    "umspannwerke",
    "transformator",
    "transformatoren",
    "leistungstransformator",
    "leistungstransformatoren",
    "poste electrique",
    "postes electriques",
    "transformateur",
    "transformateurs",
    "sottostazione",
    "sottostazioni",
    "trasformatore",
    "trasformatori",
];

fn material(text: &str) -> Option<Material> {
    match (has(text, CABLE), has(text, LINE), has(text, SUBSTATION)) {
        (true, false, false) => Some(Material::Cable),
        (false, true, false) => Some(Material::Line),
        (false, false, true) => Some(Material::Substation),
        _ => None,
    }
}

pub fn infer(prompt: &str) -> Option<(Topic, Option<Material>)> {
    let text = normalized(prompt);
    infer_text(prompt, &text, false)
}

pub fn producer_index_material(prompt: &str, selected: Option<Material>) -> Option<Material> {
    match infer_text(prompt, &normalized(prompt), true) {
        Some((Topic::Procurement, material)) => selected.or(material),
        _ => None,
    }
}

fn infer_text(prompt: &str, text: &str, producer_index: bool) -> Option<(Topic, Option<Material>)> {
    if has(text, PARTY) {
        return Some((Topic::Party, None));
    }
    if has(text, POWER) {
        return Some((Topic::PowerMarket, None));
    }
    if has(
        text,
        &[
            "usb",
            "ethernet",
            "hdmi",
            "cable tv",
            "kabel tv",
            "transformer model",
        ],
    ) {
        return None;
    }
    let selected = material(text).or_else(|| (text.trim() == "line").then_some(Material::Line));
    let named_material = prompt.split_whitespace().any(|word| {
        word.strip_prefix('@')
            .is_some_and(|tag| material(&normalized(tag)).is_some())
    });
    let explicit = named_material
        || (selected.is_some()
            && (text.split_whitespace().count() == 1
                || has(text, PRICE_OR_GRID)
                || CABLE
                    .iter()
                    .chain(LINE)
                    .chain(SUBSTATION)
                    .any(|term| *term == text.trim())));
    (producer_index || explicit || has(text, PROCUREMENT)).then_some((Topic::Procurement, selected))
}
