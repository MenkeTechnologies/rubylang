# frozen_string_literal: true
# optparse/shellwords from Ruby's standard library, without its documentation comments.
# Copyright the Ruby contributors; see LICENSE.txt in this directory.

require 'shellwords'
require "optparse"

OptionParser.accept(Shellwords) {|s,| Shellwords.shellwords(s)}
