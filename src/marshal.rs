//! `Marshal.dump` / `Marshal.load`, ported from MRI's `marshal.c` (format 4.8).
//!
//! The byte stream is MRI's: the same type tags, the same `w_long` integer
//! packing, the same symbol table (`:`/`;`) and object-link table (`@`), and
//! the same choice of which values are remembered for linking — so a dump is
//! byte-identical to MRI's and either side can load the other's.
//!
//! Values are inspected through `RubyHost::marshal_view`; user hooks
//! (`marshal_dump`/`marshal_load`, `_dump`/`_load`) run through ordinary method
//! dispatch.

use std::collections::HashMap;

use fusevm::Value;
use indexmap::IndexMap;
use num_bigint::{BigInt, Sign};
use num_traits::{Signed, ToPrimitive, Zero};

use crate::builtins::{dispatch, raise_exc};
use crate::host::{with_host, MarshalView, RKey};

pub const MAJOR_VERSION: u8 = 4;
pub const MINOR_VERSION: u8 = 8;

const TYPE_NIL: u8 = b'0';
const TYPE_TRUE: u8 = b'T';
const TYPE_FALSE: u8 = b'F';
const TYPE_FIXNUM: u8 = b'i';
const TYPE_EXTENDED: u8 = b'e';
const TYPE_UCLASS: u8 = b'C';
const TYPE_OBJECT: u8 = b'o';
const TYPE_DATA: u8 = b'd';
const TYPE_USERDEF: u8 = b'u';
const TYPE_USRMARSHAL: u8 = b'U';
const TYPE_FLOAT: u8 = b'f';
const TYPE_BIGNUM: u8 = b'l';
const TYPE_STRING: u8 = b'"';
const TYPE_REGEXP: u8 = b'/';
const TYPE_ARRAY: u8 = b'[';
const TYPE_HASH: u8 = b'{';
const TYPE_HASH_DEF: u8 = b'}';
const TYPE_STRUCT: u8 = b'S';
const TYPE_MODULE_OLD: u8 = b'M';
const TYPE_CLASS: u8 = b'c';
const TYPE_MODULE: u8 = b'm';
const TYPE_SYMBOL: u8 = b':';
const TYPE_SYMLINK: u8 = b';';
const TYPE_IVAR: u8 = b'I';
const TYPE_LINK: u8 = b'@';

/// The slots `exception_initialize` keeps on an exception (its message and
/// the per-class fields): the dump carries the message as `mesg`, the rest are
/// not Ruby-visible instance variables.
const EXCEPTION_SLOTS: [&str; 9] = [
    "message",
    "tag",
    "value",
    "args",
    "private_call?",
    "name",
    "errno",
    "key",
    "receiver",
];

/// `ARG_ENCODING_NONE` (`/n`): the Regexp option bit a binary regexp carries.
const REGEXP_NOENCODING: u8 = 32;
/// `ARG_ENCODING_FIXED`: set on a Regexp whose source is not ASCII-only.
const REGEXP_FIXEDENCODING: u8 = 16;

fn sym(name: &str) -> Value {
    with_host(|h| h.new_symbol(name))
}

fn respond_to(v: &Value, m: &str) -> Result<bool, String> {
    let r = dispatch(v, "respond_to?", &[sym(m), Value::Bool(true)], None)?;
    Ok(with_host(|h| h.truthy(&r)))
}

/// What a dumped value is remembered under for `@` links: a heap object by its
/// identity, a flonum by its bits (equal flonums are one VALUE in MRI).
#[derive(Hash, PartialEq, Eq)]
enum Ident {
    Obj(u32),
    Flonum(u64),
}

/// Whether MRI stores `d` as an immediate flonum rather than a heap Float
/// (`rb_float_new_inline`): only flonums of equal value share an identity.
fn is_flonum(d: f64) -> bool {
    let bits = d.to_bits();
    let b = ((bits >> 60) & 0x7) as i64;
    (bits != 0x3000_0000_0000_0000 && ((b - 3) & !0x01) == 0) || bits == 0
}

/// The encoding marker `encoding_name` gives a String: `None` for binary,
/// `Some(true)`/`Some(false)` for UTF-8/US-ASCII (the short `E` ivar), else the
/// name for the long `encoding` ivar.
enum EncName {
    Binary,
    Short(bool),
    Named(&'static str),
}

fn enc_name(enc: Option<&'static str>) -> EncName {
    match enc {
        None | Some(crate::host::BROKEN_UTF8) => EncName::Short(true),
        Some("ASCII-8BIT") => EncName::Binary,
        Some("US-ASCII") => EncName::Short(false),
        Some(other) => EncName::Named(other),
    }
}

struct Dumper {
    out: Vec<u8>,
    symbols: HashMap<String, usize>,
    data: HashMap<Ident, usize>,
    num_entries: usize,
    /// The encoding-name Strings already written, by name: MRI caches one per
    /// dump, so a second use is an `@` link to the first.
    encodings: HashMap<&'static str, Value>,
}

impl Dumper {
    fn byte(&mut self, b: u8) {
        self.out.push(b);
    }

    /// `ruby_marshal_write_long`.
    fn long(&mut self, x: i64) -> Result<(), String> {
        if !(-(1i64 << 31)..(1i64 << 31)).contains(&x) {
            return Err(raise_exc("TypeError", "long too big to dump"));
        }
        if x == 0 {
            self.byte(0);
        } else if 0 < x && x < 123 {
            self.byte((x + 5) as u8);
        } else if -124 < x && x < 0 {
            self.byte(((x - 5) & 0xff) as u8);
        } else {
            let mut buf = Vec::new();
            let mut x = x;
            for i in 1..=8i8 {
                buf.push((x & 0xff) as u8);
                x >>= 8;
                if x == 0 {
                    self.byte(i as u8);
                    break;
                }
                if x == -1 {
                    self.byte((-i) as u8);
                    break;
                }
            }
            self.out.extend(buf);
        }
        Ok(())
    }

    fn bytes(&mut self, b: &[u8]) -> Result<(), String> {
        self.long(b.len() as i64)?;
        self.out.extend_from_slice(b);
        Ok(())
    }

    fn remember(&mut self, id: Ident) {
        self.data.insert(id, self.num_entries);
        self.num_entries += 1;
    }

    /// `w_symbol`: a symbol's first occurrence spells it (with an encoding
    /// ivar when it is not ASCII); later ones link to it.
    fn symbol(&mut self, name: &str) -> Result<(), String> {
        if let Some(&n) = self.symbols.get(name) {
            self.byte(TYPE_SYMLINK);
            return self.long(n as i64);
        }
        let ascii = name.is_ascii();
        if !ascii {
            self.byte(TYPE_IVAR);
        }
        self.byte(TYPE_SYMBOL);
        self.bytes(name.as_bytes())?;
        let n = self.symbols.len();
        self.symbols.insert(name.to_string(), n);
        if !ascii {
            self.long(1)?;
            self.symbol("E")?;
            self.byte(TYPE_TRUE);
        }
        Ok(())
    }

    /// `w_encoding` for one String/Regexp: the `E`/`encoding` ivar pair.
    fn encoding(&mut self, enc: &EncName, limit: i64) -> Result<(), String> {
        match enc {
            EncName::Binary => Ok(()),
            EncName::Short(utf8) => {
                self.symbol("E")?;
                self.byte(if *utf8 { TYPE_TRUE } else { TYPE_FALSE });
                Ok(())
            }
            EncName::Named(name) => {
                self.symbol("encoding")?;
                let s = match self.encodings.get(name) {
                    Some(s) => s.clone(),
                    None => {
                        let s = with_host(|h| {
                            h.new_byte_string(name.as_bytes().to_vec(), "ASCII-8BIT")
                        });
                        self.encodings.insert(name, s.clone());
                        s
                    }
                };
                self.object(&s, limit)
            }
        }
    }

    /// `w_float`: the shortest round-trip digits, laid out as MRI does.
    fn float(&mut self, d: f64) -> Result<(), String> {
        let text = if d.is_infinite() {
            if d < 0.0 { "-inf" } else { "inf" }.to_string()
        } else if d.is_nan() {
            "nan".to_string()
        } else if d == 0.0 {
            if d.is_sign_negative() { "-0" } else { "0" }.to_string()
        } else {
            // `{:e}` is the shortest representation that round-trips — the
            // digits `ruby_dtoa` mode 0 produces.
            let e = format!("{:e}", d.abs());
            let (mant, exp) = e.split_once('e').expect("LowerExp has an exponent");
            let digits: String = mant.chars().filter(|c| *c != '.').collect();
            let decpt = exp.parse::<i64>().expect("exponent") + 1;
            let digs = digits.len() as i64;
            let mut s = String::new();
            if d < 0.0 {
                s.push('-');
            }
            if decpt < -3 || decpt > digs {
                s.push_str(&digits[..1]);
                if digs > 1 {
                    s.push('.');
                    s.push_str(&digits[1..]);
                }
                s.push_str(&format!("e{}", decpt - 1));
            } else if decpt > 0 {
                s.push_str(&digits[..decpt as usize]);
                if digs > decpt {
                    s.push('.');
                    s.push_str(&digits[decpt as usize..]);
                }
            } else {
                s.push_str("0.");
                s.push_str(&"0".repeat((-decpt) as usize));
                s.push_str(&digits);
            }
            s
        };
        self.bytes(text.as_bytes())
    }

    /// A `T_BIGNUM` body: sign, length in 16-bit words, little-endian words.
    fn bignum(&mut self, b: &BigInt) -> Result<(), String> {
        self.byte(TYPE_BIGNUM);
        self.byte(if b.is_negative() { b'-' } else { b'+' });
        let mut le = b.magnitude().to_bytes_le();
        if le.len() % 2 == 1 {
            le.push(0);
        }
        self.long((le.len() / 2) as i64)?;
        self.out.extend(le);
        Ok(())
    }

    /// `w_class`: the type tag then the class path as a symbol.
    fn class(&mut self, tag: u8, class: &str) -> Result<(), String> {
        if class.starts_with("#<") {
            return Err(raise_exc(
                "TypeError",
                &format!("can't dump anonymous class {class}"),
            ));
        }
        self.byte(tag);
        self.symbol(class)
    }

    /// `w_objivar`-style ivar list: count, then name/value pairs.
    fn ivars(&mut self, ivars: &[(String, Value)], limit: i64) -> Result<(), String> {
        self.long(ivars.len() as i64)?;
        for (name, v) in ivars {
            self.symbol(name)?;
            self.object(v, limit)?;
        }
        Ok(())
    }

    /// `w_object`.
    fn object(&mut self, v: &Value, limit: i64) -> Result<(), String> {
        if limit == 0 {
            return Err(raise_exc("ArgumentError", "exceed depth limit"));
        }
        match v {
            Value::Undef => {
                self.byte(TYPE_NIL);
                return Ok(());
            }
            Value::Bool(true) => {
                self.byte(TYPE_TRUE);
                return Ok(());
            }
            Value::Bool(false) => {
                self.byte(TYPE_FALSE);
                return Ok(());
            }
            Value::Int(n) => {
                let n = *n;
                // A Fixnum is 63 bits; one that does not fit `w_long`'s 32 is
                // written as a Bignum body (`w_bigfixnum`) without being
                // remembered, and a wider one is a heap Bignum, remembered.
                if (-(1i64 << 30)..(1i64 << 30)).contains(&n) {
                    self.byte(TYPE_FIXNUM);
                    return self.long(n);
                }
                if !(-(1i64 << 62)..(1i64 << 62)).contains(&n) {
                    self.num_entries += 1;
                }
                return self.bignum(&BigInt::from(n));
            }
            Value::Float(d) => {
                if is_flonum(*d) {
                    if let Some(&n) = self.data.get(&Ident::Flonum(d.to_bits())) {
                        self.byte(TYPE_LINK);
                        return self.long(n as i64);
                    }
                    self.remember(Ident::Flonum(d.to_bits()));
                } else {
                    // A heap Float is its own object: remembered, never linked.
                    self.num_entries += 1;
                }
                self.byte(TYPE_FLOAT);
                return self.float(*d);
            }
            _ => {}
        }
        let Value::Obj(id) = v else {
            let cls = with_host(|h| h.class_of(v));
            return Err(raise_exc("TypeError", &format!("can't dump {cls}")));
        };
        let view = with_host(|h| h.marshal_view(v));
        if let MarshalView::Sym(name) = &view {
            return self.symbol(name);
        }
        if let Some(&n) = self.data.get(&Ident::Obj(*id)) {
            self.byte(TYPE_LINK);
            return self.long(n as i64);
        }
        let limit = if limit > 0 { limit - 1 } else { limit };

        if let MarshalView::Object { class, .. } = &view {
            if respond_to(v, "marshal_dump")? {
                self.remember(Ident::Obj(*id));
                let data = dispatch(v, "marshal_dump", &[], None)?;
                self.class(TYPE_USRMARSHAL, class)?;
                return self.object(&data, limit);
            }
            if respond_to(v, "_dump")? {
                let data = dispatch(v, "_dump", &[Value::Int(limit)], None)?;
                let Some(bytes) = with_host(|h| h.str_bytes(&data).map(<[u8]>::to_vec)) else {
                    return Err(raise_exc("TypeError", "_dump() must return string"));
                };
                let enc = enc_name(with_host(|h| h.string_encoding(&data)));
                let hasiv = !matches!(enc, EncName::Binary);
                if hasiv {
                    self.byte(TYPE_IVAR);
                }
                self.class(TYPE_USERDEF, class)?;
                self.bytes(&bytes)?;
                if hasiv {
                    self.long(1)?;
                    self.encoding(&enc, limit)?;
                }
                self.remember(Ident::Obj(*id));
                return Ok(());
            }
        }

        self.remember(Ident::Obj(*id));
        match view {
            MarshalView::Str { bytes, enc } => {
                let enc = enc_name(enc);
                let hasiv = !matches!(enc, EncName::Binary);
                if hasiv {
                    self.byte(TYPE_IVAR);
                }
                self.byte(TYPE_STRING);
                self.bytes(&bytes)?;
                if hasiv {
                    self.long(1)?;
                    self.encoding(&enc, limit)?;
                }
            }
            MarshalView::Big(b) => self.bignum(&b)?,
            MarshalView::Array(items) => {
                self.byte(TYPE_ARRAY);
                self.long(items.len() as i64)?;
                for x in &items {
                    self.object(x, limit)?;
                }
            }
            MarshalView::Hash {
                pairs,
                default,
                has_proc,
                by_identity,
            } => {
                if by_identity {
                    self.byte(TYPE_UCLASS);
                    self.symbol("Hash")?;
                }
                let has_default = !matches!(default, Value::Undef);
                if !has_default && has_proc {
                    return Err(raise_exc("TypeError", "can't dump hash with default proc"));
                }
                self.byte(if has_default {
                    TYPE_HASH_DEF
                } else {
                    TYPE_HASH
                });
                self.long(pairs.len() as i64)?;
                for (k, x) in &pairs {
                    self.object(k, limit)?;
                    self.object(x, limit)?;
                }
                if has_default {
                    self.object(&default, limit)?;
                }
            }
            // A Set is dumped as MRI's compat form: an Object holding `@hash`,
            // a Hash of its members mapped to true with a false default.
            MarshalView::Set(items) => {
                let map: IndexMap<RKey, Value> = with_host(|h| {
                    items
                        .iter()
                        .map(|x| (h.value_to_key(x), Value::Bool(true)))
                        .collect()
                });
                let hash = with_host(|h| h.new_hash_with_default(map, Value::Bool(false)));
                self.class(TYPE_OBJECT, "Set")?;
                self.ivars(&[("@hash".to_string(), hash)], limit)?;
            }
            // `range_dumper`: an Object with `excl`, `begin`, `end`.
            MarshalView::Range { lo, hi, excl } => {
                self.class(TYPE_OBJECT, "Range")?;
                self.ivars(
                    &[
                        ("excl".to_string(), Value::Bool(excl)),
                        ("begin".to_string(), lo),
                        ("end".to_string(), hi),
                    ],
                    limit,
                )?;
            }
            // Rational and Complex define `marshal_dump` as `[a, b]`.
            MarshalView::Rational(r) => {
                let (n, d) = with_host(|h| {
                    (
                        h.new_bigint(r.numer().clone()),
                        h.new_bigint(r.denom().clone()),
                    )
                });
                let pair = with_host(|h| h.new_array(vec![n, d]));
                self.class(TYPE_USRMARSHAL, "Rational")?;
                self.object(&pair, limit)?;
            }
            // `Date#marshal_dump`: `[nth, jd, df, sf, of, sg]`.
            MarshalView::Date(jd) => {
                let parts = crate::builtins::date_marshal_parts(jd);
                let arr = with_host(|h| h.new_array(parts));
                self.class(TYPE_USRMARSHAL, "Date")?;
                self.object(&arr, limit)?;
            }
            MarshalView::DateTime(dt) => {
                let parts = crate::builtins::datetime_marshal_parts(&dt);
                let arr = with_host(|h| h.new_array(parts));
                self.class(TYPE_USRMARSHAL, "DateTime")?;
                self.object(&arr, limit)?;
            }
            MarshalView::Complex(re, im) => {
                let pair = with_host(|h| h.new_array(vec![re, im]));
                self.class(TYPE_USRMARSHAL, "Complex")?;
                self.object(&pair, limit)?;
            }
            MarshalView::Regexp { source, options } => {
                let ascii = source.is_ascii();
                let opts = options | if ascii { 0 } else { REGEXP_FIXEDENCODING };
                self.byte(TYPE_IVAR);
                self.byte(TYPE_REGEXP);
                self.bytes(source.as_bytes())?;
                self.byte(opts);
                self.long(1)?;
                self.encoding(&EncName::Short(!ascii), limit)?;
            }
            MarshalView::Class { name, module } => {
                if name.starts_with("#<") {
                    let word = if module { "module" } else { "class" };
                    return Err(raise_exc(
                        "TypeError",
                        &format!("can't dump anonymous {word} {name}"),
                    ));
                }
                self.byte(if module { TYPE_MODULE } else { TYPE_CLASS });
                self.bytes(name.as_bytes())?;
            }
            MarshalView::Struct {
                class,
                members,
                values,
            } => {
                self.class(TYPE_STRUCT, &class)?;
                self.long(members.len() as i64)?;
                for (m, x) in members.iter().zip(&values) {
                    self.symbol(m)?;
                    self.object(x, limit)?;
                }
            }
            MarshalView::Object {
                class,
                exception,
                ivars,
            } => {
                let mut list: Vec<(String, Value)> = Vec::new();
                if exception {
                    // An exception's message and backtrace are the internal
                    // `mesg`/`bt` ivars, ahead of its own.
                    let mesg = ivars
                        .iter()
                        .find(|(n, _)| n == "message")
                        .map_or(Value::Undef, |(_, m)| m.clone());
                    let bt = dispatch(v, "backtrace", &[], None)?;
                    list.push(("mesg".to_string(), mesg));
                    list.push(("bt".to_string(), bt));
                }
                list.extend(
                    ivars
                        .into_iter()
                        .filter(|(n, _)| !(exception && EXCEPTION_SLOTS.contains(&n.as_str())))
                        .map(|(n, x)| (format!("@{n}"), x)),
                );
                self.class(TYPE_OBJECT, &class)?;
                self.ivars(&list, limit)?;
            }
            MarshalView::Sym(_) => unreachable!("symbols return above"),
            // IO and MatchData are their own core types, which `w_object` cannot
            // dump at all; everything else left over is typed data without a
            // `_dump_data`.
            MarshalView::Other(cls) => {
                let msg = if matches!(cls.as_str(), "IO" | "File" | "MatchData") {
                    format!("can't dump {cls}")
                } else {
                    format!("no _dump_data is defined for class {cls}")
                };
                return Err(raise_exc("TypeError", &msg));
            }
        }
        Ok(())
    }
}

/// `Marshal.dump(obj, limit = -1)`: the 4.8 byte stream as a binary String.
pub fn dump(obj: &Value, limit: i64) -> Result<Vec<u8>, String> {
    let mut d = Dumper {
        out: vec![MAJOR_VERSION, MINOR_VERSION],
        symbols: HashMap::new(),
        data: HashMap::new(),
        num_entries: 0,
        encodings: HashMap::new(),
    };
    d.object(obj, limit)?;
    Ok(d.out)
}

struct Loader<'a> {
    src: &'a [u8],
    pos: usize,
    symbols: Vec<String>,
    entries: Vec<Value>,
    proc: Option<Value>,
    freeze: bool,
}

fn short() -> String {
    raise_exc("ArgumentError", "marshal data too short")
}

impl Loader<'_> {
    fn byte(&mut self) -> Result<u8, String> {
        let b = *self.src.get(self.pos).ok_or_else(short)?;
        self.pos += 1;
        Ok(b)
    }

    /// `r_long`.
    fn long(&mut self) -> Result<i64, String> {
        let c = self.byte()? as i8 as i64;
        if c == 0 {
            return Ok(0);
        }
        if c > 0 {
            if 4 < c && c < 128 {
                return Ok(c - 5);
            }
            let mut x = 0i64;
            for i in 0..c {
                x |= (self.byte()? as i64) << (8 * i);
            }
            Ok(x)
        } else {
            if -129 < c && c < -4 {
                return Ok(c + 5);
            }
            let n = -c;
            let mut x = -1i64;
            for i in 0..n {
                x &= !(0xff << (8 * i));
                x |= (self.byte()? as i64) << (8 * i);
            }
            Ok(x)
        }
    }

    fn bytes(&mut self) -> Result<Vec<u8>, String> {
        let len = self.long()?;
        let len = usize::try_from(len).map_err(|_| short())?;
        let end = self.pos.checked_add(len).ok_or_else(short)?;
        let b = self.src.get(self.pos..end).ok_or_else(short)?.to_vec();
        self.pos = end;
        Ok(b)
    }

    /// `r_symbol`: a symbol spelled here (possibly with an encoding ivar) or a
    /// link to one already read.
    fn symbol(&mut self) -> Result<String, String> {
        match self.byte()? {
            TYPE_IVAR => {
                if self.byte()? != TYPE_SYMBOL {
                    return Err(raise_exc(
                        "ArgumentError",
                        "dump format error for symbol(0x49)",
                    ));
                }
                let s = self.symreal()?;
                let n = self.long()?;
                for _ in 0..n {
                    self.symbol()?;
                    self.object()?;
                }
                Ok(s)
            }
            TYPE_SYMBOL => self.symreal(),
            TYPE_SYMLINK => self.symlink(),
            t => Err(raise_exc(
                "ArgumentError",
                &format!("dump format error for symbol(0x{t:x})"),
            )),
        }
    }

    fn symreal(&mut self) -> Result<String, String> {
        let s = String::from_utf8_lossy(&self.bytes()?).into_owned();
        self.symbols.push(s.clone());
        Ok(s)
    }

    fn symlink(&mut self) -> Result<String, String> {
        let n = self.long()?;
        usize::try_from(n)
            .ok()
            .and_then(|n| self.symbols.get(n).cloned())
            .ok_or_else(|| raise_exc("ArgumentError", "bad symbol"))
    }

    /// Reserve the next link slot (`r_prepare`), filled once the value exists.
    fn prepare(&mut self) -> usize {
        self.entries.push(Value::Undef);
        self.entries.len() - 1
    }

    fn entry(&mut self, v: Value) -> Value {
        self.entries.push(v.clone());
        v
    }

    /// `r_leave`: freeze if asked, then hand the value to the proc.
    fn leave(&mut self, v: Value) -> Result<Value, String> {
        if self.freeze && with_host(|h| h.classref_name(&v)).is_none() {
            with_host(|h| h.freeze_value(&v));
        }
        self.post_proc(v)
    }

    fn post_proc(&mut self, v: Value) -> Result<Value, String> {
        match &self.proc {
            Some(p) => dispatch(p, "call", &[v], None),
            None => Ok(v),
        }
    }

    fn class_ref(&self, path: &str) -> Result<Value, String> {
        let found = with_host(|h| {
            if h.has_const(path) {
                let v = h.get_const(path);
                h.classref_name(&v).is_some().then_some(v)
            } else if h.class_exists(path)
                || h.is_builtin_class(path)
                || h.struct_def(path).is_some()
            {
                Some(h.class_ref(path))
            } else {
                None
            }
        });
        found.ok_or_else(|| raise_exc("ArgumentError", &format!("undefined class/module {path}")))
    }

    /// The trailing ivars of an `I`-wrapped value: an encoding for a String
    /// or Regexp source, ordinary ivars for anything else.
    fn ivars_onto(&mut self, v: &Value) -> Result<Option<&'static str>, String> {
        let n = self.long()?;
        let mut enc = None;
        for _ in 0..n {
            let name = self.symbol()?;
            let val = self.object()?;
            match name.as_str() {
                "E" => {
                    enc = Some(if with_host(|h| h.truthy(&val)) {
                        "UTF-8"
                    } else {
                        "US-ASCII"
                    })
                }
                "encoding" => {
                    let s = with_host(|h| h.as_str(&val)).unwrap_or_default();
                    enc = crate::host::encoding_info(&s).map(|i| i.name);
                }
                _ => with_host(|h| h.set_ivar_of(v, name.trim_start_matches('@'), val)),
            }
        }
        Ok(enc)
    }

    /// Relabel the bytes of the String `v` with `enc`.
    fn set_encoding(v: &Value, enc: Option<&'static str>) {
        let Some(enc) = enc else {
            return;
        };
        with_host(|h| {
            let bytes = h.str_bytes(v).map(<[u8]>::to_vec).unwrap_or_default();
            let fresh = if enc == "UTF-8" {
                crate::rstr::RStr::from_utf8(bytes)
            } else {
                crate::rstr::RStr::Bytes(bytes, enc)
            };
            h.set_rstr(v, fresh);
        });
    }

    fn object(&mut self) -> Result<Value, String> {
        let t = self.byte()?;
        self.object_of(t)
    }

    /// `r_object_for`: the value whose type tag `t` was just read.
    fn object_of(&mut self, t: u8) -> Result<Value, String> {
        match t {
            TYPE_LINK => {
                let n = self.long()?;
                let v = usize::try_from(n)
                    .ok()
                    .and_then(|n| self.entries.get(n).cloned())
                    .ok_or_else(|| raise_exc("ArgumentError", "dump format error (unlinked)"))?;
                self.post_proc(v)
            }
            TYPE_IVAR => {
                let inner = self.byte()?;
                match inner {
                    TYPE_STRING => {
                        let v = self.string()?;
                        let enc = self.ivars_onto(&v)?;
                        Self::set_encoding(&v, enc);
                        self.leave(v)
                    }
                    TYPE_REGEXP => self.regexp(true),
                    TYPE_SYMBOL => {
                        let s = self.symreal()?;
                        let n = self.long()?;
                        for _ in 0..n {
                            self.symbol()?;
                            self.object()?;
                        }
                        let v = sym(&s);
                        self.leave(v)
                    }
                    TYPE_USERDEF => self.userdef(true),
                    other => {
                        let v = self.object_of(other)?;
                        self.ivars_onto(&v)?;
                        Ok(v)
                    }
                }
            }
            TYPE_NIL => self.leave(Value::Undef),
            TYPE_TRUE => self.leave(Value::Bool(true)),
            TYPE_FALSE => self.leave(Value::Bool(false)),
            TYPE_FIXNUM => {
                let n = self.long()?;
                self.leave(Value::Int(n))
            }
            TYPE_FLOAT => {
                let s = String::from_utf8_lossy(&self.bytes()?).into_owned();
                let d = match s.as_str() {
                    "nan" => f64::NAN,
                    "inf" => f64::INFINITY,
                    "-inf" => f64::NEG_INFINITY,
                    // `strtod` reads the longest numeric prefix (MRI then
                    // appends any legacy mantissa bytes, which 4.8 never writes).
                    _ => {
                        let end = s
                            .find(|c: char| !(c.is_ascii_digit() || "+-.eE".contains(c)))
                            .unwrap_or(s.len());
                        s[..end].parse().unwrap_or(0.0)
                    }
                };
                let v = self.entry(Value::Float(d));
                self.leave(v)
            }
            TYPE_BIGNUM => {
                let sign = self.byte()?;
                let len = usize::try_from(self.long()?).map_err(|_| short())?;
                let end = self.pos.checked_add(len * 2).ok_or_else(short)?;
                let le = self.src.get(self.pos..end).ok_or_else(short)?;
                self.pos = end;
                let mag = BigInt::from_bytes_le(Sign::Plus, le);
                let n = if sign == b'-' { -mag } else { mag };
                let v = match n.to_i64() {
                    Some(i) => Value::Int(i),
                    None => with_host(|h| h.new_bigint(n)),
                };
                let v = self.entry(v);
                self.leave(v)
            }
            TYPE_STRING => {
                let v = self.string()?;
                self.leave(v)
            }
            TYPE_REGEXP => self.regexp(false),
            TYPE_ARRAY => {
                let len = self.long()?;
                let arr = with_host(|h| h.new_array(Vec::new()));
                self.entry(arr.clone());
                for _ in 0..len.max(0) {
                    let x = self.object()?;
                    with_host(|h| h.array_push(&arr, &[x]));
                }
                self.leave(arr)
            }
            TYPE_HASH | TYPE_HASH_DEF => self.hash(t, false),
            TYPE_UCLASS => {
                let path = self.symbol()?;
                let inner = self.byte()?;
                if path == "Hash" && matches!(inner, TYPE_HASH | TYPE_HASH_DEF) {
                    return self.hash(inner, true);
                }
                self.class_ref(&path)?;
                self.object_of(inner)
            }
            TYPE_STRUCT => {
                let idx = self.prepare();
                let path = self.symbol()?;
                self.class_ref(&path)?;
                let Some((members, _)) = with_host(|h| h.struct_def(&path)) else {
                    return Err(raise_exc(
                        "TypeError",
                        &format!("class {path} not a struct"),
                    ));
                };
                let len = self.long()?;
                if len != members.len() as i64 {
                    return Err(raise_exc(
                        "TypeError",
                        &format!("struct {path} not compatible (struct size differs)"),
                    ));
                }
                let obj = with_host(|h| h.new_object(&path));
                self.entries[idx] = obj.clone();
                for m in &members {
                    let slot = self.symbol()?;
                    if &slot != m {
                        return Err(raise_exc(
                            "TypeError",
                            &format!("struct {path} not compatible (:{slot} for :{m})"),
                        ));
                    }
                    let x = self.object()?;
                    with_host(|h| h.set_ivar_of(&obj, m, x));
                }
                if with_host(|h| h.is_data_class(&path)) {
                    with_host(|h| h.freeze_value(&obj));
                }
                self.leave(obj)
            }
            TYPE_USERDEF => self.userdef(false),
            TYPE_USRMARSHAL => {
                let path = self.symbol()?;
                let cls = self.class_ref(&path)?;
                if path == "Date" || path == "DateTime" {
                    let idx = self.prepare();
                    let data = self.object()?;
                    let parts = with_host(|h| h.as_array(&data)).unwrap_or_default();
                    let (Some(Value::Int(nth)), Some(Value::Int(rjd))) =
                        (parts.first().cloned(), parts.get(1).cloned())
                    else {
                        return Err(raise_exc("TypeError", "expected an array"));
                    };
                    let jd = crate::date_core::encode_jd(nth, rjd);
                    let v = if path == "Date" {
                        with_host(|h| h.new_date(jd - crate::host::UNIX_EPOCH_JDN))
                    } else {
                        crate::builtins::datetime_from_marshal(jd, &parts)
                    };
                    self.entries[idx] = v.clone();
                    return self.leave(v);
                }
                if path == "Rational" || path == "Complex" {
                    let idx = self.prepare();
                    let data = self.object()?;
                    let parts = with_host(|h| h.as_array(&data)).unwrap_or_default();
                    let (a, b) = match parts.as_slice() {
                        [a, b] => (a.clone(), b.clone()),
                        _ => {
                            return Err(raise_exc(
                                "ArgumentError",
                                &format!(
                                    "marshaled {} must have an array whose length is 2 but {}",
                                    path.to_lowercase(),
                                    parts.len()
                                ),
                            ))
                        }
                    };
                    let v = if path == "Rational" {
                        let big = |x: &Value| match x {
                            Value::Int(i) => Some(BigInt::from(*i)),
                            other => with_host(|h| h.as_bigint(other)),
                        };
                        match (big(&a), big(&b)) {
                            (Some(n), Some(d)) if !d.is_zero() => {
                                with_host(|h| h.new_rational(num_rational::BigRational::new(n, d)))
                            }
                            _ => return Err(raise_exc("ZeroDivisionError", "divided by 0")),
                        }
                    } else {
                        with_host(|h| h.new_complex(a, b))
                    };
                    self.entries[idx] = v.clone();
                    return self.leave(v);
                }
                let v = with_host(|h| h.new_object(&path));
                let _ = cls;
                if !respond_to(&v, "marshal_load")? {
                    return Err(raise_exc(
                        "TypeError",
                        &format!("instance of {path} needs to have method 'marshal_load'"),
                    ));
                }
                self.entry(v.clone());
                let data = self.object()?;
                dispatch(&v, "marshal_load", &[data], None)?;
                if self.freeze {
                    with_host(|h| h.freeze_value(&v));
                }
                self.post_proc(v)
            }
            TYPE_OBJECT => {
                let idx = self.prepare();
                let path = self.symbol()?;
                self.class_ref(&path)?;
                let n = self.long()?;
                let mut ivars = Vec::new();
                let placeholder = match path.as_str() {
                    "Range" | "Set" => None,
                    _ => {
                        let o = with_host(|h| h.new_object(&path));
                        self.entries[idx] = o.clone();
                        Some(o)
                    }
                };
                for _ in 0..n {
                    let name = self.symbol()?;
                    let x = self.object()?;
                    ivars.push((name, x));
                }
                let get = |k: &str| {
                    ivars
                        .iter()
                        .find(|(n, _)| n == k)
                        .map_or(Value::Undef, |(_, x)| x.clone())
                };
                let v = match (path.as_str(), placeholder) {
                    ("Range", _) => {
                        let excl = with_host(|h| h.truthy(&get("excl")));
                        let r = crate::builtins::make_range(&get("begin"), &get("end"), excl)?;
                        self.entries[idx] = r.clone();
                        r
                    }
                    ("Set", _) => {
                        let members = with_host(|h| {
                            h.as_hash(&get("@hash"))
                                .map(|m| m.keys().map(|k| h.key_value(k)).collect())
                                .unwrap_or_default()
                        });
                        let s = with_host(|h| h.new_set(members));
                        self.entries[idx] = s.clone();
                        s
                    }
                    (_, Some(o)) => {
                        let exception = with_host(|h| h.is_a(&o, "Exception"));
                        for (name, x) in &ivars {
                            match name.as_str() {
                                "mesg" if exception => {
                                    let args: Vec<Value> = if matches!(x, Value::Undef) {
                                        Vec::new()
                                    } else {
                                        vec![x.clone()]
                                    };
                                    crate::builtins::exception_initialize(&o, &path, &args)?;
                                }
                                "bt" if exception => {
                                    if !matches!(x, Value::Undef) {
                                        dispatch(
                                            &o,
                                            "set_backtrace",
                                            std::slice::from_ref(x),
                                            None,
                                        )?;
                                    }
                                }
                                _ => with_host(|h| {
                                    h.set_ivar_of(&o, name.trim_start_matches('@'), x.clone())
                                }),
                            }
                        }
                        o
                    }
                    (_, None) => unreachable!("only Range/Set defer allocation"),
                };
                self.leave(v)
            }
            TYPE_CLASS | TYPE_MODULE | TYPE_MODULE_OLD => {
                let path = String::from_utf8_lossy(&self.bytes()?).into_owned();
                let v = self.class_ref(&path)?;
                let is_module = with_host(|h| h.is_module_name(&path));
                if t == TYPE_CLASS && is_module {
                    return Err(raise_exc(
                        "ArgumentError",
                        &format!("{path} does not refer to class"),
                    ));
                }
                if t == TYPE_MODULE && !is_module {
                    return Err(raise_exc(
                        "ArgumentError",
                        &format!("{path} does not refer to module"),
                    ));
                }
                let v = self.entry(v);
                self.leave(v)
            }
            TYPE_SYMBOL => {
                let s = self.symreal()?;
                self.leave(sym(&s))
            }
            TYPE_SYMLINK => {
                let s = self.symlink()?;
                Ok(sym(&s))
            }
            TYPE_EXTENDED | TYPE_DATA => Err(raise_exc(
                "ArgumentError",
                &format!("dump format error(0x{t:x})"),
            )),
            _ => Err(raise_exc(
                "ArgumentError",
                &format!("dump format error(0x{t:x})"),
            )),
        }
    }

    /// `r_string`: the bytes, binary until an encoding ivar relabels them.
    fn string(&mut self) -> Result<Value, String> {
        let b = self.bytes()?;
        let v = with_host(|h| h.new_byte_string(b, "ASCII-8BIT"));
        Ok(self.entry(v))
    }

    fn hash(&mut self, t: u8, by_identity: bool) -> Result<Value, String> {
        let len = self.long()?;
        let hash = with_host(|h| h.new_hash(IndexMap::new()));
        if by_identity {
            with_host(|h| h.set_hash_by_identity(&hash));
        }
        self.entry(hash.clone());
        for _ in 0..len.max(0) {
            let k = self.object()?;
            let x = self.object()?;
            with_host(|h| {
                let key = h.hash_key(&hash, &k);
                h.hash_insert(&hash, key, x)
            });
        }
        if t == TYPE_HASH_DEF {
            let d = self.object()?;
            with_host(|h| h.set_hash_default(&hash, d));
        }
        self.leave(hash)
    }

    fn regexp(&mut self, ivar: bool) -> Result<Value, String> {
        let src = self.bytes()?;
        let opts = self.byte()?;
        let idx = self.prepare();
        let holder = with_host(|h| h.new_byte_string(src.clone(), "ASCII-8BIT"));
        if ivar {
            self.ivars_onto(&holder)?;
        }
        let source = String::from_utf8_lossy(&src).into_owned();
        let mut flags = String::new();
        for (bit, c) in [(1u8, 'i'), (2, 'x'), (4, 'm')] {
            if opts & bit != 0 {
                flags.push(c);
            }
        }
        if opts & REGEXP_NOENCODING != 0 {
            flags.push('n');
        }
        let v = with_host(|h| h.new_regex(&source, &flags))
            .map_err(|m| raise_exc("RegexpError", &m))?;
        self.entries[idx] = v.clone();
        self.leave(v)
    }

    fn userdef(&mut self, ivar: bool) -> Result<Value, String> {
        let path = self.symbol()?;
        let cls = self.class_ref(&path)?;
        if !respond_to(&cls, "_load")? {
            return Err(raise_exc(
                "TypeError",
                &format!("class {path} needs to have method '_load'"),
            ));
        }
        let b = self.bytes()?;
        let data = with_host(|h| h.new_byte_string(b, "ASCII-8BIT"));
        if ivar {
            let enc = self.ivars_onto(&data)?;
            Self::set_encoding(&data, enc);
        }
        let v = dispatch(&cls, "_load", &[data], None)?;
        let v = self.entry(v);
        if self.freeze {
            with_host(|h| h.freeze_value(&v));
        }
        self.post_proc(v)
    }
}

/// `Marshal.load(source, proc = nil, freeze: false)`.
pub fn load(src: &[u8], proc: Option<Value>, freeze: bool) -> Result<Value, String> {
    if src.len() < 2 {
        return Err(short());
    }
    let (major, minor) = (src[0], src[1]);
    if major != MAJOR_VERSION || minor > MINOR_VERSION {
        return Err(raise_exc(
            "TypeError",
            &format!(
                "incompatible marshal file format (can't be read)\n\tformat version {MAJOR_VERSION}.{MINOR_VERSION} required; {major}.{minor} given"
            ),
        ));
    }
    let mut l = Loader {
        src,
        pos: 2,
        symbols: Vec::new(),
        entries: Vec::new(),
        proc,
        freeze,
    };
    l.object()
}

#[cfg(test)]
mod tests {
    use super::is_flonum;

    #[test]
    fn flonum_range_matches_mri() {
        assert!(is_flonum(0.0));
        assert!(is_flonum(1.5));
        assert!(!is_flonum(-0.0));
        assert!(!is_flonum(1e100));
        assert!(!is_flonum(f64::NAN));
    }
}
