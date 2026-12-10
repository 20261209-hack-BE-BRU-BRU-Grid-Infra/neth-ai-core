use crate::config::{ENTSOE_SUPPLY_REPORT, IEA_GRID_REPORT};
use reqwest::{Client, Response, StatusCode, header};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub(super) const IEA_PDF_SHA256: &str =
    "857489f872e85c0a7cdd46ef7d7aed81346b52a3379d26f07c19ffbbb0d9384f";
pub(super) const ENTSOE_PDF_SHA256: &str =
    "df1d44a3e67e7707889dfeeab95045ac5828a7ca10b1e42dea0b84f129722ba7";
const DEADLINE: Duration = Duration::from_secs(7);

struct Edition {
    url: &'static str,
    bytes: usize,
    sha256: &'static str,
    etag: &'static str,
    verified_once: AtomicBool,
}

// Publisher's complete CC BY 4.0 report. Page 3 defines the study and page 8
// prints the three benchmarks. The public summary remains the reader citation.
static IEA: Edition = Edition {
    url: IEA_GRID_REPORT,
    bytes: 2_879_535,
    sha256: IEA_PDF_SHA256,
    etag: "0x8DDF516FD955E6E",
    verified_once: AtomicBool::new(false),
};

// The European benchmark appears in the supply chain note on page 16.
static ENTSOE: Edition = Edition {
    url: ENTSOE_SUPPLY_REPORT,
    bytes: 4_646_338,
    sha256: ENTSOE_PDF_SHA256,
    etag: "0x8DF39AAEBCC3D22",
    verified_once: AtomicBool::new(false),
};

impl Edition {
    fn valid_headers(&self, response: &Response) -> bool {
        response.url().as_str() == self.url
            && response.status() == StatusCode::OK
            && response
                .content_length()
                .is_none_or(|size| size == self.bytes as u64)
            && response
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|h| h.to_str().ok())
                .and_then(|h| h.split(';').next())
                .is_some_and(|h| h.trim().eq_ignore_ascii_case("application/pdf"))
    }

    fn reviewed(&self, size: usize, hash: Sha256) -> bool {
        size == self.bytes && format!("{:x}", hash.finalize()) == self.sha256
    }

    async fn verify(&self, client: &Client) -> Result<(), &'static str> {
        let previously_verified = self.verified_once.load(Ordering::Relaxed);
        let mut request = client.get(self.url).timeout(DEADLINE);
        if previously_verified {
            request = request.header(header::IF_NONE_MATCH, format!("\"{}\"", self.etag));
        }
        let mut response = request.send().await.map_err(|_| "publisher_unavailable")?;
        if previously_verified
            && response.url().as_str() == self.url
            && response.status() == StatusCode::NOT_MODIFIED
        {
            return Ok(());
        }
        if !self.valid_headers(&response) {
            return Err("publication_response_unverified");
        }
        let same_etag = response
            .headers()
            .get(header::ETAG)
            .and_then(|h| h.to_str().ok())
            .is_some_and(|tag| tag.trim_matches('"') == self.etag);
        let mut hash = Sha256::new();
        let mut size = 0usize;
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| "publisher_unavailable")?
        {
            if chunk.len() > self.bytes - size {
                return Err("publication_changed");
            }
            size += chunk.len();
            hash.update(&chunk);
        }
        if !self.reviewed(size, hash) {
            return Err("publication_changed");
        }
        // Only an exact full-document digest enables future ETag revalidation.
        self.verified_once.store(same_etag, Ordering::Relaxed);
        Ok(())
    }
}

pub(super) async fn iea(client: &Client) -> Result<(), &'static str> {
    IEA.verify(client).await
}

pub(super) async fn entsoe(client: &Client) -> Result<(), &'static str> {
    ENTSOE.verify(client).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_claim_or_truncated_edition_cannot_revalidate_a_benchmark() {
        // SHA-256 of "abc".
        let edition = Edition {
            url: IEA_GRID_REPORT,
            bytes: 3,
            etag: "example",
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            verified_once: AtomicBool::new(false),
        };
        assert!(edition.reviewed(3, Sha256::new_with_prefix(b"abc")));
        assert!(!edition.reviewed(3, Sha256::new_with_prefix(b"abd")));
        assert!(!edition.reviewed(2, Sha256::new_with_prefix(b"ab")));
    }
}
