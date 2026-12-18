# Kobikom SMS for Laravel Rust

Send text messages and one-time codes through [Kobikom](https://www.kobikom.com.tr)'s SMS Node API
(the API of `smsportal.kobikom.com.tr` accounts) from a
[Laravel Rust](https://github.com/laravel/rust-framework) application.

Laravel Rust 0.2 has no hook for adding a driver to `laravel::sms`, so this crate sends on its own
with the same shape. Without credentials it hands every message to `laravel::sms`, so development
keeps logging texts and `laravel::sms::fake()` keeps working in your tests.

## Installation

```toml
[dependencies]
kobikom-laravel = "0.1"
```

Register the provider in `src/app.rs`:

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(kobikom_laravel::KobikomServiceProvider);
    })
```

## Configuration

```env
KOBIKOM_USERNAME=you@example.com
KOBIKOM_PASSWORD=your-api-password     # the panel's "API şifresi"
KOBIKOM_FROM=ACME                      # an approved sender header (başlık), exactly as the panel shows it
KOBIKOM_OTP=false                      # true sends .otp() messages through /sms/create-otp
KOBIKOM_TITLE="Laravel SMS"            # optional; the package label in Kobikom's reports, 5–50 characters
KOBIKOM_ENDPOINT=https://smsportal.kobikom.com.tr:9588   # optional
KOBIKOM_TIMEOUT=15                     # optional; seconds per request
```

`KOBIKOM_FROM` falls back to `SMS_FROM`. Turn `KOBIKOM_OTP` on only when Kobikom has given the
account an OTP gateway; until then, `.otp()` messages go out as ordinary informational texts.

Check the setup against the live API, without sending anything:

```shell
laravel kobikom:check
```

It prints the credit left, the sender headers and whether an OTP route exists, and exits with `1`
when `KOBIKOM_FROM` isn't an approved header.

## Sending

```rust
// From a queue worker, retried while Kobikom is unreachable:
kobikom_laravel::to("+905551234567").queue("Ödemeniz alındı.").await?;

// Now, returning Kobikom's package id:
let sent = kobikom_laravel::to("0555 123 45 67").otp().send("Kodunuz: 913642").await?;

// Under another approved header:
kobikom_laravel::to("+905551234567").from("ACME DESTEK").queue("...").await?;
```

- Numbers may be written as `+90 555 123 45 67`, `0555…` or `555…`; they are sent as `905551234567`.
- The cheapest encoding is chosen per message: GSM 7-bit, the Turkish single-shift table (so `ğ ı İ ş`
  don't force Unicode) or UCS-2.
- Messages are sent as non-commercial (`commercial: false`), which is right for codes, reminders and
  receipts. Commercial messages need İYS settings on the account and aren't supported yet.
- A queued message is held encrypted with the application key, and every attempt carries the same
  `customID`, so a retry after a lost answer never texts the recipient twice.
- A refusal (an unapproved header, no credit, a wrong password) fails a queued message at once;
  outages and `ERR_CONCURRENT_REQUEST_LIMIT` are retried. Find `kobikom_laravel::ApiError` in the error's
  source chain to read Kobikom's code.

## The API client

```rust
let client = kobikom_laravel::client();
client.credit().await?;    // the credit left
client.senders().await?;   // sender headers and whether each is approved
client.gateways().await?;  // routes, and which carry one-time codes
```

## Testing

Without `KOBIKOM_USERNAME` and `KOBIKOM_PASSWORD` messages go to `laravel::sms`, so `sms::fake()`
records them. To test the Kobikom path itself, set the variables in the test and fake the API with
`laravel::http::client::fake()`; this crate's own tests do exactly that.

## License

MIT
