//! The error type returned by every call.

use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Deserialize;

use crate::types::EInvoiceIssue;

/// Error codes the API and this client use.
///
/// [`Error::code`] can also hold codes the API adds later, or `HTTP_<status>`
/// when an answer had no code.
pub mod codes {
    /// The request body or a parameter is not valid. [`crate::Error::field`] names the field.
    pub const INVALID_INPUT: &str = "INVALID_INPUT";
    /// The e-invoice part of an invoice body is not complete.
    pub const EINVOICE_INPUT: &str = "EINVOICE_INPUT";
    /// A made e-invoice failed the official rules. See [`crate::Error::details`].
    pub const EINVOICE_RULES_FAILED: &str = "EINVOICE_RULES_FAILED";
    /// The call needs an API key and none was set.
    pub const KEY_REQUIRED: &str = "KEY_REQUIRED";
    /// The API key is not valid.
    pub const INVALID_KEY: &str = "INVALID_KEY";
    /// The API key was blocked.
    pub const KEY_BLOCKED: &str = "KEY_BLOCKED";
    /// The seller name is a brand from the ReceiptEdit catalog.
    pub const BRAND_NOT_ALLOWED: &str = "BRAND_NOT_ALLOWED";
    /// The Idempotency-Key was used before with a different body.
    pub const IDEMPOTENCY_KEY_REUSED: &str = "IDEMPOTENCY_KEY_REUSED";
    /// A call with the same Idempotency-Key is still running. Retried.
    pub const IDEMPOTENCY_IN_PROGRESS: &str = "IDEMPOTENCY_IN_PROGRESS";
    /// The per-minute limit was hit. Retried.
    pub const RATE_LIMITED: &str = "RATE_LIMITED";
    /// The monthly document limit was hit. Not retried.
    pub const MONTHLY_LIMIT: &str = "MONTHLY_LIMIT";
    /// The server is busy. Retried.
    pub const BUSY: &str = "BUSY";
    /// A sales tax state lookup found no such state.
    pub const STATE_NOT_FOUND: &str = "STATE_NOT_FOUND";
    /// A sales tax ZIP lookup found no such ZIP code.
    pub const ZIP_NOT_FOUND: &str = "ZIP_NOT_FOUND";
    /// A tax rate lookup found no such country or region.
    pub const NOT_FOUND: &str = "NOT_FOUND";
    /// The API answered with something that is not the expected JSON.
    pub const INVALID_RESPONSE: &str = "INVALID_RESPONSE";
    /// The request could not be sent or the answer could not be read.
    pub const NETWORK_ERROR: &str = "NETWORK_ERROR";
    /// No answer came within the time limit.
    pub const TIMEOUT: &str = "TIMEOUT";
}

/// An error from the API, or a network failure or timeout (status 0).
///
/// ```
/// use receiptedit::{codes, Error};
///
/// fn explain(err: &Error) -> String {
///     if err.code() == codes::ZIP_NOT_FOUND {
///         return "unknown ZIP code".to_string();
///     }
///     format!("{} (HTTP {}): {}", err.code(), err.status(), err.message())
/// }
/// # let _ = explain;
/// ```
pub struct Error(Box<Inner>);

struct Inner {
    status: u16,
    code: String,
    message: String,
    field: Option<String>,
    details: Vec<EInvoiceIssue>,
    retry_after: Option<Duration>,
    body: Vec<u8>,
    source: Option<Box<dyn std::error::Error + Send + Sync + 'static>>,
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("status", &self.0.status)
            .field("code", &self.0.code)
            .field("message", &self.0.message)
            .field("field", &self.0.field)
            .field("details", &self.0.details)
            .field("retry_after", &self.0.retry_after)
            .finish()
    }
}

impl Error {
    pub(crate) fn new(status: u16, code: &str, message: impl Into<String>) -> Self {
        Error(Box::new(Inner {
            status,
            code: code.to_string(),
            message: message.into(),
            field: None,
            details: Vec::new(),
            retry_after: None,
            body: Vec::new(),
            source: None,
        }))
    }

    pub(crate) fn input(field: &str, message: impl Into<String>) -> Self {
        let mut e = Error::new(0, codes::INVALID_INPUT, message);
        e.0.field = Some(field.to_string());
        e
    }

    pub(crate) fn with_source(
        mut self,
        source: impl std::error::Error + Send + Sync + 'static,
    ) -> Self {
        self.0.source = Some(Box::new(source));
        self
    }

    pub(crate) fn set_body(&mut self, body: Vec<u8>) {
        self.0.body = body;
    }

    /// The HTTP status, or 0 for network errors, timeouts and input the
    /// client refused before sending.
    pub fn status(&self) -> u16 {
        self.0.status
    }

    /// The API error code, for example `INVALID_INPUT`, `RATE_LIMITED`,
    /// `STATE_NOT_FOUND` or `ZIP_NOT_FOUND`. See [`codes`].
    pub fn code(&self) -> &str {
        &self.0.code
    }

    /// The human readable message.
    pub fn message(&self) -> &str {
        &self.0.message
    }

    /// The input field at fault, for example `items[0].unit_price`.
    pub fn field(&self) -> Option<&str> {
        self.0.field.as_deref()
    }

    /// Each official rule that failed, for `EINVOICE_RULES_FAILED`.
    pub fn details(&self) -> &[EInvoiceIssue] {
        &self.0.details
    }

    /// The Retry-After header, when the answer had one.
    pub fn retry_after(&self) -> Option<Duration> {
        self.0.retry_after
    }

    /// The raw answer body.
    pub fn body(&self) -> &[u8] {
        &self.0.body
    }

    /// True for the not found codes: `STATE_NOT_FOUND`, `ZIP_NOT_FOUND`
    /// and `NOT_FOUND`.
    pub fn is_not_found(&self) -> bool {
        matches!(
            self.0.code.as_str(),
            codes::STATE_NOT_FOUND | codes::ZIP_NOT_FOUND | codes::NOT_FOUND
        )
    }

    /// True when the client retries this error: `503 BUSY`,
    /// `429 RATE_LIMITED` and `409 IDEMPOTENCY_IN_PROGRESS`.
    pub fn is_retryable(&self) -> bool {
        matches!(
            (self.0.status, self.0.code.as_str()),
            (503, codes::BUSY) | (429, codes::RATE_LIMITED) | (409, codes::IDEMPOTENCY_IN_PROGRESS)
        )
    }

    /// Builds the error for a non-2xx answer.
    pub(crate) fn from_response(status: u16, retry_after: Option<&str>, body: Vec<u8>) -> Self {
        let mut e = Error::new(
            status,
            &format!("HTTP_{status}"),
            format!("Request failed with HTTP {status}"),
        );
        e.0.retry_after = retry_after.and_then(|v| parse_retry_after(v, SystemTime::now()));

        #[derive(Deserialize)]
        struct Envelope {
            error: Option<serde_json::Value>,
            message: Option<String>,
        }
        #[derive(Deserialize)]
        struct Detail {
            code: Option<String>,
            message: Option<String>,
            field: Option<String>,
            details: Option<Vec<EInvoiceIssue>>,
        }

        if let Ok(env) = serde_json::from_slice::<Envelope>(&body) {
            match env.error {
                // Sales tax 404s: {"error": "state_not_found" or "zip_not_found", "message": ...}
                Some(serde_json::Value::String(text)) => {
                    if !text.is_empty() {
                        e.0.code = text.to_ascii_uppercase();
                    }
                    if let Some(m) = env.message.filter(|m| !m.is_empty()) {
                        e.0.message = m;
                    }
                }
                Some(value @ serde_json::Value::Object(_)) => {
                    if let Ok(d) = serde_json::from_value::<Detail>(value) {
                        if let Some(c) = d.code.filter(|c| !c.is_empty()) {
                            e.0.code = c;
                        }
                        if let Some(m) = d.message.filter(|m| !m.is_empty()) {
                            e.0.message = m;
                        }
                        e.0.field = d.field.filter(|f| !f.is_empty());
                        e.0.details = d.details.unwrap_or_default();
                    }
                }
                _ => {}
            }
        }
        e.0.body = body;
        e
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "receiptedit: {}", self.0.code)?;
        if self.0.status != 0 {
            write!(f, " (HTTP {})", self.0.status)?;
        }
        if !self.0.message.is_empty() {
            write!(f, ": {}", self.0.message)?;
        }
        if let Some(field) = &self.0.field {
            write!(f, " [field {field}]")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.0
            .source
            .as_deref()
            .map(|e| e as &(dyn std::error::Error + 'static))
    }
}

/// Reads a Retry-After value: whole or decimal seconds, or an HTTP date.
pub(crate) fn parse_retry_after(value: &str, now: SystemTime) -> Option<Duration> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    if let Ok(seconds) = value.parse::<f64>() {
        if seconds.is_finite() {
            return Some(Duration::from_secs_f64(seconds.max(0.0)));
        }
        return None;
    }
    let at = parse_http_date(value)?;
    let now = now.duration_since(UNIX_EPOCH).ok()?.as_secs();
    Some(Duration::from_secs(at.saturating_sub(now)))
}

/// Parses an IMF-fixdate such as `Sun, 06 Nov 1994 08:49:37 GMT` into Unix seconds.
fn parse_http_date(value: &str) -> Option<u64> {
    let rest = value.split_once(", ")?.1;
    let parts: Vec<&str> = rest.split_whitespace().collect();
    if parts.len() != 5 || parts[4] != "GMT" {
        return None;
    }
    let day: u64 = parts[0].parse().ok()?;
    let month = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ]
    .iter()
    .position(|m| *m == parts[1])? as u64
        + 1;
    let year: i64 = parts[2].parse().ok()?;
    let hms: Vec<u64> = parts[3]
        .split(':')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    if hms.len() != 3 || day == 0 || day > 31 {
        return None;
    }
    // Days from civil date (proleptic Gregorian), Howard Hinnant's algorithm.
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    if days < 0 {
        return None;
    }
    Some(days as u64 * 86_400 + hms[0] * 3600 + hms[1] * 60 + hms[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_after_seconds_and_dates() {
        let now = UNIX_EPOCH + Duration::from_secs(784_111_777); // Sun, 06 Nov 1994 08:49:37 GMT
        assert_eq!(parse_retry_after("3", now), Some(Duration::from_secs(3)));
        assert_eq!(
            parse_retry_after("0.5", now),
            Some(Duration::from_millis(500))
        );
        assert_eq!(
            parse_retry_after("Sun, 06 Nov 1994 08:49:47 GMT", now),
            Some(Duration::from_secs(10))
        );
        assert_eq!(
            parse_retry_after("Sun, 06 Nov 1994 08:49:00 GMT", now),
            Some(Duration::ZERO)
        );
        assert_eq!(parse_retry_after("soon", now), None);
        assert_eq!(parse_retry_after("", now), None);
    }

    #[test]
    fn maps_error_shapes() {
        let e = Error::from_response(
            404,
            None,
            br#"{"error":"zip_not_found","message":"Send a 5-digit US ZIP code."}"#.to_vec(),
        );
        assert_eq!(e.code(), codes::ZIP_NOT_FOUND);
        assert!(e.is_not_found());
        assert_eq!(e.message(), "Send a 5-digit US ZIP code.");

        let e = Error::from_response(
            400,
            None,
            br#"{"error":{"code":"INVALID_INPUT","message":"bad price","field":"items[0].unit_price"}}"#
                .to_vec(),
        );
        assert_eq!(e.code(), codes::INVALID_INPUT);
        assert_eq!(e.field(), Some("items[0].unit_price"));
        assert_eq!(
            e.to_string(),
            "receiptedit: INVALID_INPUT (HTTP 400): bad price [field items[0].unit_price]"
        );

        let e = Error::from_response(502, Some("7"), b"<html>bad gateway</html>".to_vec());
        assert_eq!(e.code(), "HTTP_502");
        assert_eq!(e.retry_after(), Some(Duration::from_secs(7)));
    }
}
