# Changelog

## 1.0.0 - 2026-12-25

First release.

- Receipts and invoices as file bytes (`create`) or a 24-hour download link (`create_link`), with your own or an automatic `Idempotency-Key`.
- Free receipt and invoice totals, with the same input checks as document calls.
- Receipt and invoice layouts, document types and languages.
- US sales tax by ZIP code and by state (slug, name or code), with `ZIP_NOT_FOUND` and `STATE_NOT_FOUND` errors.
- VAT, GST and sales tax rates by country and by province or state.
- Retries on `503 BUSY`, `429 RATE_LIMITED` and `409 IDEMPOTENCY_IN_PROGRESS`, honoring `Retry-After`, up to 2 times.
- `Error` with status, code, field and failed e-invoice rules.
