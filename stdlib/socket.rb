# frozen_string_literal: true

# The Socket class over the native TCPSocket: enough for the libraries that open
# client connections through it. The platform's constants (`Socket::AF_INET`, …)
# are set natively (`install_native_constants`).
class Socket < BasicSocket
  def self.tcp(host, port, local_host = nil, local_port = nil, connect_timeout: nil,
               resolv_timeout: nil, open_timeout: nil, fast_fallback: true, &block)
    TCPSocket.open(host, port, local_host, local_port,
                   open_timeout: open_timeout || connect_timeout, &block)
  end

  def self.gethostname
    require "etc"
    Etc.uname[:nodename]
  end
end
