# frozen_string_literal: false
# uri/http from Ruby's standard library, without its documentation comments.
# Copyright the Ruby contributors; see LICENSE.txt in this directory.

require_relative 'generic'

module URI

  class HTTP < Generic
    DEFAULT_PORT = 80

    COMPONENT = %i[
      scheme
      userinfo host port
      path
      query
      fragment
    ].freeze

    def self.build(args)
      tmp = Util.make_components_hash(self, args)
      super(tmp)
    end

    def check_host(v)
      ret = super

      if ret && v.empty?
        raise InvalidComponentError,
          "bad component(expected host component): #{v}"
      end

      ret
    end

    def request_uri
      return unless @path

      url = @query ? "#@path?#@query" : @path.dup
      url.start_with?(?/.freeze) ? url : ?/ + url
    end

    def authority
      if port == default_port
        host
      else
        "#{host}:#{port}"
      end
    end

    def origin
      "#{scheme}://#{authority}"
    end
  end

  register_scheme 'HTTP', HTTP
end
