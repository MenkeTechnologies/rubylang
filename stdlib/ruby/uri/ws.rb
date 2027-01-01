# frozen_string_literal: false
# uri/ws from Ruby's standard library, without its documentation comments.
# Copyright the Ruby contributors; see LICENSE.txt in this directory.

require_relative 'generic'

module URI

  class WS < Generic
    DEFAULT_PORT = 80

    COMPONENT = %i[
      scheme
      userinfo host port
      path
      query
    ].freeze

    def self.build(args)
      tmp = Util.make_components_hash(self, args)
      super(tmp)
    end

    def request_uri
      return unless @path

      url = @query ? "#@path?#@query" : @path.dup
      url.start_with?(?/.freeze) ? url : ?/ + url
    end
  end

  register_scheme 'WS', WS
end
