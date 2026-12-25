//! The client, its builder and the request loop.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::{codes, Error};
use crate::services::{Documents, SalesTax, TaxRates};
use crate::types::Layouts;

/// The version of this crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The API host the client talks to unless [`ClientBuilder::base_url`] is used.
pub const DEFAULT_BASE_URL: &str = "https://receiptedit.com";

const ACCEPT: &str = "application/json, application/pdf, image/png, application/xml";
const MAX_BODY: u64 = 64 * 1024 * 1024;

/// A blocking client for the ReceiptEdit API. Make one and reuse it; it is
/// cheap to clone and safe to share between threads.
///
/// ```no_run
/// let client = receiptedit::Client::new();
/// let seattle = client.sales_tax().zip("98101")?;
/// println!("{}: {}%", seattle.zip, seattle.rate_pct);
/// # Ok::<(), receiptedit::Error>(())
/// ```
#[derive(Clone)]
pub struct Client {
    agent: ureq::Agent,
    api_key: Option<String>,
    base_url: String,
    max_retries: u32,
    max_retry_delay: Duration,
    user_agent: String,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("base_url", &self.base_url)
            .field("has_api_key", &self.api_key.is_some())
            .field("max_retries", &self.max_retries)
            .field("max_retry_delay", &self.max_retry_delay)
            .finish()
    }
}

impl Default for Client {
    fn default() -> Self {
        Client::new()
    }
}

/// Settings for a [`Client`]. Start with [`Client::builder`].
///
/// ```
/// use std::time::Duration;
///
/// let client = receiptedit::Client::builder()
///     .api_key("re_live_example")
///     .timeout(Duration::from_secs(30))
///     .user_agent("my-shop/2.1")
///     .build();
/// assert_eq!(client.base_url(), "https://receiptedit.com");
/// ```
#[derive(Debug, Clone)]
pub struct ClientBuilder {
    api_key: Option<String>,
    base_url: String,
    max_retries: u32,
    max_retry_delay: Duration,
    timeout: Option<Duration>,
    user_agent: String,
}

impl ClientBuilder {
    /// Sets the API key. Get a free key at
    /// <https://receiptedit.com/account/developer>. Without it the builder
    /// uses `RECEIPTEDIT_API_KEY` from the environment, if set. Calls that
    /// need no key work without one.
    pub fn api_key(mut self, key: impl Into<String>) -> Self {
        let key = key.into();
        self.api_key = if key.trim().is_empty() {
            None
        } else {
            Some(key)
        };
        self
    }

    /// Sets the API host. The default is `https://receiptedit.com`.
    pub fn base_url(mut self, url: impl Into<String>) -> Self {
        let url = url.into().trim().trim_end_matches('/').to_string();
        if !url.is_empty() {
            self.base_url = url;
        }
        self
    }

    /// Sets how many times a call is retried on `BUSY`, per-minute limits,
    /// idempotency conflicts and network errors. The default is 2.
    pub fn max_retries(mut self, n: u32) -> Self {
        self.max_retries = n;
        self
    }

    /// Sets the longest wait before a retry. When the API asks for a longer
    /// wait (Retry-After), the error is returned instead. The default is 60 seconds.
    pub fn max_retry_delay(mut self, d: Duration) -> Self {
        self.max_retry_delay = d;
        self
    }

    /// Sets the time limit for each attempt. The default is 60 seconds.
    pub fn timeout(mut self, d: Duration) -> Self {
        self.timeout = if d.is_zero() { None } else { Some(d) };
        self
    }

    /// Puts your app name in front of the User-Agent, for example
    /// `my-shop/2.1 receiptedit-rust/1.0.0`.
    pub fn user_agent(mut self, product: impl AsRef<str>) -> Self {
        let product = product.as_ref().trim();
        if !product.is_empty() {
            self.user_agent = format!("{product} {}", self.user_agent);
        }
        self
    }

    /// Makes the client.
    pub fn build(self) -> Client {
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(self.timeout)
            .user_agent(self.user_agent.as_str())
            .build();
        Client {
            agent: config.into(),
            api_key: self.api_key,
            base_url: self.base_url,
            max_retries: self.max_retries,
            max_retry_delay: self.max_retry_delay,
            user_agent: self.user_agent,
        }
    }
}

pub(crate) struct Request<'a> {
    pub method: &'a str,
    pub path: String,
    pub body: Option<Vec<u8>>,
    pub auth: bool,
    pub idempotency_key: Option<&'a str>,
}

pub(crate) struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

impl Client {
    /// Makes a client for `https://receiptedit.com` with the key in
    /// `RECEIPTEDIT_API_KEY`, if set.
    pub fn new() -> Self {
        Client::builder().build()
    }

    /// Starts a [`ClientBuilder`] with the default settings.
    pub fn builder() -> ClientBuilder {
        ClientBuilder {
            api_key: std::env::var("RECEIPTEDIT_API_KEY")
                .ok()
                .filter(|k| !k.trim().is_empty()),
            base_url: DEFAULT_BASE_URL.to_string(),
            max_retries: 2,
            max_retry_delay: Duration::from_secs(60),
            timeout: Some(Duration::from_secs(60)),
            user_agent: format!("receiptedit-rust/{VERSION}"),
        }
    }

    /// The API host the client talks to.
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// The User-Agent the client sends.
    pub fn user_agent(&self) -> &str {
        &self.user_agent
    }

    /// Receipts: receipts, donation receipts and rent receipts.
    pub fn receipts(&self) -> Documents<'_> {
        Documents::new(self, "/api/v1/receipts")
    }

    /// Invoices: invoices, quotes, estimates, proforma invoices, credit notes,
    /// purchase orders and packing slips.
    pub fn invoices(&self) -> Documents<'_> {
        Documents::new(self, "/api/v1/invoices")
    }

    /// US sales tax by ZIP code or state. No key needed.
    pub fn sales_tax(&self) -> SalesTax<'_> {
        SalesTax::new(self)
    }

    /// VAT, GST and sales tax rates by country and region. No key needed.
    pub fn tax_rates(&self) -> TaxRates<'_> {
        TaxRates::new(self)
    }

    /// Lists the receipt and invoice layouts, document types and languages.
    /// No key needed.
    ///
    /// ```no_run
    /// let layouts = receiptedit::Client::new().layouts()?;
    /// for layout in &layouts.receipt {
    ///     println!("{}: {}", layout.id, layout.name);
    /// }
    /// # Ok::<(), receiptedit::Error>(())
    /// ```
    pub fn layouts(&self) -> Result<Layouts, Error> {
        self.get_json("/api/v1/layouts".to_string())
    }

    pub(crate) fn has_key(&self) -> bool {
        self.api_key.is_some()
    }

    pub(crate) fn get_json<T: DeserializeOwned>(&self, path: String) -> Result<T, Error> {
        let resp = self.send(&Request {
            method: "GET",
            path,
            body: None,
            auth: false,
            idempotency_key: None,
        })?;
        decode(&resp)
    }

    pub(crate) fn post_json<B: Serialize + ?Sized, T: DeserializeOwned>(
        &self,
        path: String,
        body: &B,
    ) -> Result<T, Error> {
        let data = encode(body)?;
        let resp = self.send(&Request {
            method: "POST",
            path,
            body: Some(data),
            auth: false,
            idempotency_key: None,
        })?;
        decode(&resp)
    }

    /// Sends the request, retrying `BUSY`, per-minute limits, idempotency
    /// conflicts and network errors. The same body and Idempotency-Key go out
    /// on every attempt.
    pub(crate) fn send(&self, req: &Request<'_>) -> Result<Response, Error> {
        let url = format!("{}{}", self.base_url, req.path);
        let mut attempt: u32 = 0;
        loop {
            match self.attempt(&url, req) {
                Err(err) => {
                    if attempt < self.max_retries {
                        let wait =
                            Duration::from_secs(1u64 << attempt.min(6)).min(self.max_retry_delay);
                        thread::sleep(wait);
                        attempt += 1;
                        continue;
                    }
                    return Err(err);
                }
                Ok(resp) if (200..300).contains(&resp.status) => return Ok(resp),
                Ok(resp) => {
                    let retry_after = resp.header("retry-after").map(str::to_string);
                    let err = Error::from_response(resp.status, retry_after.as_deref(), resp.body);
                    let wait = err.retry_after().unwrap_or(Duration::from_secs(1));
                    if attempt < self.max_retries
                        && err.is_retryable()
                        && wait <= self.max_retry_delay
                    {
                        thread::sleep(wait);
                        attempt += 1;
                        continue;
                    }
                    return Err(err);
                }
            }
        }
    }

    fn attempt(&self, url: &str, req: &Request<'_>) -> Result<Response, Error> {
        let result = match req.method {
            "POST" => {
                let mut b = self.agent.post(url).header("Accept", ACCEPT);
                if req.body.is_some() {
                    b = b.header("Content-Type", "application/json");
                }
                if req.auth {
                    if let Some(key) = &self.api_key {
                        b = b.header("Authorization", format!("Bearer {key}"));
                    }
                }
                if let Some(key) = req.idempotency_key {
                    b = b.header("Idempotency-Key", key);
                }
                match &req.body {
                    Some(body) => b.send(body.as_slice()),
                    None => b.send_empty(),
                }
            }
            _ => self.agent.get(url).header("Accept", ACCEPT).call(),
        };
        let mut resp = result.map_err(network_error)?;
        let status = resp.status().as_u16();
        let headers = resp
            .headers()
            .iter()
            .filter_map(|(k, v)| {
                v.to_str()
                    .ok()
                    .map(|v| (k.as_str().to_string(), v.to_string()))
            })
            .collect();
        let body = resp
            .body_mut()
            .with_config()
            .limit(MAX_BODY)
            .read_to_vec()
            .map_err(network_error)?;
        Ok(Response {
            status,
            headers,
            body,
        })
    }
}

fn network_error(err: ureq::Error) -> Error {
    match err {
        ureq::Error::Timeout(_) => {
            Error::new(0, codes::TIMEOUT, format!("no answer in time: {err}")).with_source(err)
        }
        other => Error::new(0, codes::NETWORK_ERROR, format!("network error: {other}"))
            .with_source(other),
    }
}

pub(crate) fn encode<B: Serialize + ?Sized>(body: &B) -> Result<Vec<u8>, Error> {
    serde_json::to_vec(body).map_err(|e| {
        Error::input("body", format!("body could not be encoded as JSON: {e}")).with_source(e)
    })
}

pub(crate) fn decode<T: DeserializeOwned>(resp: &Response) -> Result<T, Error> {
    serde_json::from_slice(&resp.body).map_err(|e| {
        let mut err = Error::new(
            resp.status,
            codes::INVALID_RESPONSE,
            format!("the API answer is not the expected JSON: {e}"),
        );
        err.set_body(resp.body.clone());
        err.with_source(e)
    })
}

/// A random version 4 UUID for Idempotency-Key, from the standard library's
/// randomly seeded hasher, the clock and a counter.
pub(crate) fn new_uuid() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    let word = |salt: u64| {
        let mut h = RandomState::new().build_hasher();
        h.write_u128(nanos);
        h.write_u64(count);
        h.write_u64(salt);
        h.finish()
    };
    let mut b = [0u8; 16];
    b[..8].copy_from_slice(&word(1).to_le_bytes());
    b[8..].copy_from_slice(&word(2).to_le_bytes());
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// Percent-encodes one path segment.
pub(crate) fn path_escape(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for b in segment.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_shape_and_uniqueness() {
        let a = new_uuid();
        let b = new_uuid();
        assert_ne!(a, b);
        assert_eq!(a.len(), 36);
        assert_eq!(&a[14..15], "4");
        assert!(matches!(&a[19..20], "8" | "9" | "a" | "b"));
    }

    #[test]
    fn escapes_path_segments() {
        assert_eq!(path_escape("new-york"), "new-york");
        assert_eq!(path_escape("Île/x y"), "%C3%8Ele%2Fx%20y");
    }
}
