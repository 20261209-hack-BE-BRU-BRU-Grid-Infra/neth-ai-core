use serde::{Deserialize, Deserializer, Serialize, de};

/// Project market selection. The EU aggregate and its 27 members are the
/// only supported series geographies; user input never becomes a free filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Country(&'static str);

const MARKETS: [&str; 28] = [
    "EU", "AT", "BE", "BG", "HR", "CY", "CZ", "DE", "DK", "EE", "ES", "FI", "FR", "GR", "HU", "IE",
    "IT", "LT", "LU", "LV", "MT", "NL", "PL", "PT", "RO", "SE", "SI", "SK",
];

impl Default for Country {
    fn default() -> Self {
        Self("EU")
    }
}

impl Country {
    pub fn code(self) -> &'static str {
        self.0
    }

    pub fn eurostat_geo(self) -> &'static str {
        match self.0 {
            "EU" => "EU27_2020",
            "GR" => "EL",
            code => code,
        }
    }

    pub fn is_eu(self) -> bool {
        self.0 == "EU"
    }

    pub fn includes_belgium(self) -> bool {
        matches!(self.0, "EU" | "BE")
    }
}

impl<'de> Deserialize<'de> for Country {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let code = String::deserialize(deserializer)?;
        MARKETS
            .iter()
            .copied()
            .find(|market| *market == code)
            .map(Self)
            .ok_or_else(|| de::Error::custom("Expected EU or an uppercase EU member country code"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_only_supported_public_geographies() {
        for code in MARKETS {
            let country: Country = serde_json::from_value(serde_json::json!(code)).unwrap();
            assert_eq!(country.code(), code);
            assert_eq!(country.includes_belgium(), matches!(code, "BE" | "EU"));
            assert_eq!(
                country.eurostat_geo(),
                match code {
                    "EU" => "EU27_2020",
                    "GR" => "EL",
                    code => code,
                }
            );
        }
        for code in ["", "XX", "El", "EU27_2020", "de", "BE&geo=EU27_2020"] {
            assert!(serde_json::from_value::<Country>(serde_json::json!(code)).is_err());
        }
    }
}
