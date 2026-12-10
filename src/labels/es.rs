pub(super) fn lookup(key: &str) -> &'static str {
    match key {
        "procurement" => "Perspectivas de compras",
        "power_market" => "Mercado de balance belga",
        "observation" => "Última observación",
        "forecast" => "Perspectivas del índice de precios",
        "what_if" => "Escenario hipotético",
        "review" => "Revisión de compras",
        "unknown" => "Se desconoce",
        "price_index" => "Índice de precios de producción",
        "evidence" => "Datos de la fuente",
        "qualified" => "Observación provisional",
        "range" => "Intervalo histórico",
        "month" => "Mes de referencia",
        "field_months" => "Meses",
        "source" => "Fuente",
        "baseline" => "Referencia sin variación",
        "as_of" => "Fecha del análisis",
        "low_high" => "Escenarios históricos inferior y superior",
        "comparison_count" => "Periodos históricos comparables",
        "age_days" => "Días desde el cierre del mes de referencia",
        "quality" => "Estado de validación de la fuente",
        "actual" => "Valor observado",
        "scenario" => "Valor del escenario",
        "contact" => "Consulta al proveedor",
        "cable" => "Cable de alta tensión",
        "line" => "Línea aérea de transmisión",
        "substation" => "Equipos de subestación",
        "relative_period" => "Horizonte de previsión (meses)",
        "published" => "Publicado",
        "minimum_maximum" => "Mínimo y máximo observados",
        "periods" => "Intervalos observados",
        "source_imputed" => "Imputado por la fuente",
        "source_estimated" => "Estimado por la fuente",
        "source_provisional" => "La fuente lo considera provisional",
        "copper_sector" => "Índice de precios de producción de cobre de la UE-27",
        "aluminium_sector" => "Índice de precios de producción de aluminio de la UE-27",
        "equipment_sector" => {
            "Índice de precios de producción de motores eléctricos, generadores y transformadores de la UE-27"
        }
        "proxy_note" => {
            "Este índice sectorial refleja las variaciones de los precios de producción. Los precios de los equipos entregados, las existencias y los plazos de entrega requieren datos adicionales."
        }
        "withheld" => {
            "La fuente no ofrece un precio utilizable para el último cuarto de hora. El valor puede faltar o estar marcado por motivos de calidad."
        }
        "stale_power" => {
            "El último intervalo de liquidación disponible tiene más de dos horas. Comprueba si hay datos más recientes antes de utilizar el precio."
        }
        "quote" => {
            "Antes de comprar o reservar existencias, solicita al proveedor una oferta fechada y el plazo de entrega para la especificación y la cantidad necesarias."
        }
        "forecast_note" => {
            "La referencia mantiene constante el último índice. Los escenarios históricos aplican los percentiles 10 y 90 de las variaciones porcentuales pasadas en periodos de igual duración. Se conservan las unidades de la fuente."
        }
        "what_if_note" => {
            "Este escenario aplica la variación porcentual indicada al valor de referencia. Mide la sensibilidad a ese supuesto."
        }
        "no_forecast" => {
            "El historial de la fuente contiene muy pocos periodos comparables para estimar un intervalo en este horizonte."
        }
        "stale" => {
            "El último mes de referencia es demasiado antiguo para una previsión actual. Consulta si hay una publicación más reciente."
        }
        "no_source" => {
            "No se ha podido verificar la fuente pública solicitada para esta respuesta. Vuelve a realizar la consulta."
        }
        "party" => {
            "No dispongo de una declaración pública fechada de esta organización que respalde la afirmación solicitada. Pídele su posición publicada antes de la reunión."
        }
        "unsupported" => {
            "Puedo consultar datos del mercado de balance belga o índices de precios de producción de la UE para materiales de red. ¿Qué dato necesitas?"
        }
        "power_note" => {
            "Los últimos datos de liquidación pueden ser provisionales. Utiliza estos precios de desvío para analizar el mercado de balance."
        }
        "no_material" => {
            "¿Quieres consultar cables de alta tensión, líneas aéreas de transmisión o equipos de subestación?"
        }
        _ => "—",
    }
}
