use std::fmt;

/// Kobikom's refusal of a request, such as an unapproved sender header, no credit left or a
/// wrong password.
///
/// Find it in an error's source chain to read the code. A queued message that Kobikom refused
/// fails at once, unless [`is_temporary`](Self::is_temporary) says a later attempt may succeed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiError {
    status: u16,
    code: String,
    message: String,
}

impl ApiError {
    pub(crate) fn new(status: u16, code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            status,
            code: code.into(),
            message: message.into(),
        }
    }

    /// The HTTP status Kobikom answered with.
    #[must_use]
    pub fn status(&self) -> u16 {
        self.status
    }

    /// Kobikom's error code, such as `ERR_INVALID_SMS_SENDER` or `ERR_USER_CREDIT_REQUIRED`.
    #[must_use]
    pub fn code(&self) -> &str {
        &self.code
    }

    /// Kobikom's explanation, which names the field for `ERR_INVALID_PARAM`.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Whether sending again later may succeed: an outage, maintenance or too many requests at once.
    #[must_use]
    pub fn is_temporary(&self) -> bool {
        self.status >= 500 || self.code == "ERR_CONCURRENT_REQUEST_LIMIT"
    }

    /// Whether Kobikom already holds a message with this `customID`, so a retry of a send it
    /// accepted was turned away rather than sent twice.
    #[must_use]
    pub fn is_duplicate_custom_id(&self) -> bool {
        self.code == "ERR_SMS_PKG_CUSTOM_ID_DUPLICATION"
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Kobikom refused the request with HTTP {} {}", self.status, self.code)?;
        if !self.message.is_empty() && self.message != self.code {
            write!(f, ": {}", self.message)?;
        }

        Ok(())
    }
}

impl std::error::Error for ApiError {}
