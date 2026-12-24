# frozen_string_literal: true
# json/add/string from Ruby's standard library, without its documentation comments.
# Copyright the Ruby contributors; see LICENSE.txt in this directory.

unless defined?(::JSON::JSON_LOADED) and ::JSON::JSON_LOADED
  require 'json'
end

class String
  def self.json_create(object)
    object["raw"].pack("C*")
  end

  def to_json_raw_object
    {
      JSON.create_id => self.class.name,
      "raw" => unpack("C*"),
    }
  end

  def to_json_raw(...)
    to_json_raw_object.to_json(...)
  end
end
