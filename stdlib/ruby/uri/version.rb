# frozen_string_literal: false
# uri/version from Ruby's standard library, without its documentation comments.
# Copyright the Ruby contributors; see LICENSE.txt in this directory.

module URI
  VERSION = '1.1.1'.freeze
  VERSION_CODE = VERSION.split('.').map{|s| s.rjust(2, '0')}.join.freeze
end
