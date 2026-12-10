pub(super) fn lookup(key: &str) -> &'static str {
    match key {
        "procurement" => "Beschaffungsausblick",
        "power_market" => "Belgischer Regelenergiemarkt",
        "observation" => "Jüngster Messwert",
        "forecast" => "Preisindex-Ausblick",
        "what_if" => "Was-wäre-wenn-Szenario",
        "review" => "Prüfung durch den Einkauf",
        "unknown" => "Unbekannt",
        "price_index" => "Erzeugerpreisindex",
        "evidence" => "Quellenbeleg",
        "qualified" => "Vorläufiger Messwert",
        "range" => "Historische Spanne",
        "month" => "Bezugsmonat",
        "field_months" => "Monate",
        "source" => "Quelle",
        "baseline" => "Basiswert bei unverändertem Index",
        "as_of" => "Analysedatum",
        "low_high" => "Unteres und oberes historisches Szenario",
        "comparison_count" => "Vergleichbare historische Zeiträume",
        "age_days" => "Tage seit Ende des Bezugsmonats",
        "quality" => "Prüfstatus der Quelle",
        "actual" => "Beobachteter Wert",
        "scenario" => "Szenariowert",
        "contact" => "Rückfrage beim Lieferanten",
        "cable" => "Hochspannungskabel",
        "line" => "Übertragungsfreileitung",
        "substation" => "Umspannwerksausrüstung",
        "relative_period" => "Prognosehorizont (Monate)",
        "published" => "Veröffentlicht",
        "minimum_maximum" => "Beobachteter Tiefst- und Höchstwert",
        "periods" => "Beobachtete Intervalle",
        "source_imputed" => "Vom Herausgeber imputiert",
        "source_estimated" => "Vom Herausgeber geschätzt",
        "source_provisional" => "Vom Herausgeber als vorläufig gekennzeichnet",
        "copper_sector" => "Erzeugerpreisindex für die Kupfererzeugung in der EU-27",
        "aluminium_sector" => "Erzeugerpreisindex für die Aluminiumerzeugung in der EU-27",
        "equipment_sector" => {
            "Erzeugerpreisindex für Elektromotoren, Generatoren und Transformatoren in der EU-27"
        }
        "proxy_note" => {
            "Dieser Branchenindex zeigt Änderungen der Erzeugerpreise. Für Gerätepreise einschließlich Lieferung, Lagerbestände und Lieferfristen sind eigene Nachweise erforderlich."
        }
        "withheld" => {
            "Für die jüngste Viertelstunde liegt kein verwendbarer Preis vor. Der Wert fehlt möglicherweise oder ist mit einem Qualitätshinweis versehen."
        }
        "stale_power" => {
            "Das jüngste verfügbare Abrechnungsintervall liegt über zwei Stunden zurück. Prüfen Sie vor Verwendung des Preises, ob neuere Werte vorliegen."
        }
        "quote" => {
            "Holen Sie vor einem Kauf oder einer Reservierung ein datiertes Lieferantenangebot und die Lieferzeit für die benötigte Ausführung und Menge ein."
        }
        "forecast_note" => {
            "Der Basiswert hält den jüngsten Indexstand konstant. Die historischen Szenarien verwenden das 10. und 90. Perzentil früherer prozentualer Änderungen über gleich lange Zeiträume. Die Einheit der Quelle bleibt erhalten."
        }
        "what_if_note" => {
            "Dieses Szenario wendet die angegebene prozentuale Änderung auf den Basiswert an und zeigt die Auswirkung dieser Annahme."
        }
        "no_forecast" => {
            "Die Quelldaten enthalten zu wenige vergleichbare Zeiträume, um eine Spanne für diesen Horizont zu schätzen."
        }
        "stale" => {
            "Der letzte Bezugsmonat liegt für eine aktuelle Prognose zu weit zurück. Prüfen Sie, ob neuere Daten vorliegen."
        }
        "no_source" => {
            "Die angeforderte öffentliche Quelle ließ sich für diese Antwort nicht überprüfen. Bitte wiederholen Sie die Abfrage."
        }
        "party" => {
            "Mir liegt keine datierte öffentliche Erklärung dieser Organisation vor, die die angefragte Aussage belegt. Bitten Sie die Organisation vor dem Gespräch um ihre veröffentlichte Stellungnahme."
        }
        "unsupported" => {
            "Ich kann belgische Regelenergiedaten oder EU-Erzeugerpreisindizes für Netzmaterialien abrufen. Welcher Wert würde Ihnen helfen?"
        }
        "power_note" => {
            "Die jüngsten Abrechnungswerte können vorläufig sein. Verwenden Sie diese Ausgleichsenergiepreise für Gespräche über den Regelenergiemarkt."
        }
        "no_material" => {
            "Soll ich Hochspannungskabel, Übertragungsfreileitungen oder Umspannwerksausrüstung prüfen?"
        }
        _ => "—",
    }
}
