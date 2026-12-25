//! Receipts, invoices, sales tax and tax rates.

use serde::Serialize;
use serde_json::Value;

use crate::client::{decode, encode, new_uuid, path_escape, Client, Request, Response};
use crate::error::{codes, Error};
use crate::types::{
    CountryTaxRates, Document, DocumentLink, RegionTaxRate, SalesTaxIndex, SalesTaxState,
    TaxRateIndex, Totals, ZipSalesTax,
};

/// Options for [`Documents::create_with`] and [`Documents::create_link_with`].
///
/// ```
/// let opts = receiptedit::CreateOptions::default().idempotency_key("order-1042");
/// assert_eq!(opts.idempotency_key.as_deref(), Some("order-1042"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct CreateOptions {
    /// Any unique value up to 100 characters, for example your order number.
    /// The same key with the same body returns the same document for 24 hours
    /// and is not counted again. When `None`, the client makes a random UUID
    /// and sends it on every attempt of the call.
    pub idempotency_key: Option<String>,
}

impl CreateOptions {
    /// Sets the Idempotency-Key.
    pub fn idempotency_key(mut self, key: impl Into<String>) -> Self {
        self.idempotency_key = Some(key.into());
        self
    }
}

/// Makes one kind of document: [`Client::receipts`] or [`Client::invoices`].
#[derive(Debug, Clone, Copy)]
pub struct Documents<'a> {
    client: &'a Client,
    path: &'static str,
}

impl<'a> Documents<'a> {
    pub(crate) fn new(client: &'a Client, path: &'static str) -> Self {
        Documents { client, path }
    }

    /// Makes the document and returns the file bytes (PDF or PNG, or XML for
    /// XML e-invoices). `body` is a [`crate::ReceiptRequest`], an
    /// [`crate::InvoiceRequest`] or any value that encodes to a JSON object.
    /// Needs an API key.
    ///
    /// ```no_run
    /// use receiptedit::{Client, Item, Party, ReceiptRequest};
    ///
    /// let client = Client::builder().api_key("re_live_your_key").build();
    /// let receipt = ReceiptRequest {
    ///     seller: Party { name: Some("Corner Cafe".into()), ..Default::default() },
    ///     items: vec![Item::new("Latte", 2.0, 4.50)],
    ///     tax_rate: Some(10.25),
    ///     ..Default::default()
    /// };
    /// let doc = client.receipts().create(&receipt)?;
    /// std::fs::write("receipt.pdf", &doc.data).unwrap();
    /// # Ok::<(), receiptedit::Error>(())
    /// ```
    pub fn create<B: Serialize + ?Sized>(&self, body: &B) -> Result<Document, Error> {
        self.create_with(body, &CreateOptions::default())
    }

    /// [`Documents::create`] with your own Idempotency-Key.
    pub fn create_with<B: Serialize + ?Sized>(
        &self,
        body: &B,
        opts: &CreateOptions,
    ) -> Result<Document, Error> {
        let (resp, key) = self.send(body, "file", opts)?;
        let header = |name: &str| resp.header(name).map(str::to_string);
        Ok(Document {
            content_type: header("content-type")
                .unwrap_or_else(|| "application/octet-stream".to_string()),
            file_name: resp.header("content-disposition").and_then(file_name),
            document_id: header("x-receiptedit-document-id"),
            total: header("x-receiptedit-total"),
            remaining_month: remaining_month(&resp),
            replayed: resp.header("idempotent-replayed") == Some("true"),
            idempotency_key: key,
            data: resp.body,
        })
    }

    /// Makes the document and returns a download link that works for 24
    /// hours. Needs an API key.
    ///
    /// ```no_run
    /// use receiptedit::{Client, InvoiceRequest, Item, Party};
    ///
    /// let client = Client::new(); // key from RECEIPTEDIT_API_KEY
    /// let invoice = InvoiceRequest {
    ///     seller: Party { name: Some("Northwind Studio".into()), ..Default::default() },
    ///     items: vec![Item::new("Website design", 1.0, 1200.0)],
    ///     ..Default::default()
    /// };
    /// let link = client.invoices().create_link(&invoice)?;
    /// println!("{}", link.download_url);
    /// # Ok::<(), receiptedit::Error>(())
    /// ```
    pub fn create_link<B: Serialize + ?Sized>(&self, body: &B) -> Result<DocumentLink, Error> {
        self.create_link_with(body, &CreateOptions::default())
    }

    /// [`Documents::create_link`] with your own Idempotency-Key.
    pub fn create_link_with<B: Serialize + ?Sized>(
        &self,
        body: &B,
        opts: &CreateOptions,
    ) -> Result<DocumentLink, Error> {
        let (resp, key) = self.send(body, "link", opts)?;
        let mut link: DocumentLink = decode(&resp)?;
        if link.document_id.is_empty() {
            if let Some(id) = resp.header("x-receiptedit-document-id") {
                link.document_id = id.to_string();
            }
        }
        if link.remaining.is_none() {
            link.remaining = remaining_month(&resp);
        }
        link.replayed = resp.header("idempotent-replayed") == Some("true");
        link.idempotency_key = key;
        Ok(link)
    }

    /// Works out the totals without making a file. It runs the same input
    /// checks as [`Documents::create`], so it is a free way to test a body.
    /// No key needed and not counted.
    ///
    /// ```no_run
    /// use receiptedit::{Client, Item, Party, ReceiptRequest};
    ///
    /// let totals = Client::new().receipts().totals(&ReceiptRequest {
    ///     seller: Party { name: Some("Corner Cafe".into()), ..Default::default() },
    ///     items: vec![Item::new("Latte", 2.0, 4.50)],
    ///     tax_rate: Some(10.25),
    ///     ..Default::default()
    /// })?;
    /// assert_eq!(totals.totals.total, 9.92);
    /// # Ok::<(), receiptedit::Error>(())
    /// ```
    pub fn totals<B: Serialize + ?Sized>(&self, body: &B) -> Result<Totals, Error> {
        self.client.post_json(format!("{}/totals", self.path), body)
    }

    fn send<B: Serialize + ?Sized>(
        &self,
        body: &B,
        output: &str,
        opts: &CreateOptions,
    ) -> Result<(Response, String), Error> {
        if !self.client.has_key() {
            return Err(Error::new(
                401,
                codes::KEY_REQUIRED,
                "An API key is needed to make documents. Get a free key at https://receiptedit.com/account/developer.",
            ));
        }
        let mut fields = match serde_json::from_slice::<Value>(&encode(body)?) {
            Ok(Value::Object(map)) => map,
            _ => {
                return Err(Error::input(
                    "body",
                    "body must encode to a JSON object, for example a ReceiptRequest or a serde_json::json!({...}).",
                ))
            }
        };
        fields.insert("output".to_string(), Value::String(output.to_string()));
        // One key for every attempt of this call, so a retry never makes a second document.
        let key = opts
            .idempotency_key
            .clone()
            .filter(|k| !k.is_empty())
            .unwrap_or_else(new_uuid);
        let resp = self.client.send(&Request {
            method: "POST",
            path: self.path.to_string(),
            body: Some(encode(&fields)?),
            auth: true,
            idempotency_key: Some(&key),
        })?;
        Ok((resp, key))
    }
}

fn file_name(disposition: &str) -> Option<String> {
    let start = disposition.find("filename=\"")? + "filename=\"".len();
    let rest = &disposition[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string()).filter(|s| !s.is_empty())
}

fn remaining_month(resp: &Response) -> Option<i64> {
    resp.header("x-ratelimit-remaining-month")?
        .trim()
        .parse()
        .ok()
}

/// US sales tax by ZIP code or state, 2026 rates. No key needed. The data is
/// free for any use with a visible link to ReceiptEdit (<https://receiptedit.com>).
#[derive(Debug, Clone, Copy)]
pub struct SalesTax<'a> {
    client: &'a Client,
}

impl<'a> SalesTax<'a> {
    pub(crate) fn new(client: &'a Client) -> Self {
        SalesTax { client }
    }

    /// The combined state and local rate for a US ZIP code, `"98101"` or
    /// `"98101-2034"`. A badly formed ZIP is refused before any request
    /// (`INVALID_INPUT`); an unknown ZIP returns `ZIP_NOT_FOUND`.
    ///
    /// ```no_run
    /// let tax = receiptedit::Client::new().sales_tax().zip("98101")?;
    /// println!("{} {}: {}%", tax.zip, tax.state_code, tax.rate_pct);
    /// # Ok::<(), receiptedit::Error>(())
    /// ```
    pub fn zip(&self, zip: &str) -> Result<ZipSalesTax, Error> {
        let zip = zip.trim();
        if !valid_zip(zip) {
            return Err(Error::input(
                "zip",
                "zip must be a 5-digit US ZIP code, for example \"98101\" or \"98101-2034\".",
            ));
        }
        self.client
            .get_json(format!("/api/v1/sales-tax/zip/{}", path_escape(zip)))
    }

    /// One state by slug (`"new-york"`), name (`"New York"`) or two-letter
    /// code (`"NY"`). An unknown state returns `STATE_NOT_FOUND`.
    ///
    /// ```no_run
    /// let texas = receiptedit::Client::new().sales_tax().state("TX")?;
    /// println!("{}: {}%", texas.state, texas.state_sales_tax_pct);
    /// # Ok::<(), receiptedit::Error>(())
    /// ```
    pub fn state(&self, state: &str) -> Result<SalesTaxState, Error> {
        let slug = state_slug(state);
        if slug.is_empty() {
            return Err(Error::input(
                "state",
                "state must be a state name, slug or two-letter code, for example \"california\", \"New York\" or \"TX\".",
            ));
        }
        self.client
            .get_json(format!("/api/v1/sales-tax/{}", path_escape(&slug)))
    }

    /// All 50 states with base and average combined rates.
    pub fn list(&self) -> Result<SalesTaxIndex, Error> {
        self.client.get_json("/api/v1/sales-tax".to_string())
    }
}

fn valid_zip(zip: &str) -> bool {
    let b = zip.as_bytes();
    let digits = |s: &[u8]| s.iter().all(u8::is_ascii_digit);
    match b.len() {
        5 => digits(b),
        9 => digits(b),
        10 => digits(&b[..5]) && b[5] == b'-' && digits(&b[6..]),
        _ => false,
    }
}

fn state_slug(state: &str) -> String {
    state
        .trim()
        .to_lowercase()
        .split(|c: char| c.is_whitespace() || c == '_')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// VAT, GST and sales tax rates by country, and by province or state where
/// rates differ. No key needed.
#[derive(Debug, Clone, Copy)]
pub struct TaxRates<'a> {
    client: &'a Client,
}

impl<'a> TaxRates<'a> {
    pub(crate) fn new(client: &'a Client) -> Self {
        TaxRates { client }
    }

    /// Every country with its standard rate.
    pub fn list(&self) -> Result<TaxRateIndex, Error> {
        self.client.get_json("/api/v1/tax-rates".to_string())
    }

    /// The rates of one country by two-letter code, for example `"DE"`
    /// (`"UK"` works for `GB`). An unknown code returns `NOT_FOUND`.
    ///
    /// ```no_run
    /// let germany = receiptedit::Client::new().tax_rates().country("DE")?;
    /// println!("{} {:?}%", germany.tax_name, germany.standard_rate);
    /// # Ok::<(), receiptedit::Error>(())
    /// ```
    pub fn country(&self, country: &str) -> Result<CountryTaxRates, Error> {
        let code = country_code(country)?;
        self.client.get_json(format!("/api/v1/tax-rates/{code}"))
    }

    /// The combined rate of one province or state by code or name, for
    /// example `("CA", "QC")` for Quebec.
    pub fn region(&self, country: &str, region: &str) -> Result<RegionTaxRate, Error> {
        let code = country_code(country)?;
        let region = region.trim();
        if region.is_empty() || region.chars().count() > 60 {
            return Err(Error::input(
                "region",
                "region must be a province or state code or name, for example \"QC\".",
            ));
        }
        self.client
            .get_json(format!("/api/v1/tax-rates/{code}/{}", path_escape(region)))
    }
}

fn country_code(country: &str) -> Result<String, Error> {
    let code = country.trim();
    if code.len() == 2 && code.bytes().all(|b| b.is_ascii_alphabetic()) {
        Ok(code.to_ascii_uppercase())
    } else {
        Err(Error::input(
            "country",
            "country must be a two-letter code, for example \"DE\", \"GB\" or \"CA\".",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_formats() {
        for ok in ["98101", "98101-2034", "981012034"] {
            assert!(valid_zip(ok), "{ok}");
        }
        for bad in ["9810", "98101-", "abcde", "98101 2034", ""] {
            assert!(!valid_zip(bad), "{bad}");
        }
    }

    #[test]
    fn slugs() {
        assert_eq!(state_slug("  New York "), "new-york");
        assert_eq!(state_slug("north_carolina"), "north-carolina");
        assert_eq!(state_slug("TX"), "tx");
    }

    #[test]
    fn headers() {
        assert_eq!(
            file_name("attachment; filename=\"receipt-1.pdf\"").as_deref(),
            Some("receipt-1.pdf")
        );
        assert_eq!(file_name("inline"), None);
    }
}
