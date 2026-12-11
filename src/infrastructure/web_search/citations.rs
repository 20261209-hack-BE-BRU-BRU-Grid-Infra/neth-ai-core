use reqwest::Url;
use serde_json::{Value, json};

const MISSING: &str = "The web search did not return a completed cited answer";
const INVALID: &str = "The web search returned an invalid citation";
const LIMIT: &str = "The cited web answer exceeds its display limits";

fn displayable(value: &str, multiline: bool) -> bool {
    value.chars().all(|ch| {
        (!ch.is_control() || (multiline && matches!(ch, '\n' | '\r' | '\t')))
            && !matches!(ch, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    })
}

fn public_domain(domain: &str) -> bool {
    let reserved = [
        "localhost",
        "local",
        "internal",
        "test",
        "example",
        "invalid",
        "home",
        "arpa",
        "onion",
        "lan",
        "corp",
        "intranet",
        "localdomain",
        "alt",
        "i2p",
        "svc",
    ];
    let Some((_, suffix)) = domain.rsplit_once('.') else {
        return false;
    };
    domain.len() <= 253
        && suffix.len() >= 2
        && !reserved.contains(&suffix)
        && domain.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

fn source(annotation: &Value, retrieved_at: &str) -> Result<Value, &'static str> {
    let raw = annotation["url"].as_str().ok_or(INVALID)?;
    let label = annotation["title"].as_str().ok_or(INVALID)?.trim();
    let (scheme, rest) = raw.split_once("://").ok_or(INVALID)?;
    let authority = rest.split(['/', '?', '#']).next().ok_or(INVALID)?;
    if !scheme.eq_ignore_ascii_case("https")
        || authority.is_empty()
        || authority.contains('@')
        || raw.len() > 8192
        || raw.contains('\\')
        || raw.chars().any(char::is_whitespace)
        || !displayable(raw, false)
        || label.is_empty()
        || label.len() > 1024
        || !displayable(label, false)
    {
        return Err(INVALID);
    }
    let url = Url::parse(raw).map_err(|_| INVALID)?;
    let publisher = url
        .domain()
        .filter(|name| public_domain(name))
        .ok_or(INVALID)?;
    if url.port().is_some() || url.as_str().len() > 8192 {
        return Err(INVALID);
    }
    Ok(json!({"label":label,"url":url.as_str(),"publisher":publisher,"retrieved_at":retrieved_at}))
}

fn cited_part(body: &Value) -> Result<&Value, &'static str> {
    let output = body["output"].as_array().ok_or(MISSING)?;
    let search = output
        .iter()
        .rposition(|item| {
            item["type"] == "web_search_call"
                && item["status"] == "completed"
                && item["action"]["type"] == "search"
        })
        .ok_or(MISSING)?;
    let message = output[search + 1..]
        .iter()
        .rev()
        .find(|item| item["type"] == "message" && item["phase"] != "commentary")
        .ok_or(MISSING)?;
    let [part] = message["content"].as_array().ok_or(MISSING)?.as_slice() else {
        return Err(MISSING);
    };
    if body["status"] != "completed"
        || message["status"] != "completed"
        || message["role"] != "assistant"
        || part["type"] != "output_text"
    {
        return Err(MISSING);
    }
    Ok(part)
}

struct Citation {
    start: usize,
    end: usize,
    source: Value,
}

fn citations(part: &Value, retrieved_at: &str) -> Result<Vec<Citation>, &'static str> {
    let annotations = part["annotations"].as_array().ok_or(MISSING)?;
    if annotations.len() > 64 {
        return Err(LIMIT);
    }
    let mut citations = Vec::new();
    for annotation in annotations {
        if annotation["type"] == "url_citation" {
            let offset = |key: &str| {
                annotation[key]
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or(INVALID)
            };
            citations.push(Citation {
                start: offset("start_index")?,
                end: offset("end_index")?,
                source: source(annotation, retrieved_at)?,
            });
        }
    }
    if citations.is_empty() {
        return Err(MISSING);
    }
    citations.sort_by_key(|reference| (reference.start, reference.end));
    Ok(citations)
}

fn citation_token(span: &str) -> bool {
    let token = span.trim();
    let token = token
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(token);
    let markdown_link = token
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(')'))
        .and_then(|s| s.split_once("]("))
        .is_some_and(|(label, url)| !label.contains(']') && !url.chars().any(char::is_whitespace));
    markdown_link
        || (token.starts_with('\u{e200}') && token.ends_with('\u{e201}'))
        || (token.starts_with('【') && token.ends_with('】') && token.contains('†'))
}

// Only markers created from provider annotations can become links in the chat.
fn append_prose(output: &mut String, mut prose: &str) {
    while let Some((before, rest)) = prose.split_once('[') {
        output.push_str(before);
        let digits = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digits > 0
            && let Some(after) = rest[digits..].strip_prefix(']')
        {
            output.push('(');
            output.push_str(&rest[..digits]);
            output.push(')');
            prose = after;
        } else {
            output.push('[');
            prose = rest;
        }
    }
    output.push_str(prose);
}

fn source_number(sources: &mut Vec<Value>, source: Value) -> Result<usize, &'static str> {
    if let Some(index) = sources.iter().position(|s| s["url"] == source["url"]) {
        return Ok(index + 1);
    }
    if sources.len() == 8 {
        return Err(LIMIT);
    }
    sources.push(source);
    Ok(sources.len())
}

pub(super) fn parse_response(
    body: &Value,
    retrieved_at: &str,
) -> Result<(String, Vec<Value>), String> {
    let part = cited_part(body)?;
    let text = part["text"].as_str().ok_or(MISSING)?;
    if text.trim().is_empty() || text.len() > 32_768 || !displayable(text, true) {
        return Err(MISSING.into());
    }
    let boundaries: Vec<_> = text
        .char_indices()
        .map(|(byte, _)| byte)
        .chain(std::iter::once(text.len()))
        .collect();
    let mut answer = String::new();
    let mut sources = Vec::new();
    let mut cursor = 0;
    for citation in citations(part, retrieved_at)? {
        let start = *boundaries.get(citation.start).ok_or(INVALID)?;
        let end = *boundaries.get(citation.end).ok_or(INVALID)?;
        if start < cursor || end < start {
            return Err(INVALID.into());
        }
        append_prose(&mut answer, &text[cursor..start]);
        let span = &text[start..end];
        if !citation_token(span) {
            append_prose(&mut answer, span);
        }
        let number = source_number(&mut sources, citation.source)?;
        if !answer.is_empty() && !answer.ends_with(char::is_whitespace) {
            answer.push(' ');
        }
        answer.push_str(&format!("[{number}]"));
        cursor = end;
    }
    append_prose(&mut answer, &text[cursor..]);
    if answer.chars().count() > 4000 {
        return Err(LIMIT.into());
    }
    Ok((answer.trim().to_owned(), sources))
}

#[cfg(test)]
mod tests;
