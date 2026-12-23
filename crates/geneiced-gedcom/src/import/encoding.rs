//! The text of a GEDCOM file. GEDCOM 7 is always UTF-8; older files name
//! their encoding in the header (`1 CHAR ANSEL`), not always rightly.
//!
//! Text that is valid UTF-8 is read as UTF-8 whatever the header says: text
//! with accents in another encoding is practically never valid UTF-8.

use unicode_normalization::UnicodeNormalization;

/// The bytes searched for the encoding the header names.
const HEADER_BYTES: usize = 4096;

/// The text of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Decoded {
    pub(crate) text: String,
    /// The encoding the header names, when it is not one the import reads
    /// or not the one used: the accents may be wrong.
    pub(crate) unsure: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Encoding {
    Utf8,
    /// Windows-1252, a superset of ISO 8859-1.
    Ansi,
    Ansel,
}

pub(crate) fn decode(bytes: &[u8]) -> Decoded {
    let sure = |text: String| Decoded { text, unsure: None };
    match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => return decode_8_bit(rest),
        [0xFF, 0xFE, rest @ ..] => return sure(utf16(rest, u16::from_le_bytes)),
        [0xFE, 0xFF, rest @ ..] => return sure(utf16(rest, u16::from_be_bytes)),
        // The `0` of the first line, without a byte-order mark.
        [b'0', 0, ..] => return sure(utf16(bytes, u16::from_le_bytes)),
        [0, b'0', ..] => return sure(utf16(bytes, u16::from_be_bytes)),
        _ => {}
    }
    decode_8_bit(bytes)
}

fn decode_8_bit(bytes: &[u8]) -> Decoded {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Decoded {
            text: text.to_owned(),
            unsure: None,
        };
    }
    let name = declared(bytes);
    let known = name.as_deref().and_then(known_encoding);
    let text = match known {
        Some(Encoding::Ansel) => ansel(bytes),
        Some(Encoding::Ansi | Encoding::Utf8) | None => windows_1252(bytes),
    };
    let unsure = match known {
        Some(Encoding::Ansi | Encoding::Ansel) => None,
        Some(Encoding::Utf8) | None => Some(name.unwrap_or_default()),
    };
    Decoded { text, unsure }
}

/// The encoding named by the header's `CHAR` line.
fn declared(bytes: &[u8]) -> Option<String> {
    let header = &bytes[..bytes.len().min(HEADER_BYTES)];
    header
        .split(|byte| matches!(byte, b'\r' | b'\n'))
        .find_map(|line| {
            let line = std::str::from_utf8(line).ok()?;
            let mut parts = line.split_whitespace();
            (parts.next() == Some("1") && parts.next() == Some("CHAR"))
                .then(|| parts.collect::<Vec<_>>().join(" "))
        })
}

fn known_encoding(name: &str) -> Option<Encoding> {
    match name.to_uppercase().as_str() {
        "ANSEL" => Some(Encoding::Ansel),
        "ANSI" | "WINDOWS-1252" | "WINDOWS 1252" | "WINDOWS1252" | "CP1252" | "ISO-8859-1"
        | "ISO8859-1" | "ISO 8859-1" | "ISO-8859-15" | "ISO8859-15" | "LATIN1" | "LATIN-1" => {
            Some(Encoding::Ansi)
        }
        "UTF-8" | "UTF8" => Some(Encoding::Utf8),
        _ => None,
    }
}

fn utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let units = bytes.as_chunks::<2>().0.iter().map(|pair| unit(*pair));
    char::decode_utf16(units)
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

fn windows_1252(bytes: &[u8]) -> String {
    /// The characters of the bytes 0x80 to 0x9F; the others are the first
    /// 256 characters of Unicode.
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž',
        '\u{8F}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}',
        'ž', 'Ÿ',
    ];
    bytes
        .iter()
        .map(|byte| match byte {
            0x80..=0x9F => HIGH[usize::from(byte - 0x80)],
            _ => char::from(*byte),
        })
        .collect()
}

/// ANSEL (ANSI Z39.47) with the additions of GEDCOM 5.5.1. Its accents come
/// before the letter they go on, those of Unicode after it.
fn ansel(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len());
    let mut accents = Vec::new();
    for byte in bytes {
        if let Some(accent) = ansel_accent(*byte) {
            accents.push(accent);
            continue;
        }
        text.push(match byte {
            0..=0x7F => char::from(*byte),
            _ => ansel_character(*byte).unwrap_or(char::REPLACEMENT_CHARACTER),
        });
        text.extend(accents.drain(..));
    }
    text.nfc().collect()
}

fn ansel_character(byte: u8) -> Option<char> {
    Some(match byte {
        0xA1 => 'Ł',
        0xA2 => 'Ø',
        0xA3 => 'Đ',
        0xA4 => 'Þ',
        0xA5 => 'Æ',
        0xA6 => 'Œ',
        0xA7 => 'ʹ',
        0xA8 => '·',
        0xA9 => '♭',
        0xAA => '®',
        0xAB => '±',
        0xAC => 'Ơ',
        0xAD => 'Ư',
        0xAE => 'ʼ',
        0xB0 => 'ʻ',
        0xB1 => 'ł',
        0xB2 => 'ø',
        0xB3 => 'đ',
        0xB4 => 'þ',
        0xB5 => 'æ',
        0xB6 => 'œ',
        0xB7 => 'ʺ',
        0xB8 => 'ı',
        0xB9 => '£',
        0xBA => 'ð',
        0xBC => 'ơ',
        0xBD => 'ư',
        0xBE => '□',
        0xBF => '■',
        0xC0 => '°',
        0xC1 => 'ℓ',
        0xC2 => '℗',
        0xC3 => '©',
        0xC4 => '♯',
        0xC5 => '¿',
        0xC6 => '¡',
        0xC7 | 0xCF => 'ß',
        0xC8 => '€',
        0xCD => 'e',
        0xCE => 'o',
        _ => return None,
    })
}

fn ansel_accent(byte: u8) -> Option<char> {
    Some(match byte {
        0xE0 => '\u{309}',
        0xE1 => '\u{300}',
        0xE2 => '\u{301}',
        0xE3 => '\u{302}',
        0xE4 => '\u{303}',
        0xE5 => '\u{304}',
        0xE6 => '\u{306}',
        0xE7 => '\u{307}',
        0xE8 => '\u{308}',
        0xE9 => '\u{30C}',
        0xEA => '\u{30A}',
        0xEB => '\u{FE20}',
        0xEC => '\u{FE21}',
        0xED => '\u{315}',
        0xEE => '\u{30B}',
        0xEF => '\u{310}',
        0xF0 => '\u{327}',
        0xF1 => '\u{328}',
        0xF2 => '\u{323}',
        0xF3 => '\u{324}',
        0xF4 => '\u{325}',
        0xF5 => '\u{333}',
        0xF6 => '\u{332}',
        0xF7 => '\u{326}',
        0xF8 => '\u{31C}',
        0xF9 => '\u{32E}',
        0xFA => '\u{FE22}',
        0xFB => '\u{FE23}',
        0xFC => '\u{338}',
        0xFE => '\u{313}',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_header(char_set: &str, text: &[u8]) -> Vec<u8> {
        let mut bytes = format!("0 HEAD\r\n1 CHAR {char_set}\r\n1 NOTE ").into_bytes();
        bytes.extend_from_slice(text);
        bytes
    }

    #[track_caller]
    fn check(bytes: &[u8], ending: &str, unsure: Option<&str>) {
        let decoded = decode(bytes);
        assert!(decoded.text.starts_with("0 HEAD"), "{:?}", decoded.text);
        assert!(decoded.text.ends_with(ending), "{:?}", decoded.text);
        assert_eq!(decoded.unsure.as_deref(), unsure);
    }

    #[test]
    fn utf_8_is_read_whatever_the_header_says() {
        check(&with_header("UTF-8", "Léa".as_bytes()), "Léa", None);
        check(&with_header("ANSEL", "Léa".as_bytes()), "Léa", None);
        let mut marked = vec![0xEF, 0xBB, 0xBF];
        marked.extend(with_header("UTF-8", "Léa".as_bytes()));
        check(&marked, "Léa", None);
    }

    #[test]
    fn utf_16_is_read_in_both_orders_with_and_without_a_mark() {
        let text = "0 HEAD\n1 NOTE Léa œuvre";
        let little: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let big: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
        check(&little, "Léa œuvre", None);
        check(&big, "Léa œuvre", None);
        check(&[&[0xFF, 0xFE], &little[..]].concat(), "Léa œuvre", None);
        check(&[&[0xFE, 0xFF], &big[..]].concat(), "Léa œuvre", None);
    }

    #[test]
    fn ansi_is_windows_1252() {
        check(
            &with_header("ANSI", b"L\xE9a \x9Cuvre \x80"),
            "Léa œuvre €",
            None,
        );
    }

    #[test]
    fn ansel_accents_go_on_the_next_letter() {
        // Lé, ç, ô, œ, ß, and a letter with two accents (ễ).
        check(
            &with_header("ANSEL", b"L\xE2ea \xF0c \xE3o \xB6 \xCF \xE3\xE4e"),
            "Léa ç ô œ ß ễ",
            None,
        );
    }

    #[test]
    fn unknown_or_wrong_encodings_are_reported() {
        check(&with_header("IBMPC", b"L\xE9a"), "Léa", Some("IBMPC"));
        check(&with_header("UTF-8", b"L\xE9a"), "Léa", Some("UTF-8"));
        check(b"0 HEAD\n1 NOTE L\xE9a", "Léa", Some(""));
        // Without any accent, the encoding does not matter.
        check(&with_header("IBMPC", b"Lea"), "Lea", None);
    }
}
