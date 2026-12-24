# csv/core_ext/array from Ruby's standard library, without its documentation comments.
# Copyright the Ruby contributors; see LICENSE.txt in this directory.

class Array
  def to_csv(**options)
    CSV.generate_line(self, **options)
  end
end
