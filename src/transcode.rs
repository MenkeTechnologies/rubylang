//! Converting text between encodings: reading the characters of a byte
//! sequence under an encoding, and spelling characters in one.
//!
//! The Unicode forms are computed; the legacy encodings are the reference's own
//! tables (`transcode_table.rs`). A conversion between two of them goes through
//! Unicode, as MRI's transcoder chain does.

use crate::rstr::utf8;
use crate::transcode_table::{Table, TABLES};
use std::collections::HashMap;
use std::sync::OnceLock;

/// How an encoding spells its characters.
#[derive(Clone, Copy)]
pub enum Codec {
    Utf8,
    /// US-ASCII, where a high byte is broken, and ASCII-8BIT, where it stands
    /// for no character.
    Ascii {
        binary: bool,
    },
    /// UTF-16 and UTF-32: the bytes of a code unit, and its byte order.
    Wide {
        unit: usize,
        big: bool,
    },
    /// "UTF-16" and "UTF-32", whose byte order mark decides the order.
    Marked {
        unit: usize,
    },
    Table(&'static Index),
}

/// A legacy encoding's table, indexed both ways.
pub struct Index {
    table: &'static Table,
    chars: HashMap<u32, char>,
    codes: HashMap<char, u32>,
}

/// What the bytes at the start of a sequence are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Char(char, usize),
    /// This many bytes are well formed and stand for no character.
    Undefined(usize),
    /// `len` bytes are broken, seen from the `again` bytes after them; the end
    /// of the sequence cut them short when `incomplete`.
    Invalid {
        len: usize,
        again: usize,
        incomplete: bool,
    },
}

fn index(name: &str) -> Option<&'static Index> {
    static INDEXES: [OnceLock<Index>; TABLES.len()] = [const { OnceLock::new() }; TABLES.len()];
    let i = TABLES.iter().position(|t| t.name == name)?;
    Some(INDEXES[i].get_or_init(|| Index::new(&TABLES[i])))
}

impl Index {
    fn new(table: &'static Table) -> Index {
        let mut chars = HashMap::new();
        let mut codes = HashMap::new();
        if !table
            .rows
            .iter()
            .any(|&(p, first, _)| p == 0 && first < 0x80)
        {
            for b in 0..0x80u8 {
                chars.insert(u32::from(b), char::from(b));
                codes.insert(char::from(b), u32::from(b));
            }
        }
        for &(prefix, first, text) in table.rows {
            for (i, c) in (u32::from(first)..).zip(text.chars()) {
                if c != char::REPLACEMENT_CHARACTER {
                    let code = u32::from(prefix) << 8 | i;
                    chars.insert(code, c);
                    codes.entry(c).or_insert(code);
                }
            }
        }
        for &(c, code) in table.encode {
            codes.insert(c, code);
        }
        Index {
            table,
            chars,
            codes,
        }
    }

    fn read(&self, b: &[u8]) -> Unit {
        let len = match b[0] {
            0..=0x7F => 1,
            lead => usize::from(self.table.lengths[usize::from(lead) - 0x80]),
        };
        let invalid = |len, again, incomplete| Unit::Invalid {
            len,
            again,
            incomplete,
        };
        if len == 0 {
            return invalid(1, 0, false);
        }
        for i in 1..len {
            match b.get(i) {
                None => return invalid(i, 0, true),
                Some(t)
                    if !self
                        .table
                        .trails
                        .iter()
                        .any(|(lo, hi)| (lo..=hi).contains(&t)) =>
                {
                    return invalid(i, 1, false)
                }
                Some(_) => {}
            }
        }
        match self.chars.get(&code_of(&b[..len])) {
            Some(&c) => Unit::Char(c, len),
            None => Unit::Undefined(len),
        }
    }
}

/// The bytes of a character read as one big-endian number — its code point in
/// a legacy encoding.
pub fn code_of(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0, |n, &b| n << 8 | u32::from(b))
}

impl Codec {
    /// The codec of the encoding `name` (canonical), `None` when conversion to
    /// and from it is not modelled.
    pub fn of(name: &str) -> Option<Codec> {
        Some(match name {
            "UTF-8" => Codec::Utf8,
            "US-ASCII" => Codec::Ascii { binary: false },
            "ASCII-8BIT" => Codec::Ascii { binary: true },
            "UTF-16BE" | "UTF-16LE" => Codec::Wide {
                unit: 2,
                big: name.ends_with("BE"),
            },
            "UTF-32BE" | "UTF-32LE" => Codec::Wide {
                unit: 4,
                big: name.ends_with("BE"),
            },
            "UTF-16" => Codec::Marked { unit: 2 },
            "UTF-32" => Codec::Marked { unit: 4 },
            _ => Codec::Table(index(name)?),
        })
    }

    /// The name conversion errors call the encoding `name` by.
    pub fn display_name(name: &str) -> &str {
        TABLES
            .iter()
            .find(|t| t.name == name)
            .map_or(name, |t| t.display)
    }

    /// Whether every character is one byte.
    pub fn single_byte(self) -> bool {
        match self {
            Codec::Ascii { .. } => true,
            Codec::Table(i) => i.table.lengths.iter().all(|&n| n == 1),
            _ => false,
        }
    }

    pub fn is_unicode(self) -> bool {
        matches!(
            self,
            Codec::Utf8 | Codec::Wide { .. } | Codec::Marked { .. }
        )
    }

    /// The codec `bytes` are read with and where its characters start: a byte
    /// order mark decides both for UTF-16 and UTF-32.
    pub fn for_reading(self, bytes: &[u8]) -> (Codec, usize) {
        let Codec::Marked { unit } = self else {
            return (self, 0);
        };
        let marks: [(&[u8], bool); 2] = match unit {
            2 => [(&[0xFE, 0xFF], true), (&[0xFF, 0xFE], false)],
            _ => [(&[0, 0, 0xFE, 0xFF], true), (&[0xFF, 0xFE, 0, 0], false)],
        };
        match marks.iter().find(|(mark, _)| bytes.starts_with(mark)) {
            Some(&(mark, big)) => (Codec::Wide { unit, big }, mark.len()),
            None => (self, 0),
        }
    }

    /// What `b`, which is not empty, starts with.
    pub fn read(self, b: &[u8]) -> Unit {
        let invalid = |len, again, incomplete| Unit::Invalid {
            len,
            again,
            incomplete,
        };
        match self {
            Codec::Utf8 => match utf8::precise(b) {
                utf8::Mbc::Found(len) => {
                    let c = std::str::from_utf8(&b[..len]).ok();
                    Unit::Char(c.and_then(|s| s.chars().next()).unwrap_or('\0'), len)
                }
                utf8::Mbc::NeedMore => invalid(b.len(), 0, true),
                utf8::Mbc::Invalid => {
                    // The longest prefix a character could still have started
                    // with is what is broken; the byte after it shows it.
                    let len = (1..b.len().min(4))
                        .take_while(|&n| utf8::precise(&b[..n]) == utf8::Mbc::NeedMore)
                        .last();
                    invalid(len.unwrap_or(1), usize::from(len.is_some()), false)
                }
            },
            Codec::Ascii { binary } => match b[0] {
                c @ 0..=0x7F => Unit::Char(char::from(c), 1),
                _ if binary => Unit::Undefined(1),
                _ => invalid(1, 0, false),
            },
            Codec::Wide { unit, .. } | Codec::Marked { unit } if b.len() < unit => {
                invalid(b.len(), 0, true)
            }
            // No byte order mark: nothing says how to read the units.
            Codec::Marked { unit } => invalid(unit, 0, false),
            Codec::Wide { unit: 4, big } => match char::from_u32(Self::unit_at(b, 4, big)) {
                Some(c) => Unit::Char(c, 4),
                None => invalid(4, 0, false),
            },
            Codec::Wide { big, .. } => match Self::unit_at(b, 2, big) {
                0xDC00..=0xDFFF => invalid(2, 0, false),
                high @ 0xD800..=0xDBFF => {
                    // The byte that tells a low surrogate comes first in
                    // big-endian order and second in little-endian order.
                    let seen = if big { 1 } else { 2 };
                    match b.get(2 + seen - 1) {
                        None => invalid(b.len(), 0, true),
                        Some(0xDC..=0xDF) if b.len() < 4 => invalid(b.len(), 0, true),
                        Some(0xDC..=0xDF) => {
                            let low = Self::unit_at(&b[2..], 2, big);
                            let c = 0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00);
                            Unit::Char(char::from_u32(c).unwrap_or('\0'), 4)
                        }
                        Some(_) => invalid(2, seen, false),
                    }
                }
                c => Unit::Char(char::from_u32(c).unwrap_or('\0'), 2),
            },
            Codec::Table(index) => index.read(b),
        }
    }

    fn unit_at(b: &[u8], unit: usize, big: bool) -> u32 {
        if big {
            code_of(&b[..unit])
        } else {
            b[..unit]
                .iter()
                .rev()
                .fold(0, |n, &b| n << 8 | u32::from(b))
        }
    }

    /// The units of `bytes`, each with the bytes it covers.
    pub fn units(self, bytes: &[u8]) -> impl Iterator<Item = (Unit, &[u8])> + '_ {
        let (codec, mut at) = self.for_reading(bytes);
        std::iter::from_fn(move || {
            let rest = bytes.get(at..).filter(|r| !r.is_empty())?;
            let unit = codec.read(rest);
            let len = match unit {
                Unit::Char(_, n) | Unit::Undefined(n) | Unit::Invalid { len: n, .. } => n,
            };
            at += len;
            Some((unit, &rest[..len]))
        })
    }

    /// The text `bytes` spell, `None` when any of them stand for no character.
    pub fn decode(self, bytes: &[u8]) -> Option<String> {
        self.units(bytes)
            .map(|(unit, _)| match unit {
                Unit::Char(c, _) => Some(c),
                _ => None,
            })
            .collect()
    }

    /// Append `c` to `out`, answering whether the encoding has it.
    pub fn write(self, c: char, out: &mut Vec<u8>) -> bool {
        match self {
            Codec::Utf8 => out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
            Codec::Ascii { .. } if c.is_ascii() => out.push(c as u8),
            Codec::Ascii { .. } => return false,
            Codec::Wide { unit: 2, big } => {
                for u in c.encode_utf16(&mut [0; 2]) {
                    out.extend(if big {
                        u.to_be_bytes()
                    } else {
                        u.to_le_bytes()
                    });
                }
            }
            Codec::Wide { big, .. } => {
                let u = u32::from(c);
                out.extend(if big {
                    u.to_be_bytes()
                } else {
                    u.to_le_bytes()
                });
            }
            Codec::Marked { unit } => {
                let wide = Codec::Wide { unit, big: true };
                if out.is_empty() {
                    wide.write('\u{FEFF}', out);
                }
                wide.write(c, out);
            }
            Codec::Table(index) => match index.codes.get(&c) {
                Some(&code) if code != 0 || c == '\0' => {
                    let bytes = code.to_be_bytes();
                    let skip = bytes.iter().take(3).take_while(|&&b| b == 0).count();
                    out.extend_from_slice(&bytes[skip..]);
                }
                _ => return false,
            },
        }
        true
    }

    /// The bytes spelling `text`, or the first character the encoding lacks.
    pub fn encode(self, text: &str) -> Result<Vec<u8>, char> {
        let mut out = Vec::with_capacity(text.len());
        match text.chars().find(|&c| !self.write(c, &mut out)) {
            Some(c) => Err(c),
            None => Ok(out),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every code of every table converts to its character, and every character
    /// back to a code standing for it.
    #[test]
    fn tables_read_back_what_they_write() {
        for table in TABLES {
            let codec = Codec::of(table.name).unwrap();
            for c in table.rows.iter().flat_map(|(_, _, text)| text.chars()) {
                let mut bytes = Vec::new();
                if c != char::REPLACEMENT_CHARACTER && codec.write(c, &mut bytes) {
                    let back = codec.decode(&bytes);
                    assert_eq!(back, Some(c.to_string()), "{} {bytes:02X?}", table.name);
                }
            }
        }
    }
}
