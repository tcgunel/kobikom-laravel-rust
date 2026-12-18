use std::fmt;

use laravel::config::Section;
use laravel::time::ExactDuration;

/// Kobikom's SMS Node API, the one smsportal.kobikom.com.tr accounts use.
pub const DEFAULT_ENDPOINT: &str = "https://smsportal.kobikom.com.tr:9588";

/// The `kobikom` configuration section, read from the environment.
///
/// Override a field in `src/app.rs` with `config.section_mut::<KobikomConfig>().timeout = ...`.
#[derive(Clone, Section)]
pub struct KobikomConfig {
    /// The panel's user name, such as the account's email address.
    #[env("KOBIKOM_USERNAME", default = "")]
    pub username: String,
    /// The panel's **API şifresi**.
    #[env("KOBIKOM_PASSWORD", default = "")]
    pub password: String,
    /// The approved sender header (başlık) messages go out under, exactly as the panel lists
    /// it, such as `ACME`. Empty falls back to `SMS_FROM`.
    #[env("KOBIKOM_FROM", default = "")]
    pub from: String,
    /// Send one-time codes through `/sms/create-otp`. Only accounts with an OTP gateway may;
    /// without one, codes go out as ordinary informational messages.
    #[env("KOBIKOM_OTP", default = false)]
    pub otp: bool,
    /// The package label Kobikom's reports show for each send, 5 to 50 characters. Recipients
    /// don't see it.
    #[env("KOBIKOM_TITLE", default = "Laravel SMS")]
    pub title: String,
    /// The Kobikom API requests go to.
    #[env("KOBIKOM_ENDPOINT", default = "https://smsportal.kobikom.com.tr:9588")]
    pub endpoint: String,
    /// How long one request may take.
    #[env("KOBIKOM_TIMEOUT", seconds, default = 15)]
    pub timeout: ExactDuration,
}

impl KobikomConfig {
    /// Whether credentials are set. Without them, messages go to `laravel::sms` instead.
    #[must_use]
    pub fn is_configured(&self) -> bool {
        !self.username.is_empty() && !self.password.is_empty()
    }
}

impl fmt::Debug for KobikomConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KobikomConfig")
            .field("username", &self.username)
            .field("password", &redacted(&self.password))
            .field("from", &self.from)
            .field("otp", &self.otp)
            .field("title", &self.title)
            .field("endpoint", &self.endpoint)
            .field("timeout", &self.timeout)
            .finish()
    }
}

pub(crate) const fn redacted(secret: &str) -> &'static str {
    if secret.is_empty() { "<unset>" } else { "<redacted>" }
}
