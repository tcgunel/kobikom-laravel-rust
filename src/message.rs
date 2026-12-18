use serde::{Deserialize, Serialize};

const GSM_BASIC: &str = "@£$¥èéùìòÇ\nØø\rÅåΔ_ΦΓΛΩΠΨΣΘΞÆæßÉ !\"#¤%&'()*+,-./0123456789:;<=>?¡ABCDEFGHIJKLMNOPQRSTUVWXYZÄÖÑÜ§¿abcdefghijklmnopqrstuvwxyzäöñüà";
const GSM_EXTENDED: &str = "^{}\\[~]|€\u{000C}";
const TURKISH_SHIFT: &str = "ğĞıİşŞçÇ";

/// How Kobikom encodes a message's text, which decides how many characters fit in one SMS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "u8", try_from = "u8")]
pub enum Encoding {
    /// GSM 7-bit: 160 characters a segment.
    Gsm,
    /// GSM 7-bit with the Turkish single-shift table, so `ğ ı İ ş Ş ç` stay 7-bit: 155 characters a segment.
    Turkish,
    /// UCS-2, for anything else such as emoji: 70 characters a segment.
    Unicode,
}

impl Encoding {
    /// The cheapest encoding that carries this text unchanged.
    #[must_use]
    pub fn for_text(text: &str) -> Self {
        let gsm = |character: char| GSM_BASIC.contains(character) || GSM_EXTENDED.contains(character);
        if text.chars().all(gsm) {
            Self::Gsm
        } else if text
            .chars()
            .all(|character| gsm(character) || TURKISH_SHIFT.contains(character))
        {
            Self::Turkish
        } else {
            Self::Unicode
        }
    }
}

impl From<Encoding> for u8 {
    fn from(encoding: Encoding) -> Self {
        match encoding {
            Encoding::Gsm => 0,
            Encoding::Turkish => 1,
            Encoding::Unicode => 2,
        }
    }
}

impl TryFrom<u8> for Encoding {
    type Error = String;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Gsm),
            1 => Ok(Self::Turkish),
            2 => Ok(Self::Unicode),
            other => Err(format!("unknown Kobikom encoding {other}")),
        }
    }
}

/// A number as Kobikom wants it: digits only, with the country code, such as `905551234567`.
///
/// Accepts `+90 555 123 45 67`, `0555 123 45 67` and `5551234567`. A number that is neither
/// Turkish nor international is refused, rather than guessed at.
///
/// # Errors
///
/// Fails when the number has letters, or too few or too many digits.
pub fn normalize_number(number: &str) -> laravel::Result<String> {
    let kept: String = number
        .chars()
        .filter(|character| !matches!(character, ' ' | '-' | '.' | '(' | ')' | '+'))
        .collect();
    if kept.is_empty() || !kept.chars().all(|character| character.is_ascii_digit()) {
        return Err(invalid(number));
    }

    let international = number.trim_start().starts_with('+') || kept.starts_with("00");
    let digits = kept.strip_prefix("00").unwrap_or(&kept);
    let normalized = if international {
        digits.to_owned()
    } else if digits.len() == 10 && digits.starts_with('5') {
        format!("90{digits}")
    } else if digits.len() == 11 && digits.starts_with('0') {
        format!("9{digits}")
    } else {
        digits.to_owned()
    };

    if (10..=15).contains(&normalized.len()) && !normalized.starts_with('0') {
        Ok(normalized)
    } else {
        Err(invalid(number))
    }
}

fn invalid(number: &str) -> laravel::Error {
    laravel::Error::msg(format!("`{number}` isn't a phone number Kobikom can send to"))
}

#[cfg(test)]
mod tests {
    use super::{Encoding, normalize_number};

    #[test]
    fn numbers_get_the_country_code() {
        for number in [
            "+90 555 123 45 67",
            "0555 123 45 67",
            "5551234567",
            "905551234567",
            "0090 555 123 4567",
        ] {
            assert_eq!(normalize_number(number).unwrap(), "905551234567", "{number}");
        }
        assert_eq!(normalize_number("+44 7700 900123").unwrap(), "447700900123");
        for number in ["", "abc", "12345", "+", "0555 12"] {
            assert!(normalize_number(number).is_err(), "{number}");
        }
    }

    #[test]
    fn the_cheapest_encoding_is_chosen() {
        assert_eq!(Encoding::for_text("Kodunuz 123456"), Encoding::Gsm);
        assert_eq!(Encoding::for_text("Ödeme günü yaklaşıyor"), Encoding::Turkish);
        assert_eq!(Encoding::for_text("Teşekkürler 🎉"), Encoding::Unicode);
    }
}
