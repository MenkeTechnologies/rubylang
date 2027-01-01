//! `date_parse.c`: `Date._parse` and the fixed-format parsers behind
//! `Date.parse`, `DateTime.parse`, `Time.parse`, `Date._rfc2822`, … Each
//! `parse_*` here is the function of the same name there, with its pattern.
//! Fragments go into the hash in the order the reference writes them, since
//! the order of the resulting Ruby Hash is observable.

use crate::date_core::{Frag, Frags};
use fancy_regex::Regex;
use std::sync::OnceLock;

/// Abbreviated day names, `date_parse.c`'s `ABBR_DAYS`.
const ABBR_DAYS: &str = "sun|mon|tue|wed|thu|fri|sat";
/// Abbreviated month names, `date_parse.c`'s `ABBR_MONTHS`.
const ABBR_MONTHS: &str = "jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec";
const DAYS: &str = "sunday|monday|tuesday|wednesday|thursday|friday|saturday";

/// One pattern, compiled on first use. `{D}`, `{AD}`, `{AM}` and `{N}` stand
/// for `DAYS`, `ABBR_DAYS`, `ABBR_MONTHS` and `NUMBER`; `\d` is ASCII-only as
/// it is in Onigmo.
macro_rules! pat {
    ($src:expr) => {{
        static RE: OnceLock<Regex> = OnceLock::new();
        RE.get_or_init(|| {
            let src = $src
                .replace("{D}", DAYS)
                .replace("{AD}", ABBR_DAYS)
                .replace("{AM}", ABBR_MONTHS)
                .replace("{N}", r"(?<!\d)\d")
                .replace(r"\d", "[0-9]");
            Regex::new(&src).expect("date pattern")
        })
    }};
}

/// The groups of a match; group 0 is the whole match.
type Groups = Vec<Option<String>>;

fn groups(re: &Regex, s: &str) -> Option<(Groups, std::ops::Range<usize>)> {
    let c = re.captures(s).ok()??;
    let g = (0..c.len())
        .map(|i| c.get(i).map(|m| m.as_str().to_string()))
        .collect();
    Some((g, c.get(0)?.range()))
}

/// `SUBS`: match `re` in `s` and blank the matched text out.
fn subs(s: &mut String, re: &Regex) -> Option<Groups> {
    let (g, at) = groups(re, s)?;
    s.replace_range(at, " ");
    Some(g)
}

/// `rb_str_to_inum`: the leading integer of `s`.
fn num(s: &str) -> i64 {
    let s = s.trim_start();
    let (sign, body) = match s.strip_prefix('-') {
        Some(r) => (-1, r),
        None => (1, s.strip_prefix('+').unwrap_or(s)),
    };
    let n = body.bytes().take_while(u8::is_ascii_digit).count();
    sign * body[..n].parse::<i64>().unwrap_or(0)
}

fn int(h: &mut Frags, k: &'static str, s: &str) {
    h.set(k, Frag::Int(num(s)));
}

/// Set `k` from a group that may not have taken part in the match.
fn opt_int(h: &mut Frags, k: &'static str, s: &Option<String>) {
    if let Some(s) = s {
        int(h, k, s);
    }
}

/// `sec_fraction`: the digits after the decimal point as a fraction.
fn fraction(h: &mut Frags, digits: &Option<String>) {
    if let Some(d) = digits {
        // A fraction past 18 digits does not fit the numerator; the reference
        // keeps it exactly, this keeps its leading 18 digits.
        let d = &d[..d.len().min(18)];
        h.set("sec_fraction", Frag::Rat(num(d), 10i64.pow(d.len() as u32)));
    }
}

fn zone(h: &mut Frags, z: &Option<String>) {
    if let Some(z) = z {
        h.set("zone", Frag::Str(z.clone()));
        h.set("offset", zone_to_diff(z));
    }
}

/// The index of the day or month whose three-letter abbreviation starts `s`.
fn abbr_index(table: &str, s: &str) -> i64 {
    let head = s.get(..3).unwrap_or(s);
    table
        .split('|')
        .position(|n| n.eq_ignore_ascii_case(head))
        .unwrap_or(0) as i64
}

fn day_num(s: &str) -> i64 {
    abbr_index(ABBR_DAYS, s)
}

fn mon_num(s: &str) -> i64 {
    abbr_index(ABBR_MONTHS, s) + 1
}

fn comp_year69(y: i64) -> i64 {
    y + if y >= 69 { 1900 } else { 2000 }
}

/// `s3e`: decide which of three numbers is the year, the month and the day.
fn s3e(h: &mut Frags, mut y: Option<String>, m: Option<String>, mut d: Option<String>, bc: bool) {
    let mut m = m.or_else(|| Some(String::new()));
    if y.is_some() && m.is_some() && d.is_none() {
        (y, m, d) = (d, y, m);
    }
    let apost_or_long = |s: &Option<String>| {
        s.as_ref()
            .is_some_and(|s| s.len() > 2 || s.starts_with('\''))
    };
    if y.is_none() && apost_or_long(&d) {
        y = d.take();
    }
    // The span of a field from its first sign or digit, and the digits after.
    let signed_span = |s: &str| -> Option<(usize, usize)> {
        let at = s.find(|c: char| matches!(c, '-' | '+') || c.is_ascii_digit())?;
        let digits = at + usize::from(matches!(s.as_bytes()[at], b'-' | b'+'));
        let n = s[digits..].bytes().take_while(u8::is_ascii_digit).count();
        Some((at, digits + n))
    };
    if let Some(s) = y.clone() {
        if let Some((from, to)) = signed_span(&s) {
            if to < s.len() {
                y = d;
                d = Some(s[from..to].to_string());
            }
        }
    }
    if apost_or_long(&m) {
        // us -> be
        (y, m, d) = (m, d, y);
    }
    if apost_or_long(&d) {
        (y, d) = (d, y);
    }
    let mut comp = None;
    if let Some(s) = &y {
        if let Some((from, to)) = signed_span(s) {
            let signed = matches!(s.as_bytes()[from], b'-' | b'+');
            if signed || to - from > 2 {
                comp = Some(false);
            }
            int(h, "year", &s[from..to]);
        }
    }
    if bc {
        h.set("_bc", Frag::Int(1));
    }
    for (k, v) in [("mon", &m), ("mday", &d)] {
        if let Some(at) = v
            .as_ref()
            .and_then(|s| s.find(|c: char| c.is_ascii_digit()))
        {
            int(h, k, &v.as_ref().unwrap()[at..]);
        }
    }
    if comp == Some(false) {
        h.set("_comp", Frag::Int(0));
    }
}

fn is_bc(b: &Option<String>) -> bool {
    b.as_ref().is_some_and(|b| b.starts_with(['b', 'B']))
}

fn parse_day(s: &mut String, h: &mut Frags) -> Option<()> {
    let g = subs(s, pat!(r"(?i)\b({AD})[^-/0-9\s]*"))?;
    h.set("wday", Frag::Int(day_num(g[1].as_ref()?)));
    Some(())
}

fn parse_time(s: &mut String, h: &mut Frags) -> Option<()> {
    let g = subs(
        s,
        pat!(concat!(
            r"(?i)({N}+\s*(?:(?::\s*\d+(?:\s*:\s*\d+(?:[,.]\d*)?)?|h(?:\s*\d+m?(?:\s*\d+s?)?)?)",
            r"(?:\s*[ap](?:m\b|\.m\.))?|[ap](?:m\b|\.m\.)))",
            r"(?:\s*((?:gmt|utc?)?[-+]\d+(?:[,.:]\d+(?::\d+)?)?",
            r"|(?-i:[\p{Alphabetic}.\s]+)(?:standard|daylight)\stime\b",
            r"|(?-i:\p{Alphabetic}+)(?:\sdst)?\b))?"
        )),
    )?;
    if let Some(z) = &g[2] {
        h.set("zone", Frag::Str(z.clone()));
    }
    let (t, _) = groups(
        pat!(concat!(
            r"(?i)\A(\d+)h?(?:\s*:?\s*(\d+)m?(?:\s*:?\s*(\d+)(?:[,.](\d+))?s?)?)?",
            r"(?:\s*([ap])(?:m\b|\.m\.))?"
        )),
        g[1].as_ref()?,
    )?;
    let mut hour = num(t[1].as_ref()?);
    if let Some(p) = &t[5] {
        hour = hour % 12 + if p.eq_ignore_ascii_case("p") { 12 } else { 0 };
    }
    h.set("hour", Frag::Int(hour));
    opt_int(h, "min", &t[2]);
    opt_int(h, "sec", &t[3]);
    fraction(h, &t[4]);
    Some(())
}

/// The patterns whose groups are (day, month name, era, year) or (month name,
/// day, era, year), in European and American order.
fn parse_eu(s: &mut String, h: &mut Frags) -> Option<()> {
    let mut g = subs(
        s,
        pat!(concat!(
            r"(?i)('?{N}+)[^-0-9\s]*\s*({AM})[^-0-9\s']*",
            r"(?:\s*(?:\b(c(?:e|\.e\.)|b(?:ce|\.c\.e\.)|a(?:d|\.d\.)|b(?:c|\.c\.))",
            r"(?!(?<!\.)[a-z]))?\s*('?-?\d+(?:(?:st|nd|rd|th)\b)?))?"
        )),
    )?;
    let mon = mon_num(g[2].as_ref()?).to_string();
    let bc = is_bc(&g[3]);
    s3e(h, g[4].take(), Some(mon), g[1].take(), bc);
    Some(())
}

fn parse_us(s: &mut String, h: &mut Frags) -> Option<()> {
    let mut g = subs(
        s,
        pat!(concat!(
            r"(?i)\b({AM})[^-0-9\s']*\s*('?\d+)[^-0-9\s']*(?:\s*+,?\s*+",
            r"(c(?:e|\.e\.)|b(?:ce|\.c\.e\.)|a(?:d|\.d\.)|b(?:c|\.c\.))?\s*('?-?\d+))?"
        )),
    )?;
    let mon = mon_num(g[1].as_ref()?).to_string();
    let bc = is_bc(&g[3]);
    s3e(h, g[4].take(), Some(mon), g[2].take(), bc);
    Some(())
}

/// The all-numeric `y?m?d` shapes, whose three groups go to `s3e` in order.
fn parse_ymd(s: &mut String, h: &mut Frags, re: &Regex) -> Option<()> {
    let mut g = subs(s, re)?;
    s3e(h, g[1].take(), g[2].take(), g[3].take(), false);
    Some(())
}

fn parse_iso(s: &mut String, h: &mut Frags) -> Option<()> {
    parse_ymd(s, h, pat!(r"('?[-+]?{N}+)-(\d+)-('?-?\d+)"))
}

fn parse_sla(s: &mut String, h: &mut Frags) -> Option<()> {
    parse_ymd(
        s,
        h,
        pat!(r"(?i)('?-?{N}+)/\s*('?\d+)(?:[^0-9]\s*('?-?\d+))?"),
    )
}

fn parse_dot(s: &mut String, h: &mut Frags) -> Option<()> {
    parse_ymd(s, h, pat!(r"(?i)('?-?{N}+)\.\s*('?\d+)\.\s*('?-?\d+)"))
}

/// The Japanese era whose initial is `c`, as the year before its first.
fn gengo(c: u8) -> i64 {
    match c.to_ascii_uppercase() {
        b'M' => 1867,
        b'T' => 1911,
        b'S' => 1925,
        b'H' => 1988,
        b'R' => 2018,
        _ => 0,
    }
}

fn parse_jis(s: &mut String, h: &mut Frags) -> Option<()> {
    let g = subs(s, pat!(r"(?i)\b([mtshr])(\d+)\.(\d+)\.(\d+)"))?;
    let era = gengo(g[1].as_ref()?.as_bytes()[0]);
    h.set("year", Frag::Int(num(g[2].as_ref()?) + era));
    opt_int(h, "mon", &g[3]);
    opt_int(h, "mday", &g[4]);
    Some(())
}

fn parse_vms(s: &mut String, h: &mut Frags) -> Option<()> {
    if let Some(mut g) = subs(s, pat!(r"(?i)('?-?{N}+)-({AM})[^-/.]*-('?-?\d+)")) {
        let mon = mon_num(g[2].as_ref()?).to_string();
        s3e(h, g[3].take(), Some(mon), g[1].take(), false);
        return Some(());
    }
    let mut g = subs(s, pat!(r"(?i)\b({AM})[^-/.]*-('?-?\d+)(?:-('?-?\d+))?"))?;
    let mon = mon_num(g[1].as_ref()?).to_string();
    s3e(h, g[3].take(), Some(mon), g[2].take(), false);
    Some(())
}

fn parse_iso2(s: &mut String, h: &mut Frags) -> Option<()> {
    if let Some(g) = subs(s, pat!(r"(?i)\b(\d{2}|\d{4})?-?w(\d{2})(?:-?(\d))?\b")) {
        opt_int(h, "cwyear", &g[1]);
        opt_int(h, "cweek", &g[2]);
        opt_int(h, "cwday", &g[3]);
        return Some(());
    }
    if let Some(g) = subs(s, pat!(r"(?i)-w-(\d)\b")) {
        opt_int(h, "cwday", &g[1]);
        return Some(());
    }
    if let Some(g) = subs(s, pat!(r"--(\d{2})?-(\d{2})\b")) {
        opt_int(h, "mon", &g[1]);
        opt_int(h, "mday", &g[2]);
        return Some(());
    }
    if let Some(g) = subs(s, pat!(r"--(\d{2})(\d{2})?\b")) {
        opt_int(h, "mon", &g[1]);
        opt_int(h, "mday", &g[2]);
        return Some(());
    }
    if groups(pat!(r"[,.](\d{2}|\d{4})-\d{3}\b"), s).is_none() {
        if let Some(g) = subs(s, pat!(r"\b(\d{2}|\d{4})-(\d{3})\b")) {
            opt_int(h, "year", &g[1]);
            opt_int(h, "yday", &g[2]);
            return Some(());
        }
    }
    if groups(pat!(r"\d-\d{3}\b"), s).is_none() {
        let g = subs(s, pat!(r"\b-(\d{3})\b"))?;
        opt_int(h, "yday", &g[1]);
        return Some(());
    }
    None
}

fn parse_year(s: &mut String, h: &mut Frags) -> Option<()> {
    let g = subs(s, pat!(r"'(\d+)\b"))?;
    opt_int(h, "year", &g[1]);
    Some(())
}

fn parse_mon(s: &mut String, h: &mut Frags) -> Option<()> {
    let g = subs(s, pat!(r"(?i)\b({AM})\S*"))?;
    h.set("mon", Frag::Int(mon_num(g[1].as_ref()?)));
    Some(())
}

fn parse_mday(s: &mut String, h: &mut Frags) -> Option<()> {
    let g = subs(s, pat!(r"(?i)({N}+)(st|nd|rd|th)\b"))?;
    opt_int(h, "mday", &g[1]);
    Some(())
}

/// A run of digits, split by its length: `20240315`, `20240315T102030`,
/// `102030.5`, `2024075`, …
fn parse_ddd(s: &mut String, h: &mut Frags) -> Option<()> {
    let g = subs(
        s,
        pat!(concat!(
            r"(?i)([-+]?)({N}{2,14})(?:\s*t?\s*(\d{2,6})?(?:[,.](\d*))?)?",
            r"(?:\s*(z\b|[-+]\d{1,4}\b|\[[-+]?\d[^\]]*\]))?"
        )),
    )?;
    let run = g[2].as_ref()?;
    let len = run.len();
    let negative = g[1].as_deref() == Some("-");
    let signed = |y: i64| if negative { -y } else { y };
    // Fields read from the right end (`from_end`) or the left (`from_start`).
    let from_end = |h: &mut Frags, s: &str, fields: &[(&'static str, usize)]| {
        let mut end = s.len();
        for (k, w) in fields {
            if end == 0 {
                break;
            }
            let at = end.saturating_sub(*w);
            int(h, k, &s[at..end]);
            end = at;
        }
    };
    let from_start = |h: &mut Frags, s: &str, fields: &[(&'static str, usize)]| {
        let mut at = 0;
        for (k, w) in fields {
            if at >= s.len() {
                break;
            }
            int(h, k, &s[at..at + w]);
            at += w;
        }
    };
    let clock_end = [("sec", 2), ("min", 2), ("hour", 2), ("mday", 2), ("mon", 2)];
    if g[3].is_none() && g[4].is_some() {
        // A fraction follows directly, so the run ends in seconds.
        match len {
            2..=8 | 10 => from_end(h, run, &clock_end),
            12 | 14 => {
                from_end(h, &run[len - 10..], &clock_end);
                h.set("year", Frag::Int(signed(num(&run[..len - 10]))));
                if len == 14 {
                    h.set("_comp", Frag::Int(0));
                }
            }
            _ => {}
        }
    } else {
        let year_width = match len {
            5 | 6 => 2,
            7 | 8 | 10 | 12 | 14 => 4,
            _ => 0,
        };
        if year_width > 0 {
            h.set("year", Frag::Int(signed(num(&run[..year_width]))));
        }
        let rest = &run[year_width..];
        match len {
            2 => int(h, "mday", rest),
            3 | 5 | 7 => int(h, "yday", rest),
            4 | 6 => from_start(h, rest, &[("mon", 2), ("mday", 2)]),
            8 | 10 | 12 | 14 => {
                let fields = [("mon", 2), ("mday", 2), ("hour", 2), ("min", 2), ("sec", 2)];
                from_start(h, rest, &fields);
                h.set("_comp", Frag::Int(0));
            }
            _ => {}
        }
    }
    if let Some(t) = g[3].as_ref().filter(|t| t.len() % 2 == 0) {
        if g[4].is_some() {
            from_end(h, t, &clock_end[..3]);
        } else {
            from_start(h, t, &[("hour", 2), ("min", 2), ("sec", 2)]);
        }
    }
    fraction(h, &g[4]);
    if let Some(z) = &g[5] {
        match z.strip_prefix('[').and_then(|z| z.strip_suffix(']')) {
            // `[-5:EST]` names both the offset and the zone.
            Some(inner) => {
                let (off, name) = match inner.split_once(':') {
                    Some((off, name)) => (format!("{off}:"), name),
                    None if inner.starts_with(|c: char| c.is_ascii_digit()) => {
                        (format!("+{inner}"), inner)
                    }
                    None => (inner.to_string(), inner),
                };
                h.set("zone", Frag::Str(name.to_string()));
                h.set("offset", zone_to_diff(&off));
            }
            None => h.set("zone", Frag::Str(z.clone())),
        }
    }
    Some(())
}

fn parse_bc(s: &mut String, h: &mut Frags) -> Option<()> {
    subs(s, pat!(r"(?i)\b(bc\b|bce\b|b\.c\.|b\.c\.e\.)"))?;
    h.set("_bc", Frag::Int(1));
    Some(())
}

/// A lone number left over is the day when only an hour is known, or the hour
/// when only a day is.
fn parse_frag(s: &mut String, h: &mut Frags) -> Option<()> {
    let g = subs(s, pat!(r"(?i)\A\s*(\d{1,2})\s*\z"))?;
    let n = num(g[1].as_ref()?);
    if h.get("hour").is_some() && h.get("mday").is_none() && (1..=31).contains(&n) {
        h.set("mday", Frag::Int(n));
    }
    if h.get("mday").is_some() && h.get("hour").is_none() && (0..=24).contains(&n) {
        h.set("hour", Frag::Int(n));
    }
    Some(())
}

/// `date__parse`: `Date._parse(str, comp)`.
pub fn parse(text: &str, comp: bool) -> Frags {
    let mut s = pat!(r"[^-+',./:@\p{Alphabetic}\p{Nd}\[\]]+")
        .replace_all(text, " ")
        .into_owned();
    let mut h = Frags::default();
    h.set("_comp", Frag::Int(comp as i64));
    // `check_class`: which kinds of character the remaining text holds.
    let alpha = |s: &str| s.bytes().any(|c| c.is_ascii_alphabetic());
    let digit = |s: &str| s.bytes().any(|c| c.is_ascii_digit());
    let both = |s: &str| alpha(s) && digit(s);
    if alpha(&s) {
        parse_day(&mut s, &mut h);
    }
    if digit(&s) {
        parse_time(&mut s, &mut h);
    }
    type Parser = fn(&mut String, &mut Frags) -> Option<()>;
    type Applies<'a> = &'a dyn Fn(&str) -> bool;
    let steps: [(Applies, Parser); 12] = [
        (&both, parse_eu),
        (&both, parse_us),
        (&|s| digit(s) && s.contains('-'), parse_iso),
        (&|s| digit(s) && s.contains('.'), parse_jis),
        (&|s| both(s) && s.contains('-'), parse_vms),
        (&|s| digit(s) && s.contains('/'), parse_sla),
        (&|s| digit(s) && s.contains('.'), parse_dot),
        (&digit, parse_iso2),
        (&digit, parse_year),
        (&alpha, parse_mon),
        (&digit, parse_mday),
        (&digit, parse_ddd),
    ];
    for (applies, parser) in steps {
        if applies(&s) && parser(&mut s, &mut h).is_some() {
            break;
        }
    }
    if alpha(&s) {
        parse_bc(&mut s, &mut h);
    }
    if digit(&s) {
        parse_frag(&mut s, &mut h);
    }
    let bc = h.del("_bc").is_some();
    let comp = h.del("_comp") == Some(Frag::Int(1));
    for k in ["cwyear", "year"] {
        if let Some(y) = h.int(k).filter(|_| bc) {
            h.set(k, Frag::Int(1 - y));
        }
        if let Some(y) = h.int(k).filter(|y| comp && (0..=99).contains(y)) {
            h.set(k, Frag::Int(comp_year69(y)));
        }
    }
    if let (Some(Frag::Str(z)), None) = (h.get("zone"), h.get("offset")) {
        let off = zone_to_diff(&z.clone());
        h.set("offset", off);
    }
    h
}

/// `date__rfc3339`.
pub fn rfc3339(s: &str) -> Frags {
    let mut h = Frags::default();
    if let Some((g, _)) = groups(
        pat!(concat!(
            r"(?i)\A\s*(-?\d{4})-(\d{2})-(\d{2})(?:t|\s)(\d{2}):(\d{2}):(\d{2})(?:\.(\d+))?",
            r"(z|[-+]\d{2}:\d{2})\s*\z"
        )),
        s,
    ) {
        for (i, k) in ["year", "mon", "mday", "hour", "min", "sec"]
            .into_iter()
            .enumerate()
        {
            opt_int(&mut h, k, &g[i + 1]);
        }
        zone(&mut h, &g[8]);
        fraction(&mut h, &g[7]);
    }
    h
}

/// `date__xmlschema`: a date with an optional time, a time alone, or a
/// truncated `--MM-DD` / `---DD`.
pub fn xmlschema(s: &str) -> Frags {
    let mut h = Frags::default();
    let clock = |h: &mut Frags, g: &Groups, at: usize| {
        opt_int(h, "hour", &g[at]);
        opt_int(h, "min", &g[at + 1]);
        opt_int(h, "sec", &g[at + 2]);
        fraction(h, &g[at + 3]);
        zone(h, &g[at + 4]);
    };
    if let Some((g, _)) = groups(
        pat!(concat!(
            r"(?i)\A\s*(-?\d{4,})(?:-(\d{2})(?:-(\d{2}))?)?",
            r"(?:t(\d{2}):(\d{2}):(\d{2})(?:\.(\d+))?)?(z|[-+]\d{2}:\d{2})?\s*\z"
        )),
        s,
    ) {
        opt_int(&mut h, "year", &g[1]);
        opt_int(&mut h, "mon", &g[2]);
        opt_int(&mut h, "mday", &g[3]);
        clock(&mut h, &g, 4);
    } else if let Some((g, _)) = groups(
        pat!(r"(?i)\A\s*(\d{2}):(\d{2}):(\d{2})(?:\.(\d+))?(z|[-+]\d{2}:\d{2})?\s*\z"),
        s,
    ) {
        clock(&mut h, &g, 1);
    } else if let Some((g, _)) = groups(
        pat!(r"(?i)\A\s*(?:--(\d{2})(?:-(\d{2}))?|---(\d{2}))(z|[-+]\d{2}:\d{2})?\s*\z"),
        s,
    ) {
        opt_int(&mut h, "mon", &g[1]);
        opt_int(&mut h, "mday", &g[2]);
        opt_int(&mut h, "mday", &g[3]);
        zone(&mut h, &g[4]);
    }
    h
}

/// `date__rfc2822`.
pub fn rfc2822(s: &str) -> Frags {
    let mut h = Frags::default();
    let Some((g, _)) = groups(
        pat!(concat!(
            r"(?i)\A\s*(?:({AD})\s*,\s+)?(\d{1,2})\s+({AM})\s+(-?\d{2,})\s+",
            r"(\d{2}):(\d{2})(?::(\d{2}))?\s*",
            r"([-+]\d{4}|ut|gmt|e[sd]t|c[sd]t|m[sd]t|p[sd]t|[a-ik-z])\s*\z"
        )),
        s,
    ) else {
        return h;
    };
    if let Some(d) = &g[1] {
        h.set("wday", Frag::Int(day_num(d)));
    }
    opt_int(&mut h, "mday", &g[2]);
    if let (Some(m), Some(y)) = (&g[3], &g[4]) {
        h.set("mon", Frag::Int(mon_num(m)));
        let n = num(y);
        // `comp_year50`
        let n = match y.len() {
            4.. => n,
            _ if n >= 50 => n + 1900,
            _ => n + 2000,
        };
        h.set("year", Frag::Int(n));
    }
    opt_int(&mut h, "hour", &g[5]);
    opt_int(&mut h, "min", &g[6]);
    opt_int(&mut h, "sec", &g[7]);
    zone(&mut h, &g[8]);
    h
}

/// `date__httpdate`: the RFC 1123, RFC 850 and `asctime` forms.
pub fn httpdate(s: &str) -> Frags {
    let mut h = Frags::default();
    let named = |h: &mut Frags, g: &Groups, order: [&'static str; 7]| {
        for (i, k) in order.into_iter().enumerate() {
            let Some(v) = &g[i + 1] else { continue };
            let n = match k {
                "wday" => day_num(v),
                "mon" => mon_num(v),
                _ => num(v),
            };
            h.set(k, Frag::Int(n));
        }
    };
    const DMY: [&str; 7] = ["wday", "mday", "mon", "year", "hour", "min", "sec"];
    let first = pat!(concat!(
        r"(?i)\A\s*({AD})\s*,\s+(\d{2})\s+({AM})\s+(-?\d{4})\s+",
        r"(\d{2}):(\d{2}):(\d{2})\s+(gmt)\s*\z"
    ));
    let second = pat!(concat!(
        r"(?i)\A\s*({D})\s*,\s+(\d{2})\s*-\s*({AM})\s*-\s*(\d{2})\s+",
        r"(\d{2}):(\d{2}):(\d{2})\s+(gmt)\s*\z"
    ));
    if let Some((g, _)) = groups(first, s).or_else(|| groups(second, s)) {
        named(&mut h, &g, DMY);
        if let Some(y) = h
            .int("year")
            .filter(|_| g[4].as_ref().is_some_and(|y| y.len() == 2))
        {
            h.set("year", Frag::Int(comp_year69(y)));
        }
        h.set("zone", Frag::Str(g[8].clone().unwrap_or_default()));
        h.set("offset", Frag::Int(0));
    } else if let Some((g, _)) = groups(
        pat!(concat!(
            r"(?i)\A\s*({AD})\s+({AM})\s+(\d{1,2})\s+",
            r"(\d{2}):(\d{2}):(\d{2})\s+(\d{4})\s*\z"
        )),
        s,
    ) {
        named(
            &mut h,
            &g,
            ["wday", "mon", "mday", "hour", "min", "sec", "year"],
        );
    }
    h
}

/// `date__jisx0301`: a Japanese era date, else ISO 8601.
pub fn jisx0301(s: &str) -> Frags {
    let Some((g, _)) = groups(
        pat!(concat!(
            r"(?i)\A\s*([mtshr])?(\d{2})\.(\d{2})\.(\d{2})",
            r"(?:t(?:(\d{2}):(\d{2})(?::(\d{2})(?:[,.](\d*))?)?(z|[-+]\d{2}(?::?\d{2})?)?)?)?\s*\z"
        )),
        s,
    ) else {
        return crate::date_core::iso8601(s);
    };
    let mut h = Frags::default();
    let era = gengo(g[1].as_ref().map_or(b'H', |e| e.as_bytes()[0]));
    h.set("year", Frag::Int(num(g[2].as_deref().unwrap_or("")) + era));
    for (i, k) in ["mon", "mday", "hour", "min", "sec"]
        .into_iter()
        .enumerate()
    {
        opt_int(&mut h, k, &g[i + 3]);
    }
    fraction(&mut h, &g[8]);
    zone(&mut h, &g[9]);
    h
}

/// `date_zone_to_diff`: the UTC offset in seconds a zone names, or `Nil`.
pub fn zone_to_diff(z: &str) -> Frag {
    zone_offset(z).unwrap_or(Frag::Nil)
}

fn zone_offset(z: &str) -> Option<Frag> {
    // `str_end_with_word`: `s` without a trailing word that follows a space.
    fn strip_word<'a>(s: &'a str, w: &str) -> Option<&'a str> {
        let at = s.len().checked_sub(w.len()).filter(|n| *n > 0)?;
        let (head, tail) = (s.get(..at)?, s.get(at..)?);
        (tail.eq_ignore_ascii_case(w) && head.ends_with(|c: char| c.is_ascii_whitespace()))
            .then(|| head.trim_end())
    }
    let (mut s, mut dst) = (z, false);
    if let Some(t) = strip_word(s, "time") {
        if let Some(t) = strip_word(t, "standard") {
            s = t;
        } else if let Some(t) = strip_word(t, "daylight") {
            (s, dst) = (t, true);
        }
    } else if let Some(t) = strip_word(s, "dst") {
        (s, dst) = (t, true);
    }
    let name = s
        .split_ascii_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    if let Ok(i) = ZONES.binary_search_by(|(n, _)| n.cmp(&name.as_str())) {
        return Some(Frag::Int(ZONES[i].1 + if dst { 3600 } else { 0 }));
    }
    let s = match s.get(..3) {
        Some(p) if s.len() > 3 && ["gmt", "utc"].contains(&p.to_ascii_lowercase().as_str()) => {
            &s[3..]
        }
        _ => s,
    };
    let (sign, s) = match s.as_bytes().first()? {
        b'-' => (-1, &s[1..]),
        b'+' => (1, &s[1..]),
        _ => return None,
    };
    let digits = s.bytes().take_while(u8::is_ascii_digit).count();
    let hour = num(s);
    let secs = match s.as_bytes().get(digits) {
        Some(b':') => {
            let mut parts = s[digits + 1..].splitn(2, ':');
            let min = num(parts.next().unwrap_or(""));
            let sec = num(parts.next().unwrap_or(""));
            if hour > 23 || min > 59 || sec > 59 {
                return None;
            }
            hour * 3600 + min * 60 + sec
        }
        // A fraction of an hour: at most seven digits, the eighth rounding
        // half to even.
        Some(b',' | b'.') => {
            if hour > 23 {
                return None;
            }
            let all = &s[digits + 1..];
            let n = all.bytes().take_while(u8::is_ascii_digit).count().min(7);
            let mut frac = num(&all[..n]);
            if all
                .as_bytes()
                .get(n)
                .is_some_and(|c| (b'5' + u8::from(frac % 2 == 0)..=b'9').contains(c))
            {
                frac += 1;
            }
            let den = 10i64.pow(n as u32);
            let total = num_rational::Ratio::new(sign * (hour * 3600 * den + frac * 3600), den);
            return Some(if total.is_integer() {
                Frag::Int(total.to_integer())
            } else {
                Frag::Rat(*total.numer(), *total.denom())
            });
        }
        // `+H`, `+HMM`, `+HHMM`, `+HMMSS`, `+HHMMSS`.
        _ if s.len() > 2 => {
            let at = 2 - s.len() % 2;
            let two = |i: usize| num(s.get(i..i + 2).unwrap_or(""));
            num(&s[..at.min(digits)]) * 3600 + two(at) * 60 + two(at + 2)
        }
        _ => hour * 3600,
    };
    Some(Frag::Int(sign * secs))
}

/// `zonetab.list`: zone names and their offsets in seconds, sorted by name.
static ZONES: &[(&str, i64)] = &[
    ("a", 3600),
    ("acdt", 37800),
    ("acst", 34200),
    ("act", -18000),
    ("acwst", 31500),
    ("adt", -10800),
    ("aedt", 39600),
    ("aest", 36000),
    ("afghanistan", 16200),
    ("aft", 16200),
    ("ahst", -36000),
    ("akdt", -28800),
    ("akst", -32400),
    ("alaskan", -32400),
    ("almt", 21600),
    ("anast", 43200),
    ("anat", 43200),
    ("aoe", -43200),
    ("aqtt", 18000),
    ("arab", 10800),
    ("arabian", 14400),
    ("arabic", 10800),
    ("art", -10800),
    ("ast", -14400),
    ("at", -7200),
    ("atlantic", -14400),
    ("aus central", 34200),
    ("aus eastern", 36000),
    ("awdt", 32400),
    ("awst", 28800),
    ("azores", -3600),
    ("azost", 0),
    ("azot", -3600),
    ("azst", 18000),
    ("azt", 14400),
    ("b", 7200),
    ("bnt", 28800),
    ("bot", -14400),
    ("brst", -7200),
    ("brt", -10800),
    ("bst", 3600),
    ("bt", 10800),
    ("btt", 21600),
    ("c", 10800),
    ("canada central", -21600),
    ("cape verde", -3600),
    ("cast", 28800),
    ("cat", 7200),
    ("caucasus", 14400),
    ("cct", 23400),
    ("cdt", -18000),
    ("cen. australia", 34200),
    ("central", -21600),
    ("central america", -21600),
    ("central asia", 21600),
    ("central europe", 3600),
    ("central european", 3600),
    ("central pacific", 39600),
    ("cest", 7200),
    ("cet", 3600),
    ("chadt", 49500),
    ("chast", 45900),
    ("china", 28800),
    ("chost", 32400),
    ("chot", 28800),
    ("chst", 36000),
    ("chut", 36000),
    ("cidst", -14400),
    ("cist", -18000),
    ("ckt", -36000),
    ("clst", -10800),
    ("clt", -14400),
    ("cot", -18000),
    ("cst", -21600),
    ("cvt", -3600),
    ("cxt", 25200),
    ("d", 14400),
    ("dateline", -43200),
    ("davt", 25200),
    ("ddut", 36000),
    ("e", 18000),
    ("e. africa", 10800),
    ("e. australia", 36000),
    ("e. europe", 7200),
    ("e. south america", -10800),
    ("eadt", 39600),
    ("easst", -18000),
    ("east", -21600),
    ("eastern", -18000),
    ("eat", 10800),
    ("ect", -18000),
    ("edt", -14400),
    ("eest", 10800),
    ("eet", 7200),
    ("egst", 0),
    ("egt", -3600),
    ("egypt", 7200),
    ("ekaterinburg", 18000),
    ("est", -18000),
    ("f", 21600),
    ("fet", 10800),
    ("fiji", 43200),
    ("fjst", 46800),
    ("fjt", 43200),
    ("fkst", -10800),
    ("fkt", -14400),
    ("fle", 7200),
    ("fnt", -7200),
    ("fst", 7200),
    ("fwt", 3600),
    ("g", 25200),
    ("galt", -21600),
    ("gamt", -32400),
    ("get", 14400),
    ("gft", -10800),
    ("gilt", 43200),
    ("gmt", 0),
    ("greenland", -10800),
    ("greenwich", 0),
    ("gst", 36000),
    ("gtb", 7200),
    ("gyt", -14400),
    ("h", 28800),
    ("hadt", -32400),
    ("hast", -36000),
    ("hawaiian", -36000),
    ("hdt", -32400),
    ("hkt", 28800),
    ("hovst", 28800),
    ("hovt", 25200),
    ("hst", -36000),
    ("i", 32400),
    ("ict", 25200),
    ("idle", 43200),
    ("idlw", -43200),
    ("idt", 10800),
    ("india", 19800),
    ("iot", 21600),
    ("iran", 12600),
    ("irdt", 16200),
    ("irkst", 32400),
    ("irkt", 28800),
    ("irst", 12600),
    ("ist", 19800),
    ("jerusalem", 7200),
    ("jst", 32400),
    ("k", 36000),
    ("kgt", 21600),
    ("korea", 32400),
    ("kost", 39600),
    ("krast", 28800),
    ("krat", 25200),
    ("kst", 32400),
    ("kuyt", 14400),
    ("l", 39600),
    ("lhdt", 39600),
    ("lhst", 37800),
    ("lint", 50400),
    ("m", 43200),
    ("magst", 43200),
    ("magt", 39600),
    ("malay peninsula", 28800),
    ("mart", -30600),
    ("mawt", 18000),
    ("mdt", -21600),
    ("mest", 7200),
    ("mesz", 7200),
    ("met", 3600),
    ("mewt", 3600),
    ("mexico", -21600),
    ("mez", 3600),
    ("mht", 43200),
    ("mid-atlantic", -7200),
    ("mmt", 23400),
    ("mountain", -25200),
    ("msd", 14400),
    ("msk", 10800),
    ("mst", -25200),
    ("mut", 14400),
    ("mvt", 18000),
    ("myanmar", 23400),
    ("myt", 28800),
    ("n", -3600),
    ("n. central asia", 21600),
    ("nct", 39600),
    ("ndt", -5400),
    ("nepal", 20700),
    ("new zealand", 43200),
    ("newfoundland", -12600),
    ("nfdt", 43200),
    ("nft", 39600),
    ("north asia", 25200),
    ("north asia east", 28800),
    ("novst", 25200),
    ("novt", 25200),
    ("npt", 20700),
    ("nrt", 43200),
    ("nst", -9000),
    ("nt", -39600),
    ("nut", -39600),
    ("nzdt", 46800),
    ("nzst", 43200),
    ("nzt", 43200),
    ("o", -7200),
    ("omsst", 25200),
    ("omst", 21600),
    ("orat", 18000),
    ("p", -10800),
    ("pacific", -28800),
    ("pacific sa", -14400),
    ("pdt", -25200),
    ("pet", -18000),
    ("petst", 43200),
    ("pett", 43200),
    ("pgt", 36000),
    ("phot", 46800),
    ("pht", 28800),
    ("pkt", 18000),
    ("pmdt", -7200),
    ("pmst", -10800),
    ("pont", 39600),
    ("pst", -28800),
    ("pwt", 32400),
    ("pyst", -10800),
    ("q", -14400),
    ("qyzt", 21600),
    ("r", -18000),
    ("ret", 14400),
    ("romance", 3600),
    ("rott", -10800),
    ("russian", 10800),
    ("s", -21600),
    ("sa eastern", -10800),
    ("sa pacific", -18000),
    ("sa western", -14400),
    ("sakt", 39600),
    ("samoa", -39600),
    ("samt", 14400),
    ("sast", 7200),
    ("sbt", 39600),
    ("sct", 14400),
    ("se asia", 25200),
    ("sgt", 28800),
    ("south africa", 7200),
    ("sret", 39600),
    ("sri lanka", 21600),
    ("srt", -10800),
    ("sst", -39600),
    ("swt", 3600),
    ("syot", 10800),
    ("t", -25200),
    ("taht", -36000),
    ("taipei", 28800),
    ("tasmania", 36000),
    ("tft", 18000),
    ("tjt", 18000),
    ("tkt", 46800),
    ("tlt", 32400),
    ("tmt", 18000),
    ("tokyo", 32400),
    ("tonga", 46800),
    ("tost", 50400),
    ("tot", 46800),
    ("trt", 10800),
    ("tvt", 43200),
    ("u", -28800),
    ("ulast", 32400),
    ("ulat", 28800),
    ("us eastern", -18000),
    ("us mountain", -25200),
    ("ut", 0),
    ("utc", 0),
    ("uyst", -7200),
    ("uyt", -10800),
    ("uzt", 18000),
    ("v", -32400),
    ("vet", -14400),
    ("vladivostok", 36000),
    ("vlast", 39600),
    ("vlat", 36000),
    ("vost", 21600),
    ("vut", 39600),
    ("w", -36000),
    ("w. australia", 28800),
    ("w. central africa", 3600),
    ("w. europe", 3600),
    ("wadt", 28800),
    ("wakt", 43200),
    ("warst", -10800),
    ("wast", 7200),
    ("wat", 3600),
    ("west", 3600),
    ("west asia", 18000),
    ("west pacific", 36000),
    ("wet", 0),
    ("wft", 43200),
    ("wgst", -3600),
    ("wgt", -7200),
    ("wib", 25200),
    ("wit", 32400),
    ("wita", 28800),
    ("wt", 0),
    ("x", -39600),
    ("y", -43200),
    ("yakst", 36000),
    ("yakt", 32400),
    ("yakutsk", 32400),
    ("yapt", 36000),
    ("ydt", -28800),
    ("yekst", 21600),
    ("yekt", 18000),
    ("yst", -32400),
    ("z", 0),
    ("zp4", 14400),
    ("zp5", 18000),
    ("zp6", 21600),
];
