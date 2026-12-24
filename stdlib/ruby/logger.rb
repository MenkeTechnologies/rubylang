# frozen_string_literal: true
# logger from Ruby's standard library, without its documentation comments.
# Copyright the Ruby contributors; see LICENSE.txt in this directory.

require 'fiber'
require 'monitor'
require 'rbconfig'

require "logger/version"
require "logger/formatter"
require "logger/log_device"
require "logger/severity"
require "logger/errors"

class Logger
  _, name, rev = %w$Id$
  if name
    name = name.chomp(",v")
  else
    name = File.basename(__FILE__)
  end
  rev ||= "v#{VERSION}"
  ProgName = "#{name}/#{rev}"

  include Severity

  def level
    level_override[level_key] || @level
  end

  def level=(severity)
    @level = Severity.coerce(severity)
  end

  def with_level(severity)
    prev, level_override[level_key] = level, Severity.coerce(severity)
    begin
      yield
    ensure
      if prev
        level_override[level_key] = prev
      else
        level_override.delete(level_key)
      end
    end
  end

  attr_accessor :progname

  def datetime_format=(datetime_format)
    @default_formatter.datetime_format = datetime_format
  end

  def datetime_format
    @default_formatter.datetime_format
  end

  attr_accessor :formatter

  alias sev_threshold level
  alias sev_threshold= level=

  def debug?; level <= DEBUG; end

  def debug!; self.level = DEBUG; end

  def info?; level <= INFO; end

  def info!; self.level = INFO; end

  def warn?; level <= WARN; end

  def warn!; self.level = WARN; end

  def error?; level <= ERROR; end

  def error!; self.level = ERROR; end

  def fatal?; level <= FATAL; end

  def fatal!; self.level = FATAL; end

  def initialize(logdev, shift_age = 0, shift_size = 1048576, level: DEBUG,
                 progname: nil, formatter: nil, datetime_format: nil,
                 binmode: false, shift_period_suffix: '%Y%m%d',
                 reraise_write_errors: [], skip_header: false)
    self.level = level
    self.progname = progname
    @default_formatter = Formatter.new
    self.datetime_format = datetime_format
    self.formatter = formatter
    @logdev = nil
    @level_override = {}
    if logdev && logdev != File::NULL
      @logdev = LogDevice.new(logdev, shift_age: shift_age,
        shift_size: shift_size,
        shift_period_suffix: shift_period_suffix,
        binmode: binmode,
        reraise_write_errors: reraise_write_errors,
        skip_header: skip_header)
    end
  end

  def reopen(logdev = nil, shift_age = nil, shift_size = nil, shift_period_suffix: nil, binmode: nil)
    @logdev&.reopen(logdev, shift_age: shift_age, shift_size: shift_size,
                    shift_period_suffix: shift_period_suffix, binmode: binmode)
    self
  end

  def add(severity, message = nil, progname = nil)
    severity ||= UNKNOWN
    if @logdev.nil? or severity < level
      return true
    end
    if progname.nil?
      progname = @progname
    end
    if message.nil?
      if block_given?
        message = yield
      else
        message = progname
        progname = @progname
      end
    end
    @logdev.write(
      format_message(format_severity(severity), Time.now, progname, message))
    true
  end
  alias log add

  def <<(msg)
    @logdev&.write(msg)
  end

  def debug(progname = nil, &block)
    add(DEBUG, nil, progname, &block)
  end

  def info(progname = nil, &block)
    add(INFO, nil, progname, &block)
  end

  def warn(progname = nil, &block)
    add(WARN, nil, progname, &block)
  end

  def error(progname = nil, &block)
    add(ERROR, nil, progname, &block)
  end

  def fatal(progname = nil, &block)
    add(FATAL, nil, progname, &block)
  end

  def unknown(progname = nil, &block)
    add(UNKNOWN, nil, progname, &block)
  end

  def close
    @logdev&.close
  end

private

  SEV_LABEL = %w(DEBUG INFO WARN ERROR FATAL ANY).freeze

  def format_severity(severity)
    SEV_LABEL[severity] || 'ANY'
  end

  def level_override
    unless defined?(@level_override)
      bad = self.class.instance_method(:initialize)
      file, line = bad.source_location
      Kernel.warn <<~";;;", uplevel: 2
        Logger not initialized properly
        #{file}:#{line}: info: #{bad.owner}\##{bad.name}: \
        does not call super probably
      ;;;
    end
    @level_override ||= {}
  end

  def level_key
    Fiber.current
  end

  def format_message(severity, datetime, progname, msg)
    (@formatter || @default_formatter).call(severity, datetime, progname, msg)
  end
end
