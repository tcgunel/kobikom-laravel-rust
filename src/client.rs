use std::fmt;
use std::time::Duration;

use laravel::http::client;
use laravel::time::ExactDuration;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config::{DEFAULT_ENDPOINT, KobikomConfig, redacted};
use crate::error::ApiError;
use crate::message::{Encoding, normalize_number};

/// Calls Kobikom's SMS Node API directly.
///
/// The sender uses it, and an application can too, to check the balance or the approved
/// sender headers:
///
/// ```ignore
/// let client = kobikom_laravel::client();
/// let credit = client.credit().await?;
/// let headers = client.senders().await?;
/// ```
#[derive(Clone)]
pub struct KobikomClient {
    username: String,
    password: String,
    endpoint: String,
    title: String,
    timeout: ExactDuration,
}

/// One message to send, as [`KobikomClient::send`] takes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outgoing {
    /// The recipient, in any format [`normalize_number`] accepts.
    pub to: String,
    /// The approved sender header.
    pub from: String,
    /// The text, sent unchanged.
    pub text: String,
    /// Send through `/sms/create-otp`, the OTP gateway.
    pub otp: bool,
    /// Up to 100 letters, digits, `-` and `.`. Kobikom refuses a second message with the same
    /// one, so a retried send never reaches the recipient twice.
    pub custom_id: Option<String>,
}

/// Kobikom's answer to an accepted send.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sent {
    /// The package id the panel's reports use. `None` when a retry found the message already
    /// accepted under its `custom_id`.
    #[serde(rename = "pkgID")]
    pub package_id: Option<i64>,
}

/// An approved, pending or refused sender header.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sender {
    pub uuid: String,
    /// The header as recipients see it, such as `ACME`.
    pub title: String,
    /// `0` pending, `1` approved, `2` rejected, `3` restricted, `4` suspended.
    pub status: i64,
    #[serde(default)]
    pub gateways: Vec<String>,
}

impl Sender {
    /// Whether messages may go out under this header.
    #[must_use]
    pub fn is_approved(&self) -> bool {
        self.status == 1
    }
}

/// A route messages leave through.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gateway {
    pub uuid: String,
    pub title: String,
    /// Whether one-time codes may go through it, with `/sms/create-otp`.
    #[serde(default)]
    pub is_otp: bool,
    /// The sender headers it carries.
    #[serde(default)]
    pub senders: Vec<String>,
}

#[derive(Deserialize)]
struct Envelope<T> {
    data: Option<T>,
    err: Option<Refusal>,
}

#[derive(Deserialize)]
struct Refusal {
    #[serde(default)]
    status: Option<u16>,
    #[serde(default)]
    code: String,
    #[serde(default)]
    message: String,
}

#[derive(Deserialize)]
struct Credit {
    credit: i64,
}

#[derive(Deserialize)]
struct Page<T> {
    list: Vec<T>,
}

/// Why a send failed: Kobikom refused it, or it never got an answer.
#[derive(Debug)]
pub(crate) enum Failure {
    Refused(ApiError),
    Unreachable(laravel::Error),
}

impl From<Failure> for laravel::Error {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Refused(error) => laravel::Error::new(500, error),
            Failure::Unreachable(error) => error,
        }
    }
}

impl fmt::Debug for KobikomClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KobikomClient")
            .field("username", &self.username)
            .field("password", &redacted(&self.password))
            .field("endpoint", &self.endpoint)
            .field("title", &self.title)
            .field("timeout", &self.timeout)
            .finish()
    }
}

/// A client with the application's [`KobikomConfig`].
///
/// # Panics
///
/// Panics outside a request, a command, a job or `Application::scope`, where there is no
/// application configuration to read.
#[must_use]
pub fn client() -> KobikomClient {
    KobikomClient::from_config(laravel::config().section::<KobikomConfig>())
}

impl KobikomClient {
    /// A client with these credentials, the hosted API and a 15 second timeout.
    #[must_use]
    pub fn new(username: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            username: username.into(),
            password: password.into(),
            endpoint: DEFAULT_ENDPOINT.to_owned(),
            title: "Laravel SMS".to_owned(),
            timeout: ExactDuration::from(Duration::from_secs(15)),
        }
    }

    /// A client with the settings of a configuration section.
    #[must_use]
    pub fn from_config(config: &KobikomConfig) -> Self {
        Self::new(config.username.clone(), config.password.clone())
            .endpoint(config.endpoint.clone())
            .title(config.title.clone())
            .timeout(config.timeout)
    }

    /// Send requests to another Kobikom host.
    #[must_use]
    pub fn endpoint(mut self, endpoint: impl Into<String>) -> Self {
        let endpoint = endpoint.into();
        let endpoint = endpoint.trim_end_matches('/');
        if endpoint.is_empty() {
            DEFAULT_ENDPOINT
        } else {
            endpoint
        }
        .clone_into(&mut self.endpoint);
        self
    }

    /// Label each send's package with this, for Kobikom's reports.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Give each request this long.
    #[must_use]
    pub fn timeout(mut self, timeout: impl Into<ExactDuration>) -> Self {
        self.timeout = timeout.into();
        self
    }

    /// Send one message, through `/sms/create` or, for an OTP message, `/sms/create-otp`.
    ///
    /// # Errors
    ///
    /// Fails for a number Kobikom can't take, when Kobikom can't be reached, and with an
    /// [`ApiError`] in the source chain when Kobikom refuses the message.
    pub async fn send(&self, message: &Outgoing) -> laravel::Result<Sent> {
        Ok(self.deliver(message).await?)
    }

    pub(crate) async fn deliver(&self, message: &Outgoing) -> Result<Sent, Failure> {
        let number = normalize_number(&message.to).map_err(Failure::Unreachable)?;
        if message.text.trim().is_empty() {
            return Err(Failure::Unreachable(laravel::Error::msg(
                "a Kobikom message needs text",
            )));
        }
        if message.from.trim().is_empty() {
            return Err(Failure::Unreachable(laravel::Error::msg(
                "a Kobikom message needs an approved sender header; set `KOBIKOM_FROM`",
            )));
        }

        let encoding = u8::from(Encoding::for_text(&message.text));
        let mut body = if message.otp {
            json!({ "number": number, "sender": message.from, "content": message.text, "encoding": encoding })
        } else {
            json!({
                "type": 1,
                "sendingType": 0,
                "title": package_title(&self.title),
                "number": number,
                "sender": message.from,
                "content": message.text,
                "encoding": encoding,
                "commercial": false,
            })
        };
        if let Some(custom_id) = &message.custom_id {
            body["customID"] = json!(custom_id);
        }
        let path = if message.otp { "/sms/create-otp" } else { "/sms/create" };

        match self.call::<Sent>(path, Some(&body)).await {
            Err(Failure::Refused(error)) if error.is_duplicate_custom_id() => Ok(Sent { package_id: None }),
            outcome => outcome,
        }
    }

    /// The account's remaining credit.
    ///
    /// # Errors
    ///
    /// Fails when Kobikom can't be reached or refuses the credentials.
    pub async fn credit(&self) -> laravel::Result<i64> {
        Ok(self.call::<Credit>("/user/credit", None).await?.credit)
    }

    /// The account's sender headers, approved or not.
    ///
    /// # Errors
    ///
    /// Fails when Kobikom can't be reached or refuses the credentials.
    pub async fn senders(&self) -> laravel::Result<Vec<Sender>> {
        let body = json!({ "pageIndex": 0, "pageSize": 100 });
        Ok(self.call::<Page<Sender>>("/sms/list-sender", Some(&body)).await?.list)
    }

    /// The routes the account may send through, and which of them carry one-time codes.
    ///
    /// # Errors
    ///
    /// Fails when Kobikom can't be reached or refuses the credentials.
    pub async fn gateways(&self) -> laravel::Result<Vec<Gateway>> {
        Ok(self.call::<Page<Gateway>>("/sms/list-gateway", None).await?.list)
    }

    /// POSTs `body` as JSON, or GETs when there is none.
    async fn call<T: DeserializeOwned>(&self, path: &str, body: Option<&Value>) -> Result<T, Failure> {
        if self.username.is_empty() || self.password.is_empty() {
            return Err(Failure::Unreachable(laravel::Error::msg(
                "the Kobikom client has no credentials; set `KOBIKOM_USERNAME` and `KOBIKOM_PASSWORD`",
            )));
        }

        let url = format!("{}{path}", self.endpoint);
        let request = match body {
            Some(body) => client::post(url).json(body),
            None => client::get(url),
        };
        let response = request
            .basic_auth(&self.username, &self.password)
            .accept_json()
            .timeout(self.timeout)
            .send()
            .await
            .map_err(|error| Failure::Unreachable(error.into()))?;
        let status = response.status().as_u16();

        let Ok(envelope) = response.json::<Envelope<T>>() else {
            return Err(Failure::Refused(ApiError::new(
                status,
                "ERR_UNEXPECTED_RESPONSE",
                response.text().chars().take(200).collect::<String>(),
            )));
        };

        match (envelope.err, envelope.data) {
            (Some(refusal), _) => Err(Failure::Refused(ApiError::new(
                refusal.status.unwrap_or(status),
                refusal.code,
                refusal.message,
            ))),
            (None, Some(data)) if response.successful() => Ok(data),
            (None, _) => Err(Failure::Refused(ApiError::new(status, "ERR_UNEXPECTED_RESPONSE", ""))),
        }
    }
}

/// Kobikom wants 5 to 50 characters.
fn package_title(title: &str) -> String {
    let title: String = title.trim().chars().take(50).collect();
    if title.chars().count() < 5 {
        format!("{title:.<5}")
    } else {
        title
    }
}
