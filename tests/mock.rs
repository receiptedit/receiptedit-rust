//! Tests against a local mock HTTP server. No network, no key.

mod support;

use std::time::Duration;

use receiptedit::{codes, Client, CreateOptions, InvoiceRequest, Item, Party, ReceiptRequest};
use serde_json::json;
use support::{json as canned, Canned, MockServer};

fn client(url: &str) -> Client {
    Client::builder()
        .api_key("re_live_test_key")
        .base_url(url)
        .max_retry_delay(Duration::from_secs(5))
        .build()
}

fn keyless(url: &str) -> Client {
    Client::builder().api_key("").base_url(url).build()
}

fn receipt() -> ReceiptRequest {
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

const ZIP_98101: &str = r#"{"zip":"98101","state":"Washington","state_code":"WA","rate_pct":10.55,"zip5_rate_pct":10.55,"rates":[{"combined_rate_pct":10.55,"state_rate_pct":6.5,"county_rate_pct":null,"city_rate_pct":4.05,"special_rate_pct":null,"jurisdiction":"SEATTLE","share":1}],"mixed":false,"local_taxes_included":true,"accuracy":"zip_plus_4","rates_as_of":"2026-12-19","attribution":"Data by ReceiptEdit (https://receiptedit.com)."}"#;

const TOTALS: &str = r#"{"document_type":"receipt","currency":"USD","totals":{"subtotal":9,"tax":0.92,"taxes":[{"label":"Tax","rate":10.25,"amount":0.92,"taxable_amount":9}],"total":9.92,"amount_paid":9.92,"balance_due":0},"lines":[{"description":"Latte","quantity":2,"unit_price":4.5,"amount":9,"taxes":[{"label":"Tax","rate":10.25}]}]}"#;

fn pdf() -> Canned {
    Canned {
        status: 200,
        headers: vec![
            ("Content-Type".into(), "application/pdf".into()),
            (
                "Content-Disposition".into(),
                "attachment; filename=\"receipt-R-1.pdf\"".into(),
            ),
            ("X-ReceiptEdit-Document-Id".into(), "doc_123".into()),
            ("X-ReceiptEdit-Total".into(), "9.92 USD".into()),
            ("X-RateLimit-Remaining-Month".into(), "299".into()),
        ],
        body: b"%PDF-1.7 test".to_vec(),
    }
}

#[test]
fn zip_lookup_is_a_keyless_get() {
    let server = MockServer::start(vec![canned(200, ZIP_98101)]);
    let tax = client(&server.url).sales_tax().zip(" 98101 ").unwrap();
    assert_eq!(tax.state_code, "WA");
    assert_eq!(tax.rate_pct, 10.55);
    assert_eq!(tax.rates[0].city_rate_pct, Some(4.05));
    assert_eq!(tax.rates[0].county_rate_pct, None);

    let reqs = server.finish();
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].method, "GET");
    assert_eq!(reqs[0].path, "/api/v1/sales-tax/zip/98101");
    assert_eq!(
        reqs[0].header("authorization"),
        None,
        "no key on free calls"
    );
    assert!(reqs[0]
        .header("accept")
        .unwrap()
        .contains("application/json"));
    assert!(reqs[0]
        .header("user-agent")
        .unwrap()
        .starts_with("receiptedit-rust/1.0.0"));
}

#[test]
fn zip_plus_four_and_bad_zips() {
    let server = MockServer::start(vec![canned(200, ZIP_98101)]);
    let c = client(&server.url);
    c.sales_tax().zip("98101-2034").unwrap();
    assert_eq!(server.finish()[0].path, "/api/v1/sales-tax/zip/98101-2034");

    for bad in ["9810", "ABCDE", "98101-20"] {
        let err = c.sales_tax().zip(bad).unwrap_err();
        assert_eq!(err.code(), codes::INVALID_INPUT);
        assert_eq!(err.field(), Some("zip"));
        assert_eq!(err.status(), 0);
    }
}

#[test]
fn zip_not_found_maps_to_code() {
    let server = MockServer::start(vec![canned(
        404,
        r#"{"error":"zip_not_found","message":"Send a 5-digit US ZIP code, like 98101 or 98101-2034.","docs":"https://receiptedit.com/developers#zip-sales-tax"}"#,
    )]);
    let err = client(&server.url).sales_tax().zip("00000").unwrap_err();
    assert_eq!(err.status(), 404);
    assert_eq!(err.code(), codes::ZIP_NOT_FOUND);
    assert!(err.is_not_found());
    assert!(err.message().starts_with("Send a 5-digit"));
    assert_eq!(server.finish().len(), 1, "404 is not retried");
}

#[test]
fn state_lookup_slugs_names_and_maps_not_found() {
    let server = MockServer::start(vec![
        canned(
            200,
            r#"{"state":"New York","state_code":"NY","slug":"new-york","state_sales_tax_pct":4,"avg_combined_sales_tax_pct":8.53,"top_cities":["New York City"]}"#,
        ),
        canned(
            404,
            r#"{"error":"state_not_found","message":"Unknown state slug 'atlantis'.","valid_slugs":["alabama"]}"#,
        ),
    ]);
    let c = client(&server.url);
    let ny = c.sales_tax().state("New York").unwrap();
    assert_eq!(ny.state_code, "NY");
    assert_eq!(ny.state_sales_tax_pct, 4.0);
    let err = c.sales_tax().state("Atlantis").unwrap_err();
    assert_eq!(err.code(), codes::STATE_NOT_FOUND);
    let reqs = server.finish();
    assert_eq!(reqs[0].path, "/api/v1/sales-tax/new-york");
    assert_eq!(reqs[1].path, "/api/v1/sales-tax/atlantis");

    let err = c.sales_tax().state("  ").unwrap_err();
    assert_eq!(err.field(), Some("state"));
}

#[test]
fn tax_rates_country_and_region() {
    let server = MockServer::start(vec![
        canned(
            200,
            r#"{"code":"CA","name":"Canada","tax_name":"GST/HST","standard_rate":5,"has_subdivisions":true,"subdivisions":[{"code":"QC","name":"Quebec","combined_rate":14.975,"parts":[{"name":"GST","rate":5},{"name":"QST","rate":9.975}]}],"verified":true}"#,
        ),
        canned(
            200,
            r#"{"country":"CA","code":"QC","name":"Quebec","combined_rate":14.975,"parts":[{"name":"GST","rate":5},{"name":"QST","rate":9.975}]}"#,
        ),
        canned(
            404,
            r#"{"error":{"code":"NOT_FOUND","message":"Send a two-letter country code, like GB, DE or CA."}}"#,
        ),
        canned(
            200,
            r#"{"count":1,"countries":[{"code":"DE","name":"Germany","tax_name":"VAT","standard_rate":19,"has_subdivisions":false}]}"#,
        ),
    ]);
    let c = client(&server.url);
    let ca = c.tax_rates().country("ca").unwrap();
    assert_eq!(ca.standard_rate, Some(5.0));
    assert_eq!(ca.subdivisions[0].parts[1].name, "QST");
    let qc = c.tax_rates().region("CA", "Prince Edward Island").unwrap();
    assert_eq!(qc.combined_rate, 14.975);
    let err = c.tax_rates().country("ZZ").unwrap_err();
    assert_eq!(err.code(), codes::NOT_FOUND);
    assert!(err.is_not_found());
    let all = c.tax_rates().list().unwrap();
    assert_eq!(all.countries[0].standard_rate, Some(19.0));

    let reqs = server.finish();
    assert_eq!(reqs[0].path, "/api/v1/tax-rates/CA");
    assert_eq!(
        reqs[1].path,
        "/api/v1/tax-rates/CA/Prince%20Edward%20Island"
    );
    assert_eq!(reqs[2].path, "/api/v1/tax-rates/ZZ");
    assert_eq!(reqs[3].path, "/api/v1/tax-rates");

    assert_eq!(
        c.tax_rates().country("Canada").unwrap_err().code(),
        codes::INVALID_INPUT
    );
}

#[test]
fn layouts_decode() {
    let server = MockServer::start(vec![canned(
        200,
        r#"{"invoice":[{"id":"classic","name":"Classic invoice","description":"x"}],"receipt":[{"id":"thermal","name":"Thermal receipt","description":"y"}],"document_types":{"invoice":["invoice","quote"],"receipt":["receipt"]},"languages":[{"code":"en","name":"English"}],"new_field":true}"#,
    )]);
    let layouts = keyless(&server.url).layouts().unwrap();
    assert_eq!(layouts.receipt[0].id, "thermal");
    assert_eq!(layouts.document_types.invoice, vec!["invoice", "quote"]);
    assert_eq!(server.finish()[0].path, "/api/v1/layouts");
}

#[test]
fn totals_posts_json_without_key_or_idempotency() {
    let server = MockServer::start(vec![canned(200, TOTALS)]);
    let totals = client(&server.url).receipts().totals(&receipt()).unwrap();
    assert_eq!(totals.totals.total, 9.92);
    assert_eq!(totals.lines[0].amount, 9.0);

    let req = &server.finish()[0];
    assert_eq!(req.method, "POST");
    assert_eq!(req.path, "/api/v1/receipts/totals");
    assert_eq!(req.header("content-type"), Some("application/json"));
    assert_eq!(req.header("authorization"), None);
    assert_eq!(req.header("idempotency-key"), None);
    let body = req.json();
    assert_eq!(body["seller"]["name"], "Corner Cafe");
    assert_eq!(body["items"][0]["unit_price"], 4.5);
    assert!(body.get("buyer").is_none(), "empty fields are left out");
    assert!(body.get("output").is_none());
}

#[test]
fn create_receipt_returns_file_and_headers() {
    let server = MockServer::start(vec![pdf()]);
    let doc = client(&server.url).receipts().create(&receipt()).unwrap();
    assert_eq!(doc.data, b"%PDF-1.7 test");
    assert_eq!(doc.content_type, "application/pdf");
    assert_eq!(doc.file_name.as_deref(), Some("receipt-R-1.pdf"));
    assert_eq!(doc.document_id.as_deref(), Some("doc_123"));
    assert_eq!(doc.total.as_deref(), Some("9.92 USD"));
    assert_eq!(doc.remaining_month, Some(299));
    assert!(!doc.replayed);

    let req = &server.finish()[0];
    assert_eq!(req.path, "/api/v1/receipts");
    assert_eq!(req.header("authorization"), Some("Bearer re_live_test_key"));
    assert_eq!(
        req.header("idempotency-key"),
        Some(doc.idempotency_key.as_str())
    );
    assert_eq!(doc.idempotency_key.len(), 36);
    assert_eq!(req.json()["output"], "file");
}

#[test]
fn create_invoice_link_with_json_body_and_own_key() {
    let server = MockServer::start(vec![canned(
        200,
        r#"{"document_id":"6f1c","download_url":"https://receiptedit.com/api/v1/documents/6f1c/file?t=x","expires_at":"2026-12-26T10:00:00Z","file_name":"invoice-INV-1.pdf","format":"pdf","totals":{"total":1380,"currency":"USD"},"remaining":298}"#,
    )
    .header("Idempotent-Replayed", "true")]);
    let body = json!({
        "number": "INV-1",
        "seller": {"name": "Northwind Studio"},
        "items": [{"description": "Website design", "quantity": 1, "unit_price": 1200}],
        "einvoice": {"format": "xrechnung", "buyer_reference": "991-01234-56"}
    });
    let link = client(&server.url)
        .invoices()
        .create_link_with(
            &body,
            &CreateOptions::default().idempotency_key("order-1042"),
        )
        .unwrap();
    assert_eq!(link.document_id, "6f1c");
    assert_eq!(link.remaining, Some(298));
    assert_eq!(link.totals.total, 1380.0);
    assert!(link.replayed);
    assert_eq!(link.idempotency_key, "order-1042");

    let req = &server.finish()[0];
    assert_eq!(req.path, "/api/v1/invoices");
    assert_eq!(req.header("idempotency-key"), Some("order-1042"));
    let sent = req.json();
    assert_eq!(sent["output"], "link");
    assert_eq!(sent["einvoice"]["format"], "xrechnung");
}

#[test]
fn create_needs_a_key_and_an_object_body() {
    let server = MockServer::start(vec![]);
    let err = keyless(&server.url)
        .receipts()
        .create(&receipt())
        .unwrap_err();
    assert_eq!(err.code(), codes::KEY_REQUIRED);
    assert_eq!(err.status(), 401);

    let err = client(&server.url)
        .invoices()
        .create(&json!([1, 2]))
        .unwrap_err();
    assert_eq!(err.code(), codes::INVALID_INPUT);
    assert_eq!(err.field(), Some("body"));
    assert!(server.finish().is_empty(), "nothing was sent");
}

#[test]
fn retries_busy_rate_limited_and_in_progress_with_one_idempotency_key() {
    let server = MockServer::start(vec![
        canned(
            503,
            r#"{"error":{"code":"BUSY","message":"Busy, try again."}}"#,
        )
        .header("Retry-After", "0"),
        canned(
            429,
            r#"{"error":{"code":"RATE_LIMITED","message":"10 a minute."}}"#,
        )
        .header("Retry-After", "0"),
        pdf(),
    ]);
    let c = client(&server.url);
    let doc = c.receipts().create(&receipt()).unwrap();
    assert_eq!(doc.content_type, "application/pdf");
    let reqs = server.finish();
    assert_eq!(reqs.len(), 3);
    let key = reqs[0].header("idempotency-key").unwrap().to_string();
    for r in &reqs {
        assert_eq!(r.header("idempotency-key"), Some(key.as_str()));
        assert_eq!(r.body, reqs[0].body);
    }
    assert_eq!(doc.idempotency_key, key);

    let server = MockServer::start(vec![
        canned(
            409,
            r#"{"error":{"code":"IDEMPOTENCY_IN_PROGRESS","message":"Still working."}}"#,
        )
        .header("Retry-After", "0"),
        pdf(),
    ]);
    client(&server.url)
        .invoices()
        .create_with(
            &InvoiceRequest {
                seller: Party {
                    name: Some("Northwind Studio".into()),
                    ..Default::default()
                },
                items: vec![Item::new("Design", 1.0, 100.0)],
                ..Default::default()
            },
            &CreateOptions::default().idempotency_key("inv-77"),
        )
        .unwrap();
    let reqs = server.finish();
    assert_eq!(reqs.len(), 2);
    assert!(reqs
        .iter()
        .all(|r| r.header("idempotency-key") == Some("inv-77")));
}

#[test]
fn stops_after_two_retries() {
    let busy =
        || canned(503, r#"{"error":{"code":"BUSY","message":"Busy."}}"#).header("Retry-After", "0");
    let server = MockServer::start(vec![busy(), busy(), busy()]);
    let err = client(&server.url)
        .receipts()
        .create(&receipt())
        .unwrap_err();
    assert_eq!(err.code(), codes::BUSY);
    assert_eq!(err.status(), 503);
    assert!(err.is_retryable());
    assert_eq!(server.finish().len(), 3, "first try plus 2 retries");
}

#[test]
fn does_not_retry_monthly_limit_input_errors_or_long_waits() {
    let server = MockServer::start(vec![
        canned(
            429,
            r#"{"error":{"code":"MONTHLY_LIMIT","message":"300 a month."}}"#,
        )
        .header("Retry-After", "0"),
        canned(
            422,
            r#"{"error":{"code":"EINVOICE_RULES_FAILED","message":"Rules failed.","field":"einvoice","details":[{"rule":"BR-DE-15","message":"Buyer reference missing","location":"/Invoice"}]}}"#,
        ),
        canned(
            429,
            r#"{"error":{"code":"RATE_LIMITED","message":"Wait."}}"#,
        )
        .header("Retry-After", "120"),
        Canned {
            status: 503,
            headers: vec![("Content-Type".into(), "text/html".into())],
            body: b"<html>Service Unavailable</html>".to_vec(),
        },
    ]);
    let c = client(&server.url);

    let err = c.receipts().create(&receipt()).unwrap_err();
    assert_eq!(err.code(), codes::MONTHLY_LIMIT);

    let err = c
        .invoices()
        .create(&json!({"seller": {"name": "X"}}))
        .unwrap_err();
    assert_eq!(err.code(), codes::EINVOICE_RULES_FAILED);
    assert_eq!(err.field(), Some("einvoice"));
    assert_eq!(err.details().len(), 1);
    assert_eq!(err.details()[0].rule.as_deref(), Some("BR-DE-15"));

    let err = c.receipts().create(&receipt()).unwrap_err();
    assert_eq!(err.code(), codes::RATE_LIMITED);
    assert_eq!(err.retry_after(), Some(Duration::from_secs(120)));

    let err = c.receipts().totals(&receipt()).unwrap_err();
    assert_eq!(err.code(), "HTTP_503");
    assert_eq!(err.body(), b"<html>Service Unavailable</html>");

    assert_eq!(server.finish().len(), 4, "one request each, no retries");
}

#[test]
fn bad_json_and_network_errors() {
    let server = MockServer::start(vec![canned(200, "not json")]);
    let err = keyless(&server.url).layouts().unwrap_err();
    assert_eq!(err.code(), codes::INVALID_RESPONSE);
    assert_eq!(err.status(), 200);
    server.finish();

    // A port with nothing listening.
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", closed.local_addr().unwrap());
    drop(closed);
    let c = Client::builder().base_url(url).max_retries(0).build();
    let err = c.sales_tax().zip("98101").unwrap_err();
    assert_eq!(err.code(), codes::NETWORK_ERROR);
    assert_eq!(err.status(), 0);
    assert!(std::error::Error::source(&err).is_some());
}
