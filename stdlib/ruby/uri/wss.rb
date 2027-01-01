# frozen_string_literal: false
# uri/wss from Ruby's standard library, without its documentation comments.
# Copyright the Ruby contributors; see LICENSE.txt in this directory.

require_relative 'ws'

module URI

  class WSS < WS
    DEFAULT_PORT = 443
  end

  register_scheme 'WSS', WSS
end
