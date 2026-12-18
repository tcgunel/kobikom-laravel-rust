use laravel::crypt;
use laravel::sms::{self, Message};

use crate::client::{Outgoing, Sent, client};
use crate::config::KobikomConfig;
use crate::job::SendKobikomSms;
use crate::message::normalize_number;

/// Start a text message to this number.
///
/// ```ignore
/// kobikom_laravel::to("+905551234567").queue("Ödemeniz alındı.").await?;
/// kobikom_laravel::to("+905551234567").otp().send("Kodunuz: 913642").await?;
/// ```
///
/// Without `KOBIKOM_USERNAME` and `KOBIKOM_PASSWORD`, the message goes to `laravel::sms`
/// instead, so development logs it and `laravel::sms::fake()` records it in tests.
pub fn to(number: impl Into<String>) -> PendingSms {
    PendingSms {
        to: number.into(),
        from: None,
        otp: false,
    }
}

/// A message being put together; [`send`](Self::send) or [`queue`](Self::queue) sends it.
#[derive(Debug, Clone)]
#[must_use]
pub struct PendingSms {
    to: String,
    from: Option<String>,
    otp: bool,
}

impl PendingSms {
    /// Send under this approved header instead of `KOBIKOM_FROM`.
    pub fn from(mut self, header: impl Into<String>) -> Self {
        self.from = Some(header.into());
        self
    }

    /// Mark the message as a one-time code. With `KOBIKOM_OTP=true` it goes through the OTP
    /// gateway; otherwise it goes out as an ordinary informational message.
    pub fn otp(mut self) -> Self {
        self.otp = true;
        self
    }

    /// Send now, and return once Kobikom accepts the message.
    ///
    /// # Errors
    ///
    /// Fails for a number Kobikom can't take, when Kobikom can't be reached, and with an
    /// [`ApiError`](crate::ApiError) in the source chain when Kobikom refuses the message.
    pub async fn send(self, text: impl Into<String>) -> laravel::Result<Sent> {
        let text = text.into();
        let config = laravel::config().section::<KobikomConfig>().clone();
        if !config.is_configured() {
            sms::to(self.to.as_str()).send(self.fallback(text)).await?;
            return Ok(Sent { package_id: None });
        }

        let outgoing = self.outgoing(&config, text, laravel::str::uuid().to_string())?;
        client().send(&outgoing).await
    }

    /// Send from a queue worker, retrying while Kobikom is unreachable. The text is held
    /// encrypted with the application key, so one-time codes may be queued.
    ///
    /// # Errors
    ///
    /// Fails for a number Kobikom can't take, or when the job can't be queued.
    pub async fn queue(self, text: impl Into<String>) -> laravel::Result<()> {
        let text = text.into();
        let config = laravel::config().section::<KobikomConfig>().clone();
        if !config.is_configured() {
            sms::to(self.to.as_str()).queue(self.fallback(text)).await?;
            return Ok(());
        }

        let outgoing = self.outgoing(&config, text, laravel::str::uuid().to_string())?;
        SendKobikomSms {
            to: outgoing.to,
            from: outgoing.from,
            text: crypt::encrypt_string(&outgoing.text)?,
            otp: outgoing.otp,
            custom_id: outgoing.custom_id.unwrap_or_default(),
        }
        .dispatch()
        .await?;

        Ok(())
    }

    fn outgoing(self, config: &KobikomConfig, text: String, custom_id: String) -> laravel::Result<Outgoing> {
        let from = self
            .from
            .filter(|from| !from.is_empty())
            .or_else(|| Some(config.from.clone()).filter(|from| !from.is_empty()))
            .or_else(|| laravel::config().sms.from.clone())
            .unwrap_or_default();

        Ok(Outgoing {
            to: normalize_number(&self.to)?,
            from,
            text,
            otp: self.otp && config.otp,
            custom_id: Some(custom_id),
        })
    }

    fn fallback(&self, text: String) -> Message {
        match &self.from {
            Some(from) => Message::new(text).from(from.clone()),
            None => Message::new(text),
        }
    }
}
