# csv/core_ext/string from Ruby's standard library, without its documentation comments.
# Copyright the Ruby contributors; see LICENSE.txt in this directory.

class String
  def parse_csv(**options)
    CSV.parse_line(self, **options)
  end
end
