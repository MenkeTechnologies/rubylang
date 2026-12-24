# digest — the parts of Ruby's `digest` library that sit on top of the native
# algorithms (`Digest::MD5`, `SHA1`, `SHA256`, `SHA384`, `SHA512`): the
# `Digest("SHA256")` lookup and the `Digest::SHA2` front end.

module Digest
  class SHA2
    def initialize(bitlen = 256)
      @sha2 = case bitlen
              when 256 then SHA256.new
              when 384 then SHA384.new
              when 512 then SHA512.new
              else raise ArgumentError, "unsupported bit length: %s" % bitlen.inspect
              end
      @bitlen = bitlen
    end

    def self.hexdigest(str, *args); new(*args).update(str).hexdigest; end
    def self.digest(str, *args); new(*args).update(str).digest; end

    def update(str)
      @sha2.update(str)
      self
    end
    alias << update

    def reset
      @sha2.reset
      self
    end

    def digest(...) = @sha2.digest(...)
    def hexdigest(...) = @sha2.hexdigest(...)
    def base64digest(...) = @sha2.base64digest(...)
    def block_length = @sha2.block_length
    def digest_length = @sha2.digest_length
    def to_s = hexdigest

    def inspect
      "#<%s:%d %s>" % [self.class.name, @bitlen, hexdigest]
    end
  end
end

def Digest(name)
  Digest.const_get(name)
rescue NameError
  raise LoadError, "library not found for class Digest::#{name} -- digest/#{name.to_s.downcase}"
end
