# frozen_string_literal: true

# Copies pure-Ruby standard libraries out of the running reference `ruby` into
# stdlib/ruby, without their comment lines:
#
#   ruby tools/bundle_stdlib.rb net/http net/http/request resolv
#
# A library also needs its line in `reference_stdlib` (src/builtins.rs).

require "fileutils"
require "ripper"

DEST = File.expand_path("../stdlib/ruby", __dir__)
COMMENT = %i[on_comment on_embdoc_beg on_embdoc on_embdoc_end].freeze

ARGV.each do |name|
  source = File.read(File.join(RbConfig::CONFIG["rubylibdir"], "#{name}.rb"))
  lines = source.lines
  comments = Ripper.lex(source).filter_map do |(line, col), type, _|
    line - 1 if COMMENT.include?(type) && lines[line - 1].byteslice(0, col).strip.empty?
  end
  comments.each { |i| lines[i] = nil }
  code = lines.compact.join.gsub(/\n{3,}/, "\n\n").strip
  path = File.join(DEST, "#{name}.rb")
  FileUtils.mkdir_p(File.dirname(path))
  File.write(path, <<~HEAD + code + "\n")
    # frozen_string_literal: #{source.match?(/\A(#.*\n)*# *frozen[-_]string[-_]literal: true/)}
    # #{name} from Ruby's standard library, without its documentation comments.
    # Copyright the Ruby contributors; see LICENSE.txt in this directory.

  HEAD
end
