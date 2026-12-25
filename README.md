# receiptedit

ReceiptEdit is a free receipt maker and invoice generator. This is its official Rust client.

[![crates.io](https://img.shields.io/crates/v/receiptedit.svg)](https://crates.io/crates/receiptedit)
[![docs.rs](https://docs.rs/receiptedit/badge.svg)](https://docs.rs/receiptedit)

With the [ReceiptEdit API](https://receiptedit.com/developers) you can:

- Make receipts (also donation and rent receipts) as PDF or PNG.
- Make invoices, quotes, estimates, proforma invoices, credit notes, purchase orders and packing slips.
- Work out receipt and invoice totals for free.
- Look up 2026 US sales tax by ZIP code or state, and VAT, GST and sales tax rates by country. No key needed.

Blocking client built on `ureq`, `serde` types, Rust 1.85 or newer.

## Install

```sh
cargo add receiptedit
```

or in `Cargo.toml`:

```toml
[dependencies]
receiptedit = "1"
```

## Sales tax by ZIP code (no key)

```rust,no_run
fn main() -> Result<(), receiptedit::Error> {
    let client = receiptedit::Client::new();
    let tax = client.sales_tax().zip("98101")?;
    println!("{} {}: {}%", tax.zip, tax.state_code, tax.rate_pct); // 98101 WA: 10.55%

    let texas = client.sales_tax().state("TX")?;
    println!("{} state rate: {}%", texas.state, texas.state_sales_tax_pct);

    let quebec = client.tax_rates().region("CA", "QC")?;
    println!("Quebec GST + QST: {}%", quebec.combined_rate);
    Ok(())
}
```

Sales tax data is free for any use with a visible link to ReceiptEdit (https://receiptedit.com).

## Make a receipt

Making documents needs a free key from https://receiptedit.com/account/developer. Pass it to the builder or set `RECEIPTEDIT_API_KEY`.

```rust,no_run
use receiptedit::{Client, Item, Party, ReceiptRequest};

fn main() -> Result<(), receiptedit::Error> {
    let client = Client::builder().api_key("re_live_your_key").build();

    let receipt = ReceiptRequest {
        seller: Party {
            name: Some("Corner Cafe".into()),
            address: Some("88 Pike Street\nSeattle, WA 98101".into()),
            ..Default::default()
        },
        items: vec![Item::new("Latte", 2.0, 4.50), Item::new("Bagel", 1.0, 3.25)],
        tax_rate: Some(10.25),
        payment_method: Some("Card".into()),
        ..Default::default()
    };

    // Free check of the totals first (no key, not counted).
    let totals = client.receipts().totals(&receipt)?;
    println!("total {}", totals.totals.total);

    // The PDF itself.
    let doc = client.receipts().create(&receipt)?;
    std::fs::write("receipt.pdf", &doc.data).unwrap();

    // Or a download link that works for 24 hours.
    let link = client.receipts().create_link(&receipt)?;
    println!("{}", link.download_url);
    Ok(())
}
```

Invoices work the same way with `client.invoices()` and `InvoiceRequest`. Any field this crate does not name (for example `einvoice`) goes in the `extra` map, or pass a `serde_json::json!({...})` body.

## Errors and retries

Every call returns `receiptedit::Error` with `status()`, `code()`, `message()`, `field()` and `details()`. Unknown ZIP codes and states give `ZIP_NOT_FOUND` and `STATE_NOT_FOUND`.

```rust,no_run
use receiptedit::codes;

fn main() {
    match receiptedit::Client::new().sales_tax().zip("00000") {
        Err(e) if e.code() == codes::ZIP_NOT_FOUND => println!("unknown ZIP"),
        Err(e) => println!("{e}"),
        Ok(tax) => println!("{}%", tax.rate_pct),
    }
}
```

The client retries `503 BUSY`, `429 RATE_LIMITED` and `409 IDEMPOTENCY_IN_PROGRESS` up to 2 times, waiting as long as `Retry-After` says. Every document call sends one `Idempotency-Key` (yours via `create_with`, or a random UUID) on every attempt, so a retry never makes a second document. The monthly limit and input errors are not retried.

## Tests

```sh
cargo test                                                   # unit and mock server tests, no network
RECEIPTEDIT_LIVE=1 cargo test --test live -- --test-threads=1  # free no-key endpoints on receiptedit.com
```

## Links

- Receipt maker: https://receiptedit.com/receipt-maker
- Invoice generator: https://receiptedit.com/invoice-generator
- API docs: https://receiptedit.com/developers
- OpenAPI spec: https://receiptedit.com/api/v1/openapi.json

## License

MIT. Copyright ReceiptEdit.
