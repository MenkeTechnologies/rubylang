# frozen_string_literal: true
# json/add/regexp from Ruby's standard library, without its documentation comments.
# Copyright the Ruby contributors; see LICENSE.txt in this directory.

unless defined?(::JSON::JSON_LOADED) and ::JSON::JSON_LOADED
  require 'json'
end

class Regexp

  def self.json_create(object)
    new(object['s'], object['o'])
  end

  def as_json(*)
    {
      JSON.create_id => self.class.name,
      'o'            => options,
      's'            => source,
    }
  end

  def to_json(*args)
    as_json.to_json(*args)
  end
end
