//! `String#encode` (`str_transcode0` and `transcode_loop` in `transcode.c`),
//! and the String methods of a receiver whose encoding spells characters in
//! more than one byte or not as ASCII (UTF-16, Shift_JIS, …).

use super::*;
use crate::rstr::{RStr, BROKEN_UTF8};
use crate::transcode::{code_of, Codec, Unit};

/// What the `encode` options ask for.
#[derive(Default)]
struct Options {
    invalid: bool,
    undef: bool,
    replace: Option<Value>,
    fallback: Option<Value>,
    /// `xml: :text` / `xml: :attr`; the latter quotes the result too.
    xml: bool,
    attr: bool,
    newline: Option<Newline>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Newline {
    /// CRLF and CR become LF.
    Lf,
    Crlf,
    Cr,
}

impl Options {
    /// `econv_opts`.
    fn read(hash: Option<&Value>) -> Result<Options, String> {
        let mut o = Options::default();
        let Some(hash) = hash.and_then(|v| with_host(|h| h.as_hash(v))) else {
            return Ok(o);
        };
        let get = |k: &str| {
            hash.get(&RKey::Sym(k.to_string()))
                .filter(|v| !matches!(v, Value::Undef))
        };
        let symbol = |v: &Value| with_host(|h| h.as_symbol(v)).unwrap_or_default();
        let replaces = |key: &str, what: &str| match get(key) {
            None => Ok(false),
            Some(v) if symbol(v) == "replace" => Ok(true),
            Some(_) => Err(raise_exc(
                "ArgumentError",
                &format!("unknown value for {what} character option"),
            )),
        };
        o.invalid = replaces("invalid", "invalid")?;
        o.undef = replaces("undef", "undefined")?;
        o.replace = get("replace").cloned();
        o.fallback = get("fallback").cloned();
        if let Some(v) = get("xml") {
            o.xml = true;
            o.attr = match symbol(v).as_str() {
                "text" => false,
                "attr" => true,
                _ => {
                    return Err(raise_exc(
                        "ArgumentError",
                        &format!("unexpected value for xml option: {}", display(v)),
                    ))
                }
            };
        }
        o.newline = match get("newline") {
            Some(v) => Some(match symbol(v).as_str() {
                "universal" | "lf" => Newline::Lf,
                "crlf" => Newline::Crlf,
                "cr" => Newline::Cr,
                _ => {
                    return Err(raise_exc(
                        "ArgumentError",
                        &format!("unexpected value for newline option: {}", display(v)),
                    ))
                }
            }),
            None => [
                ("universal_newline", Newline::Lf),
                ("crlf_newline", Newline::Crlf),
                ("cr_newline", Newline::Cr),
                ("lf_newline", Newline::Lf),
            ]
            .into_iter()
            .find(|(k, _)| get(k).is_some_and(|v| !matches!(v, Value::Undef | Value::Bool(false))))
            .map(|(_, n)| n),
        };
        Ok(o)
    }

    fn rewrites_text(&self) -> bool {
        self.xml || self.newline.is_some()
    }
}

/// The name of the encoding `v` (a name or an `Encoding`) asks for: canonical
/// when there is such an encoding, else as given.
fn named_encoding(v: &Value) -> Result<String, String> {
    let raw = match with_host(|h| h.ivar_of(v, "name")) {
        Value::Undef => implicit_str(v)?,
        name => arg_str(&name),
    };
    Ok(encoding_info(&raw).map_or(raw, |info| info.name.to_string()))
}

/// A new String of `bytes` in the encoding `name`.
fn string_in(bytes: Vec<u8>, name: &'static str) -> Value {
    with_host(|h| h.new_byte_string(bytes, name))
}

/// The two ends of a conversion, for the calls and errors inside it.
struct Conversion {
    from: &'static str,
    to: &'static str,
    source: Codec,
    target: Codec,
}

impl Conversion {
    fn encoding(name: &str) -> Value {
        encoding_info(name).map_or(Value::Undef, |info| {
            with_host(|h| h.load_encoding(info));
            encoding_value(info)
        })
    }

    /// The fields every conversion error carries, for the step `from` → `to`.
    fn fields(from: &str, to: &str) -> Vec<(&'static str, Value)> {
        vec![
            (
                "source_encoding_name",
                new_str(Codec::display_name(from).into()),
            ),
            (
                "destination_encoding_name",
                new_str(Codec::display_name(to).into()),
            ),
            ("source_encoding", Self::encoding(from)),
            ("destination_encoding", Self::encoding(to)),
        ]
    }

    /// `make_econv_exception` for a character (`shown`) without a counterpart
    /// at the step `from` → `to`; a conversion of two steps names them all.
    fn undefined(&self, shown: &str, from: &str, to: &str, unit: Value) -> String {
        let [first, last, from_name, to_name] =
            [self.from, self.to, from, to].map(Codec::display_name);
        let msg = if (from, to) == (self.from, self.to) {
            format!("{shown} from {from_name} to {to_name}")
        } else {
            format!("{shown} to {to_name} in conversion from {first} to UTF-8 to {last}")
        };
        let mut fields = Self::fields(from, to);
        fields.push(("error_char", unit));
        raise_exc_with("Encoding::UndefinedConversionError", &msg, &fields)
    }

    fn invalid(&self, bad: &[u8], again: &[u8], incomplete: bool) -> String {
        let quoted = |b: &[u8]| {
            let v = string_in(b.to_vec(), "ASCII-8BIT");
            (with_host(|h| h.inspect(&v)), v)
        };
        let ((bad, bad_bytes), (next, again_bytes)) = (quoted(bad), quoted(again));
        let on = Codec::display_name(self.from);
        let msg = if incomplete {
            format!("incomplete {bad} on {on}")
        } else if again.is_empty() {
            format!("{bad} on {on}")
        } else {
            format!("{bad} followed by {next} on {on}")
        };
        let to = if self.source.is_unicode() && self.from == "UTF-8" {
            self.to
        } else {
            "UTF-8"
        };
        let mut fields = Self::fields(self.from, to);
        fields.extend([
            ("error_bytes", bad_bytes),
            (
                "readagain_bytes",
                if again.is_empty() {
                    Value::Undef
                } else {
                    again_bytes
                },
            ),
            ("incomplete_input", Value::Bool(incomplete)),
        ]);
        raise_exc_with("Encoding::InvalidByteSequenceError", &msg, &fields)
    }

    /// What replaces a character that does not convert: `replace:` spelled in
    /// the target encoding, else U+FFFD or `?`.
    fn replacement(&self, options: &Options) -> Result<Vec<u8>, String> {
        let Some(given) = &options.replace else {
            return Ok(if self.target.is_unicode() {
                let wide = match self.target {
                    Codec::Marked { unit } => Codec::Wide { unit, big: true },
                    codec => codec,
                };
                wide.encode("\u{FFFD}").unwrap_or_default()
            } else {
                b"?".to_vec()
            });
        };
        implicit_str(given)?;
        let (bytes, label) = with_host(|h| (h.string_bytes(given), h.string_encoding(given)));
        let label = label.unwrap_or("UTF-8");
        if label == self.to {
            return Ok(bytes);
        }
        Codec::of(label)
            .and_then(|c| c.decode(&bytes))
            .and_then(|text| self.target.encode(&text).ok())
            .ok_or_else(|| no_converter(label, self.to))
    }

    /// What `fallback:` answers for `unit`, in the target encoding; `None`
    /// when it answers nil.
    fn fallback(&self, table: &Value, unit: &Value) -> Result<Option<Vec<u8>>, String> {
        let answer = dispatch(table, "[]", std::slice::from_ref(unit), None)?;
        if matches!(answer, Value::Undef) {
            return Ok(None);
        }
        implicit_str(&answer)?;
        let (bytes, label) = with_host(|h| (h.string_bytes(&answer), h.string_encoding(&answer)));
        Codec::of(label.unwrap_or("UTF-8"))
            .and_then(|c| c.decode(&bytes))
            .and_then(|text| self.target.encode(&text).ok())
            .map(Some)
            .ok_or_else(|| raise_exc("ArgumentError", "too big fallback string"))
    }

    /// `transcode_loop`.
    fn run(&self, bytes: &[u8], options: &Options) -> Result<Vec<u8>, String> {
        let same = self.from == self.to;
        let replacement = if options.invalid || options.undef {
            self.replacement(options)?
        } else {
            Vec::new()
        };
        let mut out = Vec::with_capacity(bytes.len());
        let write_ascii = |text: &str, out: &mut Vec<u8>| {
            text.chars().for_each(|c| {
                self.target.write(c, out);
            })
        };
        if options.attr {
            write_ascii("\"", &mut out);
        }
        let mut at = bytes.len()
            - self
                .source
                .units(bytes)
                .map(|(_, b)| b.len())
                .sum::<usize>();
        let mut after_cr = false;
        for (unit, raw) in self.source.units(bytes) {
            at += raw.len();
            let c = match unit {
                Unit::Char(c, _) => c,
                _ if same && !(options.invalid && matches!(unit, Unit::Invalid { .. })) => {
                    out.extend_from_slice(raw);
                    continue;
                }
                Unit::Invalid {
                    again, incomplete, ..
                } => {
                    if !options.invalid {
                        return Err(self.invalid(raw, &bytes[at..at + again], incomplete));
                    }
                    out.extend_from_slice(&replacement);
                    continue;
                }
                Unit::Undefined(_) => {
                    if options.undef {
                        out.extend_from_slice(&replacement);
                        continue;
                    }
                    let source = string_in(raw.to_vec(), self.from);
                    if let Some(table) = &options.fallback {
                        if let Some(text) = self.fallback(table, &source)? {
                            out.extend(text);
                            continue;
                        }
                    }
                    let binary = string_in(raw.to_vec(), "ASCII-8BIT");
                    let shown = with_host(|h| h.inspect(&binary));
                    return Err(self.undefined(&shown, self.from, "UTF-8", source));
                }
            };
            let was_cr = std::mem::replace(&mut after_cr, c == '\r');
            let text = match (c, options.newline) {
                ('\r', Some(Newline::Lf)) => Some("\n"),
                ('\n', Some(Newline::Lf)) if was_cr => Some(""),
                ('\n', Some(Newline::Crlf)) => Some("\r\n"),
                ('\n', Some(Newline::Cr)) => Some("\r"),
                ('&', _) if options.xml => Some("&amp;"),
                ('<', _) if options.xml => Some("&lt;"),
                ('>', _) if options.xml => Some("&gt;"),
                ('"', _) if options.attr => Some("&quot;"),
                _ => None,
            };
            if let Some(text) = text {
                write_ascii(text, &mut out);
                continue;
            }
            if self.target.write(c, &mut out) {
                continue;
            }
            if options.xml {
                write_ascii(&format!("&#x{:X};", u32::from(c)), &mut out);
            } else if options.undef {
                out.extend_from_slice(&replacement);
            } else {
                let source = if self.from == "UTF-8" {
                    self.from
                } else {
                    "UTF-8"
                };
                let unit = new_str(c.to_string());
                let text = match &options.fallback {
                    Some(table) => self.fallback(table, &unit)?,
                    None => None,
                };
                let Some(text) = text else {
                    let shown = format!("U+{:04X}", u32::from(c));
                    return Err(self.undefined(&shown, source, self.to, unit));
                };
                out.extend(text);
            }
        }
        if options.attr {
            write_ascii("\"", &mut out);
        }
        Ok(out)
    }
}

fn no_converter(from: &str, to: &str) -> String {
    raise_exc(
        "Encoding::ConverterNotFoundError",
        &format!("code converter not found ({from} to {to})"),
    )
}

/// `String#encode` / `#encode!`. A real conversion, not `force_encoding`'s
/// relabelling: the characters stay and the bytes change.
pub(super) fn encode(recv: &Value, name: &str, args: &[Value]) -> Result<Value, String> {
    frozen_guard(recv, name, STRING_MUTATORS)?;
    let options = args
        .last()
        .filter(|a| with_host(|h| h.as_hash(a)).is_some());
    let names = &args[..args.len() - usize::from(options.is_some())];
    let options = Options::read(options)?;
    let (bytes, label) = with_host(|h| (h.string_bytes(recv), h.string_encoding(recv)));
    let label = label.unwrap_or("UTF-8");
    let finish = |bytes: Vec<u8>, to: &'static str| {
        let content = if to == BROKEN_UTF8 {
            RStr::from_utf8(bytes)
        } else {
            RStr::Bytes(bytes, to)
        };
        with_host(|h| {
            if let Some(info) = encoding_info(to) {
                h.load_encoding(info);
            }
            if name == "encode!" {
                h.set_rstr(recv, content);
                recv.clone()
            } else {
                h.new_rstr(content)
            }
        })
    };
    if names.is_empty() && !options.rewrites_text() && !options.invalid {
        return Ok(finish(bytes, label));
    }
    let to = names
        .first()
        .map_or(Ok(label.to_string()), named_encoding)?;
    let from = match names.get(1) {
        Some(v) if !matches!(v, Value::Undef) => named_encoding(v)?,
        _ => label.to_string(),
    };
    let (from_info, to_info) = (encoding_info(&from), encoding_info(&to));
    let (Some(from_info), Some(to_info)) = (from_info, to_info) else {
        return Err(no_converter(&from, &to));
    };
    let (from, to) = (from_info.name, to_info.name);
    if !options.rewrites_text()
        && ((from == to && !options.invalid)
            || (from != to
                && from_info.ascii_compatible
                && to_info.ascii_compatible
                && bytes.is_ascii()))
    {
        return Ok(finish(bytes, to));
    }
    let (Some(source), Some(target)) = (Codec::of(from), Codec::of(to)) else {
        return Err(no_converter(from, to));
    };
    let conversion = Conversion {
        from,
        to,
        source,
        target,
    };
    Ok(finish(conversion.run(&bytes, &options)?, to))
}

/// `Integer#chr` of the code point `n` in the encoding `enc` (`int_chr`).
pub(super) fn chr(n: i64, enc: &str) -> Result<Value, String> {
    let invalid = || raise_exc("RangeError", &format!("invalid codepoint 0x{n:X} in {enc}"));
    let (Some(info), Some(codec)) = (encoding_info(enc), Codec::of(enc)) else {
        return Err(invalid());
    };
    let code = u32::try_from(n).map_err(|_| invalid())?;
    let bytes = if codec.is_unicode() {
        let c = char::from_u32(code).ok_or_else(invalid)?;
        codec.encode(c.encode_utf8(&mut [0; 4])).unwrap_or_default()
    } else {
        let all = code.to_be_bytes();
        let bytes = all[all.iter().take(3).take_while(|&&b| b == 0).count()..].to_vec();
        let whole = codec.units(&bytes).next().is_some_and(|(unit, raw)| {
            raw.len() == bytes.len() && !matches!(unit, Unit::Invalid { .. })
        });
        if !whole {
            return Err(if code <= 0xFF || bytes.len() > 1 {
                invalid()
            } else {
                raise_exc("RangeError", &format!("{n} out of char range"))
            });
        }
        bytes
    };
    Ok(string_in(bytes, info.name))
}

/// String methods that read or compare the bytes whatever the encoding.
const BYTE_METHODS: &[&str] = &[
    "<=>",
    "byteindex",
    "byterindex",
    "bytesplice",
    "append_as_bytes",
    "replace",
    "initialize_copy",
    "force_encoding",
    "frozen?",
    "object_id",
];

/// Methods reading the String as ASCII source, which MRI refuses on an
/// encoding that is not a superset of ASCII.
const ASCII_METHODS: &[&str] = &["to_i", "to_f", "to_r", "to_c", "hex", "oct", "%"];

const CASE_METHODS: &[&str] = &[
    "upcase",
    "downcase",
    "capitalize",
    "swapcase",
    "upcase!",
    "downcase!",
    "capitalize!",
    "swapcase!",
];

/// A String method on a receiver whose encoding's characters are not its bytes
/// one by one: the method runs on the text the bytes spell and its String
/// results are spelled back. `None` leaves the call to the byte methods.
pub(super) fn dispatch_encoded(
    recv: &Value,
    name: &str,
    args: &[Value],
    block: Option<&Value>,
) -> Option<Result<Value, String>> {
    let enc = with_host(|h| h.string_encoding(recv))
        .filter(|e| !matches!(*e, BROKEN_UTF8 | "ASCII-8BIT" | "US-ASCII" | "ISO-8859-1"))?;
    let codec = Codec::of(enc)?;
    let ascii_superset = encoding_info(enc)?.ascii_compatible;
    let bytes = with_host(|h| h.string_bytes(recv));
    if name.starts_with("unicode_normalize") && !codec.is_unicode() {
        return Some(Err(raise_exc(
            "Encoding::CompatibilityError",
            &format!("Unicode Normalization not appropriate for {enc}"),
        )));
    }
    if BYTE_METHODS.contains(&name) || (ascii_superset && bytes.is_ascii()) {
        return None;
    }
    let cases = CASE_METHODS.contains(&name);
    if codec.single_byte() && ascii_superset && !cases && name != "casecmp?" {
        return None;
    }
    if !ascii_superset && ASCII_METHODS.contains(&name) {
        return Some(Err(raise_exc(
            "Encoding::CompatibilityError",
            &format!("ASCII incompatible encoding: {enc}"),
        )));
    }
    // MRI reads a dummy encoding's bytes one by one.
    if matches!(codec, Codec::Marked { .. }) && !matches!(name, "ascii_only?" | "dump") {
        return None;
    }
    match name {
        "ascii_only?" => return Some(Ok(Value::Bool(false))),
        "valid_encoding?" => {
            let broken = |(u, _)| matches!(u, Unit::Invalid { .. });
            return Some(Ok(Value::Bool(!codec.units(&bytes).any(broken))));
        }
        "inspect" => return Some(Ok(new_str(with_host(|h| h.inspect(recv))))),
        "dump" => {
            let dumped = match super::dispatch_string_body(recv, name, args, None) {
                Ok(v) => with_host(|h| h.as_str(&v)).unwrap_or_default(),
                Err(e) => return Some(Err(e)),
            };
            return Some(Ok(if ascii_superset {
                string_in(dumped.into_bytes(), enc)
            } else {
                let epilogue = format!("{dumped}.dup.force_encoding(\"{enc}\")");
                string_in(epilogue.into_bytes(), "ASCII-8BIT")
            }));
        }
        "scrub" | "scrub!" => return Some(scrub(recv, name, args, block, codec, enc, &bytes)),
        _ if super::BROKEN_UTF8_BYTE_METHODS.contains(&name) => return None,
        _ => {}
    }
    Some(on_text(recv, name, args, block, codec, enc, &bytes))
}

fn scrub(
    recv: &Value,
    name: &str,
    args: &[Value],
    block: Option<&Value>,
    codec: Codec,
    enc: &'static str,
    bytes: &[u8],
) -> Result<Value, String> {
    frozen_guard(recv, name, STRING_MUTATORS)?;
    let given = args.first().filter(|a| !matches!(a, Value::Undef));
    let default = codec.encode("\u{FFFD}").unwrap_or_else(|_| b"?".to_vec());
    let mut out = Vec::with_capacity(bytes.len());
    for (unit, raw) in codec.units(bytes) {
        match (unit, given, block) {
            (Unit::Invalid { .. }, Some(v), _) => {
                out.extend(with_host(|h| h.string_bytes(v)));
            }
            (Unit::Invalid { .. }, None, Some(b)) => {
                let v = call_proc(b, &[string_in(raw.to_vec(), enc)])?;
                out.extend(with_host(|h| h.string_bytes(&v)));
            }
            (Unit::Invalid { .. }, None, None) => out.extend_from_slice(&default),
            _ => out.extend_from_slice(raw),
        }
    }
    if name == "scrub" {
        return Ok(string_in(out, enc));
    }
    with_host(|h| h.set_rstr(recv, RStr::Bytes(out, enc)));
    Ok(recv.clone())
}

fn on_text(
    recv: &Value,
    name: &str,
    args: &[Value],
    block: Option<&Value>,
    codec: Codec,
    enc: &'static str,
    bytes: &[u8],
) -> Result<Value, String> {
    // The characters, a broken sequence being one of its own.
    let chars = || -> Vec<Value> {
        let unit = |(_, raw): (Unit, &[u8])| string_in(raw.to_vec(), enc);
        codec.units(bytes).map(unit).collect()
    };
    let list = |v: Value, each: bool| -> Result<Value, String> {
        if !each {
            return Ok(v);
        }
        let out = dispatch(&v, "each", &[], block.cloned())?;
        Ok(if block.is_some() { recv.clone() } else { out })
    };
    let each = name.starts_with("each_");
    match name {
        "length" | "size" => return Ok(Value::Int(codec.units(bytes).count() as i64)),
        "chars" | "each_char" => return list(new_arr(chars()), each),
        "ord" | "codepoints" | "each_codepoint" => {
            let codes = codec.units(bytes).map(|(unit, raw)| match unit {
                Unit::Char(c, _) if codec.is_unicode() => Ok(Value::Int(i64::from(u32::from(c)))),
                Unit::Invalid { .. } => Err(()),
                _ => Ok(Value::Int(i64::from(code_of(raw)))),
            });
            let take = if name == "ord" { 1 } else { usize::MAX };
            let codes: Result<Vec<Value>, ()> = codes.take(take).collect();
            let codes = codes.map_err(|()| {
                raise_exc("ArgumentError", &format!("invalid byte sequence in {enc}"))
            })?;
            if name != "ord" {
                return list(new_arr(codes), each);
            }
            return codes
                .into_iter()
                .next()
                .ok_or_else(|| raise_exc("ArgumentError", "empty string"));
        }
        "each_line" => return list(on_text(recv, "lines", args, None, codec, enc, bytes)?, true),
        "each_grapheme_cluster" => {
            let all = on_text(recv, "grapheme_clusters", args, None, codec, enc, bytes)?;
            return list(all, true);
        }
        _ => {}
    }
    frozen_guard(recv, name, STRING_MUTATORS)?;
    let Some(text) = codec.decode(bytes) else {
        return Err(raise_exc(
            "ArgumentError",
            &format!("invalid byte sequence in {enc}"),
        ));
    };
    let mut plain = Vec::with_capacity(args.len());
    for arg in args {
        if with_host(|h| h.class_of(arg)) == "Regexp"
            && !encoding_info(enc).is_some_and(|i| i.ascii_compatible)
        {
            return Err(raise_exc(
                "Encoding::CompatibilityError",
                &format!("incompatible encoding regexp match (US-ASCII regexp with {enc} string)"),
            ));
        }
        plain.push(if with_host(|h| h.is_a(arg, "String")) {
            with_host(|h| h.check_encoding_compatible(recv, arg))?;
            let raw = with_host(|h| h.string_bytes(arg));
            match codec.decode(&raw) {
                Some(t) => new_str(t),
                None => arg.clone(),
            }
        } else {
            arg.clone()
        });
    }
    // Only the ISO-8859 and Windows encodings and the Unicode ones map the case
    // of letters beyond ASCII.
    let maps_case =
        codec.is_unicode() || enc.starts_with("ISO-8859") || enc.starts_with("Windows-125");
    if CASE_METHODS.contains(&name) && plain.is_empty() && !maps_case {
        plain.push(with_host(|h| h.new_symbol("ascii")));
    }
    let copy = new_str(text.clone());
    let out = super::dispatch_string(&copy, name, &plain, block.cloned())?;
    let spelled = |v: &Value| -> Option<Result<Vec<u8>, String>> {
        let text = with_host(|h| h.as_str(v))?;
        Some(codec.encode(&text).map_err(|c| {
            raise_exc(
                "RangeError",
                &format!("invalid codepoint 0x{:X} in {enc}", u32::from(c)),
            )
        }))
    };
    if name.ends_with('!') || STRING_MUTATORS.contains(&name) {
        if let Some(bytes) = spelled(&copy) {
            let bytes = bytes?;
            with_host(|h| h.set_rstr(recv, RStr::Bytes(bytes, enc)));
        }
        if matches!((&out, &copy), (Value::Obj(a), Value::Obj(b)) if a == b) {
            return Ok(recv.clone());
        }
    }
    if let Some(bytes) = spelled(&out) {
        return Ok(string_in(bytes?, enc));
    }
    let Some(items) = with_host(|h| h.as_array(&out)) else {
        return Ok(out);
    };
    let items: Result<Vec<Value>, String> = items
        .iter()
        .map(|v| match spelled(v) {
            Some(bytes) => Ok(string_in(bytes?, enc)),
            None => Ok(v.clone()),
        })
        .collect();
    Ok(new_arr(items?))
}
