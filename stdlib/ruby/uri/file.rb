# frozen_string_literal: true
# uri/file from Ruby's standard library, without its documentation comments.
# Copyright the Ruby contributors; see LICENSE.txt in this directory.

require_relative 'generic'

module URI

  class File < Generic
    DEFAULT_PORT = nil

    COMPONENT = [
      :scheme,
      :host,
      :path
    ].freeze

    def self.build(args)
      tmp = Util::make_components_hash(self, args)
      super(tmp)
    end

    def set_host(v)
      v = "" if v.nil? || v == "localhost"
      @host = v
    end

    def set_port(v)
    end

    def check_userinfo(user)
      raise URI::InvalidURIError, "cannot set userinfo for file URI"
    end

    def check_user(user)
      raise URI::InvalidURIError, "cannot set user for file URI"
    end

    def check_password(user)
      raise URI::InvalidURIError, "cannot set password for file URI"
    end

    def set_userinfo(v)
    end

    def set_user(v)
    end

    def set_password(v)
    end
  end

  register_scheme 'FILE', File
end
