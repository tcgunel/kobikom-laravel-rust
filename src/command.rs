use laravel::console::{Console, command};

use crate::client::client;
use crate::config::KobikomConfig;

/// Check the Kobikom credentials: the credit left, the sender headers and whether an OTP route exists.
#[command("kobikom:check")]
pub async fn check(console: &mut Console) -> laravel::Result<u8> {
    let config = laravel::config().section::<KobikomConfig>().clone();
    if !config.is_configured() {
        console.error("KOBIKOM_USERNAME and KOBIKOM_PASSWORD aren't set; texts go to laravel::sms.");
        return Ok(1);
    }

    let client = client();
    console.info(format!("Credit: {}", client.credit().await?));

    let senders = client.senders().await?;
    for sender in &senders {
        let state = if sender.is_approved() {
            "approved"
        } else {
            "not approved"
        };
        console.line(format!("Header {}: {state}", sender.title));
    }
    let header_ok = senders
        .iter()
        .any(|sender| sender.is_approved() && sender.title == config.from);

    let gateways = client.gateways().await?;
    let otp_route = gateways.iter().any(|gateway| gateway.is_otp);
    console.line(format!("OTP route: {}", if otp_route { "yes" } else { "no" }));

    if !header_ok {
        console.error(format!("KOBIKOM_FROM `{}` isn't an approved header.", config.from));
        return Ok(1);
    }
    if config.otp && !otp_route {
        console.error("KOBIKOM_OTP is on, but the account has no OTP route.");
        return Ok(1);
    }

    console.success("Kobikom is ready.");
    Ok(0)
}
