//! Live tests against the real API. They only call free, no-key endpoints
//! and make no documents. Run them with:
//!
//! ```sh
//! RECEIPTEDIT_LIVE=1 cargo test --test live -- --test-threads=1
//! ```
//!
//! RECEIPTEDIT_BASE_URL changes the host (default https://receiptedit.com).
//! The document test also needs RECEIPTEDIT_TEST_KEY and is skipped without it.

use std::thread::sleep;
use std::time::Duration;

use receiptedit::{codes, Client, Item, Party, ReceiptRequest};

fn live() -> Option<Client> {
    if std::env::var("RECEIPTEDIT_LIVE").as_deref() != Ok("1") {
        eprintln!("skipped: set RECEIPTEDIT_LIVE=1 to call the real API");
        return None;
    }
    let base = std::env::var("RECEIPTEDIT_BASE_URL")
        .unwrap_or_else(|_| receiptedit::DEFAULT_BASE_URL.to_string());
    Some(
        Client::builder()
            .api_key("")
            .base_url(base)
            .user_agent("receiptedit-rust-live-test")
            .max_retry_delay(Duration::from_secs(20))
            .build(),
    )
}

fn pause() {
    sleep(Duration::from_millis(1500));
}

fn cafe() -> ReceiptRequest {
    ReceiptRequest {
        seller: Party {
            name: Some("Corner Cafe".into()),
            ..Default::default()
        },
        items: vec![Item::new("Latte", 2.0, 4.5)],
        tax_rate: Some(10.25),
        ..Default::default()
    }
}

#[test]
fn live_sales_tax_zip_98101() {
    let Some(c) = live() else { return };
    let tax = c.sales_tax().zip("98101").unwrap();
    assert_eq!(tax.zip, "98101");
    assert_eq!(tax.state_code, "WA");
    assert!(tax.rate_pct > 6.5, "Seattle rate {}", tax.rate_pct);
    assert!(!tax.rates.is_empty());
    pause();
    let err = c.sales_tax().zip("00000").unwrap_err();
    assert_eq!(err.code(), codes::ZIP_NOT_FOUND);
    assert_eq!(err.status(), 404);
    pause();
}

#[test]
fn live_sales_tax_state() {
    let Some(c) = live() else { return };
    let ny = c.sales_tax().state("New York").unwrap();
    assert_eq!(ny.slug, "new-york");
    assert_eq!(ny.state_code, "NY");
    pause();
    let tx = c.sales_tax().state("TX").unwrap();
    assert_eq!(tx.state, "Texas");
    assert_eq!(tx.state_sales_tax_pct, 6.25);
    pause();
    let err = c.sales_tax().state("Atlantis").unwrap_err();
    assert_eq!(err.code(), codes::STATE_NOT_FOUND);
    pause();
}

#[test]
fn live_layouts() {
    let Some(c) = live() else { return };
    let layouts = c.layouts().unwrap();
    assert!(layouts.receipt.iter().any(|l| l.id == "thermal"));
    assert!(layouts.invoice.iter().any(|l| l.id == "classic"));
    assert!(layouts.languages.iter().any(|l| l.code == "en"));
    pause();
}

#[test]
fn live_totals() {
    let Some(c) = live() else { return };
    let totals = c.receipts().totals(&cafe()).unwrap();
    assert_eq!(totals.totals.subtotal, 9.0);
    assert_eq!(totals.totals.tax, 0.92);
    assert_eq!(totals.totals.total, 9.92);
    pause();
}

#[test]
fn live_tax_rates() {
    let Some(c) = live() else { return };
    let ca = c.tax_rates().country("CA").unwrap();
    assert_eq!(ca.tax_name, "GST/HST");
    assert_eq!(ca.standard_rate, Some(5.0));
    pause();
    let qc = c.tax_rates().region("CA", "QC").unwrap();
    assert_eq!(qc.combined_rate, 14.975);
    pause();
}

#[test]
fn live_create_receipt_with_test_key() {
    let Some(_) = live() else { return };
    let Ok(key) = std::env::var("RECEIPTEDIT_TEST_KEY") else {
        eprintln!("skipped: set RECEIPTEDIT_TEST_KEY to make a real receipt");
        return;
    };
    let base = std::env::var("RECEIPTEDIT_BASE_URL")
        .unwrap_or_else(|_| receiptedit::DEFAULT_BASE_URL.to_string());
    let c = Client::builder().api_key(key).base_url(base).build();
    let doc = c.receipts().create(&cafe()).unwrap();
    assert!(doc.data.starts_with(b"%PDF"));
}
