# frozen_string_literal: false
# uri/ldaps from Ruby's standard library, without its documentation comments.
# Copyright the Ruby contributors; see LICENSE.txt in this directory.

require_relative 'ldap'

module URI

  class LDAPS < LDAP
    DEFAULT_PORT = 636
  end

  register_scheme 'LDAPS', LDAPS
end
