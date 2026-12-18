use laravel::crypt;
use laravel::queue::{Attempt, Queueable, job};

use crate::client::{Failure, Outgoing, client};

/// One queued Kobikom message. Its `custom_id` stays the same on every attempt, so a retry
/// after a lost answer never texts the recipient twice.
#[derive(Queueable)]
pub struct SendKobikomSms {
    pub to: String,
    pub from: String,
    /// The text, encrypted with the application key.
    pub text: String,
    pub otp: bool,
    pub custom_id: String,
}

#[job(
    name = "kobikom.send",
    tries = 5,
    backoff = [10.seconds(), 1.minutes(), 5.minutes(), 15.minutes()],
    timeout = 30.seconds(),
)]
impl SendKobikomSms {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        let outgoing = Outgoing {
            to: self.to,
            from: self.from,
            text: crypt::decrypt_string(&self.text)?,
            otp: self.otp,
            custom_id: Some(self.custom_id).filter(|id| !id.is_empty()),
        };

        match client().deliver(&outgoing).await {
            Ok(_) => Ok(()),
            Err(Failure::Refused(error)) if !error.is_temporary() => {
                attempt.fail(laravel::Error::new(500, error));
                Ok(())
            }
            Err(failure) => Err(failure.into()),
        }
    }
}
