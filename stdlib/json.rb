# The `json` library: Ruby's own `json/common` over the native generator and
# parser (`src/json.rs`), which stand in for its C extension.
require 'json/common'

module JSON
  module Ext
    class Parser
      class Config
        def self.parse(source, opts) = JSON.__parse(source, opts)

        def initialize(opts = nil)
          @opts = opts
        end

        def parse(source) = JSON.__parse(source, @opts)
      end

      def self.parse(source, opts) = JSON.__parse(source, opts)

      attr_reader :source

      def initialize(source, opts = nil)
        @source = source
        @config = Config.new(opts)
      end

      def parse = @config.parse(@source)
    end

    module Generator
      # How a document is laid out, and how deep the generator currently is. The
      # generator reads these fields; a `to_json` it calls is handed the State.
      class State
        SETTINGS = %i[
          indent space space_before object_nl array_nl as_json allow_nan ascii_only
          max_nesting script_safe strict depth buffer_initial_length
        ].freeze
        FLAGS = %i[allow_nan ascii_only script_safe strict].freeze
        private_constant :SETTINGS, :FLAGS

        def self.from_state(opts)
          case opts
          when self then opts
          when Hash then new(opts)
          else new
          end
        end

        def self.generate(obj, opts, io)
          unless opts.nil? || opts.is_a?(Hash)
            raise TypeError, "wrong argument type #{opts.class} (expected Hash)"
          end
          new(opts).generate(obj, io)
        end

        attr_accessor(*(SETTINGS - FLAGS))
        attr_writer(*FLAGS)
        FLAGS.each { |f| define_method(:"#{f}?") { instance_variable_get(:"@#{f}") } }
        alias_method :script_safe, :script_safe?
        alias_method :strict, :strict?

        def initialize(opts = nil)
          @indent = @space = @space_before = @object_nl = @array_nl = ''
          @as_json = @allow_nan = @ascii_only = @script_safe = @strict = false
          @max_nesting = 100
          @depth = 0
          @buffer_initial_length = 1024
          configure(opts) if opts && !opts.empty?
        end

        def configure(opts)
          unless opts.is_a?(Hash)
            if opts.respond_to?(:to_hash)
              opts = opts.to_hash
            elsif opts.respond_to?(:to_h)
              opts = opts.to_h
            else
              raise TypeError, "can't convert #{opts.class} into Hash"
            end
          end
          opts.each do |key, value|
            case key = key.to_sym
            when :max_nesting then @max_nesting = value || 0
            when :escape_slash then @script_safe = value ? true : false
            when :allow_duplicate_key then @allow_duplicate_key = value ? true : false
            when *FLAGS then instance_variable_set(:"@#{key}", value ? true : false)
            when :as_json then @as_json = value ? value.to_proc : false
            when *SETTINGS then instance_variable_set(:"@#{key}", value)
            end
          end
          self
        end
        alias_method :merge, :configure

        def check_circular? = !@max_nesting.zero?

        def generate(obj, io = nil)
          json = JSON.__generate(obj, self)
          return json unless io
          io.write(json)
          io
        end

        def to_h
          result = SETTINGS.to_h { |name| [name, instance_variable_get(:"@#{name}")] }
          result[:allow_duplicate_key] = @allow_duplicate_key if defined?(@allow_duplicate_key)
          (instance_variables.map { |iv| iv.to_s.delete_prefix('@').to_sym } - result.keys).each do |name|
            result[name] = instance_variable_get(:"@#{name}")
          end
          result
        end
        alias_method :to_hash, :to_h

        def [](name)
          respond_to?(name) ? __send__(name) : instance_variable_get("@#{name}")
        end

        def []=(name, value)
          respond_to?("#{name}=") ? __send__("#{name}=", value) : instance_variable_set("@#{name}", value)
        end
      end
    end
  end

  self.parser = Ext::Parser
  @generator = Ext::Generator
  self.state = Ext::Generator::State
  State = Ext::Generator::State
end
