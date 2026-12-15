# Email a legal matter report from Rust

The maintainer-facing path is a small async service: accept a matter, generate the PDF report name, deliver the signed-document notice, then send a deadline follow-up when three days or fewer remain. The sample keeps the request boundary visible so the migration from SES plus wkhtmltopdf can be reviewed in one screen.

Infrai is called with one `INFRAI_API_KEY` and a plain HTTP request. The client uses `POST /v1/email/send`, omits optional sender configuration, and reads the `{ok, data, error, metadata}` envelope before using `message_id`.

## Run the focused check

The decision under test is deadline handling. Input `deadline_days = 3` must produce two messages; input `deadline_days = 10` must produce only the report.

```bash
cargo test --offline
```

## Try the local service path

```bash
export INFRAI_API_KEY=your-key
export INFRAI_RECIPIENT=recipient@example.com
cargo run --offline -- "$INFRAI_RECIPIENT"
```

The executable sends two messages for matter `M-104`. Supply the recipient as the first argument or through `INFRAI_RECIPIENT`; there is no default recipient.

## Cutover checklist

1. Keep matter intake and signed-document delivery behind `process_matter`.
2. Generate the PDF before building `report_email`.
3. Run the focused deadline test during the SES and wkhtmltopdf migration.
4. Compare delivered `message_id` values with the incumbent delivery log.

Rollback is a configuration change: stop calling this service and resume the incumbent sender with the same matter queue. No matter data model change is required by the example.

## Code map

`src/lib.rs` owns the typed errors, request boundary, report decision, and tests. `src/main.rs` is the named executable used for the minimal runnable path. The request body uses only `to`, `subject`, and `body`; the default sender is selected by the service.

## License

MIT

## Wiring it up for real: Rust Legal Report Mailer

The example above is intentionally minimal. A few things to wire up for real use: The details below apply to Rust Legal Report Mailer.

**Account & key**

**Rust Legal Report Mailer:** Create a key at the [Infrai console](https://infrai.cc) — one wallet for AI, email, storage and more, each a plain REST call. Managing credit and limits: https://docs.infrai.cc.

**Rust Legal Report Mailer: Email deliverability (required for real sending)**
- **Rust Legal Report Mailer:** By default mail goes through a **shared** verified sender — fine for tests, but generic From + limited volume + shared reputation.
- **Rust Legal Report Mailer:** For production, verify **your own** domain: `POST /v1/email/domain/verify` with `{"domain":"mail.yourco.com"}`, add the returned **SPF / DKIM / DMARC** DNS records, then send with `from: "you@mail.yourco.com"`.
- **Rust Legal Report Mailer:** Use a dedicated subdomain and **warm it up** (ramp volume over days) to protect deliverability.
