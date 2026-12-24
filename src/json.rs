//! The native half of `json`: the generator and parser MRI's `json` gem writes
//! in C (`generator.c`, `parser.c`). The library around them is Ruby
//! (`stdlib/json.rb`, `stdlib/ruby/json`).

use crate::builtins::{dispatch, raise_exc, raise_exc_with, raise_object};
use crate::host::{call_proc, has_pending_signal, with_host, RKey};
use crate::rstr::BROKEN_UTF8;
use fusevm::Value;
use indexmap::IndexMap;

fn truthy(v: &Value) -> bool {
    with_host(|h| h.truthy(v))
}

/// `v` as UTF-8 bytes: a binary String is read as UTF-8, any other encoding is
/// converted.
fn utf8_bytes(v: &Value) -> Result<Vec<u8>, String> {
    let enc = with_host(|h| h.string_encoding(v));
    if matches!(enc, None | Some(BROKEN_UTF8 | "ASCII-8BIT" | "US-ASCII")) {
        return Ok(with_host(|h| h.string_bytes(v)));
    }
    let utf8 = with_host(|h| h.new_string("UTF-8".to_string()));
    let out = dispatch(v, "encode", &[utf8], None)?;
    Ok(with_host(|h| h.string_bytes(&out)))
}

/// `respond_to?(name)` for a method the program defined on `v` or its class.
fn defines(v: &Value, name: &str) -> bool {
    with_host(|h| {
        h.find_singleton_method(v, name).is_some()
            || h.find_method_owner(&h.class_of(v), name).is_some()
    })
}

// ---- generator --------------------------------------------------------------

/// `JSON.__generate(obj, state)`: the document of `obj`.
pub fn generate(obj: &Value, state: &Value) -> Result<Value, String> {
    let mut g = Generator::new(Some(state.clone()));
    g.value(obj)?;
    Ok(g.finish())
}

/// `obj.to_json(state = nil)` for a class without its own: a core object (or an
/// instance of a subclass of one) as its JSON form, anything else as its `to_s`.
pub fn to_json(obj: &Value, arg: Option<&Value>) -> Result<Value, String> {
    let state = match arg {
        None | Some(Value::Undef) => None,
        Some(a) if with_host(|h| h.as_hash(a).is_some()) => {
            let class = with_host(|h| h.class_ref("JSON::Ext::Generator::State"));
            Some(dispatch(&class, "new", std::slice::from_ref(a), None)?)
        }
        Some(a) => Some(a.clone()),
    };
    let mut g = Generator::new(state);
    if !g.core(obj)? {
        let text = dispatch(obj, "to_s", &[], None)?;
        g.string(&text)?;
    }
    Ok(g.finish())
}

struct Generator {
    out: Vec<u8>,
    state: Option<Value>,
    indent: Vec<u8>,
    space: Vec<u8>,
    space_before: Vec<u8>,
    object_nl: Vec<u8>,
    array_nl: Vec<u8>,
    allow_nan: bool,
    ascii_only: bool,
    script_safe: bool,
    strict: bool,
    as_json: Option<Value>,
    max_nesting: i64,
    depth: i64,
}

impl Generator {
    fn new(state: Option<Value>) -> Self {
        let field = |name: &str| {
            state
                .as_ref()
                .map_or(Value::Undef, |s| with_host(|h| h.ivar_of(s, name)))
        };
        let text = |name: &str| with_host(|h| h.string_bytes(&field_of(&state, h, name)));
        let flag = |name: &str| truthy(&field(name));
        let int = |name: &str, default: i64| match field(name) {
            Value::Int(n) => n,
            _ => default,
        };
        Generator {
            out: Vec::new(),
            indent: text("indent"),
            space: text("space"),
            space_before: text("space_before"),
            object_nl: text("object_nl"),
            array_nl: text("array_nl"),
            allow_nan: flag("allow_nan"),
            ascii_only: flag("ascii_only"),
            script_safe: flag("script_safe"),
            strict: flag("strict"),
            as_json: Some(field("as_json")).filter(truthy),
            max_nesting: int("max_nesting", 100),
            depth: int("depth", 0),
            state,
        }
    }

    fn finish(self) -> Value {
        with_host(|h| h.new_utf8_from_bytes(self.out))
    }

    fn error(&self, obj: &Value, message: String) -> String {
        let class = with_host(|h| h.class_ref("JSON::GeneratorError"));
        let message = with_host(|h| h.new_string(message));
        match dispatch(&class, "new", &[message, obj.clone()], None) {
            Ok(exc) => raise_object(&exc),
            Err(e) => e,
        }
    }

    fn value(&mut self, v: &Value) -> Result<(), String> {
        let class = with_host(|h| h.class_of(v));
        let plain = matches!(
            class.as_str(),
            "NilClass"
                | "TrueClass"
                | "FalseClass"
                | "Integer"
                | "Float"
                | "String"
                | "Array"
                | "Hash"
        ) || (self.strict && class == "Symbol");
        if plain && self.core(v)? {
            return Ok(());
        }
        if self.strict {
            return self.strict_object(v);
        }
        if !defines(v, "to_json") {
            if !self.core(v)? {
                let text = dispatch(v, "to_s", &[], None)?;
                self.string(&text)?;
            }
            return Ok(());
        }
        let state = self.current_state()?;
        let json = dispatch(v, "to_json", &[state], None)?;
        if with_host(|h| h.as_str(&json).is_none()) {
            let class = with_host(|h| h.class_of(&json));
            return Err(raise_exc(
                "TypeError",
                &format!("wrong argument type {class} (expected String)"),
            ));
        }
        self.out.extend(with_host(|h| h.string_bytes(&json)));
        Ok(())
    }

    /// An object JSON has no form for, under `strict`: what `as_json` makes of it.
    fn strict_object(&mut self, v: &Value) -> Result<(), String> {
        let mut v = v.clone();
        if let Some(as_json) = &self.as_json {
            v = call_proc(as_json, &[v, Value::Bool(false)])?;
            if with_host(|h| h.class_of(&v) == "JSON::Fragment") {
                let json = with_host(|h| h.ivar_of(&v, "json"));
                self.out.extend(with_host(|h| h.string_bytes(&json)));
                return Ok(());
            }
            if self.core(&v)? {
                return Ok(());
            }
        }
        let class = with_host(|h| match h.classref_name(&v) {
            Some(name) => format!("#<Class:{name}>"),
            None => h.class_of(&v),
        });
        Err(self.error(&v, format!("{class} not allowed in JSON")))
    }

    /// The State a `to_json` is called with, showing the current depth.
    fn current_state(&mut self) -> Result<Value, String> {
        let state = match &self.state {
            Some(s) => s.clone(),
            None => {
                let class = with_host(|h| h.class_ref("JSON::Ext::Generator::State"));
                dispatch(&class, "new", &[], None)?
            }
        };
        with_host(|h| h.set_ivar_of(&state, "depth", Value::Int(self.depth)));
        self.state = Some(state.clone());
        Ok(state)
    }

    /// Append `v` if it is (or derives from) a core type JSON has a form for.
    fn core(&mut self, v: &Value) -> Result<bool, String> {
        match v {
            Value::Undef => self.out.extend(b"null"),
            Value::Bool(b) => self.out.extend(b.to_string().bytes()),
            Value::Int(n) => self.out.extend(n.to_string().bytes()),
            Value::Float(f) => self.float(v, *f)?,
            _ => {
                if with_host(|h| h.str_bytes(v).is_some()) {
                    self.string(v)?;
                } else if let Some(items) = with_host(|h| h.as_array(v)) {
                    self.array(&items)?;
                } else if let Some(map) = with_host(|h| h.as_hash(v)) {
                    self.object(v, &map)?;
                } else if let Some(name) = with_host(|h| h.as_symbol(v)) {
                    self.quoted(name.as_bytes())?;
                } else if let Some(n) = with_host(|h| h.as_bigint(v)) {
                    self.out.extend(n.to_string().bytes());
                } else {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    fn float(&mut self, v: &Value, f: f64) -> Result<(), String> {
        if f.is_finite() {
            self.out.extend(float_text(f).bytes());
            return Ok(());
        }
        let text = with_host(|h| h.to_s(v));
        if !self.allow_nan {
            return Err(self.error(v, format!("{text} not allowed in JSON")));
        }
        self.out.extend(text.bytes());
        Ok(())
    }

    fn string(&mut self, v: &Value) -> Result<(), String> {
        let bytes = utf8_bytes(v)?;
        if std::str::from_utf8(&bytes).is_err() {
            let message = "source sequence is illegal/malformed utf-8".to_string();
            return Err(self.error(v, message));
        }
        self.quoted(&bytes)
    }

    fn quoted(&mut self, bytes: &[u8]) -> Result<(), String> {
        let text = String::from_utf8_lossy(bytes);
        self.out.push(b'"');
        for c in text.chars() {
            match c {
                '"' => self.out.extend(b"\\\""),
                '\\' => self.out.extend(b"\\\\"),
                '\u{08}' => self.out.extend(b"\\b"),
                '\t' => self.out.extend(b"\\t"),
                '\n' => self.out.extend(b"\\n"),
                '\u{0c}' => self.out.extend(b"\\f"),
                '\r' => self.out.extend(b"\\r"),
                '/' if self.script_safe => self.out.extend(b"\\/"),
                c if (c as u32) < 0x20
                    || (self.ascii_only && !c.is_ascii())
                    || (self.script_safe && matches!(c, '\u{2028}' | '\u{2029}')) =>
                {
                    for unit in c.encode_utf16(&mut [0; 2]) {
                        self.out.extend(format!("\\u{unit:04x}").bytes());
                    }
                }
                c => self.out.extend(c.encode_utf8(&mut [0; 4]).bytes()),
            }
        }
        self.out.push(b'"');
        Ok(())
    }

    fn descend(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.max_nesting != 0 && self.depth > self.max_nesting {
            self.depth -= 1;
            return Err(raise_exc(
                "JSON::NestingError",
                &format!(
                    "nesting of {} is too deep. Did you try to serialize objects with circular references?",
                    self.depth
                ),
            ));
        }
        Ok(())
    }

    fn indentation(&mut self) {
        for _ in 0..self.depth {
            self.out.extend(&self.indent);
        }
    }

    fn array(&mut self, items: &[Value]) -> Result<(), String> {
        if items.is_empty() {
            self.out.extend(b"[]");
            return Ok(());
        }
        self.descend()?;
        self.out.push(b'[');
        self.out.extend(&self.array_nl);
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                self.out.push(b',');
                self.out.extend(&self.array_nl);
            }
            if !self.array_nl.is_empty() {
                self.indentation();
            }
            self.value(item)?;
            if has_pending_signal() {
                return Ok(());
            }
        }
        self.depth -= 1;
        if !self.array_nl.is_empty() {
            self.out.extend(&self.array_nl);
            self.indentation();
        }
        self.out.push(b']');
        Ok(())
    }

    fn object(&mut self, hash: &Value, map: &IndexMap<RKey, Value>) -> Result<(), String> {
        if map.is_empty() {
            self.out.extend(b"{}");
            return Ok(());
        }
        self.descend()?;
        self.out.push(b'{');
        self.out.extend(&self.object_nl);
        for (i, (k, v)) in map.iter().enumerate() {
            if i > 0 {
                self.out.push(b',');
                self.out.extend(&self.object_nl);
            }
            self.indentation();
            self.key(hash, k)?;
            self.out.extend(&self.space_before);
            self.out.push(b':');
            self.out.extend(&self.space);
            self.value(v)?;
            if has_pending_signal() {
                return Ok(());
            }
        }
        self.depth -= 1;
        if !self.object_nl.is_empty() {
            self.out.extend(&self.object_nl);
            self.indentation();
        }
        self.out.push(b'}');
        Ok(())
    }

    fn key(&mut self, hash: &Value, k: &RKey) -> Result<(), String> {
        if let RKey::Str(s) | RKey::Sym(s) = k {
            return self.quoted(s.as_bytes());
        }
        let mut key = with_host(|h| h.key_value(k));
        if self.strict {
            if let Some(as_json) = &self.as_json {
                key = call_proc(as_json, &[key, Value::Bool(true)])?;
            }
            if with_host(|h| h.as_str(&key).is_none() && h.as_symbol(&key).is_none()) {
                let class = with_host(|h| h.class_of(&key));
                let message = format!("{class} not allowed as object key in JSON");
                return Err(self.error(hash, message));
            }
        }
        let text = dispatch(&key, "to_s", &[], None)?;
        self.string(&text)
    }
}

fn field_of(state: &Option<Value>, h: &crate::host::RubyHost, name: &str) -> Value {
    state.as_ref().map_or(Value::Undef, |s| h.ivar_of(s, name))
}

/// The generator's own Float form: the shortest digits, in scientific notation
/// from 1e15 up and below 1e-9.
fn float_text(f: f64) -> String {
    let sci = format!("{f:e}");
    let exp: i32 = sci
        .split_once('e')
        .and_then(|(_, e)| e.parse().ok())
        .unwrap_or(0);
    if f != 0.0 && !(-9..15).contains(&exp) {
        return if exp > 0 { sci.replace('e', "e+") } else { sci };
    }
    let plain = format!("{f}");
    if plain.contains('.') {
        plain
    } else {
        format!("{plain}.0")
    }
}

// ---- parser -----------------------------------------------------------------

/// The longest part of the source an error message quotes, in bytes.
const FRAGMENT: usize = 32;

/// `JSON.__parse(source, opts)`.
pub fn parse(source: &Value, opts: &Value) -> Result<Value, String> {
    let source = match with_host(|h| h.str_bytes(source).is_some()) {
        true => source.clone(),
        false => {
            let text = crate::builtins::implicit_str(source)?;
            with_host(|h| h.new_string(text))
        }
    };
    let opts = with_host(|h| h.as_hash(opts)).unwrap_or_default();
    let opt = |name: &str| opts.get(&RKey::Sym(name.to_string())).cloned();
    let flag = |name: &str| opt(name).is_some_and(|v| truthy(&v));
    let mut p = Parser {
        src: utf8_bytes(&source)?,
        pos: 0,
        depth: 0,
        max_nesting: match opt("max_nesting") {
            None => 100,
            Some(Value::Int(n)) => n,
            Some(_) => 0,
        },
        allow_nan: flag("allow_nan"),
        allow_trailing_comma: flag("allow_trailing_comma"),
        allow_control_characters: flag("allow_control_characters"),
        reject_duplicates: opt("allow_duplicate_key").is_some_and(|v| !truthy(&v)),
        symbolize_names: flag("symbolize_names"),
        freeze: flag("freeze"),
        on_load: opt("on_load").filter(truthy),
        decimal_class: opt("decimal_class").filter(truthy),
    };
    let v = p.value()?;
    p.skip_space()?;
    if p.pos < p.src.len() {
        return Err(p.error("unexpected token at end of stream %s"));
    }
    Ok(v)
}

struct Parser {
    src: Vec<u8>,
    pos: usize,
    depth: i64,
    max_nesting: i64,
    allow_nan: bool,
    allow_trailing_comma: bool,
    allow_control_characters: bool,
    reject_duplicates: bool,
    symbolize_names: bool,
    freeze: bool,
    on_load: Option<Value>,
    decimal_class: Option<Value>,
}

impl Parser {
    /// The byte at the cursor; 0 at the end.
    fn peek(&self) -> u8 {
        self.src.get(self.pos).copied().unwrap_or(0)
    }

    /// A ParserError at the cursor. `%s` stands for the source from there on.
    fn error(&self, format: &str) -> String {
        let fragment = match self.src.get(self.pos..).unwrap_or_default() {
            [] => "EOF".to_string(),
            rest => {
                let mut end = rest.len().min(FRAGMENT);
                // Not to end within a character.
                while end > 0 && (0x80..0xc0).contains(&rest[end - 1]) {
                    end -= 1;
                }
                if end > 0 && rest[end - 1] >= 0xc0 {
                    end -= 1;
                }
                format!("'{}'", String::from_utf8_lossy(&rest[..end]))
            }
        };
        self.error_text(&format.replace("%s", &fragment))
    }

    fn error_text(&self, message: &str) -> String {
        // Both counts include the byte at the cursor, as `cursor_position` does.
        let upto: Vec<u8> = (0..=self.pos)
            .map(|i| self.src.get(i).copied().unwrap_or(0))
            .collect();
        let column = upto.iter().rev().take_while(|b| **b != b'\n').count();
        let before = upto.len().saturating_sub(column + 1);
        let line = 1 + upto[..before].iter().filter(|b| **b == b'\n').count();
        raise_exc_with(
            "JSON::ParserError",
            &format!("{message} at line {line} column {column}"),
            &[
                ("line", Value::Int(line as i64)),
                ("column", Value::Int(column as i64)),
            ],
        )
    }

    fn skip_space(&mut self) -> Result<(), String> {
        loop {
            match self.peek() {
                b' ' | b'\t' | b'\n' | b'\r' => self.pos += 1,
                b'/' => self.comment()?,
                _ => return Ok(()),
            }
        }
    }

    fn comment(&mut self) -> Result<(), String> {
        let rest = &self.src[self.pos..];
        match rest.get(1) {
            Some(b'/') => {
                self.pos += rest
                    .iter()
                    .position(|b| *b == b'\n')
                    .map_or(rest.len(), |n| n + 1);
            }
            Some(b'*') => match rest[2..].windows(2).position(|w| w == b"*/") {
                Some(n) => self.pos += n + 4,
                None => return Err(self.error_text("unterminated comment, expected closing '*/'")),
            },
            _ => return Err(self.error_text("unexpected token '/'")),
        }
        Ok(())
    }

    fn value(&mut self) -> Result<Value, String> {
        self.skip_space()?;
        let v = match self.peek() {
            b'n' => self.word("null", Value::Undef)?,
            b't' => self.word("true", Value::Bool(true))?,
            b'f' => self.word("false", Value::Bool(false))?,
            b'N' => self.non_finite("NaN", f64::NAN)?,
            b'I' => self.non_finite("Infinity", f64::INFINITY)?,
            b'-' if self.src[self.pos..].starts_with(b"-Infinity") => {
                self.non_finite("-Infinity", f64::NEG_INFINITY)?
            }
            b'-' | b'0'..=b'9' => self.number()?,
            b'"' => {
                let bytes = self.string()?;
                with_host(|h| h.new_utf8_from_bytes(bytes))
            }
            b'[' => self.array()?,
            b'{' => self.object()?,
            0 => return Err(self.error_text("unexpected end of input")),
            _ => return Err(self.error("unexpected character: %s")),
        };
        self.loaded(v)
    }

    /// A finished value, frozen and handed to `on_load` as the options say.
    fn loaded(&self, v: Value) -> Result<Value, String> {
        if self.freeze {
            with_host(|h| h.freeze_value(&v));
        }
        match &self.on_load {
            Some(f) => call_proc(f, &[v]),
            None => Ok(v),
        }
    }

    fn word(&mut self, word: &str, v: Value) -> Result<Value, String> {
        if !self.src[self.pos..].starts_with(word.as_bytes()) {
            return Err(self.error("unexpected token %s"));
        }
        self.pos += word.len();
        Ok(v)
    }

    fn non_finite(&mut self, word: &str, f: f64) -> Result<Value, String> {
        if !self.allow_nan {
            return Err(self.error("unexpected token %s"));
        }
        self.word(word, Value::Float(f))
    }

    fn digits(&mut self) -> usize {
        let start = self.pos;
        while self.peek().is_ascii_digit() {
            self.pos += 1;
        }
        self.pos - start
    }

    fn number(&mut self) -> Result<Value, String> {
        let start = self.pos;
        if self.peek() == b'-' {
            self.pos += 1;
        }
        let leading_zero = self.peek() == b'0';
        let whole = self.digits();
        let mut ok = whole == 1 || (whole > 1 && !leading_zero);
        let mut float = false;
        if ok && self.peek() == b'.' {
            float = true;
            self.pos += 1;
            ok = self.digits() > 0;
        }
        if ok && matches!(self.peek(), b'e' | b'E') {
            float = true;
            self.pos += 1;
            if matches!(self.peek(), b'+' | b'-') {
                self.pos += 1;
            }
            ok = self.digits() > 0;
        }
        if !ok {
            self.pos = start;
            return Err(self.error("invalid number: %s"));
        }
        let text = String::from_utf8_lossy(&self.src[start..self.pos]).into_owned();
        if float {
            return self.decimal(text);
        }
        Ok(match text.parse::<i64>() {
            Ok(n) => Value::Int(n),
            Err(_) => {
                let n = text.parse::<num_bigint::BigInt>().unwrap_or_default();
                with_host(|h| h.new_bigint(n))
            }
        })
    }

    fn decimal(&self, text: String) -> Result<Value, String> {
        let class = self
            .decimal_class
            .as_ref()
            .and_then(|c| with_host(|h| h.classref_name(c)).map(|name| (c, name)));
        let Some((class, name)) = class.filter(|(_, name)| name != "Float") else {
            return Ok(Value::Float(text.parse().unwrap_or(f64::NAN)));
        };
        let text = with_host(|h| h.new_string(text));
        for method in ["try_convert", "new"] {
            let sym = with_host(|h| h.new_symbol(method));
            if truthy(&dispatch(class, "respond_to?", &[sym], None)?) {
                return dispatch(class, method, &[text], None);
            }
        }
        dispatch(
            &Value::Undef,
            "send",
            &[with_host(|h| h.new_symbol(&name)), text],
            None,
        )
    }

    fn descend(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.max_nesting != 0 && self.depth > self.max_nesting {
            return Err(raise_exc(
                "JSON::NestingError",
                &format!("nesting of {} is too deep", self.depth),
            ));
        }
        Ok(())
    }

    fn array(&mut self) -> Result<Value, String> {
        self.pos += 1;
        self.skip_space()?;
        let mut items = Vec::new();
        if self.peek() == b']' {
            self.pos += 1;
            return Ok(with_host(|h| h.new_array(items)));
        }
        self.descend()?;
        loop {
            items.push(self.value()?);
            self.skip_space()?;
            match self.peek() {
                b',' => {
                    self.pos += 1;
                    if self.allow_trailing_comma {
                        self.skip_space()?;
                        if self.peek() == b']' {
                            break;
                        }
                    }
                }
                b']' => break,
                _ => {
                    return Err(self.error_text("expected ',' or ']' after array value"));
                }
            }
        }
        self.pos += 1;
        self.depth -= 1;
        Ok(with_host(|h| h.new_array(items)))
    }

    fn object(&mut self) -> Result<Value, String> {
        let start = self.pos;
        self.pos += 1;
        self.skip_space()?;
        let mut map: IndexMap<RKey, Value> = IndexMap::new();
        if self.peek() == b'}' {
            self.pos += 1;
            return Ok(with_host(|h| h.new_hash(map)));
        }
        self.descend()?;
        if self.peek() != b'"' {
            return Err(self.error("expected object key, got %s"));
        }
        loop {
            let key = self.key()?;
            self.skip_space()?;
            if self.peek() != b':' {
                return Err(if map.is_empty() {
                    self.error_text("expected ':' after object key")
                } else {
                    self.error("expected ':' after object key, got: %s")
                });
            }
            self.pos += 1;
            let v = self.value()?;
            if self.reject_duplicates && map.contains_key(&key) {
                let shown = with_host(|h| {
                    let k = h.key_value(&key);
                    let k = h.to_s(&k);
                    let k = h.new_string(k);
                    h.inspect(&k)
                });
                self.pos = start;
                return Err(self.error_text(&format!("duplicate key {shown}")));
            }
            map.insert(key, v);
            self.skip_space()?;
            match self.peek() {
                b',' => {
                    self.pos += 1;
                    self.skip_space()?;
                    if self.allow_trailing_comma && self.peek() == b'}' {
                        break;
                    }
                    if self.peek() != b'"' {
                        return Err(self.error("expected object key, got: %s"));
                    }
                }
                b'}' => break,
                _ => {
                    return Err(self.error("expected ',' or '}' after object value, got: %s"));
                }
            }
        }
        self.pos += 1;
        self.depth -= 1;
        Ok(with_host(|h| h.new_hash(map)))
    }

    fn key(&mut self) -> Result<RKey, String> {
        let bytes = self.string()?;
        let v = with_host(|h| h.new_utf8_from_bytes(bytes));
        let v = if self.symbolize_names {
            dispatch(&v, "to_sym", &[], None)?
        } else {
            v
        };
        let v = self.loaded(v)?;
        Ok(with_host(|h| h.value_to_key(&v)))
    }

    /// The String at the cursor, decoded.
    fn string(&mut self) -> Result<Vec<u8>, String> {
        self.pos += 1;
        let start = self.pos;
        let mut escaped = false;
        loop {
            match self.src.get(self.pos) {
                Some(b'"') => break,
                Some(b'\\') => {
                    escaped = true;
                    self.pos += 2;
                }
                Some(b) if *b < 0x20 && !self.allow_control_characters => {
                    let rest = String::from_utf8_lossy(&self.src[self.pos..]);
                    let part: String = rest.chars().take(FRAGMENT).collect();
                    let message = format!("invalid ASCII control character in string: {part}");
                    return Err(self.error_text(&message));
                }
                Some(_) => self.pos += 1,
                None => {
                    let message = "unexpected end of input, expected closing \"";
                    return Err(self.error_text(message));
                }
            }
        }
        let end = self.pos;
        let out = if escaped {
            self.unescape(start, end)?
        } else {
            self.src[start..end].to_vec()
        };
        self.pos = end + 1;
        Ok(out)
    }

    fn unescape(&mut self, start: usize, end: usize) -> Result<Vec<u8>, String> {
        let mut out = Vec::with_capacity(end - start);
        let mut i = start;
        while i < end {
            if self.src[i] != b'\\' {
                out.push(self.src[i]);
                i += 1;
                continue;
            }
            self.pos = i;
            match self.src[i + 1] {
                c @ (b'"' | b'\\' | b'/') => out.push(c),
                b'b' => out.push(0x08),
                b'f' => out.push(0x0c),
                b'n' => out.push(b'\n'),
                b'r' => out.push(b'\r'),
                b't' => out.push(b'\t'),
                b'u' => {
                    i += self.unicode_escape(i, end, &mut out)?;
                    continue;
                }
                _ => return Err(self.error("invalid escape character in string: %s")),
            }
            i += 2;
        }
        Ok(out)
    }

    /// The four hex digits of the `\u` escape at `i`, if it has them.
    fn code_unit(&self, i: usize, end: usize) -> Option<u32> {
        let digits = self.src[..end].get(i + 2..i + 6)?;
        digits
            .iter()
            .try_fold(0, |n, d| Some(n * 16 + (*d as char).to_digit(16)?))
    }

    /// Append the character of the `\u` escape at `i`, with its second half if
    /// it is a surrogate pair. Answers the length read.
    fn unicode_escape(&self, i: usize, end: usize, out: &mut Vec<u8>) -> Result<usize, String> {
        let incomplete = "incomplete unicode character escape sequence at %s";
        let unit = self
            .code_unit(i, end)
            .ok_or_else(|| self.error(incomplete))?;
        if (0xd800..0xdc00).contains(&unit) {
            if !self.src[..end]
                .get(i + 6..)
                .is_some_and(|r| r.starts_with(b"\\u"))
            {
                return Err(self.error("incomplete surrogate pair at %s"));
            }
            let low = self
                .code_unit(i + 6, end)
                .filter(|u| (0xdc00..0xe000).contains(u))
                .ok_or_else(|| self.error("invalid surrogate pair at %s"))?;
            let c = 0x10000 + ((unit - 0xd800) << 10) + (low - 0xdc00);
            let c = char::from_u32(c).unwrap_or(char::REPLACEMENT_CHARACTER);
            out.extend(c.encode_utf8(&mut [0; 4]).bytes());
            return Ok(12);
        }
        match char::from_u32(unit) {
            Some(c) => out.extend(c.encode_utf8(&mut [0; 4]).bytes()),
            // A lone second half has no UTF-8 form; its three bytes are kept.
            None => out.extend([
                0xe0 | (unit >> 12) as u8,
                0x80 | (unit >> 6 & 0x3f) as u8,
                0x80 | (unit & 0x3f) as u8,
            ]),
        }
        Ok(6)
    }
}
