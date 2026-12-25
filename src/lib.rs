//! Receipt maker and invoice generator API client for
//! [ReceiptEdit](https://receiptedit.com/receipt-maker).
//!
//! ReceiptEdit is a free receipt maker and invoice generator. This crate is
//! its official Rust client for the public API:
//!
//! - Make receipts and invoices (also quotes, estimates, credit notes and
//!   more) as PDF or PNG files, or as 24-hour download links. Needs a free
//!   key from <https://receiptedit.com/account/developer>.
//! - Work out receipt and invoice totals for free.
//! - Look up 2026 US sales tax by ZIP code or state, and VAT, GST and sales
//!   tax rates by country. No key needed.
//! - List receipt and invoice layouts, document types and languages.
//!
//! The client is blocking (built on `ureq`) and retries `503 BUSY`,
//! `429 RATE_LIMITED` and `409 IDEMPOTENCY_IN_PROGRESS` up to 2 times,
//! waiting as long as `Retry-After` says. Every document call sends one
//! `Idempotency-Key` on every attempt, so a retry never makes a second document.
//!
//! # Sales tax by ZIP code (no key)
//!
//! ```no_run
//! let client = receiptedit::Client::new();
//! let tax = client.sales_tax().zip("98101")?;
//! println!("Seattle {}: {}%", tax.zip, tax.rate_pct);
//! # Ok::<(), receiptedit::Error>(())
//! ```
//!
//! # Make a receipt
//!
//! ```no_run
//! use receiptedit::{Client, Item, Party, ReceiptRequest};
//!
//! let client = Client::builder().api_key("re_live_your_key").build();
//! let doc = client.receipts().create(&ReceiptRequest {
//!     seller: Party {
//!         name: Some("Corner Cafe".into()),
//!         address: Some("88 Pike Street\nSeattle, WA 98101".into()),
//!         ..Default::default()
//!     },
//!     items: vec![Item::new("Latte", 2.0, 4.50), Item::new("Bagel", 1.0, 3.25)],
//!     tax_rate: Some(10.25),
//!     payment_method: Some("Card".into()),
//!     ..Default::default()
//! })?;
//! std::fs::write("receipt.pdf", &doc.data).expect("write file");
//! # Ok::<(), receiptedit::Error>(())
//! ```
//!
//! # Errors
//!
//! Every call returns [`Error`] with the HTTP status, the API code, the
//! field at fault and, for e-invoices, the failed rules (`details()`).
//!
//! ```no_run
//! use receiptedit::{codes, Client};
//!
//! match Client::new().sales_tax().zip("00000") {
//!     Err(e) if e.code() == codes::ZIP_NOT_FOUND => println!("unknown ZIP"),
//!     Err(e) => println!("{e}"),
//!     Ok(tax) => println!("{}%", tax.rate_pct),
//! }
//! ```
//!
//! Links: [receipt maker](https://receiptedit.com/receipt-maker),
//! [invoice generator](https://receiptedit.com/invoice-generator),
//! [API docs](https://receiptedit.com/developers).

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod client;
mod error;
mod services;
pub mod types;

pub use client::{Client, ClientBuilder, DEFAULT_BASE_URL, VERSION};
pub use error::{codes, Error};
pub use services::{CreateOptions, Documents, SalesTax, TaxRates};
pub use types::*;

#[doc = include_str!("../README.md")]
#[cfg(doctest)]
pub struct ReadmeDoctests;
