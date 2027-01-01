# frozen_string_literal: false
# uri/https from Ruby's standard library, without its documentation comments.
# Copyright the Ruby contributors; see LICENSE.txt in this directory.

require_relative 'http'

module URI

  class HTTPS < HTTP
    DEFAULT_PORT = 443
  end

  register_scheme 'HTTPS', HTTPS
end
