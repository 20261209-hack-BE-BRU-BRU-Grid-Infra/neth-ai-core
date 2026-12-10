pub(super) fn lookup(key: &str) -> &'static str {
    match key {
        "procurement" => "Perspectives d’achat",
        "power_market" => "Marché belge de l’équilibrage",
        "observation" => "Dernière observation",
        "forecast" => "Perspectives de l’indice des prix",
        "what_if" => "Scénario hypothétique",
        "review" => "Vérification par les achats",
        "unknown" => "Inconnu",
        "price_index" => "Indice des prix à la production",
        "evidence" => "Données de la source",
        "qualified" => "Observation provisoire",
        "range" => "Fourchette historique",
        "month" => "Mois de référence",
        "field_months" => "Mois",
        "source" => "Source",
        "baseline" => "Référence à indice constant",
        "as_of" => "Date de l’analyse",
        "low_high" => "Scénarios historiques bas et haut",
        "comparison_count" => "Périodes historiques comparables",
        "age_days" => "Jours depuis la fin du mois de référence",
        "quality" => "État de validation de la source",
        "actual" => "Valeur observée",
        "scenario" => "Valeur du scénario",
        "contact" => "Demande au fournisseur",
        "cable" => "Câble à haute tension",
        "line" => "Ligne aérienne de transport",
        "substation" => "Équipement de poste électrique",
        "relative_period" => "Horizon de prévision (mois)",
        "published" => "Publié",
        "minimum_maximum" => "Minimum et maximum observés",
        "periods" => "Intervalles observés",
        "source_imputed" => "Valeur imputée par la source",
        "source_estimated" => "Estimation de la source",
        "source_provisional" => "Valeur provisoire selon la source",
        "copper_sector" => "Indice des prix à la production de cuivre dans l’UE à 27",
        "aluminium_sector" => "Indice des prix à la production d’aluminium dans l’UE à 27",
        "equipment_sector" => {
            "Indice des prix à la production de moteurs électriques, génératrices et transformateurs dans l’UE à 27"
        }
        "proxy_note" => {
            "Cet indice sectoriel suit l’évolution des prix à la production. Les prix des équipements livrés, les stocks et les délais fournisseurs doivent être vérifiés séparément."
        }
        "withheld" => {
            "La source ne fournit aucun prix exploitable pour le dernier quart d’heure. La valeur peut être manquante ou signalée pour un problème de qualité."
        }
        "stale_power" => {
            "Le dernier intervalle de règlement disponible remonte à plus de deux heures. Vérifiez si des données plus récentes existent avant d’utiliser le prix."
        }
        "quote" => {
            "Avant tout achat ou réservation de stock, demandez au fournisseur un devis daté et un délai de livraison pour les spécifications et la quantité requises."
        }
        "forecast_note" => {
            "La référence maintient le dernier indice constant. Les scénarios historiques appliquent les 10e et 90e centiles des variations passées en pourcentage sur des périodes de même durée. Les unités de la source sont conservées."
        }
        "what_if_note" => {
            "Ce scénario applique la variation en pourcentage indiquée à la référence. Il mesure la sensibilité à cette hypothèse."
        }
        "no_forecast" => {
            "L’historique de la source contient trop peu de périodes comparables pour estimer une fourchette à cet horizon."
        }
        "stale" => {
            "Le dernier mois de référence est trop ancien pour une prévision actuelle. Vérifiez si de nouvelles données ont été publiées."
        }
        "no_source" => {
            "La source publique demandée n’a pas pu être vérifiée pour cette réponse. Relancez la recherche."
        }
        "party" => {
            "Je ne dispose d’aucune déclaration publique datée de cette organisation qui étaye l’affirmation demandée. Demandez-lui sa position publiée avant la réunion."
        }
        "unsupported" => {
            "Je peux consulter les données d’équilibrage belges ou les indices des prix à la production de l’UE pour les matériaux du réseau. Quelle observation vous serait utile ?"
        }
        "power_note" => {
            "Les dernières données de règlement peuvent être provisoires. Utilisez ces prix de déséquilibre pour les échanges sur le marché de l’équilibrage."
        }
        "no_material" => {
            "Souhaitez-vous examiner les câbles à haute tension, les lignes aériennes de transport ou les équipements de poste électrique ?"
        }
        _ => "—",
    }
}
