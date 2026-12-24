# frozen_string_literal: true
# json/add/bigdecimal from Ruby's standard library, without its documentation comments.
# Copyright the Ruby contributors; see LICENSE.txt in this directory.

unless defined?(::JSON::JSON_LOADED) and ::JSON::JSON_LOADED
  require 'json'
end
begin
  require 'bigdecimal'
rescue LoadError
end

class BigDecimal

  def self.json_create(object)
    BigDecimal._load object['b']
  end

  def as_json(*)
    {
      JSON.create_id => self.class.name,
      'b'            => _dump.force_encoding(Encoding::UTF_8),
    }
  end

  def to_json(*args)
    as_json.to_json(*args)
  end
end if defined?(::BigDecimal)
