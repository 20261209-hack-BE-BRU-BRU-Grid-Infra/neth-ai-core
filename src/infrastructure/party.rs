use crate::config::ENGIE_NEWSROOM;
use chrono::Utc;
use reqwest::Client;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::Duration;

const PUBLISHER: &str = "ENGIE Belgium";
const MAX_BYTES: usize = 128 * 1024;

struct Edition {
    language: &'static str,
    slug: &'static str,
    release_time: &'static str,
    digest: &'static str,
}

// The two publisher translations describe one event. The press site's publication
// timestamps are UTC; source dates below use the Belgian day printed in each story.
const COMMISSIONING: [Edition; 2] = [
    Edition {
        language: "nl",
        slug: "batterijpark-van-engie-in-vilvoorde-volledig-operationeel",
        release_time: "2025-11-13 23:00:00",
        digest: "266a1dd2a9f63933aa49780244b2f50399282809fc5b22fed9d29d5837cdf0c1",
    },
    Edition {
        language: "fr",
        slug: "le-parc-de-batteries-dengie-a-vilvoorde-est-desormais-entierement-operationnel",
        release_time: "2025-11-13 23:00:00",
        digest: "701039a5959dcd1f225929b89f601bcfa901c60321b3c3d2dc7f6d6bc0ded8e8",
    },
];
const INAUGURATION: [Edition; 2] = [
    Edition {
        language: "nl",
        slug: "batterijpark-van-engie-in-vilvoorde-officieel-ingehuldigd-door-vlaams-minister-president-matthias-diependaele-en-vlaams-minister-van-energie-hans-bonte",
        release_time: "2026-01-25 23:00:00",
        digest: "7267f576174916cee1fe820b5c428fee2c84694741b2582a59cf51a85d0251bd",
    },
    Edition {
        language: "fr",
        slug: "le-parc-de-batteries-dengie-a-vilvorde-a-ete-inaugure-par-le-ministre-president-flamand-matthias-diependaele-et-le-ministre-flamand-de-lenergie-hans-bonte",
        release_time: "2026-01-25 23:00:00",
        digest: "3e0ad0f26cb20b876b275fb60d42c5690225b1c7869cba29413de86c37a16564",
    },
];

#[derive(Deserialize)]
struct Release {
    title: String,
    subtitle: String,
    published_at: String,
    culture: String,
    url: String,
    body: String,
}

impl Release {
    fn matches(&self, expected: &Edition, url: &str) -> bool {
        if self.url != url
            || self.culture != expected.language
            || self.published_at != expected.release_time
        {
            return false;
        }
        // Hash only the reviewed passages. Negation or a numerical change requires
        // a new editorial review; unrelated contact/widget edits do not invalidate evidence.
        let mut parts = vec![self.title.as_str(), self.subtitle.as_str()];
        parts.extend(self.body.split("</p>").take(2));
        format!("{:x}", Sha256::digest(parts.join("\n").as_bytes())) == expected.digest
    }
}

pub fn supports(prompt: &str) -> bool {
    prompt.split(|c: char| !c.is_alphanumeric()).any(|word| {
        ["engie", "vilvoorde", "vilvorde"]
            .iter()
            .any(|name| word.eq_ignore_ascii_case(name))
    })
}

async fn verify(client: &Client, edition: &Edition, date: &str) -> Result<Value, &'static str> {
    let url = format!("{ENGIE_NEWSROOM}/{}", edition.slug);
    let data_url = format!("{url}.json");
    let mut res = client
        .get(&data_url)
        .timeout(Duration::from_secs(7))
        .send()
        .await
        .map_err(|_| "publisher_unavailable")?;
    if !res.status().is_success() || res.url().as_str() != data_url {
        return Err("publisher_unavailable");
    }
    if res.content_length().is_some_and(|n| n > MAX_BYTES as u64) {
        return Err("publisher_response_too_large");
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|_| "publisher_unavailable")? {
        if chunk.len() > MAX_BYTES - bytes.len() {
            return Err("publisher_response_too_large");
        }
        bytes.extend_from_slice(&chunk);
    }
    let release: Release =
        serde_json::from_slice(&bytes).map_err(|_| "publisher_format_changed")?;
    if !release.matches(edition, &url) {
        return Err("source_changed_review_required");
    }
    Ok(
        json!({"label":release.title,"publisher":PUBLISHER,"url":url,"date":date,
        "published_at":date,"language":edition.language,"passage_sha256":edition.digest,
        "country":"BE","geo":"BE"}),
    )
}

struct Copy {
    title: &'static str,
    commissioning: &'static str,
    inauguration: &'static str,
    limitation: &'static str,
    discussion: &'static str,
}

fn copy(locale: &str) -> Copy {
    match locale {
        "es" => Copy {
            title: "ENGIE · batería de Vilvoorde",
            commissioning: "El 14-11-2025 ENGIE anunció el inicio de la explotación comercial de 200 MW / 800 MWh en Vilvoorde. Una posible ampliación se encontraba en fase de estudio.",
            inauguration: "El 26-01-2026 ENGIE anunció la inauguración oficial de la instalación y citó 200 MW / 800 MWh.",
            limitation: "Son comunicados históricos de la empresa. Se desconoce la disponibilidad actual, la precalificación como proveedor de balance y su posición sobre una consulta determinada.",
            discussion: "Pregunte a ENGIE qué capacidad está precalificada para cada producto de balance y si dispone de una actualización pública con fecha.",
        },
        "de" => Copy {
            title: "ENGIE · Batteriespeicher Vilvoorde",
            commissioning: "Am 14.11.2025 meldete ENGIE den kommerziellen Betrieb von 200 MW / 800 MWh in Vilvoorde. Eine mögliche Erweiterung wurde geprüft.",
            inauguration: "Am 26.01.2026 meldete ENGIE die offizielle Einweihung und nannte 200 MW / 800 MWh.",
            limitation: "Dies sind historische Unternehmensmeldungen. Die heutige Verfügbarkeit, eine Präqualifikation für Regelreserve und Positionen zu konkreten Konsultationen bleiben offen.",
            discussion: "Fragen Sie ENGIE, welche Leistung für welche Regelreserveprodukte präqualifiziert ist und ob es dazu eine datierte öffentliche Mitteilung gibt.",
        },
        "fr" => Copy {
            title: "ENGIE · batterie de Vilvorde",
            commissioning: "Le 14/11/2025, ENGIE a annoncé la mise en service commerciale de 200 MW / 800 MWh à Vilvorde. Une extension éventuelle était à l’étude.",
            inauguration: "Le 26/01/2026, ENGIE a annoncé l’inauguration officielle du site et cité une capacité de 200 MW / 800 MWh.",
            limitation: "Ces communiqués datés décrivent les déclarations de l’entreprise. La disponibilité actuelle, la préqualification pour l’équilibrage et sa position sur une consultation précise restent à vérifier.",
            discussion: "Demandez à ENGIE quelle puissance est préqualifiée pour chaque produit d’équilibrage et s’il existe une mise à jour publique datée.",
        },
        "it" => Copy {
            title: "ENGIE · batteria di Vilvoorde",
            commissioning: "Il 14/11/2025 ENGIE ha annunciato l’entrata in esercizio commerciale di 200 MW / 800 MWh a Vilvoorde. Un possibile ampliamento era allo studio.",
            inauguration: "Il 26/01/2026 ENGIE ha annunciato l’inaugurazione ufficiale dell’impianto e indicato 200 MW / 800 MWh.",
            limitation: "Si tratta di comunicati storici dell’azienda. Restano da verificare la disponibilità attuale, la prequalifica per il bilanciamento e la posizione su una consultazione specifica.",
            discussion: "Chiedere a ENGIE quale potenza è prequalificata per ciascun prodotto di bilanciamento e se esistono aggiornamenti pubblici datati.",
        },
        _ => Copy {
            title: "ENGIE · Vilvoorde battery",
            commissioning: "On 14 Nov 2025 ENGIE reported commercial operation of 200 MW / 800 MWh at Vilvoorde. A possible expansion was under study.",
            inauguration: "On 26 Jan 2026 ENGIE reported the site's formal inauguration and cited 200 MW / 800 MWh.",
            limitation: "These are historical company statements. Current availability, balancing prequalification and positions on specific consultations remain unverified.",
            discussion: "Ask ENGIE which capacity is prequalified for each balancing product and whether a dated public update is available.",
        },
    }
}

pub async fn fetch(client: &Client, prompt: &str, locale: &str) -> Result<Value, String> {
    if !supports(prompt) {
        return Err("This party has no matching reviewed public statement.".into());
    }
    let commissioning_date = "2025-11-14";
    let inauguration_date = "2026-01-26";
    let (a, b, c, d) = tokio::join!(
        verify(client, &COMMISSIONING[0], commissioning_date),
        verify(client, &COMMISSIONING[1], commissioning_date),
        verify(client, &INAUGURATION[0], inauguration_date),
        verify(client, &INAUGURATION[1], inauguration_date)
    );
    let copy = copy(locale);
    let mut claims = Vec::new();
    let mut sources = Vec::new();
    let mut failures = Vec::new();
    let mut sentences = Vec::new();
    for (id, date, claim, result) in [
        (
            "vilvoorde-commercial-operation",
            commissioning_date,
            copy.commissioning,
            [a, b],
        ),
        (
            "vilvoorde-inauguration",
            inauguration_date,
            copy.inauguration,
            [c, d],
        ),
    ] {
        let mut editions = Vec::new();
        for (entry, lang) in result.into_iter().zip(["nl", "fr"]) {
            match entry {
                Ok(s) => editions.push(s),
                Err(code) => failures.push(json!({"event_id":id,"language":lang,"status":code})),
            }
        }
        if editions.is_empty() {
            continue;
        }
        editions.sort_by_key(|v| {
            v["language"].as_str() != Some(if locale == "fr" { "fr" } else { "nl" })
        });
        claims.push(json!({"id":id,"published_at":date,"claim":claim,"evidence":editions}));
        sources.extend(editions);
        sentences.push(claim);
    }
    let primary = claims
        .last()
        .and_then(|c| c["evidence"].get(0))
        .ok_or("No matching publisher edition passed the date and reviewed-passage checks.")?;
    sentences.push(copy.limitation);
    sentences.push(copy.discussion);
    Ok(
        json!({"title":copy.title,"body":sentences.join(" "),"url":primary["url"],"publisher":PUBLISHER,
        "published_at":primary["date"],"language":primary["language"],"fetched_at":Utc::now().to_rfc3339(),
        "claims":claims,"sources":sources,"unverified_editions":failures,
        "limitation":copy.limitation,"discussion":copy.discussion}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restricts_brief_to_named_party_or_asset() {
        assert!(supports("Préparer un rendez-vous avec ENGIE à Vilvorde."));
        assert!(!supports("Give me all operating capacity in Belgium"));
        assert!(!supports("engieering"));
    }

    #[test]
    fn invalidates_changes_in_reviewed_passages_only() {
        let edition = Edition {
            language: "fr",
            slug: "test",
            release_time: "2025-01-01",
            digest: "d5f3c9b152b1f1ae281c35f94697eff7fa1d775a1a26678f7a637fd8fed6dd27",
        };
        let mut article = Release {
            title: "title".into(),
            subtitle: "subtitle".into(),
            published_at: "2025-01-01".into(),
            culture: "fr".into(),
            url: "test".into(),
            body: "<p>date</p><p>claim</p><p>contact changed</p>".into(),
        };
        assert!(article.matches(&edition, "test"));
        article.body = "<p>date</p><p>retracted claim</p>".into();
        assert!(!article.matches(&edition, "test"));
    }
}
