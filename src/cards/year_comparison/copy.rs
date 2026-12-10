pub(super) struct Copy {
    pub title: &'static str,
    pub change: &'static str,
    pub points: &'static str,
    pub unavailable: &'static str,
    pub qualifier: &'static str,
    pub buyer: &'static str,
}

const DE: Copy = Copy {
    title: "Erzeugerpreise im Vorjahresvergleich",
    change: "Veränderung gegenüber dem Vorjahresmonat",
    points: "Indexpunkte",
    unavailable: "Für denselben Monat des Vorjahres liegt kein verwertbarer Indexwert vor.",
    qualifier: "Der Index misst die Erzeugerpreise der Branche. Für den Preis der fertigen Ausrüstung am Lieferort brauchen Sie ein Angebot des Lieferanten.",
    buyer: "Welche Spezifikation und Menge deckt das Angebot ab? Wie werden Materialpreisänderungen verrechnet? Welchen Preis und welchen Liefertermin können Sie für unseren Standort zusagen?",
};

const ES: Copy = Copy {
    title: "Comparación interanual de los precios de producción",
    change: "Variación respecto al mismo mes del año anterior",
    points: "puntos de índice",
    unavailable: "No hay un valor utilizable del índice para el mismo mes del año anterior.",
    qualifier: "El índice mide los precios de producción del sector. Para conocer el precio del equipo terminado y entregado en destino se necesita una oferta del proveedor.",
    buyer: "¿Qué especificaciones y cantidades cubre la oferta? ¿Cómo se repercuten los cambios en el precio del material? ¿Qué precio y fecha de entrega pueden confirmar para nuestro emplazamiento?",
};

const FR: Copy = Copy {
    title: "Comparaison des prix à la production sur un an",
    change: "Variation par rapport au même mois de l’année précédente",
    points: "points d’indice",
    unavailable: "Aucune valeur d’indice exploitable n’est disponible pour le même mois de l’année précédente.",
    qualifier: "L’indice mesure les prix à la production du secteur. Pour connaître le prix de l’équipement fini livré sur site, il faut un devis du fournisseur.",
    buyer: "Quelles spécifications et quantités votre devis couvre-t-il ? Comment répercutez-vous les variations du prix des matériaux ? Quel prix et quelle date de livraison pouvez-vous confirmer pour notre site ?",
};

const IT: Copy = Copy {
    title: "Confronto annuo dei prezzi alla produzione",
    change: "Variazione rispetto allo stesso mese dell’anno precedente",
    points: "punti indice",
    unavailable: "Per lo stesso mese dell’anno precedente manca un valore dell’indice utilizzabile.",
    qualifier: "L’indice misura i prezzi alla produzione del settore. Per conoscere il prezzo dell’apparecchiatura finita e consegnata sul posto occorre un preventivo del fornitore.",
    buyer: "Quali specifiche e quantità copre il preventivo? Come vengono applicate le variazioni del prezzo dei materiali? Quale prezzo e quale data di consegna potete confermare per il nostro sito?",
};

const EN: Copy = Copy {
    title: "Year-over-year producer price comparison",
    change: "Change from the same month a year earlier",
    points: "index points",
    unavailable: "There is no usable index value for the same month a year earlier.",
    qualifier: "The index tracks producer prices across the sector. Pricing the finished equipment delivered to your site requires a supplier quote.",
    buyer: "Which specification and quantity does your quote cover? How do you adjust the price when material costs change? What price and delivery date can you commit to for our site?",
};

pub(super) fn copy(locale: &str) -> Copy {
    match locale.split(['-', '_']).next().unwrap_or("en") {
        "de" => DE,
        "es" => ES,
        "fr" => FR,
        "it" => IT,
        _ => EN,
    }
}
