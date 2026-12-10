use super::receive;
use reqwest::{Client, Url};
use std::{net::Ipv4Addr, time::Duration};

pub(super) fn identity_url(endpoint: &str, client_id: Option<&str>) -> Result<Url, String> {
    let mut url = Url::parse(endpoint).map_err(|_| "Invalid managed identity endpoint")?;
    let local = url.host_str() == Some("localhost")
        || url
            .host_str()
            .and_then(|host| host.parse::<Ipv4Addr>().ok())
            .is_some_and(|ip| ip.is_loopback() || ip.is_link_local());
    if url.scheme() != "http"
        || !local
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/msi/token"
    {
        return Err("Untrusted managed identity endpoint".into());
    }
    url.query_pairs_mut()
        .append_pair("api-version", "2019-08-01")
        .append_pair("resource", "https://ai.azure.com/");
    if let Some(client_id) = client_id {
        let valid = client_id.len() == 36
            && client_id.bytes().enumerate().all(|(i, ch)| {
                if matches!(i, 8 | 13 | 18 | 23) {
                    ch == b'-'
                } else {
                    ch.is_ascii_hexdigit()
                }
            });
        if !valid {
            return Err("Invalid Azure identity client identifier".into());
        }
        url.query_pairs_mut().append_pair("client_id", client_id);
    }
    Ok(url)
}

pub async fn azure_identity_token_for(
    client: &Client,
    endpoint: &str,
    header: &str,
    client_id: Option<&str>,
) -> Result<String, String> {
    if header.is_empty() {
        return Err("Missing managed identity header".into());
    }
    let request = client
        .get(identity_url(endpoint, client_id)?)
        .header("X-IDENTITY-HEADER", header);
    let metadata = receive(request, Duration::from_secs(4)).await?;
    if !metadata["token_type"]
        .as_str()
        .is_some_and(|s| s.eq_ignore_ascii_case("bearer"))
    {
        return Err("Unexpected managed identity token type".into());
    }
    metadata["access_token"]
        .as_str()
        .filter(|token| !token.is_empty() && token.len() <= 32_768)
        .map(str::to_owned)
        .ok_or_else(|| "Missing managed identity access token".to_string())
}
