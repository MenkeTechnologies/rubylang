# frozen_string_literal: true
# optparse/uri from Ruby's standard library, without its documentation comments.
# Copyright the Ruby contributors; see LICENSE.txt in this directory.

require "optparse"
require 'uri'

OptionParser.accept(URI) {|s,| URI.parse(s) if s}
