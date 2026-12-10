use super::text::{has, normalized};
use crate::domain::Material;

macro_rules! terms {
    ($($group:expr),+ $(,)?) => {
        concat!($($group, "|"),+)
    };
}

fn matches_terms(text: &str, terms: &str) -> bool {
    terms
        .split('|')
        .filter(|term| !term.is_empty())
        .any(|term| has(text, &[term]))
}

const TIMING: &str = terms!(
    "lead time|lead times|leadtime|lead timescale|delivery time|delivery times",
    "delivery lead|delivery window|delivery schedule|delivery date|manufacturing time",
    "how long to source|how long to procure|procurement time|time to procure",
    "plazo de entrega|plazos de entrega|tiempo de entrega|tiempos de entrega",
    "fecha de entrega|plazo de suministro|lieferzeit|lieferzeiten|lieferfrist",
    "lieferfristen|liefertermin|beschaffungszeit|beschaffungsdauer|delai de livraison",
    "delais de livraison|delai d approvisionnement|date de livraison",
    "tempi di consegna|tempo di consegna|tempi di fornitura",
    "tempi di approvvigionamento|data di consegna|levertijd|levertijden|levertermijn",
);
const WHEN: &str = terms!(
    "how long|how soon|how many months|how many weeks|when|cuanto tarda|cuanto tardan",
    "cuanto se tarda|cuando|wie lange|wann|quand|combien de temps|quanto tempo|quando",
    "hoe lang|wanneer",
);
const DURATION: &str = terms!(
    "how much time|how long|how many weeks|how many months|cuanto tiempo",
    "wie viel zeit|wie lange|combien de temps|quanto tempo|hoeveel tijd|hoe lang",
);
const PLANNING: &str = terms!(
    "plan for|allow for|budget for|set aside|prever|reservar|einplanen|rechnen",
    "prevoir|compter|prevedere|mettere in conto|inplannen|rekenen",
);
const OTHER_PLANNING: &str = terms!(
    "price|prices|cost|costs|index|forecast|forecasts|outlook|lifespan|installation|maintenance",
    "precio|precios|coste|prevision|instalacion|mantenimiento|preis|preise|kosten",
    "prognose|montage|wartung|prix|cout|entretien|prezzo|prezzi|costo|previsione",
    "installazione|manutenzione|prijs|kostenraming|installatie|onderhoud",
    "not how|not asking|do not estimate|don t estimate|ignore how|no preguntamos",
    "nicht gefragt|nicht wie|ne demande pas|pas combien|non chiediamo|non quanto",
);
const DELIVERY: &str = terms!(
    "deliver|delivery|delivered|arrive|shipment|order|procure|manufacture|entrega",
    "entregar|suministro|llegar|recibir|lieferung|liefern|geliefert|beschaffung",
    "livraison|livre|livres|livrer|recevoir|consegna|consegnare|consegnato|ricevere",
    "levering|leveren",
);
const NON_GRID: &str = terms!(
    "usb|hdmi|ethernet|lightning cable|charger|charging cable|phone cable|headphone",
    "television|guitar|train conductor|orchestra conductor|conductor de tren|cargador",
    "cable de carga|ladegerat|ladekabel|chargeur|cable de recharge|caricabatterie",
    "cavo di ricarica|transformer model|transformer models|neural network|toy|toys",
    "transformers movie|audio cable|patch cable",
);
const CABLES: &str = terms!(
    "cable|cables|kabel|cavo|cavi|hochspannungskabel|erdkabel|seekabel",
    "hoogspanningskabel|hoogspanningskabels|subsea cable|submarine cable",
);
const LINES: &str = terms!(
    "overhead line|overhead lines|transmission line|transmission lines",
    "overhead conductor|overhead conductors|conductor|conductors|acsr",
    "linea aerea|lineas aereas|linea de transmision",
    "lineas de transmision|conductor aereo|conductores aereos|freileitung",
    "freileitungen|leiterseil|leiterseile|ubertragungsleitung|ubertragungsleitungen",
    "ligne aerienne|lignes aeriennes|ligne de transport|lignes de transport",
    "conducteur aerien|conducteurs aeriens|linee aeree|linea di trasmissione",
    "linee di trasmissione|conduttore aereo|conduttori aerei|bovengrondse lijn",
    "hoogspanningslijn",
);
const TRANSFORMERS: &str = terms!(
    "transformer|transformers|transformador|transformadores|transformator",
    "transformatoren|leistungstransformator|leistungstransformatoren",
    "netztransformator|transformateur|transformateurs|trasformatore|trasformatori",
    "vermogentransformator",
);
const SPECIFIC_ORDER: &str = terms!(
    "contract|contracted|purchase order|my order|our order|our supplier|our vendor",
    "our cable|my cable|order number|quotation|supplier quote|named supplier",
    "firm delivery date|guaranteed delivery|contrato|pedido|nuestro proveedor",
    "mi proveedor|fecha garantizada|oferta del proveedor|vertrag|vertragsnummer",
    "bestellung|unser lieferant|unserem lieferanten|lieferzusage|contrat",
    "notre fournisseur|notre commande|ma commande|bon de commande|devis|contratto",
    "nostro fornitore|nostro ordine|mio ordine|ordine di acquisto|preventivo",
    "ons contract|onze bestelling",
);
const SUPPLIER: &str = terms!(
    "prysmian|nexans|nkt|abb|siemens|hitachi|schneider|ge vernova|pfisterer|sumitomo",
    "ls cable|hubbell|elia|50hertz",
);

fn has_timing(text: &str) -> bool {
    matches_terms(text, TIMING)
        || (matches_terms(text, WHEN) && matches_terms(text, DELIVERY))
        || (matches_terms(text, DURATION)
            && matches_terms(text, PLANNING)
            && [CABLES, LINES, TRANSFORMERS]
                .iter()
                .any(|terms| matches_terms(text, terms))
            && !matches_terms(text, OTHER_PLANNING))
}

pub fn asks_lead_time(prompt: &str) -> bool {
    let text = normalized(prompt);
    !matches_terms(&text, NON_GRID) && has_timing(&text)
}

fn named_counterparty(prompt: &str) -> bool {
    let words: Vec<_> = prompt
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let relation = [
        "can",
        "will",
        "from",
        "chez",
        "bei",
        "von",
        "at",
        "by",
        "proveedor",
        "fournisseur",
        "fornitore",
        "vendor",
        "supplier",
        "lieferant",
    ];
    let qualifiers = [
        "europe", "eu", "belgium", "the", "grid", "high", "hv", "power", "how", "what", "which",
        "public", "typical", "i", "we", "you", "en", "la", "le", "gli", "il", "ein", "einer",
        "der", "die",
    ];
    words.windows(2).any(|pair| {
        let (preceding, candidate) = (pair[0].to_lowercase(), pair[1]);
        relation.contains(&preceding.as_str())
            && candidate.starts_with(char::is_uppercase)
            && !qualifiers.contains(&candidate.to_lowercase().as_str())
            && ![CABLES, LINES, TRANSFORMERS]
                .iter()
                .any(|terms| matches_terms(&normalized(candidate), terms))
    }) || words.windows(2).any(|pair| {
        pair[0].starts_with(char::is_uppercase)
            && ["inc", "corp", "gmbh", "ltd", "nv", "srl", "sas", "sa"]
                .contains(&pair[1].to_lowercase().as_str())
    }) || words.windows(3).any(|w| {
        w[0].starts_with(char::is_uppercase)
            && w[1].eq_ignore_ascii_case("s")
            && ["lead", "delivery", "contractual"].contains(&w[2].to_lowercase().as_str())
    })
}

fn supplier_specific(prompt: &str, text: &str) -> bool {
    matches_terms(text, SPECIFIC_ORDER)
        || matches_terms(text, SUPPLIER)
        || named_counterparty(prompt)
}

pub fn asks_supplier_lead_time(prompt: &str) -> bool {
    let text = normalized(prompt);
    !matches_terms(&text, NON_GRID) && has_timing(&text) && supplier_specific(prompt, &text)
}

/// A public sector benchmark can cover a single equipment class. Delivery commitments need a quote.
pub fn availability_material(prompt: &str) -> Option<Material> {
    let text = normalized(prompt);
    if !has_timing(&text) || matches_terms(&text, NON_GRID) || supplier_specific(prompt, &text) {
        return None;
    }
    match (
        matches_terms(&text, CABLES),
        matches_terms(&text, LINES),
        matches_terms(&text, TRANSFORMERS),
    ) {
        (true, false, false) => Some(Material::Cable),
        (false, true, false) => Some(Material::Line),
        (false, false, true) => Some(Material::Substation),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifies_equipment_and_planning_questions_in_five_locales() {
        for (prompt, material) in [
            (
                "What lead time should I allow for high-voltage cables?",
                Material::Cable,
            ),
            (
                "¿Cuál es el plazo de entrega de un transformador de potencia?",
                Material::Substation,
            ),
            ("Welche Lieferzeit haben Leiterseile?", Material::Line),
            (
                "Wie lange dauert die Lieferung von Hochspannungskabel?",
                Material::Cable,
            ),
            (
                "How long will I wait for transformer delivery?",
                Material::Substation,
            ),
            (
                "Quel délai d’approvisionnement pour les câbles à haute tension ?",
                Material::Cable,
            ),
            (
                "Quali sono i tempi di consegna dei conduttori aerei?",
                Material::Line,
            ),
            (
                "How long does it take to manufacture a power transformer?",
                Material::Substation,
            ),
        ] {
            assert!(asks_lead_time(prompt), "{prompt}");
            assert_eq!(availability_material(prompt), Some(material), "{prompt}");
        }
    }

    #[test]
    fn distinguishes_sector_benchmarks_from_vendor_commitments() {
        for prompt in [
            "What is Nexans' lead time for cables?",
            "When will Acme deliver transformers?",
            "¿Cuál es el plazo de entrega de nuestro pedido de cables?",
            "Lieferzeit für Transformatoren bei Musterfirma?",
            "Quel délai de livraison pour les câbles de notre commande ?",
            "Tempi di consegna dei cavi per il nostro contratto?",
        ] {
            assert!(asks_supplier_lead_time(prompt), "{prompt}");
            assert_eq!(availability_material(prompt), None, "{prompt}");
        }
    }

    #[test]
    fn recognizes_procurement_duration_without_the_term_delivery() {
        for prompt in [
            "How much time should we plan for a large power transformer?",
            "How many months should we allow for a large power transformer?",
            "¿Cuánto tiempo debemos prever para un transformador de potencia?",
            "Wie viel Zeit sollten wir für einen Leistungstransformator einplanen?",
            "Combien de temps faut-il prévoir pour un transformateur de puissance ?",
            "Quanto tempo dobbiamo prevedere per un trasformatore di potenza?",
        ] {
            assert_eq!(
                availability_material(prompt),
                Some(Material::Substation),
                "{prompt}"
            );
        }
        for prompt in [
            "How much should we budget for a large power transformer?",
            "How long should we plan for transformer prices to keep rising?",
            "How much time should we plan for transformer maintenance?",
            "We are not asking how much time to allow for transformers.",
            "How much time should we plan for our meeting?",
            "How much time should we plan for the transformer model?",
        ] {
            assert!(!asks_lead_time(prompt), "{prompt}");
        }
    }

    #[test]
    fn requires_a_timing_request_and_one_equipment_class() {
        for prompt in [
            "price of cables",
            "Are transformers in stock?",
            "Lead time for USB cables?",
            "Lead time for power transformers and overhead lines?",
            "Copper delivery time?",
        ] {
            assert_eq!(availability_material(prompt), None, "{prompt}");
        }
        assert!(asks_lead_time("And what about the delivery time?"));
        assert!(!asks_lead_time("Lead time for HDMI cables?"));
    }
}
