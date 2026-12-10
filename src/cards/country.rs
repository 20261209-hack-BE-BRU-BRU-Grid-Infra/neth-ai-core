use super::{card, trusted_url};
use crate::{
    api::Outcome,
    domain::{Country, Material},
    labels::label,
};
use reqwest::Url;
use serde_json::json;

pub(super) fn national_sector(locale: &str, material: Material) -> &'static str {
    use Material::{Cable, Line, Substation};
    match (locale, material) {
        ("de", Cable) => "Erzeugerpreisindex für die Kupfererzeugung",
        ("de", Line) => "Erzeugerpreisindex für die Aluminiumerzeugung",
        ("de", Substation) => {
            "Erzeugerpreisindex für Elektromotoren, Generatoren und Transformatoren"
        }
        ("es", Cable) => "Índice de precios de producción de cobre",
        ("es", Line) => "Índice de precios de producción de aluminio",
        ("es", Substation) => {
            "Índice de precios de producción de motores eléctricos, generadores y transformadores"
        }
        ("fr", Cable) => "Indice des prix à la production de cuivre",
        ("fr", Line) => "Indice des prix à la production d’aluminium",
        ("fr", Substation) => {
            "Indice des prix à la production de moteurs électriques, génératrices et transformateurs"
        }
        ("it", Cable) => "Indice dei prezzi alla produzione del rame",
        ("it", Line) => "Indice dei prezzi alla produzione dell’alluminio",
        ("it", Substation) => {
            "Indice dei prezzi alla produzione di motori elettrici, generatori e trasformatori"
        }
        (_, Cable) => "Producer price index for copper production",
        (_, Line) => "Producer price index for aluminium production",
        (_, Substation) => "Producer price index for electric motors, generators and transformers",
    }
}

pub fn country_market_gap(
    locale: &str,
    country: Country,
    material: Material,
    url: Option<Url>,
    language: &str,
) -> Outcome {
    let detail = match locale {
        "de" => "Für diese nationale Eurostat-Reihe konnte kein Messwert bestätigt werden.",
        "es" => "No se ha podido verificar ningún valor para esta serie nacional de Eurostat.",
        "fr" => "Aucune valeur n’a pu être vérifiée pour cette série nationale d’Eurostat.",
        "it" => "Nessun valore verificato per questa serie nazionale di Eurostat.",
        _ => "No observation could be verified for this national Eurostat series.",
    };
    let text = format!(
        "{} · {}. {detail}",
        country.code(),
        national_sector(locale, material)
    );
    let url = url.filter(|url| trusted_url(url.as_str(), "ec.europa.eu"));
    Outcome {
        cards: vec![card("evidence_gap", label(locale, "evidence"), &text, &[])],
        sources: vec![],
        requires_review: false,
        data: json!({
            "status":"insufficient_evidence","reason":"no_source","country":country.code(),
            "material":material,"source_metadata":{"country":country.code(),"geo":country.eurostat_geo(),
                "language":language,"url":url.as_ref().map(Url::as_str)}
        }),
        text,
    }
}

pub fn belgian_source_gap(locale: &str, country: Country, publisher: &str) -> Outcome {
    let code = country.code();
    let text = match locale {
        "de" => format!(
            "Die hier verwendete Quelle von {publisher} deckt Belgien ab. Der ausgewählte Markt ist {code}."
        ),
        "es" => format!(
            "La fuente de {publisher} utilizada aquí abarca Bélgica. El mercado seleccionado es {code}."
        ),
        "fr" => format!(
            "La source de {publisher} utilisée ici couvre la Belgique. Le marché sélectionné est {code}."
        ),
        "it" => format!(
            "La fonte di {publisher} utilizzata qui copre il Belgio. Il mercato selezionato è {code}."
        ),
        _ => format!(
            "The {publisher} source used here covers Belgium. The selected market is {code}."
        ),
    };
    Outcome {
        cards: vec![card("evidence_gap", label(locale, "evidence"), &text, &[])],
        sources: vec![],
        requires_review: false,
        data: json!({"status":"insufficient_evidence","reason":"geography_unavailable",
            "country":code,"source_country":"BE"}),
        text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_greek_observation_keeps_publisher_geo_without_citing_a_value() {
        let country: Country = serde_json::from_value(json!("GR")).unwrap();
        let url = Url::parse(
            "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/sts_inpp_m?geo=EL",
        )
        .unwrap();
        let out = country_market_gap("es", country, Material::Cable, Some(url.clone()), "en");
        assert!(
            out.text
                .contains("GR · Índice de precios de producción de cobre")
        );
        assert_eq!(out.data["country"], "GR");
        assert_eq!(out.data["source_metadata"]["geo"], "EL");
        assert_eq!(out.data["source_metadata"]["url"], url.as_str());
        assert!(out.sources.is_empty());
        assert!(out.data.get("analysis").is_none());
    }

    #[test]
    fn belgian_feed_gap_identifies_the_publisher_scope_in_each_supported_locale() {
        let country: Country = serde_json::from_value(json!("DE")).unwrap();
        for (locale, belgium) in [
            ("en", "Belgium"),
            ("fr", "Belgique"),
            ("de", "Belgien"),
            ("es", "Bélgica"),
            ("it", "Belgio"),
        ] {
            let out = belgian_source_gap(locale, country, "Elia");
            assert!(out.text.contains(belgium));
            assert!(out.text.contains("DE"));
            assert_eq!(out.data["source_country"], "BE");
            assert!(out.sources.is_empty());
            assert!(!out.requires_review);
        }
    }
}
