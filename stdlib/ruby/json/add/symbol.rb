# frozen_string_literal: true
# json/add/symbol from Ruby's standard library, without its documentation comments.
# Copyright the Ruby contributors; see LICENSE.txt in this directory.

unless defined?(::JSON::JSON_LOADED) and ::JSON::JSON_LOADED
  require 'json'
end

class Symbol

  def as_json(*)
    {
      JSON.create_id => self.class.name,
      's'            => to_s,
    }
  end

  def to_json(state = nil, *a)
    state = ::JSON::State.from_state(state)
    if state.strict?
      super
    else
      as_json.to_json(state, *a)
    end
  end

  def self.json_create(o)
    o['s'].to_sym
  end
end
