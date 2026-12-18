//! [Kobikom](https://www.kobikom.com.tr) SMS for [Laravel Rust](https://github.com/laravel/rust-framework),
//! through the SMS Node API that smsportal.kobikom.com.tr accounts use.
//!
//! Laravel Rust 0.2 has no way to add an SMS driver to `laravel::sms`, so this crate sends on
//! its own, with the same shape:
//!
//! ```ignore
//! kobikom_laravel::to("+905551234567").queue("Ödemeniz alındı.").await?;
//! kobikom_laravel::to("+905551234567").otp().send("Kodunuz: 913642").await?;
//! ```
//!
//! Without credentials every message is handed to `laravel::sms`, so development keeps logging
//! texts and `laravel::sms::fake()` keeps working in tests.
//!
//! - [`KobikomServiceProvider`] registers the `kobikom` config section and `kobikom:check`.
//! - [`KobikomClient`] calls the API directly, for the balance, sender headers and gateways.
//!
//! Requests go through the framework's HTTP client, so `laravel::http::client::fake()` answers
//! them in tests. The password is never logged and is redacted from `Debug` output.

mod client;
mod command;
mod config;
mod error;
mod job;
mod message;
mod pending;
mod provider;

pub use client::{Gateway, KobikomClient, Outgoing, Sender, Sent, client};
pub use config::{DEFAULT_ENDPOINT, KobikomConfig};
pub use error::ApiError;
pub use job::SendKobikomSms;
pub use message::{Encoding, normalize_number};
pub use pending::{PendingSms, to};
pub use provider::KobikomServiceProvider;
