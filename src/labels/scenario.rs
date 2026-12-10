use super::text::{has, normalized};

const MONTH_UNITS: &[&str] = &[
    "month", "months", "mes", "meses", "monat", "monate", "monaten", "mois", "mese", "mesi",
];
const NEXT_MONTH: &[&str] = &[
    "next month",
    "proximo mes",
    "mes proximo",
    "nachsten monat",
    "kommenden monat",
    "mois prochain",
    "prossimo mese",
    "mese prossimo",
];
const NEXT_QUARTER: &[&str] = &[
    "next quarter",
    "proximo trimestre",
    "trimestre proximo",
    "nachstes quartal",
    "nachsten quartal",
    "kommenden quartal",
    "trimestre prochain",
    "prochain trimestre",
    "prossimo trimestre",
    "trimestre prossimo",
];
const UP: &[&str] = &[
    "up",
    "rise",
    "rises",
    "increase",
    "increases",
    "higher",
    "gain",
    "sube",
    "suban",
    "subida",
    "aumenta",
    "aumento",
    "aumentan",
    "alza",
    "steigt",
    "steigen",
    "steigung",
    "anstieg",
    "hoher",
    "hausse",
    "augmente",
    "augmentent",
    "augmentation",
    "rialzo",
    "sale",
    "salgono",
];
const DOWN: &[&str] = &[
    "down",
    "fall",
    "falls",
    "drop",
    "drops",
    "decline",
    "decrease",
    "decreases",
    "lower",
    "baja",
    "bajan",
    "bajada",
    "cae",
    "caida",
    "reduccion",
    "disminuye",
    "sinkt",
    "sinken",
    "fallt",
    "fallen",
    "ruckgang",
    "niedriger",
    "baisse",
    "baissent",
    "diminue",
    "recul",
    "diminuisce",
    "diminuiscono",
    "calo",
    "scende",
    "scendono",
    "ribasso",
];

fn scenario_tokens(prompt: &str) -> Vec<String> {
    let folded = prompt.to_lowercase().replace('−', "-");
    let mut input = folded.chars().peekable();
    let mut tokens = Vec::new();
    while let Some(first) = input.next() {
        if first.is_whitespace() {
            continue;
        }
        let mut token = String::from(first);
        if first.is_ascii_digit() {
            while input.peek().is_some_and(char::is_ascii_digit) {
                token.push(input.next().unwrap());
            }
            if matches!(input.peek(), Some('.' | ','))
                && input.clone().nth(1).is_some_and(|c| c.is_ascii_digit())
            {
                input.next();
                token.push('.');
                while input.peek().is_some_and(char::is_ascii_digit) {
                    token.push(input.next().unwrap());
                }
            }
        } else if first.is_alphabetic() {
            while input.peek().is_some_and(|c| c.is_alphabetic()) {
                token.push(input.next().unwrap());
            }
            token = normalized(&token).trim().to_owned();
        }
        tokens.push(token);
    }
    tokens
}

fn set_once<T: PartialEq>(slot: &mut Option<T>, value: T) -> Result<(), ()> {
    if slot.as_ref().is_some_and(|previous| previous != &value) {
        return Err(());
    }
    *slot = Some(value);
    Ok(())
}

fn percent_unit(here: &str, following: Option<&String>) -> bool {
    matches!(here, "%" | "percent" | "prozent")
        || matches!(
            (here, following.map(String::as_str)),
            ("por", Some("ciento")) | ("pour", Some("cent")) | ("per", Some("cent" | "cento"))
        )
}

fn percent_change(tokens: &[String], i: usize, value: f64) -> Result<f64, ()> {
    let left = &tokens[i.saturating_sub(6)..i];
    let right = &tokens[i + 2..tokens.len().min(i + 7)];
    let words = format!(" {} {} ", left.join(" "), right.join(" "));
    let rising = has(&words, UP);
    let falling = has(&words, DOWN);
    let sign = left.last().map(String::as_str);
    if (rising && falling) || (rising && sign == Some("-")) || (falling && sign == Some("+")) {
        return Err(());
    }
    if sign == Some("-") || falling {
        Ok(-value)
    } else if sign == Some("+") || rising || value == 0.0 {
        Ok(value)
    } else {
        Err(())
    }
}

fn has_prior_bound(tokens: &[String], i: usize) -> bool {
    if i < 2 {
        return false;
    }
    let separator = tokens[i - 1].as_str();
    let previous = tokens[i - 2].as_str();
    let numeric = previous.starts_with(|c: char| c.is_ascii_digit());
    numeric
        && matches!(
            separator,
            "-" | "–"
                | "—"
                | "/"
                | "."
                | ","
                | "to"
                | "or"
                | "a"
                | "ou"
                | "et"
                | "y"
                | "e"
                | "and"
                | "oder"
                | "bis"
                | "und"
        )
}

pub fn scenario_inputs(prompt: &str) -> Result<(Option<u8>, Option<f64>), ()> {
    let tokens = scenario_tokens(prompt);
    let text = normalized(prompt);
    let mut months = None;
    let mut shock = None;
    if has(&text, NEXT_MONTH) {
        set_once(&mut months, 1)?;
    }
    if has(&text, NEXT_QUARTER) {
        set_once(&mut months, 3)?;
    }
    for (i, pair) in tokens.windows(2).enumerate() {
        let unit = pair[1].as_str();
        let hyphenated = unit == "-"
            && tokens
                .get(i + 2)
                .is_some_and(|w| MONTH_UNITS.contains(&w.as_str()));
        if pair[0].starts_with(|c: char| c.is_ascii_digit())
            && matches!(
                unit,
                "year"
                    | "years"
                    | "weeks"
                    | "days"
                    | "quarter"
                    | "quarters"
                    | "años"
                    | "semaines"
                    | "semana"
                    | "semanas"
                    | "trimestre"
                    | "trimestres"
                    | "jahre"
                    | "jahren"
                    | "wochen"
                    | "quartale"
                    | "quartalen"
                    | "anni"
                    | "settimane"
                    | "trimestri"
            )
        {
            return Err(());
        }
        if !MONTH_UNITS.contains(&unit) && !hyphenated && !percent_unit(unit, tokens.get(i + 2)) {
            continue;
        }
        let number = &pair[0];
        if !number.starts_with(|c: char| c.is_ascii_digit()) {
            if percent_unit(unit, tokens.get(i + 2)) {
                return Err(());
            }
            continue;
        }
        if has_prior_bound(&tokens, i) {
            return Err(());
        }
        if MONTH_UNITS.contains(&unit) || hyphenated {
            let n = number.parse::<u8>().map_err(|_| ())?;
            if !(1..=6).contains(&n) || i.checked_sub(1).is_some_and(|j| tokens[j] == "-") {
                return Err(());
            }
            set_once(&mut months, n)?;
        } else {
            let n = number.parse::<f64>().map_err(|_| ())?;
            let value = percent_change(&tokens, i, n)?;
            if !value.is_finite() || value <= -100.0 || value > 10_000.0 {
                return Err(());
            }
            set_once(&mut shock, value)?;
        }
    }
    Ok((months, shock))
}
