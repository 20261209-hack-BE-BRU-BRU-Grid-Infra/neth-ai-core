pub(super) fn lookup(key: &str) -> &'static str {
    match key {
        "procurement" => "Prospettive di acquisto",
        "power_market" => "Mercato belga del bilanciamento",
        "observation" => "Ultima osservazione",
        "forecast" => "Prospettive dell’indice dei prezzi",
        "what_if" => "Scenario ipotetico",
        "review" => "Verifica degli acquisti",
        "unknown" => "Sconosciuto",
        "price_index" => "Indice dei prezzi alla produzione",
        "evidence" => "Dati della fonte",
        "qualified" => "Osservazione provvisoria",
        "range" => "Intervallo storico",
        "month" => "Mese di riferimento",
        "field_months" => "Mesi",
        "source" => "Fonte",
        "baseline" => "Riferimento a indice invariato",
        "as_of" => "Data dell’analisi",
        "low_high" => "Scenari storici inferiore e superiore",
        "comparison_count" => "Periodi storici comparabili",
        "age_days" => "Giorni dalla fine del mese di riferimento",
        "quality" => "Stato di validazione della fonte",
        "actual" => "Valore osservato",
        "scenario" => "Valore dello scenario",
        "contact" => "Richiesta al fornitore",
        "cable" => "Cavo ad alta tensione",
        "line" => "Linea aerea di trasmissione",
        "substation" => "Apparecchiature di sottostazione",
        "relative_period" => "Orizzonte di previsione (mesi)",
        "published" => "Pubblicato",
        "minimum_maximum" => "Minimo e massimo osservati",
        "periods" => "Intervalli osservati",
        "source_imputed" => "Valore imputato dalla fonte",
        "source_estimated" => "Stima della fonte",
        "source_provisional" => "Valore provvisorio secondo la fonte",
        "copper_sector" => "Indice dei prezzi alla produzione del rame nell’UE a 27",
        "aluminium_sector" => "Indice dei prezzi alla produzione dell’alluminio nell’UE a 27",
        "equipment_sector" => {
            "Indice dei prezzi alla produzione di motori elettrici, generatori e trasformatori nell’UE a 27"
        }
        "proxy_note" => {
            "Questo indice settoriale segue le variazioni dei prezzi alla produzione. I prezzi delle apparecchiature consegnate, le scorte e i tempi di consegna richiedono dati distinti."
        }
        "withheld" => {
            "La fonte non fornisce un prezzo utilizzabile per l’ultimo quarto d’ora. Il valore può essere assente o segnalato per problemi di qualità."
        }
        "stale_power" => {
            "L’intervallo di regolazione disponibile più recente risale a oltre due ore fa. Verifica la disponibilità di dati più recenti prima di utilizzare il prezzo."
        }
        "quote" => {
            "Prima di acquistare o prenotare scorte, chiedi al fornitore un preventivo datato e i tempi di consegna per le specifiche e la quantità richieste."
        }
        "forecast_note" => {
            "Il riferimento mantiene costante l’ultimo indice. Gli scenari storici applicano il 10° e il 90° percentile delle variazioni percentuali passate su periodi di pari durata. Le unità sono quelle della fonte."
        }
        "what_if_note" => {
            "Questo scenario applica la variazione percentuale indicata al riferimento e misura la sensibilità a tale ipotesi."
        }
        "no_forecast" => {
            "La serie storica contiene troppo pochi periodi comparabili per stimare un intervallo su questo orizzonte."
        }
        "stale" => {
            "L’ultimo mese di riferimento è troppo lontano per una previsione attuale. Verifica se sono disponibili dati più recenti."
        }
        "no_source" => {
            "Non è stato possibile verificare la fonte pubblica richiesta per questa risposta. Ripeti la ricerca."
        }
        "party" => {
            "Non dispongo di una dichiarazione pubblica datata dell’organizzazione a sostegno dell’affermazione richiesta. Prima dell’incontro, chiedi all’organizzazione la sua posizione pubblicata."
        }
        "unsupported" => {
            "Posso consultare i dati belgi di bilanciamento o gli indici UE dei prezzi alla produzione per i materiali di rete. Quale dato ti serve?"
        }
        "power_note" => {
            "Gli ultimi dati di regolazione possono essere provvisori. Utilizza questi prezzi di sbilanciamento per discutere del mercato del bilanciamento."
        }
        "no_material" => {
            "Vuoi consultare i dati sui cavi ad alta tensione, sulle linee aeree di trasmissione o sulle apparecchiature di sottostazione?"
        }
        _ => "—",
    }
}
