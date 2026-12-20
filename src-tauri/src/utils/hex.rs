use anyhow::Result;

use crate::utils::errors::LauncherError;

pub fn to_hex(data: &[u8]) -> String {
    let mut hex = String::with_capacity(data.len() * 2);
    for byte in data {
        use std::fmt::Write as _;
        let _ = write!(hex, "{:02x}", byte);
    }
    hex
}

pub fn digest_hex(digest: impl AsRef<[u8]>) -> String {
    to_hex(digest.as_ref())
}

pub fn from_hex(s: &str) -> Result<Vec<u8>> {
    let bytes = s.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return Err(
            LauncherError::CredentialsStorage("Нечётная длина hex строки".to_string()).into(),
        );
    }
    let mut result = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        let hi = hex_digit(pair[0]);
        let lo = hex_digit(pair[1]);
        match (hi, lo) {
            (Some(hi), Some(lo)) => result.push((hi << 4) | lo),
            _ => {
                return Err(LauncherError::CredentialsStorage(format!(
                    "Неверный hex символ в строке: {s}"
                ))
                .into())
            }
        }
    }
    Ok(result)
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{from_hex, to_hex};
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig { cases: 256, failure_persistence: None, ..ProptestConfig::default() })]

        #[test]
        fn prop_round_trip_preserves_any_bytes(bytes in prop::collection::vec(any::<u8>(), 0..=1024)) {
            let encoded = to_hex(&bytes);
            prop_assert_eq!(encoded.len(), bytes.len() * 2);
            prop_assert!(encoded.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')));
            prop_assert_eq!(from_hex(&encoded).expect("hex-строка декодируется"), bytes);
        }

        #[test]
        fn prop_from_hex_rejects_garbage_without_panicking(
            chars in prop::collection::vec(any::<char>(), 0..=64),
        ) {
            let input: String = chars.into_iter().collect();
            let is_valid_hex = input.len().is_multiple_of(2)
                && input.bytes().all(|byte| byte.is_ascii_hexdigit());
            match from_hex(&input) {
                Ok(decoded) => {
                    prop_assert!(is_valid_hex, "принят мусор: {:?}", input);
                    prop_assert_eq!(decoded.len(), input.len() / 2);
                    prop_assert_eq!(to_hex(&decoded), input.to_ascii_lowercase());
                }
                Err(_) => prop_assert!(!is_valid_hex, "отклонена корректная hex-строка: {:?}", input),
            }
        }
    }

    #[test]
    fn round_trip() {
        let data = [0u8, 1, 0xab, 0xff];
        let hex = to_hex(&data);
        assert_eq!(hex, "0001abff");
        assert_eq!(from_hex(&hex).expect("hex"), data);
    }

    #[test]
    fn from_hex_rejects_garbage() {
        assert!(from_hex("abc").is_err());
        assert!(from_hex("zz").is_err());
        assert!(from_hex("").unwrap().is_empty());
    }
}
