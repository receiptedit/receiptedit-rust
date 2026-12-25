//! Request bodies and API answers.
//!
//! Request types skip empty fields, so `..Default::default()` fills only what
//! you set. Every request type has an `extra` map for fields this crate does
//! not name, such as `einvoice`; see <https://receiptedit.com/api/v1/openapi.json>.
//! Answer types fill missing fields with defaults, so new API fields never
//! break decoding.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

// ---------------------------------------------------------------------------
// Request bodies
// ---------------------------------------------------------------------------

/// A seller, buyer or ship-to address. Every field is optional, except that
/// the seller needs a name.
///
/// ```
/// let seller = receiptedit::Party {
///     name: Some("Corner Cafe".into()),
///     address: Some("88 Pike Street\nSeattle, WA 98101".into()),
///     ..Default::default()
/// };
/// assert_eq!(seller.name.as_deref(), Some("Corner Cafe"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Party {
    /// Name of the business or person. For the seller, brand names from the
    /// ReceiptEdit catalog are refused with `BRAND_NOT_ALLOWED`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Up to 6 address lines, separated by `\n`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// Email address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// Phone number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    /// Website address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub website: Option<String>,
    /// A VAT, GST, EIN or other tax number to print.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tax_id: Option<String>,
    /// Two-letter ISO 3166 country code, for example `US`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    /// Any other party field from the API reference.
    #[serde(flatten, skip_serializing_if = "Map::is_empty")]
    pub extra: Map<String, Value>,
}

/// One line of a receipt or invoice.
///
/// ```
/// let latte = receiptedit::Item::new("Latte", 2.0, 4.50);
/// assert_eq!(latte.quantity, Some(2.0));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Item {
    /// What was sold.
    pub description: String,
    /// Quantity. The API uses 1 when it is left out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quantity: Option<f64>,
    /// Price of one unit. Always sent; 0 makes a free line.
    pub unit_price: f64,
    /// Unit name, for example `hours`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// This line's tax rate in percent, when lines have different rates.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tax_rate: Option<f64>,
    /// `Some(false)` leaves this line untaxed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub taxable: Option<bool>,
    /// Money off this line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub discount: Option<f64>,
    /// Percent off this line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub discount_percent: Option<f64>,
    /// Any other item field from the API reference.
    #[serde(flatten, skip_serializing_if = "Map::is_empty")]
    pub extra: Map<String, Value>,
}

impl Item {
    /// A line with a description, quantity and unit price.
    pub fn new(description: impl Into<String>, quantity: f64, unit_price: f64) -> Self {
        Item {
            description: description.into(),
            quantity: Some(quantity),
            unit_price,
            ..Default::default()
        }
    }
}

/// One of several taxes on every line, for example CGST and SGST.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TaxLine {
    /// Label printed on the document, for example `CGST`.
    pub label: String,
    /// Rate in percent.
    pub rate: f64,
}

/// An extra label and value printed on the document.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CustomField {
    /// The label.
    pub label: String,
    /// The value.
    pub value: String,
}

/// A QR code printed on the document.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QrCode {
    /// Text or URL inside the QR code.
    pub data: String,
    /// Optional caption under the code.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// The body for [`crate::Documents::create`], [`crate::Documents::create_link`]
/// and [`crate::Documents::totals`] on receipts.
///
/// ```
/// use receiptedit::{Item, Party, ReceiptRequest};
///
/// let receipt = ReceiptRequest {
///     seller: Party { name: Some("Corner Cafe".into()), ..Default::default() },
///     items: vec![Item::new("Latte", 2.0, 4.50), Item::new("Bagel", 1.0, 3.25)],
///     tax_rate: Some(10.25),
///     payment_method: Some("Card".into()),
///     ..Default::default()
/// };
/// let json = serde_json::to_value(&receipt).unwrap();
/// assert_eq!(json["seller"]["name"], "Corner Cafe");
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReceiptRequest {
    /// `receipt` (default), `donation_receipt` or `rent_receipt`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_type: Option<String>,
    /// `thermal` (default) or `simple`. See [`crate::Client::layouts`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    /// `pdf` (default) or `png`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// Document language: en, es, fr, de, pt, it, nl, hi, ar, zh or ja.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Title printed at the top.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Receipt number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    /// Date as `YYYY-MM-DD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// Time, for example `14:05`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    /// ISO 4217 currency code, for example `USD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    /// Number format, for example `en-US` or `de-DE`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    /// The business that issues the receipt.
    pub seller: Party,
    /// The customer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buyer: Option<Party>,
    /// The lines.
    pub items: Vec<Item>,
    /// Tax rate in percent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tax_rate: Option<f64>,
    /// Tax label, for example `Sales tax` or `VAT`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tax_label: Option<String>,
    /// Up to 3 taxes on every line.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub taxes: Vec<TaxLine>,
    /// True when unit prices already include tax.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prices_include_tax: Option<bool>,
    /// Money off the whole receipt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub discount: Option<f64>,
    /// Shipping charge.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shipping: Option<f64>,
    /// Tip.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tip: Option<f64>,
    /// Amount paid. Defaults to the total on receipts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount_paid: Option<f64>,
    /// Payment method, for example `Card` or `Cash`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payment_method: Option<String>,
    /// Notes printed at the bottom.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// Extra labels and values.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub custom_fields: Vec<CustomField>,
    /// QR code to print.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qr_code: Option<QrCode>,
    /// Code 128 barcode text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub barcode: Option<String>,
    /// PNG, JPEG or WebP data URL, 300 KB or smaller.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo: Option<String>,
    /// Accent color as `#RRGGBB`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<String>,
    /// Any other field from the API reference.
    #[serde(flatten, skip_serializing_if = "Map::is_empty")]
    pub extra: Map<String, Value>,
}

/// The body for [`crate::Documents::create`], [`crate::Documents::create_link`]
/// and [`crate::Documents::totals`] on invoices.
///
/// ```
/// use receiptedit::{InvoiceRequest, Item, Party};
///
/// let invoice = InvoiceRequest {
///     number: Some("INV-1001".into()),
///     seller: Party { name: Some("Northwind Studio".into()), ..Default::default() },
///     buyer: Some(Party { name: Some("Contoso Ltd".into()), ..Default::default() }),
///     items: vec![Item::new("Website design", 1.0, 1200.0)],
///     tax_rate: Some(8.25),
///     ..Default::default()
/// };
/// assert_eq!(serde_json::to_value(&invoice).unwrap()["number"], "INV-1001");
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct InvoiceRequest {
    /// `invoice` (default), `quote`, `estimate`, `proforma`, `credit_note`,
    /// `purchase_order` or `packing_slip`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_type: Option<String>,
    /// `classic` (default) or `modern`. See [`crate::Client::layouts`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    /// `pdf` (default) or `png`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// Document language: en, es, fr, de, pt, it, nl, hi, ar, zh or ja.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Title printed at the top.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Invoice number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    /// Date as `YYYY-MM-DD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// Due date as `YYYY-MM-DD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due_date: Option<String>,
    /// Valid-until date for quotes and estimates.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid_until: Option<String>,
    /// ISO 4217 currency code, for example `USD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    /// Number format, for example `en-US` or `de-DE`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    /// The business that sends the invoice.
    pub seller: Party,
    /// The customer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buyer: Option<Party>,
    /// Ship-to address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ship_to: Option<Party>,
    /// The lines.
    pub items: Vec<Item>,
    /// Tax rate in percent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tax_rate: Option<f64>,
    /// Tax label, for example `Sales tax` or `VAT`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tax_label: Option<String>,
    /// Up to 3 taxes on every line.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub taxes: Vec<TaxLine>,
    /// True when unit prices already include tax.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prices_include_tax: Option<bool>,
    /// Money off the whole invoice.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub discount: Option<f64>,
    /// Shipping charge.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shipping: Option<f64>,
    /// Amount already paid.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount_paid: Option<f64>,
    /// Notes printed at the bottom.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// Payment terms.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terms: Option<String>,
    /// Bank or payment details.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payment_details: Option<String>,
    /// Extra labels and values.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub custom_fields: Vec<CustomField>,
    /// QR code to print.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qr_code: Option<QrCode>,
    /// Code 128 barcode text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub barcode: Option<String>,
    /// PNG, JPEG or WebP data URL, 300 KB or smaller.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo: Option<String>,
    /// Accent color as `#RRGGBB`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<String>,
    /// Any other field from the API reference, for example `einvoice`.
    #[serde(flatten, skip_serializing_if = "Map::is_empty")]
    pub extra: Map<String, Value>,
}

// ---------------------------------------------------------------------------
// Documents
// ---------------------------------------------------------------------------

/// A made document as bytes, with the API's response headers.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Document {
    /// The file: PDF or PNG, or XML for XML e-invoices.
    pub data: Vec<u8>,
    /// `application/pdf`, `image/png` or `application/xml`.
    pub content_type: String,
    /// The suggested file name, when the API sent one.
    pub file_name: Option<String>,
    /// The ID stamped into the file (`X-ReceiptEdit-Document-Id`).
    pub document_id: Option<String>,
    /// The total and currency, for example `9.92 USD` (`X-ReceiptEdit-Total`).
    pub total: Option<String>,
    /// Documents left this month (`X-RateLimit-Remaining-Month`).
    pub remaining_month: Option<i64>,
    /// True when the answer is a stored copy for a repeated Idempotency-Key.
    pub replayed: bool,
    /// The Idempotency-Key that was sent (yours, or one the client made).
    pub idempotency_key: String,
}

/// The e-invoice behind a [`DocumentLink`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct LinkEInvoice {
    /// The e-invoice format, for example `xrechnung`.
    pub format: String,
    /// The standard it follows.
    pub standard: String,
    /// True when it passed the official rules.
    pub valid: bool,
}

/// The answer of [`crate::Documents::create_link`]. The download URL works for 24 hours.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct DocumentLink {
    /// The document ID.
    pub document_id: String,
    /// `invoice`, `receipt` and so on.
    pub document_type: Option<String>,
    /// The document number used.
    pub number: Option<String>,
    /// Due or valid-until date, if any.
    pub due_date: Option<String>,
    /// The buyer's name, if any.
    pub buyer_name: Option<String>,
    /// Link to the file, valid for 24 hours.
    pub download_url: String,
    /// A readable PDF copy, when the main file is an XML e-invoice.
    pub pdf_download_url: Option<String>,
    /// E-invoice details, for e-invoices.
    pub einvoice: Option<LinkEInvoice>,
    /// When the link stops working (RFC 3339).
    pub expires_at: String,
    /// The suggested file name.
    pub file_name: String,
    /// `pdf`, `png` or an e-invoice format.
    pub format: String,
    /// The money totals.
    pub totals: TotalsSummary,
    /// Documents left this month, when the key has a monthly limit.
    pub remaining: Option<i64>,
    /// True when the answer is a stored copy for a repeated Idempotency-Key.
    #[serde(skip)]
    pub replayed: bool,
    /// The Idempotency-Key that was sent.
    #[serde(skip)]
    pub idempotency_key: String,
}

// ---------------------------------------------------------------------------
// Totals
// ---------------------------------------------------------------------------

/// One tax in a totals answer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct TaxAmount {
    /// The label, for example `Tax`.
    pub label: String,
    /// Rate in percent.
    pub rate: f64,
    /// Tax amount.
    pub amount: f64,
    /// The amount the tax was worked out on.
    pub taxable_amount: f64,
}

/// The money totals of a document.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct TotalsSummary {
    /// The document type.
    pub document_type: String,
    /// The currency code.
    pub currency: String,
    /// Sum of the lines before tax.
    pub subtotal: f64,
    /// Total discount.
    pub discount: f64,
    /// Total tax.
    pub tax: f64,
    /// Each tax.
    pub taxes: Vec<TaxAmount>,
    /// True when prices include tax.
    pub prices_include_tax: bool,
    /// Shipping.
    pub shipping: f64,
    /// Tip.
    pub tip: f64,
    /// Grand total.
    pub total: f64,
    /// Amount paid.
    pub amount_paid: f64,
    /// Amount still due.
    pub balance_due: f64,
}

/// One worked-out line in a totals answer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct TotalsLine {
    /// The description.
    pub description: String,
    /// The quantity.
    pub quantity: f64,
    /// The unit price.
    pub unit_price: f64,
    /// Discount on this line.
    pub discount: f64,
    /// Line amount.
    pub amount: f64,
    /// Taxes on this line.
    pub taxes: Vec<TaxLine>,
}

/// The answer of [`crate::Documents::totals`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Totals {
    /// The document type.
    pub document_type: String,
    /// The currency code.
    pub currency: String,
    /// The money totals.
    pub totals: TotalsSummary,
    /// Each worked-out line.
    pub lines: Vec<TotalsLine>,
}

// ---------------------------------------------------------------------------
// Layouts
// ---------------------------------------------------------------------------

/// One receipt or invoice layout.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Layout {
    /// The ID to send as `layout`, for example `thermal`.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Short description.
    pub description: String,
}

/// A document language the API can print.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Language {
    /// Language code, for example `en`.
    pub code: String,
    /// Language name.
    pub name: String,
}

/// Document types for receipts and invoices.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct DocumentTypes {
    /// Receipt document types.
    pub receipt: Vec<String>,
    /// Invoice document types.
    pub invoice: Vec<String>,
}

/// The answer of [`crate::Client::layouts`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Layouts {
    /// Receipt layouts.
    pub receipt: Vec<Layout>,
    /// Invoice layouts.
    pub invoice: Vec<Layout>,
    /// Document types.
    pub document_types: DocumentTypes,
    /// Languages.
    pub languages: Vec<Language>,
}

// ---------------------------------------------------------------------------
// US sales tax
// ---------------------------------------------------------------------------

/// One state in a [`SalesTaxIndex`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct SalesTaxStateSummary {
    /// State name.
    pub name: String,
    /// Two-letter code.
    pub code: String,
    /// Slug, for example `new-york`.
    pub slug: String,
    /// State base rate in percent.
    pub state_sales_tax_pct: f64,
    /// Population-weighted average combined rate in percent.
    pub avg_combined_sales_tax_pct: f64,
    /// What the rate is.
    pub rate_label: String,
    /// The state's tax office.
    pub official_source: String,
    /// API path for this state.
    pub endpoint: String,
}

/// All 50 states with base and average combined rates.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct SalesTaxIndex {
    /// Date of the rates.
    pub rates_as_of: String,
    /// Number of states.
    pub total_states: u32,
    /// Required attribution text.
    pub attribution: String,
    /// The states.
    pub states: Vec<SalesTaxStateSummary>,
}

/// The sales tax guide for one state.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct SalesTaxState {
    /// State name.
    pub state: String,
    /// Two-letter code.
    pub state_code: String,
    /// Slug.
    pub slug: String,
    /// State base rate in percent.
    pub state_sales_tax_pct: f64,
    /// Population-weighted average combined rate in percent.
    pub avg_combined_sales_tax_pct: f64,
    /// What the rate is.
    pub rate_label: String,
    /// Date of the rates.
    pub rates_as_of: String,
    /// `exempt`, `taxable` or `reduced`.
    pub grocery_tax_status: Option<String>,
    /// Grocery tax details.
    pub grocery_tax_note: Option<String>,
    /// Lodging tax details.
    pub lodging_tax_note: Option<String>,
    /// The state's tax office.
    pub official_source: Option<String>,
    /// Largest cities.
    pub top_cities: Vec<Value>,
    /// Required attribution text.
    pub attribution: String,
}

/// One rate area inside a ZIP code. `None` means the part does not apply.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct ZipSalesTaxRate {
    /// Combined rate in percent.
    pub combined_rate_pct: f64,
    /// State part in percent.
    pub state_rate_pct: f64,
    /// County part in percent.
    pub county_rate_pct: Option<f64>,
    /// City part in percent.
    pub city_rate_pct: Option<f64>,
    /// Special district part in percent.
    pub special_rate_pct: Option<f64>,
    /// Illinois only: all local taxes together.
    pub local_rate_pct: Option<f64>,
    /// The tax area.
    pub jurisdiction: String,
    /// Part of the ZIP (0 to 1) at this rate.
    pub share: Option<f64>,
}

/// The combined state and local sales tax for a US ZIP code.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct ZipSalesTax {
    /// The ZIP code.
    pub zip: String,
    /// State name.
    pub state: String,
    /// Two-letter state code.
    pub state_code: String,
    /// The rate for most of the ZIP (largest share), in percent.
    pub rate_pct: f64,
    /// The state's official rate for the 5-digit ZIP, when published.
    pub zip5_rate_pct: Option<f64>,
    /// Each rate area.
    pub rates: Vec<ZipSalesTaxRate>,
    /// True when parts of the ZIP have different rates.
    pub mixed: bool,
    /// True when local taxes are in the rate.
    pub local_taxes_included: bool,
    /// `address`, `zip_plus_4`, `zip`, `estimate`, `estimate_partial`,
    /// `statewide` or `state_only`.
    pub accuracy: String,
    /// How the rate was found.
    pub accuracy_note: String,
    /// `state_only` answers: the state's average combined rate.
    pub avg_combined_sales_tax_pct: Option<f64>,
    /// Date of the rates.
    pub rates_as_of: String,
    /// What the rate covers.
    pub note: String,
    /// Official source files.
    pub sources: Vec<String>,
    /// Required attribution text.
    pub attribution: String,
}

// ---------------------------------------------------------------------------
// VAT, GST and sales tax rates by country
// ---------------------------------------------------------------------------

/// One country in a [`TaxRateIndex`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct TaxRateCountry {
    /// Two-letter country code.
    pub code: String,
    /// Country name.
    pub name: String,
    /// `VAT`, `GST`, `GST/HST` and so on.
    pub tax_name: String,
    /// Standard rate in percent; `None` with no national rate.
    pub standard_rate: Option<f64>,
    /// True when provinces or states have their own rates.
    pub has_subdivisions: bool,
}

/// Every country with its standard VAT, GST or sales tax rate.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct TaxRateIndex {
    /// Date the rates were read.
    pub read_on: String,
    /// Number of countries.
    pub count: u32,
    /// Required attribution text.
    pub attribution: String,
    /// The countries.
    pub countries: Vec<TaxRateCountry>,
}

/// A reduced or higher rate and what it applies to.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct TaxRateItem {
    /// Rate in percent.
    pub rate: f64,
    /// What the rate applies to.
    pub applies_to: Option<String>,
}

/// One part of a combined rate, for example GST 5 and QST 9.975.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct TaxRatePart {
    /// Tax name.
    pub name: String,
    /// Rate in percent.
    pub rate: f64,
}

/// The rate for one province or state.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct RegionTaxRate {
    /// Country code, on single region answers.
    pub country: Option<String>,
    /// Region code, for example `QC`.
    pub code: String,
    /// Region name.
    pub name: String,
    /// Combined rate in percent.
    pub combined_rate: f64,
    /// The parts of the combined rate.
    pub parts: Vec<TaxRatePart>,
    /// US only: population-weighted average with local taxes.
    pub avg_combined_rate: Option<f64>,
    /// Tax number label for this region.
    pub registration_number_label: Option<String>,
}

/// A coming rate change that is already in law.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct TaxRateChange {
    /// When it starts.
    pub date: String,
    /// What changes.
    pub change: String,
    /// The official source.
    pub source_url: Option<String>,
}

/// The VAT, GST or sales tax rates of one country.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct CountryTaxRates {
    /// Two-letter country code.
    pub code: String,
    /// Country name.
    pub name: String,
    /// `VAT`, `GST`, `GST/HST` and so on.
    pub tax_name: String,
    /// Currency code.
    pub currency: Option<String>,
    /// Standard rate in percent; `None` with no national rate (US).
    pub standard_rate: Option<f64>,
    /// Reduced rates.
    pub reduced_rates: Vec<TaxRateItem>,
    /// Higher rates.
    pub higher_rates: Vec<TaxRateItem>,
    /// True when a 0% rate exists.
    pub zero_rate: bool,
    /// True when provinces or states have their own rates.
    pub has_subdivisions: bool,
    /// Provinces or states with their rates.
    pub subdivisions: Vec<RegionTaxRate>,
    /// Name of the tax number.
    pub registration_number_label: Option<String>,
    /// Format of the tax number.
    pub registration_number_format: Option<String>,
    /// Coming changes already in law.
    pub upcoming: Vec<TaxRateChange>,
    /// False when the rate could not be confirmed with the tax office.
    pub verified: bool,
    /// Official sources.
    pub sources: Vec<String>,
    /// Date the rates were checked.
    pub checked_on: String,
    /// Required attribution text.
    pub attribution: String,
}

/// One failed or warned rule in an e-invoice check.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct EInvoiceIssue {
    /// Rule ID, for example `BR-CO-15`.
    pub rule: Option<String>,
    /// What is wrong.
    pub message: String,
    /// XPath of the element.
    pub location: Option<String>,
    /// The input field at fault.
    pub field: Option<String>,
}
