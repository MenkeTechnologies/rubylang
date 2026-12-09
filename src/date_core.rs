//! The `Date` calendar core, ported from MRI's `ext/date/date_core.c`.
//!
//! A `Date` is a Julian Day Number viewed through a calendar-reform day (`sg`).
//! Days before the reform are on the proleptic Julian calendar, days on or
//! after it on the Gregorian one. rubylang's `Date` always uses
//! [`ITALY`] (`Date::ITALY`, 1582-10-15), MRI's default start, so
//! `Date.new(1582, 10, 10)` is invalid and `Date.new(-4712, 1, 1).jd` is 0.
//!
//! The conversions keep MRI's double-precision arithmetic (`floor(365.25 * y)`
//! and friends) so the results agree with the reference to the day.

/// `Date::ITALY`: Julian Day Number of the Gregorian reform in Italy.
pub const ITALY: f64 = 2_299_161.0;
/// `Date::ENGLAND`: Julian Day Number of the Gregorian reform in England.
pub const ENGLAND: f64 = 2_361_222.0;

/// MRI's `MOD`: the floored remainder.
fn md(x: i64, y: i64) -> i64 {
    x.rem_euclid(y)
}

/// MRI's `DIV`: the floored quotient.
fn dv(x: i64, y: i64) -> i64 {
    x.div_euclid(y)
}

/// `c_civil_to_jd`: the JD of civil `(y, m, d)` under reform day `sg`.
pub fn civil_to_jd(y: i64, m: i64, d: i64, sg: f64) -> i64 {
    let (mut y, mut m) = (y as f64, m as f64);
    if m <= 2.0 {
        y -= 1.0;
        m += 12.0;
    }
    let a = (y / 100.0).floor();
    let b = 2.0 - a + (a / 4.0).floor();
    let mut jd =
        (365.25 * (y + 4716.0)).floor() + (30.6001 * (m + 1.0)).floor() + d as f64 + b - 1524.0;
    if jd < sg {
        jd -= b;
    }
    jd as i64
}

/// `c_jd_to_civil`: the civil `(year, month, day)` of `jd` under reform day `sg`.
pub fn jd_to_civil(jd: i64, sg: f64) -> (i64, i64, i64) {
    let jdf = jd as f64;
    let a = if jdf < sg {
        jdf
    } else {
        let x = ((jdf - 1_867_216.25) / 36_524.25).floor();
        jdf + 1.0 + x - (x / 4.0).floor()
    };
    let b = a + 1524.0;
    let c = ((b - 122.1) / 365.25).floor();
    let d = (365.25 * c).floor();
    let e = ((b - d) / 30.6001).floor();
    let dom = b - d - (30.6001 * e).floor();
    let (m, y) = if e <= 13.0 {
        (e - 1.0, c - 4716.0)
    } else {
        (e - 13.0, c - 4715.0)
    };
    (y as i64, m as i64, dom as i64)
}

/// `CM_PERIOD`: the largest multiple of the full calendar cycle (lcm of 7,
/// 1461 and 146097 days) that fits 28 bits.
const CM_PERIOD: i64 = 0xfff_ffff / 71_149_239 * 71_149_239;

/// `decode_jd`: a JD as `(nth, rjd)`, the period count and the day within it.
pub fn decode_jd(jd: i64) -> (i64, i64) {
    (jd.div_euclid(CM_PERIOD), jd.rem_euclid(CM_PERIOD))
}

/// `encode_jd`: the inverse of [`decode_jd`].
pub fn encode_jd(nth: i64, rjd: i64) -> i64 {
    nth * CM_PERIOD + rjd
}

/// `c_valid_civil_p`: the JD of civil `(y, m, d)` if that date exists. A
/// negative month counts from the end of the year, a negative day from the end
/// of the month (`Date.new(2024, -1, -1)` is 2024-12-31).
pub fn valid_civil(y: i64, m: i64, d: i64, sg: f64) -> Option<i64> {
    let m = if m < 0 { m + 13 } else { m };
    if !(1..=12).contains(&m) {
        return None;
    }
    let d = if d < 0 {
        let ldom = find_ldom(y, m, sg)?;
        let (ry, rm, rd) = jd_to_civil(ldom + d + 1, sg);
        if ry != y || rm != m {
            return None;
        }
        rd
    } else {
        d
    };
    let jd = civil_to_jd(y, m, d, sg);
    (jd_to_civil(jd, sg) == (y, m, d)).then_some(jd)
}

/// `c_find_fdoy`: the JD of the first day of year `y`.
fn find_fdoy(y: i64, sg: f64) -> Option<i64> {
    (1..31).find_map(|d| valid_civil(y, 1, d, sg))
}

/// `c_find_ldoy`: the JD of the last day of year `y`.
fn find_ldoy(y: i64, sg: f64) -> Option<i64> {
    (0..30).find_map(|i| valid_civil(y, 12, 31 - i, sg))
}

/// `c_find_ldom`: the JD of the last day of month `m` of year `y`.
fn find_ldom(y: i64, m: i64, sg: f64) -> Option<i64> {
    (0..30).find_map(|i| valid_civil(y, m, 31 - i, sg))
}

/// `c_ordinal_to_jd`.
fn ordinal_to_jd(y: i64, d: i64, sg: f64) -> i64 {
    find_fdoy(y, sg).unwrap_or(0) + d - 1
}

/// `c_jd_to_ordinal`: `(year, day_of_year)`.
pub fn jd_to_ordinal(jd: i64, sg: f64) -> (i64, i64) {
    let (y, _, _) = jd_to_civil(jd, sg);
    (y, jd - find_fdoy(y, sg).unwrap_or(jd) + 1)
}

/// `c_valid_ordinal_p`: the JD of ordinal date `(y, d)` if it exists; a
/// negative `d` counts back from the last day of the year.
pub fn valid_ordinal(y: i64, d: i64, sg: f64) -> Option<i64> {
    let d = if d < 0 {
        let (ry, rd) = jd_to_ordinal(find_ldoy(y, sg)? + d + 1, sg);
        if ry != y {
            return None;
        }
        rd
    } else {
        d
    };
    let jd = ordinal_to_jd(y, d, sg);
    (jd_to_ordinal(jd, sg) == (y, d)).then_some(jd)
}

/// `c_commercial_to_jd`: the JD of ISO week date `(y, w, d)`.
fn commercial_to_jd(y: i64, w: i64, d: i64, sg: f64) -> i64 {
    let rjd2 = find_fdoy(y, sg).unwrap_or(0) + 3;
    (rjd2 - md(rjd2, 7)) + 7 * (w - 1) + (d - 1)
}

/// `c_jd_to_commercial`: `(cwyear, cweek, cwday)`.
pub fn jd_to_commercial(jd: i64, sg: f64) -> (i64, i64, i64) {
    let (a, _, _) = jd_to_civil(jd - 3, sg);
    let mut rjd2 = commercial_to_jd(a + 1, 1, 1, sg);
    let ry = if jd >= rjd2 {
        a + 1
    } else {
        rjd2 = commercial_to_jd(a, 1, 1, sg);
        a
    };
    let rw = 1 + dv(jd - rjd2, 7);
    let rd = match md(jd + 1, 7) {
        0 => 7,
        n => n,
    };
    (ry, rw, rd)
}

/// `c_valid_commercial_p`: the JD of ISO week date `(y, w, d)` if it exists.
/// A negative weekday counts from Sunday, a negative week from the year's end.
pub fn valid_commercial(y: i64, w: i64, d: i64, sg: f64) -> Option<i64> {
    let d = if d < 0 { d + 8 } else { d };
    let w = if w < 0 {
        let rjd2 = commercial_to_jd(y + 1, 1, 1, sg);
        let (ry2, rw2, _) = jd_to_commercial(rjd2 + w * 7, sg);
        if ry2 != y {
            return None;
        }
        rw2
    } else {
        w
    };
    let jd = commercial_to_jd(y, w, d, sg);
    (jd_to_commercial(jd, sg) == (y, w, d)).then_some(jd)
}

/// `c_jd_to_wday`: 0 = Sunday.
pub fn jd_to_wday(jd: i64) -> i64 {
    md(jd + 1, 7)
}

/// `c_gregorian_leap_p`.
pub fn gregorian_leap(y: i64) -> bool {
    (md(y, 4) == 0 && y % 100 != 0) || md(y, 400) == 0
}

/// `c_julian_leap_p`.
pub fn julian_leap(y: i64) -> bool {
    md(y, 4) == 0
}

/// `Date#>>`: `jd` moved by `n` months, the day pulled back to the end of a
/// shorter target month (`d_lite_rshift`). `None` when no day of the target
/// month exists (MRI's `Date::Error`).
pub fn add_months(jd: i64, n: i64, sg: f64) -> Option<i64> {
    let (y, m, d) = jd_to_civil(jd, sg);
    let t = y * 12 + (m - 1) + n;
    let (y, m) = (dv(t, 12), md(t, 12) + 1);
    (1..=d).rev().find_map(|d| valid_civil(y, m, d, sg))
}

/// The `%.4d` year rendering MRI's `Date#to_s` uses: at least four digits,
/// the sign outside the padding (`-0001`).
pub fn fmt_year(y: i64) -> String {
    if y < 0 {
        format!("-{:04}", -y)
    } else {
        format!("{y:04}")
    }
}

/// `c_weeknum_to_jd`: the JD of week-number date `(y, w, d)`, weeks starting
/// on Sunday (`f == 0`, `%U`) or Monday (`f == 1`, `%W`).
fn weeknum_to_jd(y: i64, w: i64, d: i64, f: i64, sg: f64) -> i64 {
    let rjd2 = find_fdoy(y, sg).unwrap_or(0) + 6;
    (rjd2 - md((rjd2 - f) + 1, 7) - 7) + 7 * w + d
}

/// `c_jd_to_weeknum`: `(year, week, day)`.
fn jd_to_weeknum(jd: i64, f: i64, sg: f64) -> (i64, i64, i64) {
    let (y, _, _) = jd_to_civil(jd, sg);
    let rjd = find_fdoy(y, sg).unwrap_or(0) + 6;
    let j = jd - (rjd - md((rjd - f) + 1, 7)) + 7;
    (y, dv(j, 7), md(j, 7))
}

/// `c_valid_weeknum_p`.
fn valid_weeknum(y: i64, w: i64, d: i64, f: i64, sg: f64) -> Option<i64> {
    let d = if d < 0 { d + 7 } else { d };
    let w = if w < 0 {
        let rjd2 = weeknum_to_jd(y + 1, 1, f, f, sg);
        let (ry2, rw2, _) = jd_to_weeknum(rjd2 + w * 7, f, sg);
        if ry2 != y {
            return None;
        }
        rw2
    } else {
        w
    };
    let jd = weeknum_to_jd(y, w, d, f, sg);
    (jd_to_weeknum(jd, f, sg) == (y, w, d)).then_some(jd)
}

/// One value of a parsed-date fragment hash (`Date._strptime`'s answer).
#[derive(Debug, Clone, PartialEq)]
pub enum Frag {
    Int(i64),
    /// A fraction `num / den` (`sec_fraction`, the `%Q` milliseconds).
    Rat(i64, i64),
    Str(String),
}

/// The fragment hash `date__strptime` fills, in insertion order (it becomes a
/// Ruby Hash whose key order is observable).
#[derive(Debug, Clone, Default)]
pub struct Frags(pub Vec<(&'static str, Frag)>);

impl Frags {
    pub fn get(&self, k: &str) -> Option<&Frag> {
        self.0.iter().find(|(n, _)| *n == k).map(|(_, v)| v)
    }
    pub fn int(&self, k: &str) -> Option<i64> {
        match self.get(k) {
            Some(Frag::Int(n)) => Some(*n),
            _ => None,
        }
    }
    pub fn set(&mut self, k: &'static str, v: Frag) {
        match self.0.iter_mut().find(|(n, _)| *n == k) {
            Some(slot) => slot.1 = v,
            None => self.0.push((k, v)),
        }
    }
    fn del(&mut self, k: &str) -> Option<Frag> {
        let i = self.0.iter().position(|(n, _)| *n == k)?;
        Some(self.0.remove(i).1)
    }
}

const DAY_NAMES: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// `num_pattern_p`: whether the format at `f` starts with a digit or a
/// numeric directive, so the directive before it reads a bounded width.
fn num_pattern_p(f: &[u8]) -> bool {
    match f.first() {
        Some(c) if c.is_ascii_digit() => true,
        Some(b'%') => {
            let mut i = 1;
            if matches!(f.get(i), Some(b'E' | b'O')) {
                i += 1;
            }
            f.get(i).is_some_and(|c| {
                b"CDdeFGgHIjkLlMmNQRrSsTUuVvWwXxYy".contains(c) || c.is_ascii_digit()
            })
        }
        _ => false,
    }
}

/// `read_digits`: up to `width` leading digits of `s`, as `(value, length)`.
fn read_digits(s: &[u8], width: usize) -> Option<(i64, usize)> {
    let l = s
        .iter()
        .take(width)
        .take_while(|c| c.is_ascii_digit())
        .count();
    if l == 0 {
        return None;
    }
    let v = std::str::from_utf8(&s[..l]).ok()?.parse().ok()?;
    Some((v, l))
}

/// Case-insensitive prefix match of `name[..len]` at the head of `s`.
fn head_match(s: &[u8], name: &str, len: usize) -> bool {
    s.len() >= len && s[..len].eq_ignore_ascii_case(&name.as_bytes()[..len])
}

/// The zone token `%z`/`%Z` accept, MRI's `\A((?:gmt|utc?)?[-+]\d+(?:[,.:]\d+
/// (?::\d+)?)?|[[:alpha:]]+(?:\s+dst)?\b)` (case-insensitive). The
/// `… standard|daylight time` spelling is not recognised. Answers the token's
/// length.
fn zone_len(s: &[u8]) -> Option<usize> {
    let lower: Vec<u8> = s.iter().map(u8::to_ascii_lowercase).collect();
    let digits = |i: usize| s[i..].iter().take_while(|c| c.is_ascii_digit()).count();
    let mut i = ["gmt", "utc", "ut"]
        .iter()
        .find(|p| lower.starts_with(p.as_bytes()))
        .map_or(0, |p| p.len());
    if matches!(s.get(i), Some(b'+' | b'-')) && digits(i + 1) > 0 {
        i += 1 + digits(i + 1);
        if matches!(s.get(i), Some(b',' | b'.' | b':')) && digits(i + 1) > 0 {
            i += 1 + digits(i + 1);
            if s.get(i) == Some(&b':') && digits(i + 1) > 0 {
                i += 1 + digits(i + 1);
            }
        }
        return Some(i);
    }
    let alpha = s.iter().take_while(|c| c.is_ascii_alphabetic()).count();
    if alpha == 0 {
        return None;
    }
    let ws = s[alpha..]
        .iter()
        .take_while(|c| c.is_ascii_whitespace())
        .count();
    let after = alpha + ws;
    if ws > 0
        && lower[after..].starts_with(b"dst")
        && !s
            .get(after + 3)
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
    {
        return Some(after + 3);
    }
    Some(alpha)
}

/// `date__strptime_internal`: match `s` against `fmt`, filling `h`. Answers
/// the bytes consumed, or `None` on a mismatch (MRI's `_fail`).
fn strptime_internal(s: &[u8], fmt: &[u8], h: &mut Frags) -> Option<usize> {
    let (mut si, mut fi) = (0usize, 0usize);
    let flen = fmt.len();
    let recur = |sub: &str, si: &mut usize, h: &mut Frags| -> Option<()> {
        *si += strptime_internal(&s[*si..], sub.as_bytes(), h)?;
        Some(())
    };
    while fi < flen {
        if fmt[fi].is_ascii_whitespace() {
            while si < s.len() && s[si].is_ascii_whitespace() {
                si += 1;
            }
            fi += 1;
            while fi < flen && fmt[fi].is_ascii_whitespace() {
                fi += 1;
            }
            continue;
        }
        if si >= s.len() {
            return None;
        }
        if fmt[fi] != b'%' {
            if s[si] != fmt[fi] {
                return None;
            }
            si += 1;
            fi += 1;
            continue;
        }
        // `%E`/`%O` modifiers are accepted before the directives they apply
        // to; anywhere else the `%` is matched literally.
        fi += 1;
        let mut c = fmt.get(fi).copied().unwrap_or(0);
        if c == b'E' || c == b'O' {
            let allowed: &[u8] = if c == b'E' {
                b"cCxXyY"
            } else {
                b"deHImMSuUVwWy"
            };
            match fmt.get(fi + 1) {
                Some(n) if allowed.contains(n) => {
                    fi += 1;
                    c = *n;
                }
                _ => {
                    fi -= 1;
                    if s[si] != fmt[fi] {
                        return None;
                    }
                    si += 1;
                    fi += 1;
                    continue;
                }
            }
        }
        if c == b':' {
            let mut i = 1;
            while i < 3 && fmt.get(fi + i) == Some(&b':') {
                i += 1;
            }
            if fmt.get(fi + i) != Some(&b'z') {
                return None;
            }
            fi += i;
            c = b'z';
        }
        let rest = &s[si..];
        let num_next = num_pattern_p(&fmt[(fi + 1).min(flen)..]);
        // A field read to a fixed width, rejecting values outside `lo..=hi`.
        let field = |width: usize, lo: i64, hi: i64, si: &mut usize| -> Option<i64> {
            let (n, l) = read_digits(&s[*si..], width)?;
            *si += l;
            (lo..=hi).contains(&n).then_some(n)
        };
        match c {
            b'A' | b'a' => {
                let (i, l) = DAY_NAMES.iter().enumerate().find_map(|(i, n)| {
                    if head_match(rest, n, n.len()) {
                        Some((i, n.len()))
                    } else if head_match(rest, n, 3) {
                        Some((i, 3))
                    } else {
                        None
                    }
                })?;
                si += l;
                h.set("wday", Frag::Int(i as i64));
            }
            b'B' | b'b' | b'h' => {
                let (i, l) = MONTH_NAMES.iter().enumerate().find_map(|(i, n)| {
                    if head_match(rest, n, n.len()) {
                        Some((i, n.len()))
                    } else if head_match(rest, n, 3) {
                        Some((i, 3))
                    } else {
                        None
                    }
                })?;
                si += l;
                h.set("mon", Frag::Int(i as i64 + 1));
            }
            b'C' => {
                let w = if num_next { 2 } else { usize::MAX };
                let n = field(w, i64::MIN, i64::MAX, &mut si)?;
                h.set("_cent", Frag::Int(n));
            }
            b'c' => recur("%a %b %e %H:%M:%S %Y", &mut si, h)?,
            b'D' | b'x' => recur("%m/%d/%y", &mut si, h)?,
            b'd' | b'e' => {
                let w = if s[si] == b' ' {
                    si += 1;
                    1
                } else {
                    2
                };
                let n = field(w, 1, 31, &mut si)?;
                h.set("mday", Frag::Int(n));
            }
            b'F' => recur("%Y-%m-%d", &mut si, h)?,
            b'G' => {
                let w = if num_next { 4 } else { usize::MAX };
                let n = field(w, i64::MIN, i64::MAX, &mut si)?;
                h.set("cwyear", Frag::Int(n));
            }
            b'g' => {
                let n = field(2, 0, 99, &mut si)?;
                h.set("cwyear", Frag::Int(n));
                if h.get("_cent").is_none() {
                    h.set("_cent", Frag::Int(if n >= 69 { 19 } else { 20 }));
                }
            }
            b'H' | b'k' | b'I' | b'l' => {
                let w = if s[si] == b' ' {
                    si += 1;
                    1
                } else {
                    2
                };
                let (lo, hi) = if matches!(c, b'H' | b'k') {
                    (0, 24)
                } else {
                    (1, 12)
                };
                let n = field(w, lo, hi, &mut si)?;
                h.set("hour", Frag::Int(n));
            }
            b'j' => {
                let n = field(3, 1, 366, &mut si)?;
                h.set("yday", Frag::Int(n));
            }
            b'L' | b'N' => {
                let mut sign = 1;
                if matches!(s[si], b'+' | b'-') {
                    if s[si] == b'-' {
                        sign = -1;
                    }
                    si += 1;
                }
                let w = match (num_next, c) {
                    (true, b'L') => 3,
                    (true, _) => 9,
                    _ => usize::MAX,
                };
                let (n, l) = read_digits(&s[si..], w)?;
                si += l;
                h.set("sec_fraction", Frag::Rat(sign * n, 10i64.pow(l as u32)));
            }
            b'M' => {
                let n = field(2, 0, 59, &mut si)?;
                h.set("min", Frag::Int(n));
            }
            b'm' => {
                let n = field(2, 1, 12, &mut si)?;
                h.set("mon", Frag::Int(n));
            }
            b'n' | b't' => recur(" ", &mut si, h)?,
            b'P' | b'p' => {
                if s.len() - si < 2 {
                    return None;
                }
                let first = s[si];
                let hour = if matches!(first, b'P' | b'p') { 12 } else { 0 };
                if hour == 0 && !matches!(first, b'A' | b'a') {
                    return None;
                }
                let mut m = s[si + 1];
                if m == b'.' {
                    if s.len() - si < 4 || s[si + 3] != b'.' {
                        return None;
                    }
                    si += 2;
                    m = s[si];
                }
                if !matches!(m, b'M' | b'm') {
                    return None;
                }
                si += 2;
                h.set("_merid", Frag::Int(hour));
            }
            b'Q' | b's' => {
                let mut sign = 1;
                if s[si] == b'-' {
                    sign = -1;
                    si += 1;
                }
                let (n, l) = read_digits(&s[si..], usize::MAX)?;
                si += l;
                let v = if c == b'Q' {
                    Frag::Rat(sign * n, 1000)
                } else {
                    Frag::Int(sign * n)
                };
                h.set("seconds", v);
            }
            b'R' => recur("%H:%M", &mut si, h)?,
            b'r' => recur("%I:%M:%S %p", &mut si, h)?,
            b'S' => {
                let n = field(2, 0, 60, &mut si)?;
                h.set("sec", Frag::Int(n));
            }
            b'T' | b'X' => recur("%H:%M:%S", &mut si, h)?,
            b'U' | b'W' => {
                let n = field(2, 0, 53, &mut si)?;
                h.set(if c == b'U' { "wnum0" } else { "wnum1" }, Frag::Int(n));
            }
            b'u' => {
                let n = field(1, 1, 7, &mut si)?;
                h.set("cwday", Frag::Int(n));
            }
            b'V' => {
                let n = field(2, 1, 53, &mut si)?;
                h.set("cweek", Frag::Int(n));
            }
            b'v' => recur("%e-%b-%Y", &mut si, h)?,
            b'w' => {
                let n = field(1, 0, 6, &mut si)?;
                h.set("wday", Frag::Int(n));
            }
            b'Y' => {
                let mut sign = 1;
                if matches!(s[si], b'+' | b'-') {
                    if s[si] == b'-' {
                        sign = -1;
                    }
                    si += 1;
                }
                let w = if num_next { 4 } else { usize::MAX };
                let n = field(w, i64::MIN, i64::MAX, &mut si)?;
                h.set("year", Frag::Int(sign * n));
            }
            b'y' => {
                let n = field(2, 0, 99, &mut si)?;
                h.set("year", Frag::Int(n));
                if h.get("_cent").is_none() {
                    h.set("_cent", Frag::Int(if n >= 69 { 19 } else { 20 }));
                }
            }
            b'Z' | b'z' => {
                let l = zone_len(rest)?;
                let zone = String::from_utf8_lossy(&rest[..l]).into_owned();
                si += l;
                h.set("zone", Frag::Str(zone.clone()));
                if let Some(off) = zone_to_diff(&zone) {
                    h.set("offset", Frag::Int(off));
                } else {
                    h.set("offset", Frag::Str(String::new()));
                }
            }
            b'%' => {
                if s[si] != b'%' {
                    return None;
                }
                si += 1;
            }
            b'+' => recur("%a %b %e %H:%M:%S %Z %Y", &mut si, h)?,
            _ => {
                if s[si] != b'%' {
                    return None;
                }
                si += 1;
                if fi < flen {
                    if si >= s.len() || s[si] != fmt[fi] {
                        return None;
                    }
                    si += 1;
                }
            }
        }
        fi += 1;
    }
    Some(si)
}

/// The UTC offset in seconds of a numeric zone token (`+09:00`, `-0500`,
/// `UTC+3`, `Z`/`UTC`/`GMT`). `None` for a named zone other than those; MRI's
/// `date_zone_to_diff` also knows the abbreviation table, which this does not.
fn zone_to_diff(z: &str) -> Option<i64> {
    let lower = z.to_ascii_lowercase();
    if matches!(lower.as_str(), "z" | "utc" | "gmt" | "ut") {
        return Some(0);
    }
    let body = ["gmt", "utc", "ut"]
        .iter()
        .find_map(|p| lower.strip_prefix(p))
        .unwrap_or(&lower);
    let (sign, digits) = match body.as_bytes().first()? {
        b'+' => (1, &body[1..]),
        b'-' => (-1, &body[1..]),
        _ => return None,
    };
    let parts: Vec<&str> = digits.split([':', ',', '.']).collect();
    let (h, m, s) = if parts.len() == 1 {
        let d = parts[0];
        match d.len() {
            1 | 2 => (d.parse().ok()?, 0, 0),
            3 => (d[..1].parse().ok()?, d[1..].parse().ok()?, 0),
            4 => (d[..2].parse().ok()?, d[2..].parse().ok()?, 0),
            5 => (
                d[..1].parse().ok()?,
                d[1..3].parse().ok()?,
                d[3..].parse().ok()?,
            ),
            _ => (
                d[..2].parse().ok()?,
                d[2..4].parse().ok()?,
                d[4..6].parse().ok()?,
            ),
        }
    } else {
        let p = |i: usize| {
            parts
                .get(i)
                .and_then(|x| x.parse::<i64>().ok())
                .unwrap_or(0)
        };
        (p(0), p(1), p(2))
    };
    Some(sign * (h * 3600 + m * 60 + s))
}

/// `date__strptime`: `Date._strptime(str, fmt)`. `None` when the string does
/// not match; any unmatched tail is recorded under `leftover`.
pub fn strptime(s: &str, fmt: &str) -> Option<Frags> {
    let mut h = Frags::default();
    let si = strptime_internal(s.as_bytes(), fmt.as_bytes(), &mut h);
    let si = si?;
    if s.len() > si {
        h.set("leftover", Frag::Str(s[si..].to_string()));
    }
    if let Some(Frag::Int(cent)) = h.del("_cent") {
        for k in ["cwyear", "year"] {
            if let Some(y) = h.int(k) {
                h.set(k, Frag::Int(y + cent * 100));
            }
        }
    }
    if let Some(Frag::Int(merid)) = h.del("_merid") {
        if let Some(hour) = h.int("hour") {
            h.set("hour", Frag::Int(hour % 12 + merid));
        }
    }
    Some(h)
}

/// `d_new_by_frags` for `Date`: the JD the fragments name, filling missing
/// leading fields from `today_jd` and trailing ones with their minimum
/// (`rt_complete_frags`), then trying each calendar in MRI's order
/// (`rt__valid_date_frags_p`). `None` is MRI's `Date::Error`.
pub fn jd_from_frags(h: &Frags, today_jd: i64, sg: f64) -> Option<i64> {
    let g = |k: &str| h.int(k);
    if g("jd").is_none() && g("yday").is_none() {
        if let (Some(y), Some(m), Some(d)) = (g("year"), g("mon"), g("mday")) {
            return valid_civil(y, m, d, sg);
        }
    }
    let mut h = h.clone();
    // rt_rewrite_frags: whole `seconds` since the epoch name the day.
    if let Some(sec) = h.del("seconds") {
        let secs = match sec {
            Frag::Int(n) => n,
            Frag::Rat(n, d) => n.div_euclid(d),
            Frag::Str(_) => 0,
        } + h.int("offset").unwrap_or(0);
        h.set("jd", Frag::Int(2_440_588 + secs.div_euclid(86_400)));
    }
    complete_frags(&mut h, today_jd, sg);
    let g = |k: &str| h.int(k);
    if let Some(jd) = g("jd") {
        return Some(jd);
    }
    if let (Some(yd), Some(y)) = (g("yday"), g("year")) {
        if let Some(jd) = valid_ordinal(y, yd, sg) {
            return Some(jd);
        }
    }
    if let (Some(d), Some(m), Some(y)) = (g("mday"), g("mon"), g("year")) {
        if let Some(jd) = valid_civil(y, m, d, sg) {
            return Some(jd);
        }
    }
    let cwday = g("cwday").or_else(|| g("wday").map(|w| if w == 0 { 7 } else { w }));
    if let (Some(wd), Some(wk), Some(y)) = (cwday, g("cweek"), g("cwyear")) {
        if let Some(jd) = valid_commercial(y, wk, wd, sg) {
            return Some(jd);
        }
    }
    let wday0 = g("wday").or_else(|| g("cwday").map(|w| if w == 7 { 0 } else { w }));
    if let (Some(wd), Some(wk), Some(y)) = (wday0, g("wnum0"), g("year")) {
        if let Some(jd) = valid_weeknum(y, wk, wd, 0, sg) {
            return Some(jd);
        }
    }
    let wday1 = g("wday").or_else(|| g("cwday")).map(|w| md(w - 1, 7));
    if let (Some(wd), Some(wk), Some(y)) = (wday1, g("wnum1"), g("year")) {
        if let Some(jd) = valid_weeknum(y, wk, wd, 1, sg) {
            return Some(jd);
        }
    }
    None
}

/// `rt_complete_frags`, date part: pick the calendar whose fields are most
/// present and fill the gaps.
fn complete_frags(h: &mut Frags, today_jd: i64, sg: f64) {
    const TAB: [(&str, &[&str]); 11] = [
        ("time", &["hour", "min", "sec"]),
        ("", &["jd"]),
        ("ordinal", &["year", "yday", "hour", "min", "sec"]),
        ("civil", &["year", "mon", "mday", "hour", "min", "sec"]),
        (
            "commercial",
            &["cwyear", "cweek", "cwday", "hour", "min", "sec"],
        ),
        ("wday", &["wday", "hour", "min", "sec"]),
        ("wnum0", &["year", "wnum0", "wday", "hour", "min", "sec"]),
        ("wnum1", &["year", "wnum1", "wday", "hour", "min", "sec"]),
        ("", &["cwyear", "cweek", "wday", "hour", "min", "sec"]),
        ("", &["year", "wnum0", "cwday", "hour", "min", "sec"]),
        ("", &["year", "wnum1", "cwday", "hour", "min", "sec"]),
    ];
    let mut best: Option<(&str, &'static [&'static str])> = None;
    let mut eno = 0;
    for (k, a) in TAB {
        let n = a.iter().filter(|f| h.get(f).is_some()).count();
        if n > eno {
            eno = n;
            best = Some((k, a));
        }
    }
    let Some((k, a)) = best else {
        return;
    };
    if a.len() <= eno {
        return;
    }
    let (ty, tm, td) = jd_to_civil(today_jd, sg);
    let (tcy, tcw, tcd) = jd_to_commercial(today_jd, sg);
    let today = |f: &str| -> i64 {
        match f {
            "year" => ty,
            "mon" => tm,
            "mday" => td,
            "cwyear" => tcy,
            "cweek" => tcw,
            "cwday" => tcd,
            "wday" => jd_to_wday(today_jd),
            "wnum0" => jd_to_weeknum(today_jd, 0, sg).1,
            "wnum1" => jd_to_weeknum(today_jd, 1, sg).1,
            _ => 0,
        }
    };
    let fill_leading = |h: &mut Frags| {
        for f in a {
            if h.get(f).is_some() {
                break;
            }
            h.set(f, Frag::Int(today(f)));
        }
    };
    let default = |h: &mut Frags, k: &'static str, v: i64| {
        if h.get(k).is_none() {
            h.set(k, Frag::Int(v));
        }
    };
    match k {
        "ordinal" => {
            default(h, "year", ty);
            default(h, "yday", 1);
        }
        "civil" => {
            fill_leading(h);
            default(h, "mon", 1);
            default(h, "mday", 1);
        }
        "commercial" => {
            fill_leading(h);
            default(h, "cweek", 1);
            default(h, "cwday", 1);
        }
        "wday" => {
            let w = h.int("wday").unwrap_or(0);
            h.set("jd", Frag::Int(today_jd - jd_to_wday(today_jd) + w));
        }
        "wnum0" => {
            fill_leading(h);
            default(h, "wnum0", 0);
            default(h, "wday", 0);
        }
        "wnum1" => {
            fill_leading(h);
            default(h, "wnum1", 0);
            default(h, "wday", 1);
        }
        _ => {}
    }
}

/// `comp_year69`: a two-digit year in 1969..=2068.
fn comp_year69(y: i64) -> i64 {
    if y >= 69 {
        y + 1900
    } else {
        y + 2000
    }
}

/// `sec_fraction`: the digits after the decimal point as a fraction.
fn sec_fraction(digits: &str) -> Frag {
    Frag::Rat(
        digits.parse().unwrap_or(0),
        10i64.saturating_pow(digits.len() as u32),
    )
}

/// `date__iso8601`: `Date._iso8601(str)` — the extended (`2024-03-15`,
/// `2024-075`, `2024-W11-5`) and basic (`20240315`, `2024075`, `2024W115`)
/// date forms, each optionally followed by a time, or a time alone. An empty
/// `Frags` when nothing matches.
pub fn iso8601(s: &str) -> Frags {
    use std::sync::OnceLock;
    static PATS: OnceLock<[regex::Regex; 4]> = OnceLock::new();
    let pats = PATS.get_or_init(|| {
        [
            concat!(
                r"(?i)\A\s*(?:([-+]?[0-9]{2,}|-)-([0-9]{2})?(?:-([0-9]{2}))?|",
                r"([-+]?[0-9]{2,})?-([0-9]{3})|",
                r"([0-9]{4}|[0-9]{2})?-w([0-9]{2})-([0-9])|",
                r"-w-([0-9]))",
                r"(?:t",
                r"([0-9]{2}):([0-9]{2})(?::([0-9]{2})(?:[,.]([0-9]+))?)?",
                r"(z|[-+][0-9]{2}(?::?[0-9]{2})?)?)?\s*\z"
            ),
            concat!(
                r"(?i)\A\s*(?:([-+]?(?:[0-9]{4}|[0-9]{2})|--)([0-9]{2}|-)([0-9]{2})|",
                r"([-+]?(?:[0-9]{4}|[0-9]{2}))([0-9]{3})|",
                r"-([0-9]{3})|",
                r"([0-9]{4}|[0-9]{2})w([0-9]{2})([0-9])|",
                r"-w([0-9]{2})([0-9])|",
                r"-w-([0-9]))",
                r"(?:t?",
                r"([0-9]{2})([0-9]{2})(?:([0-9]{2})(?:[,.]([0-9]+))?)?",
                r"(z|[-+][0-9]{2}(?:[0-9]{2})?)?)?\s*\z"
            ),
            r"(?i)\A\s*([0-9]{2}):([0-9]{2})(?::([0-9]{2})(?:[,.]([0-9]+))?(z|[-+][0-9]{2}(:?[0-9]{2})?)?)?\s*\z",
            r"(?i)\A\s*([0-9]{2})([0-9]{2})(?:([0-9]{2})(?:[,.]([0-9]+))?(z|[-+][0-9]{2}([0-9]{2})?)?)?\s*\z",
        ]
        .map(|p| regex::Regex::new(p).expect("iso8601 pattern"))
    });
    let mut h = Frags::default();
    let num = |m: &str| -> i64 { m.parse().unwrap_or(0) };
    let year = |m: &str| -> i64 {
        let y = num(m);
        if m.len() < 4 {
            comp_year69(y)
        } else {
            y
        }
    };
    // The shared time-of-day tail: hour, min, sec, fraction, zone groups.
    let time = |h: &mut Frags, c: &regex::Captures, at: usize| {
        if let Some(hr) = c.get(at) {
            h.set("hour", Frag::Int(num(hr.as_str())));
            h.set("min", Frag::Int(num(&c[at + 1])));
            if let Some(sec) = c.get(at + 2) {
                h.set("sec", Frag::Int(num(sec.as_str())));
            }
        }
        if let Some(f) = c.get(at + 3) {
            h.set("sec_fraction", sec_fraction(f.as_str()));
        }
        if let Some(z) = c.get(at + 4) {
            h.set("zone", Frag::Str(z.as_str().to_string()));
            h.set(
                "offset",
                zone_to_diff(z.as_str()).map_or(Frag::Str(String::new()), Frag::Int),
            );
        }
    };
    if let Some(c) = pats[0].captures(s) {
        if let Some(y) = c.get(1) {
            if let Some(d) = c.get(3) {
                h.set("mday", Frag::Int(num(d.as_str())));
            }
            if y.as_str() != "-" {
                h.set("year", Frag::Int(year(y.as_str())));
            }
            match c.get(2) {
                None if y.as_str() != "-" => return Frags::default(),
                None => {}
                Some(m) => h.set("mon", Frag::Int(num(m.as_str()))),
            }
        } else if let Some(yd) = c.get(5) {
            h.set("yday", Frag::Int(num(yd.as_str())));
            if let Some(y) = c.get(4) {
                h.set("year", Frag::Int(year(y.as_str())));
            }
        } else if let Some(wd) = c.get(8) {
            h.set("cweek", Frag::Int(num(&c[7])));
            h.set("cwday", Frag::Int(num(wd.as_str())));
            if let Some(y) = c.get(6) {
                h.set("cwyear", Frag::Int(year(y.as_str())));
            }
        } else if let Some(wd) = c.get(9) {
            h.set("cwday", Frag::Int(num(wd.as_str())));
        }
        time(&mut h, &c, 10);
    } else if let Some(c) = pats[1].captures(s) {
        if let Some(d) = c.get(3) {
            h.set("mday", Frag::Int(num(d.as_str())));
            if &c[1] != "--" {
                h.set("year", Frag::Int(year(&c[1])));
            }
            if c[2].starts_with('-') {
                if &c[1] != "--" {
                    return Frags::default();
                }
            } else {
                h.set("mon", Frag::Int(num(&c[2])));
            }
        } else if let Some(yd) = c.get(5) {
            h.set("yday", Frag::Int(num(yd.as_str())));
            h.set("year", Frag::Int(year(&c[4])));
        } else if let Some(yd) = c.get(6) {
            h.set("yday", Frag::Int(num(yd.as_str())));
        } else if let Some(wd) = c.get(9) {
            h.set("cweek", Frag::Int(num(&c[8])));
            h.set("cwday", Frag::Int(num(wd.as_str())));
            h.set("cwyear", Frag::Int(year(&c[7])));
        } else if let Some(wd) = c.get(11) {
            h.set("cweek", Frag::Int(num(&c[10])));
            h.set("cwday", Frag::Int(num(wd.as_str())));
        } else if let Some(wd) = c.get(12) {
            h.set("cwday", Frag::Int(num(wd.as_str())));
        }
        time(&mut h, &c, 13);
    } else if let Some(c) = pats[2].captures(s).or_else(|| pats[3].captures(s)) {
        time(&mut h, &c, 1);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reform_boundaries_match_mri() {
        // -4712-01-01 (Julian) is JD 0; the reform day is 1582-10-15.
        assert_eq!(civil_to_jd(-4712, 1, 1, ITALY), 0);
        assert_eq!(jd_to_civil(2_299_161, ITALY), (1582, 10, 15));
        assert_eq!(jd_to_civil(2_299_160, ITALY), (1582, 10, 4));
        assert_eq!(valid_civil(1582, 10, 10, ITALY), None);
        assert_eq!(valid_civil(-1, 1, 1, ITALY), Some(1_720_693));
    }

    #[test]
    fn negative_fields_count_from_the_end() {
        assert_eq!(valid_civil(2024, 2, -1, ITALY), Some(2_460_370));
        assert_eq!(valid_civil(2024, -1, -1, ITALY), Some(2_460_676));
        assert_eq!(valid_civil(2023, 2, 29, ITALY), None);
    }

    #[test]
    fn commercial_round_trip() {
        assert_eq!(jd_to_commercial(2_460_385, ITALY), (2024, 11, 5));
        assert_eq!(valid_commercial(2024, 1, 1, ITALY), Some(2_460_311));
    }
}
