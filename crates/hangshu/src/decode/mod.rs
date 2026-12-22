//! Bytes to text.

use std::borrow::Cow;

/// How a file's text is stored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize), serde(rename_all = "kebab-case"))]
#[non_exhaustive]
pub enum Encoding {
    /// UTF-8, or bytes close enough to it to split into lines.
    #[default]
    Utf8,
    /// UTF-16, little-endian, as its byte order mark says.
    Utf16Le,
    /// UTF-16, big-endian, as its byte order mark says.
    Utf16Be,
}

/// How much of a file is searched for the zero byte that makes it binary.
const BINARY_WINDOW: usize = 8192;

pub(crate) struct Text<'a> {
    pub(crate) bytes: Cow<'a, [u8]>,
    pub(crate) encoding: Encoding,
    pub(crate) valid: bool,
}

/// The text of a file, without its byte order mark, or `None` if it is binary.
pub(crate) fn decode(bytes: &[u8]) -> Option<Text<'_>> {
    let (encoding, unit): (_, fn([u8; 2]) -> u16) = match bytes {
        [0xff, 0xfe, ..] => (Encoding::Utf16Le, u16::from_le_bytes),
        [0xfe, 0xff, ..] => (Encoding::Utf16Be, u16::from_be_bytes),
        _ => {
            let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
            let head = &bytes[..bytes.len().min(BINARY_WINDOW)];
            let valid = bytes.is_ascii() || std::str::from_utf8(bytes).is_ok();
            return memchr::memchr(0, head).is_none().then_some(Text {
                bytes: Cow::Borrowed(bytes),
                encoding: Encoding::Utf8,
                valid,
            });
        }
    };
    let (units, rest) = bytes[2..].as_chunks::<2>();
    let mut valid = rest.is_empty();
    let text: String = char::decode_utf16(units.iter().map(|&pair| unit(pair)))
        .map(|decoded| {
            decoded.unwrap_or_else(|_| {
                valid = false;
                char::REPLACEMENT_CHARACTER
            })
        })
        .collect();
    Some(Text { bytes: Cow::Owned(text.into_bytes()), encoding, valid })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(bytes: &[u8]) -> Option<(String, Encoding, bool)> {
        let text = decode(bytes)?;
        Some((String::from_utf8_lossy(&text.bytes).into_owned(), text.encoding, text.valid))
    }

    #[test]
    fn byte_order_marks_choose_the_encoding() {
        let expect = |encoding, valid| Some(("a\n".to_owned(), encoding, valid));
        assert_eq!(text(b"a\n"), expect(Encoding::Utf8, true));
        assert_eq!(text(b"\xef\xbb\xbfa\n"), expect(Encoding::Utf8, true));
        assert_eq!(text(b"\xff\xfea\0\n\0"), expect(Encoding::Utf16Le, true));
        assert_eq!(text(b"\xfe\xff\0a\0\n"), expect(Encoding::Utf16Be, true));
        assert_eq!(text(b"\xff\xfea\0\n\0x"), expect(Encoding::Utf16Le, false));
    }

    #[test]
    fn a_zero_byte_is_binary_and_stray_bytes_are_invalid() {
        assert!(text(b"\x7fELF\0").is_none());
        assert!(!text(b"caf\xe9\n").unwrap().2);
        assert!(!text(b"\xff\xfe\x00\xd8").unwrap().2);
    }
}
