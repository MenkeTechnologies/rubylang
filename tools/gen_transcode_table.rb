# Regenerates `src/transcode_table.rs` — what each byte sequence of the legacy
# encodings `src/transcode.rs` converts stands for, read off the reference
# interpreter's own transcoders.
#
#   /opt/homebrew/opt/ruby/bin/ruby tools/gen_transcode_table.rb > src/transcode_table.rs \
#     && cargo fmt
#
# MUST be a real MRI, given by absolute path (see tools/gen_encoding_table.rb).

abort "gen_transcode_table.rb: RUBY_ENGINE is #{RUBY_ENGINE.inspect}, not \"ruby\"" unless RUBY_ENGINE == "ruby"

SINGLE = %w[
  ISO-8859-1 ISO-8859-2 ISO-8859-3 ISO-8859-4 ISO-8859-5 ISO-8859-6 ISO-8859-7 ISO-8859-8 ISO-8859-9
  ISO-8859-10 ISO-8859-11 ISO-8859-13 ISO-8859-14 ISO-8859-15 ISO-8859-16 KOI8-R KOI8-U
  Windows-1250 Windows-1251 Windows-1252 Windows-1253 Windows-1254 Windows-1255 Windows-1256 Windows-1257
  Windows-874 TIS-620 IBM037 IBM437 IBM720 IBM737 IBM775 CP850 IBM852 CP852 IBM855 CP855 IBM857 IBM860 IBM861
  IBM862 IBM863 IBM864 IBM865 IBM866 IBM869 macCroatian macCyrillic macGreek macIceland macRoman
  macRomania macTurkish macUkraine
].freeze
MULTI = %w[Shift_JIS Windows-31J EUC-JP EUC-KR CP949 GB2312 GBK Big5].freeze

# The character `bytes` stands for, or nil.
def char_of(bytes, enc)
  c = bytes.pack("C*").force_encoding(enc).encode("UTF-8")
  c.size == 1 ? c : nil
rescue Encoding::UndefinedConversionError, Encoding::InvalidByteSequenceError
  nil
end

# The length of the character `lead` starts, 0 when it starts none.
def lead_length(lead, enc)
  return 1 if [lead].pack("C").force_encoding(enc).valid_encoding?
  (2..3).find { |n| (0x40..0xFE).any? { |t| [lead, *[t] * (n - 1)].pack("C*").force_encoding(enc).then { |s| s.valid_encoding? && s.size == 1 } } } || 0
end

# The bytes that may follow a lead byte, as inclusive ranges. 0xB0 leads a
# character of every multibyte encoding here but Shift_JIS's, where 0x93 does.
def trail_ranges(lens, enc)
  lead = [0xB0, 0x93].find { |b| lens[b - 0x80] == 2 } or return []
  (0..0xFF).select { |t| [lead, t].pack("CC").force_encoding(enc).then { |s| s.valid_encoding? && s.size == 1 } }
           .slice_when { |a, b| b != a + 1 }.map { |r| [r.first, r.last] }
end

# The name the reference's transcoder calls the encoding in its messages.
def display_name(enc)
  "\u{10FFFF}".encode(enc)
  abort "#{enc} converts U+10FFFF"
rescue Encoding::UndefinedConversionError => e
  e.message[/ to (\S+)\z/, 1]
end

def row(prefix, first, chars)
  chars = chars.map { |c| c || "\uFFFD" }
  chars.pop while chars.last == "\uFFFD"
  skip = chars.index { |c| c != "\uFFFD" } or return nil
  [prefix, first + skip, chars.drop(skip).join]
end

def lit(s)
  escaped = s.each_char.map do |c|
    c.match?(/["\\]/) ? "\\#{c}" : c.match?(/[\p{M}\p{C}\p{Z}\p{Arabic}\p{Hebrew}]/) ? format("\\u{%X}", c.ord) : c
  end
  "\"#{escaped.join}\""
end

def table(enc, multi)
  lens = multi ? (0x80..0xFF).map { |b| lead_length(b, enc) } : [1] * 128
  rows = []
  low = (0..0x7F).map { |b| char_of([b], enc) }
  rows << row(0, 0, low) unless low.each_with_index.all? { |c, b| c == b.chr }
  rows << row(0, 0x80, (0x80..0xFF).map { |b| lens[b - 0x80] == 1 ? char_of([b], enc) : nil })
  lens.each_with_index do |n, i|
    lead = i + 0x80
    if n == 2
      rows << row(lead, 0, (0..0xFF).map { |t| char_of([lead, t], enc) })
    elsif n == 3
      (0x80..0xFF).each { |m| rows << row(lead << 8 | m, 0, (0..0xFF).map { |t| char_of([lead, m, t], enc) }) }
    end
  end
  rows.compact!
  # A character several codes stand for encodes as one of them, and some
  # characters encode without any code standing for them alone.
  codes = Hash.new { |h, k| h[k] = [] }
  rows.each { |p, f, s| s.each_char.with_index { |c, i| codes[c] << (p << 8 | (f + i)) unless c == "\uFFFD" } }
  override = []
  (0..0xFFFF).each do |u|
    next if (0xD800..0xDFFF).cover?(u) || u == 0xFFFD
    c = [u].pack("U")
    code = begin
      c.encode(enc).bytes.inject(0) { |a, b| a << 8 | b }
    rescue Encoding::UndefinedConversionError
      nil
    end
    next if u < 0x80 && low[u] == c && code == u
    override << [c, code] if codes.fetch(c, []).first != code
  end
  [display_name(enc), lens, trail_ranges(lens, enc), rows, override]
end

puts <<~HEAD
  //! What each byte sequence of a legacy encoding stands for.
  //!
  //! GENERATED — do not edit by hand. Regenerate against the reference
  //! interpreter, named by ABSOLUTE PATH, with:
  //!
  //! ```text
  //! /opt/homebrew/opt/ruby/bin/ruby tools/gen_transcode_table.rb > src/transcode_table.rs
  //! cargo fmt
  //! ```
  //!
  //! Generated from #{RUBY_DESCRIPTION}.

  /// One encoding.
  pub struct Table {
      pub name: &'static str,
      /// The name conversion errors call it by.
      pub display: &'static str,
      /// The length of the character each byte from 0x80 starts, 0 for none.
      pub lengths: &'static [u8; 128],
      /// The bytes that may follow a lead byte, as inclusive ranges.
      pub trails: &'static [(u8, u8)],
      /// The bytes before the last one, the first last byte, and the characters
      /// from there on (U+FFFD where a code stands for none). Bytes below 0x80
      /// are ASCII unless a row says otherwise.
      pub rows: &'static [(u16, u8, &'static str)],
      /// Characters that do not encode as the first code standing for them
      /// (0 when the character does not encode).
      pub encode: &'static [(char, u32)],
  }

  #[rustfmt::skip]
  pub const TABLES: &[Table] = &[
HEAD
(SINGLE.map { |e| [e, false] } + MULTI.map { |e| [e, true] }).each do |enc, multi|
  display, lens, trails, rows, override = table(enc, multi)
  puts "    Table {"
  puts "        name: #{enc.inspect}, display: #{display.inspect},"
  puts "        lengths: #{lens.uniq.size == 1 ? "&[#{lens[0]}; 128]" : "&[#{lens.join(", ")}]"},"
  puts "        trails: &[#{trails.map { |a, b| format("(0x%02X, 0x%02X)", a, b) }.join(", ")}],"
  puts "        rows: &["
  rows.each { |p, f, s| puts format("            (0x%X, 0x%02X, %s),", p, f, lit(s)) }
  puts "        ],"
  puts "        encode: &[#{override.map { |c, code| format("('\\u{%X}', 0x%X)", c.ord, code || 0) }.join(", ")}],"
  puts "    },"
end
puts "];"
