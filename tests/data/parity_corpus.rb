class MM
  def method_missing(n, *a) = n
  def respond_to_missing?(*) = true
  def initialize_copy(o) = nil
end
p MM.instance_methods(false), MM.private_instance_methods(false).sort, MM.new.zork
#==#
t = {"h" => 1, "e" => 1, "l" => 2, "o" => 1}
p t.max_by(2) { _2 }, t.min_by(2) { _2 }
p (1..20).max_by(3) { _1 % 3 }, (1..20).min_by(3) { _1 % 3 }, [1, 1, 2].max_by(2) { 0 }, [3, 1].min_by(5) { _1 }
#==#
puts case 2 when 1 then "one" when 2 then "two" end
p begin 7 end
class Base; def m(x) = x * 2; end
class Kid < Base
  def m(x)
    p super
    p super(5)
    super
  end
end
p Kid.new.m(3)
#==#
a = [1, 2, 3]
p a.map!.with_index { |v, i| v * i }, a
b = [4, 5, 6, 7]
p b.select!.with_index { |v, i| i.odd? }, b, b.reject!.each_with_index { |v, i| false }
c = [1, 2, 3]
r = c.map! { |x| break :stop if x == 2; x * 10 }
p r, c
d = [1, 2, 3, 4]
r = d.select! { |x| break :early if x == 3; x == 1 }
p r, d
p [5, 6].map!, [5, 6].delete_if, [5, 6].reject!, [5, 6].sort_by!
#==#
w = %w[a b c d]
p w.filter_map.with_index { |x, i| x * i if i.odd? }, w.sort_by.with_index { |x, i| -i }
p w.group_by.with_index { |x, i| i % 2 }, w.partition.with_index { |x, i| i > 1 }
p w.find.with_index { |x, i| i == 2 }, w.take_while.with_index { |x, i| i < 2 }, w.each_index.to_a
p [1, 2].filter_map, [1, 2].sort_by, [1, 2].group_by, [1, 2].each_index, [1, 2].min_by(2)
h = {a: 1, b: 2}
p h.map, h.each, h.select, h.each_key, h.map.with_index { |(k, v), i| [k, v, i] }
p h.select.with_index { |(k, v), i| i == 0 }, h.each.with_index(1) { |(k, v), i| }, h.each.next
#==#
class Pt
  def initialize(x, y) = (@x, @y = x, y)
end
class Node; attr_accessor :nxt; end
n = Node.new
n.nxt = n
hex = /0x\h{16}/
p Pt.new(1, "s").inspect.gsub(hex, "X"), Pt.new(1, 2).to_s.gsub(hex, "X"), Object.new.inspect.gsub(hex, "X")
p n.inspect.gsub(hex, "X"), [Pt.new([1], nil)].inspect.gsub(hex, "X"), Pt.new(1, 2).inspect =~ /\A#<Pt:0x\h{16} @x=1, @y=2>\z/
#==#
p __ENCODING__, __ENCODING__ == Encoding::UTF_8
x = class Foo; 7; end
y = module Mod; :m; end
z = class Bar; def hi = 1; end
p x, y, z, (class Empty; end)
#==#
p Integer.sqrt(2**80), Integer.sqrt(10**16 - 1), Integer.sqrt(10**40 + 5), Integer.sqrt(24.9)
begin
  Integer.sqrt(-(2**70))
rescue Math::DomainError => e
  p e.message
end
#==#
p [[1, 2]].map { "#{_1}-#{_2}" }, %w[a b].map { "<#{it}>" }, [3].map { :"s#{_1}" }
p [["ab", "b"]].map { /#{_2}/.match?(_1) }, [2].map { "#{[3].map { _1 * 10 }}#{it}" }, [1].map { %W[#{_1} x] }
#==#
srand(42)
p rand(100), rand, rand(1..6), rand(2.5), rand(-7), rand(1.9), rand(5..1), rand(1.0...2.0), rand(3...4)
r = Random.new(2024)
p r.rand(1000), r.rand, r.rand(10..20), r.seed, Random.new(2**70).rand(10**30)
p (1..10).to_a.shuffle(random: Random.new(7)), (1..10).to_a.sample(random: Random.new(7))
p (1..30).to_a.sample(3, random: Random.new(1)), (1..30).to_a.sample(6, random: Random.new(2)), (1..100).to_a.sample(30, random: Random.new(3))
p (1..5000).to_a.sample(15, random: Random.new(4)), srand(9) == 42
begin
  Random.new(1).rand(0)
rescue ArgumentError => e
  p e.message
end
#==#
puts 1 + 2 * 3
#==#
puts (1 + 2) * 3
#==#
puts 2 ** 10
#==#
puts 10 / 3
puts -7 / 2
puts -7 % 3
puts 10.0 / 4
#==#
puts "hello".upcase
puts "WORLD".downcase
puts "racecar".reverse
puts "  hi  ".strip
puts "a,b,c".split(",").length
puts "x" * 5
puts "ruby".length
#==#
x = 6
y = 7
puts "#{x} * #{y} = #{x * y}"
#==#
puts [1, 2, 3, 4].select { |n| n.even? }.inspect
puts [1, 2, 3].map { |n| n * n }.inspect
puts [1, 2, 3, 4, 5].reduce(0) { |a, b| a + b }
puts [3, 1, 2].sort.inspect
puts [1, 2, 2, 3, 3, 3].uniq.inspect
puts [1, [2, [3, 4]]].flatten.inspect
puts [1, 2, 3].include?(2)
puts [10, 20, 30].first
puts [10, 20, 30].last
puts [1, 2, 3].map { |x| x * 10 }.join("-")
#==#
h = { a: 1, b: 2 }
h[:c] = 3
puts h.keys.length
puts h[:b]
puts h.values.sum
puts({ x: 10 }.merge({ y: 20 }).values.sum)
#==#
puts (1..5).to_a.inspect
puts (1...5).to_a.inspect
puts (1..100).sum
puts (1..10).select { |n| n % 3 == 0 }.inspect
#==#
def fib(n)
  n < 2 ? n : fib(n - 1) + fib(n - 2)
end
puts (0..10).map { |i| fib(i) }.join(", ")
#==#
sum = 0
[1, 2, 3, 4].each { |x| sum += x }
puts sum
#==#
def first_even(a)
  a.each { |x| return x if x.even? }
  nil
end
puts first_even([1, 3, 4, 7])
#==#
def add
  yield(2) + yield(3)
end
puts add { |n| n * 10 }
#==#
i = 0
while true
  i += 1
  break if i > 5
end
puts i
#==#
n = 7
case n
when 1..5 then puts "low"
when 6..10 then puts "high"
else puts "other"
end
#==#
[[1, 10], [2, 20]].each { |k, v| puts "#{k}=#{v}" }
#==#
(1..15).each do |n|
  if n % 15 == 0
    puts "FizzBuzz"
  elsif n % 3 == 0
    puts "Fizz"
  elsif n % 5 == 0
    puts "Buzz"
  else
    puts n
  end
end
#==#
puts [5, 3, 8, 1].min
puts [5, 3, 8, 1].max
puts [1, 2, 3, 4].sum
puts ["b", "a", "c"].sort.inspect
#==#
puts "hello world".split(" ").map { |w| w.capitalize }.join(" ")
#==#
a = [10, 20, 30]
a[1] = 99
puts a.inspect
puts a[-1]
#==#
class Point
  attr_accessor :x, :y
  def initialize(x, y)
    @x = x
    @y = y
  end
  def to_s
    "(#{@x}, #{@y})"
  end
end
p1 = Point.new(3, 4)
puts p1.x
p1.x = 10
puts p1
#==#
class Animal
  def speak; "..."; end
  def describe; "I say #{speak}"; end
end
class Dog < Animal
  def speak; "woof"; end
end
puts Dog.new.describe
puts Animal.new.describe
#==#
class Counter
  def initialize; @n = 0; end
  def inc; @n += 1; self; end
  def value; @n; end
end
c = Counter.new
c.inc.inc.inc
puts c.value
#==#
begin
  raise "boom"
rescue => e
  puts "caught: #{e.message}"
end
puts "after"
#==#
class MyError < StandardError; end
begin
  raise MyError, "custom"
rescue MyError => e
  puts "got #{e.message}"
ensure
  puts "cleanup"
end
#==#
def safe_div(a, b)
  a / b
rescue ZeroDivisionError
  0
end
puts safe_div(10, 2)
puts(begin; 1 / 0; rescue ZeroDivisionError; -1; end)
#==#
a, b = 1, 2
a, b = b, a
puts "#{a},#{b}"
x, y, z = [10, 20, 30]
puts x + y + z
#==#
def greet(name = "world")
  "hello, #{name}"
end
puts greet
puts greet("ruby")
#==#
def parse_int(s)
  Integer(s)
rescue
  -1
end
puts parse_int("42")
puts parse_int("abc")
nil.foo rescue puts("rescued a bad call")
#==#
class Stack
  def initialize; @items = []; end
  def push(x); @items.push(x); self; end
  def pop; @items.pop; end
  def size; @items.size; end
end
s = Stack.new
s.push(1).push(2).push(3)
puts s.size
puts s.pop
puts s.size
#==#
class Animal
  def initialize(name); @name = name; end
  def greet; "I am #{@name}"; end
end
class Dog < Animal
  def initialize(name); super(name); @legs = 4; end
  def greet; super + " with #{@legs} legs"; end
end
puts Dog.new("Rex").greet
#==#
module Greetable
  def hello; "hello from #{name}"; end
end
class Person
  include Greetable
  def initialize(n); @n = n; end
  def name; @n; end
end
puts Person.new("Ann").hello
#==#
class Widget
  def self.build(n); new(n); end
  def initialize(n); @n = n; end
  def label; "widget #{@n}"; end
end
puts Widget.build(7).label
#==#
def stats(label, *nums)
  "#{label}: count=#{nums.length} sum=#{nums.sum}"
end
puts stats("scores", 10, 20, 30)
puts stats("empty")
#==#
puts [1, 2, 3].map(&:to_s).inspect
puts [1, 2, 3, 4].select(&:even?).inspect
puts (1..5).map(&:to_s).join(",")
#==#
puts format("%-10s|%5d|%08.2f", "item", 42, 3.14159)
puts "%x %X %o %b" % [255, 255, 64, 10]
puts "total: %+d" % 7
#==#
[1, "two", :three, 4.5, [6]].each do |v|
  case v
  when Integer then puts "int #{v}"
  when String then puts "str #{v}"
  when Float then puts "float #{v}"
  when Array then puts "arr #{v.inspect}"
  else puts "other #{v.inspect}"
  end
end
#==#
puts 5.is_a?(Integer)
puts 5.is_a?(Numeric)
puts "x".is_a?(Comparable)
class Base; end
class Sub < Base; end
puts Sub.new.is_a?(Base)
#==#
puts (1..10).partition(&:even?).inspect
puts [1, 2, 3, 4, 5, 6].group_by { |n| n % 3 }.inspect
puts "mississippi".chars.tally.inspect
puts [1, 2, 3].zip([4, 5, 6]).inspect
puts({ a: 1, b: 2, c: 3 }.transform_values { |v| v * 10 }.inspect)
#==#
acc = [1, 2, 3, 4].each_with_object([]) { |x, memo| memo << x * x }
puts acc.inspect
stack = []
stack << 1 << 2 << 3
puts stack.inspect
#==#
def add(a, b, c); a + b + c; end
nums = [1, 2, 3]
puts add(*nums)
parts = [2, 3]
puts [1, *parts, 4].inspect
first, *rest = [10, 20, 30, 40]
puts "#{first} / #{rest.inspect}"
a, *mid, z = [1, 2, 3, 4, 5]
puts "#{a} #{mid.inspect} #{z}"
#==#
def greet(name:, greeting: "hi")
  "#{greeting}, #{name}"
end
puts greet(name: "Ann")
puts greet(name: "Bob", greeting: "yo")
#==#
def build(width:, height:, label: "box")
  "#{label} #{width}x#{height}"
end
puts build(height: 3, width: 5)
puts build(width: 2, height: 2, label: "square")
#==#
def config(host, port: 80, secure: false)
  scheme = secure ? "https" : "http"
  "#{scheme}://#{host}:#{port}"
end
puts config("example.com")
puts config("example.com", port: 8080, secure: true)
#==#
fruits = %w[apple banana cherry]
puts fruits.length
puts fruits.map(&:upcase).join(", ")
syms = %i[red green blue]
puts syms.inspect
puts %w(one two three).reverse.inspect
#==#
class Version
  include Comparable
  attr_reader :n
  def initialize(n); @n = n; end
  def <=>(other); @n <=> other.n; end
  def to_s; "v#{@n}"; end
end
puts Version.new(1) < Version.new(2)
puts Version.new(3) >= Version.new(3)
puts [Version.new(3), Version.new(1), Version.new(2)].sort.map(&:to_s).join(", ")
puts [Version.new(5), Version.new(2)].min.to_s
#==#
class Vec
  attr_reader :x, :y
  def initialize(x, y); @x = x; @y = y; end
  def +(o); Vec.new(@x + o.x, @y + o.y); end
  def ==(o); @x == o.x && @y == o.y; end
  def to_s; "(#{@x}, #{@y})"; end
end
puts (Vec.new(1, 2) + Vec.new(3, 4)).to_s
puts Vec.new(1, 1) == Vec.new(1, 1)
#==#
puts [3, 1, 2].sort { |a, b| b <=> a }.inspect
puts ["bb", "a", "ccc"].sort_by(&:length).inspect
puts [5, 3, 8, 1].max { |a, b| a <=> b }
#==#
def describe(name, **attrs)
  "#{name}: #{attrs.map { |k, v| "#{k}=#{v}" }.join(", ")}"
end
puts describe("widget", size: 5, color: "red")
puts describe("empty")
#==#
def connect(host:, port: 80, **opts)
  extra = opts.empty? ? "" : " (#{opts.inspect})"
  "#{host}:#{port}#{extra}"
end
settings = { host: "example.com", port: 8080, timeout: 30 }
puts connect(**settings)
puts connect(host: "localhost")
#==#
def with_logging(&block)
  "before / #{block.call} / after"
end
puts with_logging { "work" }
def run
  block_given? ? yield * 2 : -1
end
puts run { 21 }
puts run
#==#
square = ->(x) { x * x }
puts square.call(6)
puts square.(7)
puts square[8]
adder = ->(a, b) { a + b }
puts [1, 2, 3].map { |n| square.call(n) }.inspect
puts adder.call(10, 20)
#==#
total = 0
1.step(20, 4) { |n| total += n }
puts total
puts [1, 2, 3, 4].each_with_object(0) { |x, _| }.inspect rescue puts "ok"
#==#
def make_counter
  count = 0
  increment = -> { count += 1 }
  get = -> { count }
  [increment, get]
end
inc, get = make_counter
inc.call
inc.call
inc.call
puts get.call
#==#
def multiplier(factor)
  ->(x) { x * factor }
end
double = multiplier(2)
triple = multiplier(3)
puts double.call(10)
puts triple.call(10)
adders = (1..3).map { |n| ->(x) { x + n } }
puts adders.map { |f| f.call(100) }.inspect
#==#
n = 99
[1, 2, 3].each { |n| n * 2 }
puts n
running = 0
[10, 20, 30].each { |v| running += v }
puts running
#==#
puts "ruby".center(10, "-")
puts "a-b-c-d".tr("-", ".")
puts "hello".delete("l")
puts "one\ntwo\nthree".lines.inspect
puts "mississippi".count("s")
#==#
config = { db: { host: "localhost", port: 5432 } }
puts config.dig(:db, :host)
puts config.dig(:db, :missing).inspect
nested = [[1, [2, 3]], [4]]
puts nested.dig(0, 1, 1)
#==#
puts [5, 3, 8, 1, 9, 2].min(3).inspect
puts [5, 3, 8, 1, 9, 2].max(2).inspect
puts [1, 2, 3, 4, 5].first(3).inspect
puts [1, 2, 3, 4, 5].last(2).inspect
puts [1, 2, 3, 4].sum { |x| x * x }
result = []
[1, 2, 3, 4].each_cons(2) { |a, b| result << a + b }
puts result.inspect
#==#
puts 255.to_s(16)
puts 10.to_s(2)
puts "ff".to_i(16)
puts "1010".to_i(2)
puts ?A
puts ?z
#==#
puts "Hello World".scan(/\w+/).inspect
puts "a1b2c3".scan(/([a-z])(\d)/).inspect
puts "a1b2".gsub(/\d/, "#")
puts("foo123" =~ /\d+/)
puts "a,b;c".split(/[,;]/).inspect
puts "hello".match?(/l+/)
puts "hello world".gsub(/o/) { |m| m.upcase }
m = "2024-01-15".match(/(\d+)-(\d+)-(\d+)/)
puts m[1]
puts m[2]
puts m[3]
puts m.pre_match.inspect
puts "cat dog bird".scan(/\w+/).map(&:upcase).inspect
puts(/\d+/.match("id 42").to_s)
#==#
puts Array.new(3).inspect
puts Array.new(3, 0).inspect
puts Array.new(4) { |i| i * i }.inspect
h = Hash.new(0)
"aabbbc".each_char { |c| h[c] += 1 }
puts h.inspect
g = Hash.new { |hh, k| hh[k] = [] }
g[:x] << 1
g[:x] << 2
g[:y] << 9
puts g.inspect
puts Hash[[[:a, 1], [:b, 2]]].inspect
puts "path/to/file".partition("/").inspect
puts "path/to/file".rpartition("/").inspect
puts "Hello".casecmp?("HELLO")
puts "mississippi".tr_s("sp", "*")
#==#
"order #4271 shipped" =~ /#(\d+)/
puts $1
puts $~[0]
puts $~.pre_match
"2024-12-25" =~ /(\d+)-(\d+)-(\d+)/
puts "#{$3}/#{$2}/#{$1}"
puts "the quick brown fox".gsub(/(\w)(\w*)/) { $1.upcase + $2 }
puts "hello world".gsub(/\w+/) { $&.capitalize }
"no match here" =~ /\d+/
puts $1.inspect
#==#
r = []
"one1two2three3".scan(/([a-z]+)(\d)/) { |word, num| r << "#{word}:#{num}" }
puts r.inspect
puts "hello world".gsub(/[aeiou]/, "a" => "4", "e" => "3", "o" => "0")
puts "2024".gsub(/\d/, "0" => "zero", "2" => "two")
#==#
puts [1, 2, 3, 4, 5].inject(&:+)
puts [1, 2, 3, 4].reduce(&:*)
puts [1, 2, 3].reduce(100, &:+)
total = ->(*nums) { nums.sum }
puts total.call(10, 20, 30)
puts [[1, 2], [3, 4]].map { |first, *rest| "#{first}|#{rest.inspect}" }.inspect
#==#
puts "2024-01-15".split("-", 2).inspect
puts "key=value=extra".split("=", 2).inspect
puts "a1b2c3".split(/(\d)/).inspect
puts "one two  three".split(" ").inspect
puts "trailing,,,".split(",").inspect
s = "hello world"
removed = s.slice!(0, 5)
puts removed
puts s
puts "café".eql?("café")
#==#
line = "2024-01-15 event"
puts line[..9]
puts line[11..]
nums = [10, 20, 30, 40, 50]
puts nums[2..].inspect
puts nums[..1].inspect
puts (1..).first(5).inspect
puts (100..).take(3).inspect
result = []
(1..).each { |n| break if n > 6; result << n * n }
puts result.inspect
puts (..10).include?(7)
#==#
puts("%2$s, %1$s!" % ["World", "Hello"])
puts("item %1$d costs $%2$.2f (that's %1$d units)" % [3, 4.5])
puts "STRASSE".downcase(:ascii)
puts "hello world".upcase(:ascii)
puts "10:30:45".tr("0-9", "X")
#==#
puts 2 ** 128
puts (1..30).reduce(1) { |a, b| a * b }
puts (2 ** 100).to_s(16)
puts (2 ** 80) % 1000000
big = 10 ** 40
puts big.bit_length
puts (big / 7).to_s
puts 1.0e20
puts 0.00001
#==#
seen = Set.new
["a", "b", "a", "c", "b"].each { |x| seen << x }
puts seen.to_a.inspect
puts seen.size
evens = Set[2, 4, 6]
odds = Set[1, 3, 5]
puts (evens | odds).to_a.sort.inspect
puts (Set[1, 2, 3, 4] & Set[2, 4, 6]).to_a.inspect
puts Set[1, 2, 3].subset?(Set[1, 2, 3, 4])
puts([1, 2, 3, 4] & [3, 4, 5]).inspect if false
puts ([1, 2, 3] | [3, 4]).inspect
#==#
Point = Struct.new(:x, :y)
origin = Point.new(0, 0)
p1 = Point.new(3, 4)
puts p1.x + p1.y
puts p1.to_a.inspect
puts p1.to_h.inspect
puts (p1 == Point.new(3, 4))
puts p1.inspect
Person = Struct.new(:name, :age, keyword_init: true)
alice = Person.new(name: "Alice", age: 30)
puts "#{alice.name} is #{alice.age}"
puts Point.new(1, 2).members.inspect
#==#
sql = <<~SQL
  SELECT name, age
  FROM users
  WHERE active = true
SQL
puts sql
count = 3
report = <<-REPORT
  Total items: #{count}
  Status: OK
REPORT
puts report
puts(<<~A + <<~B)
  first
A
  second
B
#==#
half = Rational(1, 2)
third = Rational(1, 3)
puts (half + third).inspect
puts (half * 6).inspect
puts Rational(10, 4).inspect
puts Rational(22, 7).to_f.round(4)
total = [Rational(1, 2), Rational(1, 3), Rational(1, 6)].reduce(:+)
puts total.inspect
puts (3/4r).inspect
puts Rational(7, 2).to_i
#==#
a = Complex(2, 3)
b = Complex(1, -1)
puts (a + b).inspect
puts (a * b).inspect
puts a.conjugate.inspect
puts a.abs
puts (3 + 4i).inspect
puts (Complex(0, 1) ** 2).inspect
puts [Complex(1, 0), Complex(0, 1), Complex(1, 1)].reduce(:+).inspect
#==#
def describe(shape)
  case shape
  in {type: "circle", radius:}
    "circle area=#{(3.14 * radius * radius).round(2)}"
  in {type: "rect", w:, h:}
    "rect area=#{w * h}"
  in [x, y]
    "point (#{x}, #{y})"
  in Integer => n
    "number #{n}"
  else
    "unknown"
  end
end
puts describe({type: "circle", radius: 2})
puts describe({type: "rect", w: 3, h: 4})
puts describe([5, 6])
puts describe(42)
puts describe("x")
case [1, 2, 3, 4, 5]
in [first, *middle, last]
  puts "#{first} .. #{last}, middle=#{middle.inspect}"
end
#==#
class DynamicConfig
  def initialize; @data = {}; end
  def method_missing(name, *args)
    key = name.to_s
    if key.end_with?("=")
      @data[key[0..-2]] = args.first
    else
      @data[key]
    end
  end
  def respond_to_missing?(name, include_private = false)
    true
  end
end
c = DynamicConfig.new
c.host = "localhost"
c.port = 8080
puts c.host
puts c.port
puts c.respond_to?(:anything)
nums = [3, 1, 2]
puts nums.send(:sort).inspect
puts [1, 2, 3].send(:map, *[]) { |x| x + 10 }.inspect
#==#
class BankAccount
  @@total_accounts = 0
  @@total_balance = 0

  def initialize(balance)
    @balance = balance
    @@total_accounts += 1
    @@total_balance += balance
  end

  def self.stats
    "#{@@total_accounts} accounts, $#{@@total_balance} total"
  end
end
BankAccount.new(100)
BankAccount.new(250)
BankAccount.new(50)
puts BankAccount.stats

class Registry
  ENTRIES = []
  def self.register(name); ENTRIES << name; end
  def self.list; ENTRIES.join(", "); end
end
Registry.register("alpha")
Registry.register("beta")
puts Registry.list
#==#
class Config
  SETTINGS = [:host, :port, :timeout]
  SETTINGS.each do |key|
    define_method(key) { instance_variable_get("@#{key}") }
    define_method("#{key}=") { |val| instance_variable_set("@#{key}", val) }
  end
end
c = Config.new
c.host = "example.com"
c.port = 443
c.timeout = 30
puts "#{c.host}:#{c.port} (#{c.timeout}s)"

class Calculator
  [[:add, :+], [:sub, :-], [:mul, :*]].each do |name, op|
    define_method(name) { |a, b| a.send(op, b) }
  end
end
calc = Calculator.new
puts calc.add(3, 4)
puts calc.sub(10, 3)
puts calc.mul(6, 7)
#==#
class Stack
  def initialize; @items = []; end
  def push(x); @items.push(x); self; end
  def pop; @items.pop; end
  def size; @items.size; end
  alias_method :<<, :push
  alias length size
  alias count size
end
s = Stack.new
s << 1
s << 2
s << 3
puts s.length
puts s.count
puts s.pop
puts s.size
#==#
first_10_squares = (1..).lazy.map { |n| n * n }.first(10)
puts first_10_squares.inspect
primes = (2..).lazy.select { |n| (2...n).none? { |d| n % d == 0 } }.first(8)
puts primes.inspect
pipeline = (1..).lazy.select { |n| n % 3 == 0 }.map { |n| n * n }.take_while { |sq| sq < 500 }.to_a
puts pipeline.inspect
#==#
total = (1..100)
  .select { |n| n.even? }
  .map { |n| n * n }
  .reduce(0) { |acc, n| acc + n }
puts total
puts Float::INFINITY
puts(-Float::INFINITY < 0)
squares = (1..Float::INFINITY)
  .lazy
  .map { |n| n * n }
  .take_while { |sq| sq < 100 }
  .to_a
puts squares.inspect
#==#
def find_user(id)
  id == 1 ? {name: "Alice", address: {city: "NYC"}} : nil
end
u = find_user(1)
puts u&.fetch(:name)
puts u&.fetch(:address)&.fetch(:city)
missing = find_user(99)
puts missing&.fetch(:name).inspect
puts missing&.fetch(:address)&.fetch(:city).inspect
config = {timeout: 30}
puts config&.fetch(:timeout)
puts config[:retries]&.to_s.inspect
#==#
def greet(name:, greeting: "hi")
  "#{greeting}, #{name}"
end
puts greet name: "Ann"
puts greet greeting: "yo", name: "Bob"
def opts(x, **rest)
  "#{x} #{rest.inspect}"
end
puts opts 5, a: 1, b: 2
defaults = {color: "red", size: 10}
puts opts 9, **defaults
def total(*nums)
  nums.sum
end
puts total *[4, 5, 6]
#==#
e = [10, 20, 30].each
puts e.next
puts e.next
puts e.peek
puts e.next
e.rewind
puts e.next
puts e.size
begin
  e.next
  e.next
  e.next
  e.next
rescue StopIteration => err
  puts err.message
end
letters = %w[a b c].each_with_index
p letters.next
p letters.next
squares = [1, 2, 3, 4].map
puts squares.next
puts squares.each_with_index.map { |x, i| x + i }.inspect
#==#
scores = [85, 92, 78, 90]
labeled = scores.map.with_index(1) { |s, i| "##{i}: #{s}" }
puts labeled.inspect
evens_at_even = [10, 20, 30, 40].select.with_index { |x, i| i.even? }
puts evens_at_even.inspect
kept = [10, 20, 30, 40].reject.with_index { |x, i| x > 25 }
puts kept.inspect
sum = [1, 2, 3, 4].each.with_object({ total: 0 }) { |x, h| h[:total] += x }
puts sum.inspect
[100, 200].each.with_index(10) { |v, i| puts "#{i} -> #{v}" }
#==#
launch = Time.utc(2001, 9, 9, 1, 46, 40)
puts launch.to_i
puts launch.strftime("%Y-%m-%d %H:%M:%S %Z")
puts launch.strftime("%A %B %-d")
deadline = launch + (7 * 24 * 3600)
puts deadline.strftime("%F")
puts (deadline - launch)
epochs = [1_600_000_000, 1_500_000_000, 1_700_000_000]
times = epochs.map { |e| Time.at(e).utc }
puts times.sort.map(&:year).inspect
t = Time.at(0).utc
puts [t.year, t.month, t.day, t.wday, t.yday].inspect
newyear = Time.gm(2024, 1, 1, 0, 0, 0)
puts newyear.strftime("%j %u")
#==#
require "date"
launch = Date.new(2024, 7, 4)
puts launch.to_s
puts launch.strftime("%A, %B %-d, %Y")
puts launch.wday
puts launch.leap?
deadline = launch >> 2
puts deadline.to_s
puts (deadline - launch).to_i
eom = Date.new(2024, 1, 31)
puts eom.next_month.to_s
puts eom.next_year.to_s
dates = [Date.new(2024, 3, 15), Date.new(2024, 1, 5), Date.new(2024, 2, 20)]
puts dates.sort.map(&:iso8601).inspect
puts Date.parse("2000-02-29").leap?
puts Date.new(2024, 12, 31).yday
#==#
def try(&blk)
  blk.call
rescue NoMethodError => e
  e.message
end
puts try { "hello".no_such_method }
puts try { 42.no_such_method }
puts try { [1, 2, 3].no_such_method }
puts try { {a: 1}.no_such_method }
puts try { :sym.no_such_method }
puts try { (1..10).no_such_method }
puts try { nil.no_such_method }
puts try { true.no_such_method }
puts try { Integer.no_such_method }
begin
  nil.upcase
rescue NoMethodError => e
  puts "#{e.class}: #{e.message}"
end
#==#
word = "Ruby"
puts word.each_char.to_a.inspect
puts word.each_char.map { |c| c.ord }.inspect
enum = word.each_char
puts "#{enum.next}#{enum.next}"
text = "one\ntwo\nthree"
puts text.each_line.map(&:chomp).inspect
puts "abc".each_byte.to_a.inspect
squares = 5.times.map { |i| i * i }
puts squares.inspect
puts 1.upto(5).select(&:even?).inspect
puts 10.step(2, -2).to_a.inspect
counter = 3.times
puts [counter.next, counter.next].inspect
puts "hello".each_char.with_index.map { |c, i| "#{i}:#{c}" }.inspect
#==#
pairs = [[1, 2], [3, 4], [5, 6]]
puts pairs.map { |(a, b)| a * b }.inspect
puts pairs.each_with_index.map { |(a, b), i| "#{i}:#{a + b}" }.inspect
nested = [[1, [2, 3]], [4, [5, 6]]]
puts nested.map { |(a, (b, c))| a + b + c }.inspect
prices = {apple: 3, banana: 2}
total = prices.each_with_object([]) { |(name, cost), lines| lines << "#{name}: $#{cost}" }
puts total.inspect
puts prices.map { |(k, v)| "#{k}=#{v}" }.inspect
rows = [[10, 20, 30], [40, 50, 60]]
puts rows.map { |(first, *others)| [first, others.sum] }.inspect
add = ->((x, y)) { x + y }
puts add.call([7, 8])
grouped = [[:a, 1], [:a, 2], [:b, 3]]
puts grouped.each_with_object(Hash.new { |h, k| h[k] = [] }) { |(key, val), acc| acc[key] << val }.inspect
#==#
rows = [[1, 2, 3], [4, 5, 6], [7, 8, 9]]
puts rows.map(&:sum).inspect
puts rows.map(&:max).inspect
puts rows.map(&:min).inspect
words = [["hello", "world"], ["foo", "bar"]]
puts words.map(&:join).inspect
puts (1..12).each_slice(4).map(&:sum).inspect
puts "abcdefgh".each_char.each_slice(2).map(&:join).inspect
puts [1, 2, 3, 4, 5].reduce(&:+)
puts [2, 3, 4].reduce(&:*)
puts [[3, 1], [2, 4], [5, 0]].map(&:min).inspect
puts [[3, 1], [2, 4]].sort_by(&:first).inspect
#==#
puts (1.0..2.0).step(0.5).to_a.inspect
puts (0.0..1.0).step(0.25).to_a.inspect
puts (1..3).step(0.5).to_a.inspect
puts (1.5..4.5).include?(3.2)
puts (1.0...2.0).exclude_end?
puts((1.5..4.5) === 3.0)
puts((1..10) === 5)
puts(Integer === 42)
puts(Float === 3.14)
puts(/\d+/ === "abc123")
temps = [-5.0, 0.0, 15.0, 25.0, 40.0]
temps.each do |t|
  label = case t
          when -100.0...0.0 then "freezing"
          when 0.0..20.0 then "cold"
          when 20.0..30.0 then "mild"
          else "hot"
          end
  puts "#{t}: #{label}"
end
#==#
inventory = {apples: 30, bananas: 12, cherries: 45}
total = inventory.reduce(0) { |sum, (name, count)| sum + count }
puts total
low_stock = inventory.find_all { |name, count| count < 20 }
puts low_stock.inspect
by_parity = inventory.group_by { |name, count| count.even? ? :even : :odd }
puts by_parity.inspect
big, small = inventory.partition { |name, count| count >= 30 }
puts big.inspect
puts small.inspect
counts = Hash.new(0)
"mississippi".each_char { |c| counts[c] += 1 }
puts counts.inspect
puts counts.default
seen = {}
seen.default = "unseen"
puts seen[:missing]
puts inventory.inject(:apples => 0) { |acc, (k, v)| acc }.inspect
#==#
puts 0.5.to_r.inspect
puts 0.1.to_r.inspect
puts 3.to_r.inspect
puts "22/7".to_r.inspect
puts "3.14159".to_r.inspect
puts 3.14159.rationalize(0.001).inspect
puts 0.3.rationalize.inspect
puts 42.to_c.inspect
puts (0.25.to_r + 0.5.to_r).inspect
puts ("1/6".to_r + "1/3".to_r).inspect
puts nil.to_a.inspect
prices = [1.5, 2.25, 0.75]
exact = prices.map(&:to_r)
puts exact.inspect
puts exact.sum.inspect
#==#
values = [42, 3.14, "hello", :sym, [1, 2], {a: 1}, nil, true]
values.each { |v| puts v.class }
puts values.map { |v| v.class.name }.inspect
puts(5.class == Integer)
puts("x".class == String)
puts(5.class == Float)
class Animal; end
class Dog < Animal; end
d = Dog.new
puts d.class
puts(d.class == Dog)
puts d.class.name
begin
  Integer("not a number")
rescue => e
  puts "#{e.class}: caught"
end
puts values.map(&:class).uniq.length
puts values.count { |v| v.class == Integer }
#==#
puts Integer.ancestors.inspect
puts String.superclass
puts Float.superclass
puts(Integer < Numeric)
puts(Integer < Comparable)
puts(String < Numeric).inspect
class Shape; def area; 0; end; end
class Circle < Shape; end
class Square < Shape; end
puts Circle.superclass
puts Circle.ancestors.inspect
puts(Circle < Shape)
puts(Shape > Circle)
puts(Circle < Square).inspect
module Drawable; end
class Sprite; include Drawable; end
puts Sprite.ancestors.inspect
puts Sprite.ancestors.include?(Drawable)
puts [Integer, Float, Numeric].sort_by { |c| c.ancestors.length }.map(&:name).inspect
#==#
data = [1, 2.5, "hello", :sym, 3, "world", 4.0, :other]
grouped = data.group_by(&:class)
grouped.each { |cls, vals| puts "#{cls}: #{vals.inspect}" }
puts grouped.keys.map(&:name).sort.inspect
tally = Hash.new(0)
data.each { |v| tally[v.class] += 1 }
puts tally.map { |cls, n| "#{cls}=#{n}" }.sort.inspect
type_map = {Integer => :whole, Float => :decimal, String => :text}
puts data.map { |v| type_map[v.class] || :unknown }.inspect
puts({Integer => 1, Float => 2}.fetch(2.0.class))
#==#
grid = {}
grid[[0, 0]] = "origin"
grid[[1, 2]] = "point"
grid[[1, 2]] = "updated"
puts grid[[1, 2]]
puts grid.size
puts grid.keys.inspect
moves = [[0, 1], [1, 0], [0, 1], [-1, 0], [1, 0]]
freq = Hash.new(0)
moves.each { |m| freq[m] += 1 }
puts freq.sort_by { |k, v| [-v, k] }.inspect
buckets = {(0..9) => "low", (10..19) => "mid", (20..29) => "high"}
puts buckets[(10..19)]
puts buckets.keys.inspect
paths = [[1, 2, 3], [1, 2, 3], [4, 5]]
puts paths.group_by(&:itself).transform_values(&:size).inspect
memo = {}
fib = lambda do |n|
  memo[[:fib, n]] ||= n < 2 ? n : fib.call(n - 1) + fib.call(n - 2)
end
puts fib.call(10)
puts memo.size
#==#
matrix = [[1, 2, 3], [4, 5, 6], [7, 8, 9]]
puts matrix.transpose.inspect
puts matrix.map { |row| row.sum }.inspect
words = ["apple", "banana", "", "cherry", nil, "date"]
puts words.filter_map { |w| w.upcase if w && !w.empty? }.inspect
log = "2024-03-15 ERROR failed; 2024-03-16 WARN retry"
puts log.scan(/\d{4}-\d{2}-\d{2}/).inspect
puts log[/ERROR|WARN/]
puts log[/(\d{4})-(\d{2})/, 1]
flags = [0b001, 0b010, 0b100, 0b111]
puts flags.map { |f| f.to_s(2) }.inspect
puts flags.sum
perms = 0o755
puts perms
puts 0xCAFE
mask = 0xFF & 0b1010_1010
puts mask
#==#
name = "Ruby"
puts %q(literal #{name} stays)
puts %Q(interpolated #{name} works)
puts %w[red green blue].map(&:upcase).inspect
tokens = "foo=1; bar=2; baz=3".scan(%r{(\w+)=(\d+)})
puts tokens.inspect
puts %q{path: /usr/local/bin}
labels = %i[alpha beta gamma]
puts labels.inspect
text = "The year 2024 and month 03"
puts text.scan(%r{\d+}).inspect
puts(%r{^\d{4}$}.match?("2024"))
puts %s(symbol).class
#==#
def celsius_to_f(c) = c * 9.0 / 5 + 32
puts celsius_to_f(100)
puts celsius_to_f(0)
def factorial(n) = n <= 1 ? 1 : n * factorial(n - 1)
puts factorial(6)
class Point
  def initialize(x, y)
    @x = x
    @y = y
  end
  def sum = @x + @y
  def to_s = "(#{@x}, #{@y})"
end
pt = Point.new(3, 4)
puts pt.sum
puts pt
def pipeline(x) = [x, x * 2, x * 3]
puts (1..3).flat_map { |n| pipeline(n) }.inspect
class Calc
  def self.pi = 3.14159
  def square(n) = n * n
end
puts Calc.pi
puts Calc.new.square(9)
#==#
def distance(x1, y1, x2, y2) = Math.sqrt((x2 - x1) ** 2 + (y2 - y1) ** 2)
puts distance(0, 0, 3, 4)
puts distance(1, 1, 4, 5)
radius = 10
puts (Math::PI * radius ** 2).round(4)
puts (2 * Math::PI * radius).round(4)
angles = [0, 30, 60, 90]
sines = angles.map { |deg| (Math.sin(deg * Math::PI / 180)).round(4) }
puts sines.inspect
puts Math.log(1000, 10).round(6)
puts Math.hypot(5, 12)
puts [1, 2, 4, 8, 16].map { |n| Math.log2(n).to_i }.inspect
compound = 1000 * Math::E ** (0.05 * 10)
puts compound.round(2)
#==#
puts defined?(puts)
puts defined?(String).inspect
puts defined?(NoSuchThing).inspect
count = 0
puts defined?(count)
puts defined?(@missing).inspect
CONFIG = {debug: true}
puts defined?(CONFIG)
result = defined?(Integer) ? "has Integer" : "no Integer"
puts result
[:puts, :nope, :require].each do |m|
  puts "#{m}: #{defined?(m) ? 'sym' : 'sym'}"
end
def check(x) = defined?(x) ? "defined" : "undefined"
puts check(42)
puts defined?(1 + 2 * 3)
puts defined?({a: 1}).inspect
#==#
puts "tab\tsep\tvalues".inspect
puts "line1\nline2".inspect
puts "esc\e[1mbold".inspect
puts "bell\a and null\x00".inspect
puts "ctrl\x01\x1f\x7f".inspect
puts "literal \#{not_interp}".inspect
puts "unicode: café ☃".inspect
puts ["a\tb", "c\nd", "e\x00f"].inspect
puts({"key\t1" => "val\e2"}.inspect)
data = "field1\x1ffield2\x1efield3"
puts data.inspect
puts data.split("\x1f").inspect
#==#
puts(-7.abs)
puts(-2.abs)
puts(-2**2)
puts(-2.abs**2)
x = 1/0 rescue 99
puts x
puts((1/0 rescue 42))
#==#
puts %(hi #{1 + 1})
puts %{braces}
puts %[brackets]
v = 10
puts v % 3
puts 1
__END__
this is data, ignored
#==#
module Greet
  def hello
    "hi"
  end
end
class C
  extend Greet
end
puts C.hello
module Loud
  def shout
    super.upcase
  end
end
class D
  prepend Loud
  def shout
    "quiet"
  end
end
puts D.new.shout
class E
  class << self
    def build
      "built"
    end
  end
end
puts E.build
#==#
module P
  def who
    "P(" + super + ")"
  end
end
module M
  def who
    "M"
  end
end
class C
  prepend P
  include M
end
puts C.new.who
puts C.ancestors.map(&:to_s).inspect
#==#
case [1, 2, 3, 4, 5]
in [*a, 3, *b]
  puts [a, 3, b].inspect
end
case {a: 1}
in {a:, **nil}
  puts a
end
case {a: 1, b: 2}
in {a:, **nil}
  puts "closed"
else
  puts "open"
end
case 5
in Integer | Float => n
  puts n
end
case 2
in 1 | 2
  puts "alt"
end
#==#
puts 3.pow(4, 5)
puts 2.pow(10, 1000)
puts 15.clamp(..10)
puts 1.clamp(3..)
puts 5.clamp(3..10)
srand(1)
a = rand
srand(1)
b = rand
puts a == b
begin
  3.pow(-1, 7)
rescue RangeError
  puts "range error"
end
#==#
def f(in: 5); :ok; end
p f
def g(**o); o; end
p g(class: 1, if: 2)
p({if: 1, class: 2, end: 3})
#==#
class P
  def deconstruct
    [1, 2, 3, 4, 5]
  end
  def deconstruct_keys(keys)
    {x: 1, y: 2, z: 3}
  end
end
case P.new
in [a, b, *rest]
  p [a, b, rest]
end
case P.new
in [*pre, 3, *post]
  p [pre, post]
end
case P.new
in {x:, **others}
  p [x, others]
end
case 5
in [a, b]
  p :arr
in {a:}
  p :hash
else
  p :fell_through
end
#==#
require "date"
d = DateTime.new(2020, 1, 1, 12, 30, 45)
puts d.to_s
puts d.iso8601
puts d.inspect
puts d.strftime("%Y-%m-%dT%H:%M:%S")
puts [d.year, d.month, d.day, d.hour, d.min, d.sec, d.wday, d.yday, d.jd, d.leap?].inspect
puts (d + 1).to_s
puts (d >> 1).to_s
puts (d << 2).to_s
puts (DateTime.new(2020, 1, 5) - d).to_s
puts d.to_date.to_s
puts DateTime.parse("2019-06-15T08:00:00").to_s
puts [d, DateTime.new(2019, 1, 1), DateTime.new(2020, 1, 5)].sort.map(&:to_s).inspect
puts d.is_a?(Date)
#==#
p Enumerator.new { |y| y << 1; y << 2; y << 3 }.to_a
p Enumerator.new { |y| y.yield(10); y.yield(20) }.to_a
p Enumerator.new { |y| y << 100; y << 200; y << 300 }.first(2)
fib = Enumerator.new { |y| a, b = 0, 1; loop { y << a; a, b = b, a + b } }
p fib.first(10)
g = Enumerator.new { |y| n = 0; loop { y << n; n += 1 } }
p g.lazy.map { |x| x * x }.select { |x| x.even? }.first(4)
p [1, 2, 3].cycle(3).to_a
p Enumerator.new { |y| y << :a; y << :b }.map { |s| s.to_s.upcase }
#==#
def wrap; "[" + yield + "]"; end
p wrap { "core" }
def tight; "<"+yield+">"; end
p tight { "x" }
p [:mm, :bb, :a].sort
p %i[banana apple cherry].sort
S = Struct.new(:x, :y)
pt = S.new(3, 4)
case pt
in [a, b]
  p [a, b]
end
case pt
in {x:, y:}
  p({x: x, y: y})
end
p pt.deconstruct_keys([:y, :x])
class Animal
  def speak; end
  def name; end
end
class Dog < Animal
  def bark; end
end
p Dog.instance_methods(false).sort
p Dog.method_defined?(:speak)
p Dog.method_defined?(:bark)
p Dog.method_defined?(:meow)
#==#
require "json"
puts JSON.generate({"name" => "rubylang", "nums" => [1, 2, 3], "nested" => {"ok" => true, "x" => nil}})
puts({lang: "ruby", version: 4, tags: ["fast", "compiled"]}.to_json)
puts [1, "two", 3.5, true, false, nil].to_json
data = JSON.parse('{"a":1,"b":[2,3],"c":{"d":"e"}}')
p data
p data["b"]
sym = JSON.parse('{"k":[1,2]}', symbolize_names: true)
p sym
puts JSON.parse(JSON.generate({"round" => ["trip", 42]})).inspect
puts JSON.pretty_generate({"a" => 1, "b" => [1, 2]})
begin
  JSON.parse("{bad}")
rescue => e
  puts e.class.name
end
#==#
f = Fiber.new { Fiber.yield(1); Fiber.yield(2); 3 }
p [f.resume, f.resume, f.resume]
gen = Fiber.new do
  n = 1
  loop { Fiber.yield(n * n); n += 1 }
end
p (1..5).map { gen.resume }
producer = Fiber.new do |start|
  acc = start
  3.times { acc = Fiber.yield(acc * 2) }
  acc
end
p producer.resume(5)
p producer.resume(10)
p producer.resume(100)
p producer.resume(7)
fib = Fiber.new { Fiber.yield(:only) }
p fib.alive?
fib.resume
fib.resume
p fib.alive?
begin
  fib.resume
rescue FiberError
  puts "dead"
end
#==#
p [1, 2, 3, 4].map { |x| break x * 100 if x == 3; x }
p [10, 20, 30, 40].inject { |a, b| break :halted if b == 30; a + b }
p(loop { break "done" })
p [1, 2, 3].to_h { |x| [x, x.to_s] }
p({a: 1, b: 2}.merge({b: 10, c: 3}) { |key, old, new| old + new })
p({x: 1, y: 2}.transform_keys({x: :a, y: :b}))
p [1, 2, 3, 4].lazy.zip([:a, :b, :c, :d]).map { |n, s| "#{n}#{s}" }.first(3)
p((1..Float::INFINITY).lazy.zip(["x", "y"]).first(3))
p 42.object_id
p [true.object_id, false.object_id, nil.object_id]

# ── differential-fuzz regression cases (arith/reduce/slice/sort/symbols) ──
#==#
h = { Lang: -1 }; p h[:Lang]
#==#
h = { Lang: -3 }; p h[:Lang]
#==#
h = { Lang: -7 }; p h[:Lang]
#==#
h = { Lang: 0 }; p h[:Lang]
#==#
h = { Lang: 1 }; p h[:Lang]
#==#
h = { Lang: 10 }; p h[:Lang]
#==#
h = { Lang: 100 }; p h[:Lang]
#==#
h = { Lang: 2 }; p h[:Lang]
#==#
h = { Lang: 42 }; p h[:Lang]
#==#
h = { Lang: 5 }; p h[:Lang]
#==#
h = { Lang: 7 }; p h[:Lang]
#==#
h = { Lang: 9 }; p h[:Lang]
#==#
h = { Ruby: -1 }; p h[:Ruby]
#==#
h = { Ruby: -3 }; p h[:Ruby]
#==#
h = { Ruby: -7 }; p h[:Ruby]
#==#
h = { Ruby: 0 }; p h[:Ruby]
#==#
h = { Ruby: 1 }; p h[:Ruby]
#==#
h = { Ruby: 10 }; p h[:Ruby]
#==#
h = { Ruby: 100 }; p h[:Ruby]
#==#
h = { Ruby: 2 }; p h[:Ruby]
#==#
h = { Ruby: 42 }; p h[:Ruby]
#==#
h = { Ruby: 5 }; p h[:Ruby]
#==#
h = { Ruby: 7 }; p h[:Ruby]
#==#
h = { Ruby: 9 }; p h[:Ruby]
#==#
p --1 ** -7
#==#
p --7 ** 42
#==#
p -1 ** -1 % 5
#==#
p -1 ** -3
#==#
p -1 ** -7
#==#
p -10 ** -1
#==#
p -10 ** -3
#==#
p -100 ** -7
#==#
p -100 ** 10
#==#
p -100 ** 100
#==#
p -100 ** 42
#==#
p -2 ** -7
#==#
p -2 ** 100
#==#
p -3 - 1 ** -1
#==#
p -3 ** -7 - 100
#==#
p -3 ** -7 % 100
#==#
p -3 ** -7 % 42
#==#
p -3 / 42 ** 42
#==#
p -3 % -7 ** 100
#==#
p -42 ** -1
#==#
p -42 ** -7
#==#
p -5 ** -3
#==#
p -5 ** -7
#==#
p -7 ** -1
#==#
p -7 ** -1 ** 9
#==#
p -7 ** -7
#==#
p -7 + -7 ** -7
#==#
p -9 ** 100
#==#
p "abc"[-4, 1]
#==#
p "abc"[-4, 2]
#==#
p "abc"[-4, 3]
#==#
p "abc"[-4, 4]
#==#
p "bar"[-4, 0]
#==#
p "bar"[-4, 2]
#==#
p "bar"[-4, 3]
#==#
p "baz"[-4, 0]
#==#
p "baz"[-4, 1]
#==#
p "baz"[-4, 4]
#==#
p "foo"[-4, 0]
#==#
p "foo"[-4, 3]
#==#
p "foo"[-4, 4]
#==#
p "xyz"[-4, 0]
#==#
p "xyz"[-4, 2]
#==#
p "xyz"[-4, 4]
#==#
p (-3 ** -7) % 42
#==#
p (-3 ** 100) ** 0
#==#
p (-3 ** 100) ** 1
#==#
p (-3 ** 100) / -7
#==#
p (-3 ** 42) % 2
#==#
p (-3 + 2) ** -3
#==#
p (-7 ** -1) ** 0
#==#
p (-7 ** -1) / 5
#==#
p (-7 ** 42) + -7
#==#
p (1 - 0) ** -3
#==#
p (1 ** -7) - -1
#==#
p (1 ** 9) ** -7
#==#
p (1..21).reduce(1, :*)
#==#
p (1..22).reduce(1, :*)
#==#
p (1..23).reduce(1, :*)
#==#
p (1..25).reduce(1, :*)
#==#
p (1..26).reduce(1, :*)
#==#
p (1..27).reduce(1, :*)
#==#
p (1..28).reduce(1, :*)
#==#
p (1..29).reduce(1, :*)
#==#
p (1..30).reduce(1, :*)
#==#
p (1..31).reduce(1, :*)
#==#
p (1..32).reduce(1, :*)
#==#
p (1..33).reduce(1, :*)
#==#
p (1..34).reduce(1, :*)
#==#
p (1..35).reduce(1, :*)
#==#
p (1..36).reduce(1, :*)
#==#
p (1..37).reduce(1, :*)
#==#
p (1..39).reduce(1, :*)
#==#
p (1..40).reduce(1, :*)
#==#
p (100 ** -1) % 1
#==#
p (100 ** -3) % -1
#==#
p [-1, 0, 7, 2, -7].max_by { |x| x.abs }
#==#
p [-3, -3, -3, 7, -7].max_by { |x| x.abs }
#==#
p [-3, -7, 7, 1, 5].max_by { |x| x.abs }
#==#
p [-7, 7, -1].max_by { |x| x.abs }
#==#
p [-7, 7, -3].max_by { |x| x.abs }
#==#
p [-7, 7, 0, -3].max_by { |x| x.abs }
#==#
p [-7, 7, 7].max_by { |x| x.abs }
#==#
p [1, 0, 7, 2, -7].max_by { |x| x.abs }
#==#
p [2, -1, 7, -7].max_by { |x| x.abs }
#==#
p [2, -7, 7].max_by { |x| x.abs }
#==#
p [5, -7, -1, 7].max_by { |x| x.abs }
#==#
p [5, -7, 7, 2, -1, -3].max_by { |x| x.abs }
#==#
p 0 - -1 ** -3
#==#
p 1 ** -3 % 2
#==#
p 1 ** -7 + 2
#==#
p 1 ** 7 ** -3
#==#
p 1 % 42 ** 100
#==#
p 1 + -1 ** -3
#==#
p 10 ** 42 ** -7
#==#
p 10 + -7 ** 100
#==#
p 42 ** -3 % 2
#==#
p 42 % 7 ** -7
#==#
p 5 - 1 ** -3
#==#
p 7 * 1 ** -1
#==#
p 7 % 1 ** -1
#==#
p 7 % 42 ** 100
#==#
p 9 ** -1 % 9
#==#
p 9 ** 10 ** 100
#==#
p (-1.5 / 0.0).round(0)
#==#
p (1.0 / 0.0).round(0)
#==#
p (10.0 / 0.0).round(0)
#==#
p 1e15
#==#
# ── intmeth / enumerable / exceptions / struct / rational / pattern-match / kernel-conv ──
p 48.gcd(36)
#==#
p 4.lcm(6)
#==#
p 100.divmod(7)
#==#
p 255.to_s(16)
#==#
p (-42).abs.digits
#==#
p 5.pow(3, 13)
#==#
p 12.bit_length
#==#
p [10.even?, 7.odd?, 0.zero?]
#==#
p [1, 2, 3, 4, 5].each_slice(2).to_a
#==#
p [1, 2, 3, 4].each_cons(2).to_a
#==#
p [1, -2, 3, -4].partition { |x| x > 0 }
#==#
p [1, 2, 3, 4, 5, 6].group_by { |x| x % 3 }
#==#
p [1, 2, 3].flat_map { |x| [x, -x] }
#==#
p [3, 1, 3, 2, 1].tally
#==#
p [1, 2, 2, 3, 3, 3].chunk_while { |a, b| a == b }.to_a
#==#
p (begin; raise "boom"; rescue => e; e.message; end)
#==#
p (begin; 1 / 0; rescue ZeroDivisionError => e; e.message; end)
#==#
p (begin; Integer("nope"); rescue ArgumentError; :caught; end)
#==#
r = []; begin; r << 1; raise "x"; rescue; r << 2; ensure; r << 3; end; p r
#==#
class E1 < StandardError; end; p (begin; raise E1; rescue E1; :custom; end)
#==#
S = Struct.new(:a, :b); p S.new(1, 2).to_a
#==#
S2 = Struct.new(:a, :b); p S2.new(1, 2).to_h
#==#
S3 = Struct.new(:x, :y); p(S3.new(1, 2) == S3.new(1, 2))
#==#
S4 = Struct.new(:a, keyword_init: true); p S4.new(a: 9).a
#==#
p(Rational(1, 3) + Rational(1, 6))
#==#
p(Rational(3, 4) * Rational(2, 9))
#==#
p(Rational(7, 2) % Rational(1, 3))
#==#
p(Rational(2, 3) ** -2)
#==#
p(5 / Rational(2, 3))
#==#
p [Rational(6, 4).numerator, Rational(6, 4).denominator]
#==#
case [1, 2]; in [a, b]; p a + b; end
#==#
case {name: "Ann", age: 30}; in {name: String => s}; p s; end
#==#
case [1, 2, 3, 4]; in [_, _, *rest]; p rest; end
#==#
p Integer("ff", 16)
#==#
p Integer("1010", 2)
#==#
p Float("3.14")
#==#
p Array(nil)
#==#
p Array([1, 2])
#==#
p format("%05.2f", 3.14159)
#==#
# ── regex backreferences + look-around (fancy-regex engine) ──
p "hello".gsub(/([a-z])\1/, "D")
#==#
p "aabbcc".scan(/(.)\1/)
#==#
p "Mississippi".gsub(/(\w)\1/, "-")
#==#
p "committee".scan(/(.)\1/)
#==#
p "foobar".gsub(/o(?=b)/, "0")
#==#
p "banana".gsub(/a(?=n)/, "A")
#==#
p "abcabc".match?(/(abc)\1/)
#==#
p "noon".gsub(/(\w)(\w)\2\1/, "P")
#==#
# ── Ruby 3 argument forwarding `...` (def + call) ──
def fwd_g(a, b:, &blk); r = a + b; blk ? blk.call(r) : r; end
def fwd_h(...); fwd_g(...); end
p fwd_h(1, b: 2)
#==#
def fwd_g2(a, b:, &blk); r = a + b; blk ? blk.call(r) : r; end
def fwd_h2(...); fwd_g2(...); end
p fwd_h2(1, b: 2) { |x| x * 10 }
#==#
def fwd_lead(first, ...); [first, fwd_sum(...)]; end
def fwd_sum(*a, **k); a.sum + k.values.sum; end
p fwd_lead(0, 1, 2, x: 3)
#==#
# ── String#encoding (UTF-8 only) ──
p "café".encoding.name
#==#
p "abc".encoding.to_s
#==#
p "x".encoding.inspect
#==#
# ── respond_to_missing? default via super ──
class RtmD
  def respond_to_missing?(n, priv = false); n.to_s.start_with?("q_") || super; end
end
d = RtmD.new
p [d.respond_to?(:q_x), d.respond_to?(:nope)]
#==#
# ── bound Kernel method (method(:name) over Kernel private methods) ──
method(:puts).call("bound-puts")
#==#
m = method(:format); p m.call("%05.2f", 3.5)
#==#
# ── Enumerable#cycle without a block (endless Enumerator) ──
p [1, 2, 3].cycle.first(7)
#==#
p [1, 2].cycle.take(5)
#==#
c = %w[a b].cycle; p [c.next, c.next, c.next]
#==#
p [1, 2, 3].cycle.lazy.map { |x| x + 10 }.first(4)
#==#
p [].cycle.first(3)
#==#
# ── StringIO reader methods (readlines / each_line / getc) ──
require "stringio"
io = StringIO.new("a\nb\nc\n"); p io.readlines
#==#
require "stringio"
io = StringIO.new("a\nb\nc\n"); p io.each_line.to_a
#==#
require "stringio"
io = StringIO.new("héllo"); p [io.getc, io.getc]
#==#
# ── block passed by value: &blk forwarding keeps block_given? faithful ──
def bpv_outer(&blk); bpv_inner(&blk); end
def bpv_inner; block_given? ? yield(5) : -1; end
p [bpv_outer { |x| x + 1 }, bpv_outer]
#==#
def bpv_map(&b); [1, 2].map(&b); end
p bpv_map { |x| x * 2 }
#==#
def bpv_map2(&b); [1, 2].map(&b); end
p bpv_map2
#==#
def bpv_pairs(&b); { a: 1, b: 2 }.map(&b); end
p bpv_pairs { |k, v| "#{k}=#{v}" }
#==#
p [1, 2, 3].map(&nil)
#==#
sq = ->(x) { x * x }
p [1, 2, 3].map(&sq)
#==#
# ── Array#replace / #clear (in-place) ──
a = [1, 2, 3]; a.replace([9, 8]); p a
#==#
a = [1, 2, 3]; a.clear; p a
#==#
# ── bundled stdlib: uri ──
require "uri"
u = URI.parse("https://user@host.com:9000/a/b?x=1&y=2#frag")
p [u.scheme, u.userinfo, u.host, u.port, u.path, u.query, u.fragment]
#==#
require "uri"
p [URI.parse("http://h.com/a").port, URI.parse("https://h.com/a").port]
#==#
require "uri"
p URI.parse("https://h.com/a/b?c=1").to_s
#==#
require "uri"
p URI.encode_www_form({"a" => "1", "b" => "hello world"})
#==#
require "uri"
p URI.decode_www_form("a=1&b=hello+world")
#==#
require "uri"
p URI("https://x.com").class.to_s
#==#
# ── bundled stdlib: csv ──
require "csv"
p CSV.parse("a,b,c\n1,2,3")
#==#
require "csv"
p CSV.parse(%Q{a,"b,c",d\n1,"x\ny",3})
#==#
require "csv"
p CSV.generate_line(["a", "b,c", "d"])
#==#
require "csv"
s = CSV.generate { |c| c << [1, 2]; c << ["x", "y,z"] }; p s
#==#
# ── bundled stdlib: optparse ──
require "optparse"
o = {}
op = OptionParser.new { |x| x.on("-v", "--verbose") { o[:v] = true }; x.on("--name NAME") { |n| o[:name] = n } }
argv = ["-v", "--name", "bob", "file.txt"]
op.parse!(argv)
p [o, argv]
#==#
require "optparse"
o = {}
OptionParser.new { |x| x.on("--count N", Integer) { |n| o[:c] = n } }.parse!(a = ["--count=5"])
p o
#==#
# ── bundled stdlib: yaml (dump + load round-trip) ──
require "yaml"
p YAML.dump({"a" => 1, "b" => [1, 2]})
#==#
require "yaml"
p YAML.load("---\na: 1\nb:\n- 1\n- 2\n")
#==#
require "yaml"
p YAML.dump([1, "two", :three, true, nil])
#==#
require "yaml"
h = {"name" => "x", "nums" => [1, 2, 3], "nested" => {"k" => "v"}}
p YAML.load(YAML.dump(h)) == h
#==#
require "yaml"
p YAML.load("db:\n  host: localhost\n  port: 5432\n  tags:\n  - a\n  - b")
#==#
# ── subject-less case (multi-way if) ──
x = 5
p(case; when x < 0 then "neg"; when x.zero? then "zero"; else "pos"; end)
#==#
p(case; when false then 1; when 2 == 2, 3 == 4 then "b"; end)
#==#
# ── chained assignment binds into ||/&& (a = b || c = d) ──
c = nil
a = false || c = 5
p [a, c]
#==#
# ── superclass with leading :: (top-level scope) ──
class MyHash < ::Hash; end
p MyHash.new.class.to_s
#==#
# ── Array#to_set / Integer#size ──
require "set"
p [1, 2, 2, 3, 3, 3].to_set.size
#==#
p 255.size
#==#
# ── Regexp class methods ──
p Regexp.escape("a.b*c?")
#==#
p Regexp.union("a", "b.c").source
#==#
p Regexp.new("ab+").class.to_s
#==#
"hello" =~ /l+/
p Regexp.last_match(0)
#==#
# ── extend a sibling nested module by bare name (class + module bodies) ──
module Outer
  module Helper
    def helped; "yes"; end
  end
  extend Helper
end
p Outer.helped
#==#
class Klass
  module Mixin
    def mixed; 42; end
  end
  extend Mixin
end
p Klass.mixed
#==#
# ── super(&block) forwards the block (block_given? stays faithful) ──
class SBase
  def each; yield 1; yield 2; end
end
class SDeriv < SBase
  def each(&b); super(&b); end
end
r = []
SDeriv.new.each { |x| r << x }
p r
#==#
class GBase
  def go; block_given? ? yield : :none; end
end
class GDeriv < GBase
  def go(&b); super(&b); end
end
p GDeriv.new.go
#==#
# ── quoted symbol literals ──
p :"hello world".length
#==#
p :"a\tb".to_s
#==#
# ── modifier if/unless inside parentheses ──
p((5 if true))
#==#
p((5 if false) || 9)
#==#
p [1, 2, 3].map { |n| (n * 2 if n.odd?) }
#==#
# ── block parameters with defaults ──
f = lambda { |a, b = 10| a + b }
p [f.call(1), f.call(1, 2)]
#==#
p [1, 2].map { |x, i = 99| [x, i] }
#==#
# ── `and`/`or` with a leading `not` operand ──
def ang; 1 if true and not (false); end
p ang
#==#
# ── setter alias name ──
class AliasC
  def val=(v); @val = v; end
  def val; @val; end
  alias value= val=
end
o = AliasC.new
o.value = 42
p o.val
#==#
# ── expression superclass: class C < Struct.new(...) ──
class Point < Struct.new(:x, :y)
  def dist; Math.sqrt(x * x + y * y); end
end
pt = Point.new(3, 4)
p [pt.x, pt.y, pt.dist]
#==#
class OneField < Struct.new(:a)
end
p OneField.new(7).a
#==#
# ── leading-:: constant as an expression and as a command argument ──
p ::Kernel.respond_to?(:puts)
#==#
puts ::Math::PI
#==#
def collect(*a, &b); [a, b.call]; end
def forward(&blk); collect ::Kernel, 1, &blk; end
p forward { 9 }
#==#
# ── parenthesized statement sequence ──
p((a = 4; b = 5; a * b))
#==#
# ── splat of a Range / Set expands to elements ──
p [0, *1..3, 4]
#==#
p [*"a".."e"]
#==#
# ── alias with operator + setter method names ──
class Store
  def []=(k, v); (@h ||= {})[k] = v; end
  def [](k); (@h ||= {})[k]; end
  alias set []=
end
s = Store.new
s.set(:a, 1)
p s[:a]
#==#
# ── hash literal larger than the MKHASH argc limit (>127 pairs) ──
big = {}
(1..200).each { |i| big[i] = i * i }
lit = eval("{" + (1..200).map { |i| "#{i} => #{i * i}" }.join(", ") + "}")
p [lit.size, lit[200], lit == big]
#==#
# ── begin/rescue/else (else runs when no exception) ──
p(begin; 1 + 1; rescue; :err; else; :ok; end)
#==#
def raises_then_else
  begin
    raise "boom"
  rescue
    :caught
  else
    :no_raise
  end
end
p raises_then_else
#==#
# ── do...end block with an inline rescue/else (Ruby 2.6+) ──
r = [1, 0, 2].map do |n|
  10 / n
rescue ZeroDivisionError
  -1
end
p r
#==#
# ── UnboundMethod: instance_method / bind / bind_call ──
um = String.instance_method(:upcase)
p um.bind("hi").call
#==#
p Integer.instance_method(:+).bind_call(3, 4)
#==#
# ── rescue with a top-level-scoped exception class ──
p(begin; raise NameError, "boom"; rescue ::NameError => e; e.message; end)
#==#
# ── runtime / conditional include & prepend (with hooks) ──
module Loud
  def self.included(base); puts "included in #{base}"; end
  def speak; "LOUD"; end
end
class Speaker
  include Loud if true
end
p Speaker.new.speak
#==#
module Wrap
  def val; "[" + super + "]"; end
end
class Boxed
  def val; "x"; end
end
Boxed.prepend(Wrap)
p Boxed.new.val
#==#
# ── runtime attr_accessor (class_eval / send / direct) ──
class Dyn1; end
Dyn1.class_eval { attr_accessor :name }
d = Dyn1.new
d.name = "set at runtime"
p d.name
#==#
class Dyn2; end
Dyn2.send(:attr_reader, :a)
Dyn2.send(:attr_writer, :a)
d2 = Dyn2.new
d2.a = 7
p d2.a
#==#
# ── return / break with multiple values yields an Array ──
def multi; return 1, 2, 3; end
p multi
#==#
# ── multi-line index / subscript ──
s = "hello"
p s[
  1, 3
]
#==#
# ── alias to a keyword-named method ──
class Kw
  def foo; 42; end
  alias bar foo
end
p Kw.new.bar
#==#
# ── Encoding constants ──
p Encoding::UTF_8
#==#
p "abc".encoding == Encoding::UTF_8
#==#
# ── and/or are looser than assignment ──
a = (v = 3 or 9)
p [a, v]
#==#
def orassign; l = 5; l or l += 1; l; end
p orassign
#==#
# ── compound assign rebinds into the rightmost &&/|| operand ──
u = nil
r = (true && u ||= 7)
p [r, u]
#==#
# ── punctuation character literals (?c) ──
p ?.
p "x/y"[1] == ?/
p ?A.ord
#==#
# ── namespaced constant assignment (A::B = v) ──
module NsMod; end
NsMod::VALUE = 42
p NsMod::VALUE
#==#
# ── old-style attr (reader) ──
class AttrOld
  attr :label
  def initialize(l); @label = l; end
end
p AttrOld.new("hi").label
#==#
# ── splat on the RHS of parallel assignment + MatchData coercion ──
a, b, c = *[1, 2, 3]
p [a, b, c]
#==#
_, first, second = *"x-y".match(/(.)-(.)/)
p [first, second]
#==#
p Array("a-b".match(/(.)-(.)/))
#==#
# ── /=/ is a regex in match position; /= stays divide-assign after a value ──
p("a=b" =~ /=/)
#==#
n = 10
n /= 2
p n
#==#
# ── Float#round(ndigits) underflows to a POSITIVE zero (MRI float_round_underflow) ──
p (-1.5 / 1e10).round(4)
p (-0.0001).round(2)
p (-0.00001).ceil(2)
p (-0.00001).truncate(2)
p (-0.0).round(2)
#==#
# ── Float#round repairs the `x * 10**n` product's rounding error (round_half_up) ──
p 1.005.round(2)
p 0.145.round(2)
p 2.675.round(2)
p (-2.675).round(2)
#==#
# ── ndigits past DBL_DIG redoes the rounding in exact rationals ──
p 49.989999999999995.round(15)
p (-1.0e-14).ceil(15)
p (-1.0e-14).truncate(17)
p (-1.5e-16).round(16)
#==#
# ── Integer/Float rounding to a power of ten stays in exact integer math ──
p 123456789012345678.0.floor(-3)
p (2**70).round(-3)
p 9999999999999999999999.round(-3)
p (-12345).round(-2)
p (-12345).floor(-2)
p (-12345).ceil(-2)
p 12345.round(-20)
#==#
# ── Integer#fdiv / Rational#to_f cancel the gcd, then convert each side ──
p 49989999999999995.fdiv(10**15)
p Rational(49989999999999995, 10**15).to_f
p 10000000000000001.fdiv(3)
p Rational(1, 3).to_f
#==#
# ── Float#to_s keeps fixed notation while the point falls inside the digits ──
p 3333333333333333.5
p 123456789012345.6
p 1e15
p 1e16
p 1234567890123456.0
p 0.0001
p 9.999e-5
p(-0.0)
p 1.0e-320
#==#
# ── String#to_f honours exponents and digit-separating underscores ──
p "1e15".to_f
p "1_000.5".to_f
p "1.0e-320".to_f
p "1e-400".to_f
p "1e400".to_f
p "1e".to_f
p ".5".to_f
p "0x10".to_f
p "1__0".to_f
p "  3.5  ".to_f
#==#
# ── unpack covers the fixed-width integer and float directives pack emits ──
p [1.5, -2.25].pack("D2").unpack("D2")
p [1.5, -2.25].pack("g2").unpack("g2")
p [-3, 300].pack("i2").unpack("i2")
p [2**64 - 3].pack("Q").unpack1("Q")
p [-1].pack("s").unpack1("s")
p "abcdef".unpack("a2 X1 a2")
p "abcdef".unpack("@3a2")
#==#
# ── `while`/`until` evaluate to their `break` operand, not always nil ──
p(while true do break 7 end)
p(until false do break 8 end)
p(while false do break 9 end)
v = while true
  begin
    break 11
  rescue
    nil
  end
end
p v
#==#
# ── break/next raised from a `begin` body still target the enclosing loop ──
i = 0
until i >= 3
  i += 1
  begin
    next
  rescue
    nil
  end
end
p i
log = []
n = 0
while true
  n += 1
  begin
    break if n == 4
  ensure
    log << n
  end
end
p [n, log]
#==#
# ── a `break` from a block keeps belonging to the method, not the outer loop ──
i = 0
seen = []
while i < 3
  i += 1
  [10, 20].each do |x|
    begin
      break if x == 20
    rescue
      nil
    end
    seen << [i, x]
  end
end
p [i, seen]
#==#
# ── return / raise still unwind straight through a loop's begin ──
def loop_ret
  k = 0
  while true
    k += 1
    begin
      return k if k == 3
    ensure
      nil
    end
  end
end
p loop_ret
def loop_raise
  while true
    begin
      raise ArgumentError, "stop"
    rescue ArgumentError => e
      return e.message
    end
  end
end
p loop_raise
#==#
# ── the builtin exception tree has its real intermediate layers ──
p [ArgumentError.superclass, NoMethodError.superclass, KeyError.superclass]
p [FloatDomainError.superclass, FrozenError.superclass, LoadError.superclass]
p [StandardError.superclass, SystemExit.superclass, NotImplementedError.superclass]
class MyErr < ArgumentError; end
begin
  raise MyErr, "boom"
rescue => e
  p [e.class, e.is_a?(ArgumentError), e.is_a?(StandardError), e.is_a?(Exception)]
end
begin; raise KeyError, "k"; rescue IndexError; puts "KeyError < IndexError"; end
begin; raise FloatDomainError, "f"; rescue RangeError; puts "FloatDomainError < RangeError"; end
#==#
# ── a bare `rescue` catches StandardError only, so ScriptError falls through ──
begin
  begin
    raise NotImplementedError, "ni"
  rescue => e
    puts "wrongly caught #{e.class}"
  end
rescue NotImplementedError => e
  puts "fell through: #{e.class}"
end
#==#
# ── an exception keeps its class across a Fiber boundary ──
f = Fiber.new { raise TypeError, "tboom" }
begin
  f.resume
rescue => e
  p [e.class, e.message]
end
g = Fiber.new { Fiber.yield 1; raise KeyError, "kb" }
p g.resume
begin
  g.resume
rescue KeyError => e
  p [e.class, e.message]
end
#==#
# ── block scoping: a block param is per-iteration, `for` shares one binding ──
procs = []
3.times { |i| procs << -> { i } }
p procs.map(&:call)
cs = []
for k in 0..2
  cs << -> { k }
end
p [cs.map(&:call), k]
1.times { x = 1 }
p defined?(x)
z = 5
[1].each { z = 9 }
p z
#==#
# ── explicit block-locals shadow instead of assigning the outer name ──
tmp = "outer"
[1, 2].each { |i; tmp| tmp = i * 100 }
p tmp
a = 1
[9].each { |a| }
p a
#==#
# ── Proc.new takes the block, like Kernel#proc ──
sq = Proc.new { |n| n * n }
p [sq.call(5), sq.class, sq.lambda?]
p [1, 2, 3].map { |n| Proc.new { n * 2 } }.map(&:call)
#==#
# ── redo re-runs the current block iteration without advancing the iterator ──
n = 0
[1, 2, 3].each do |x|
  n += 1
  redo if x == 2 && n < 5
  p [x, n]
end
p n
c = 0
a = [1, 2].map do |x|
  c += 1
  redo if c == 1
  x * 10
end
p [a, c]
c2 = 0
2.times { |x| c2 += 1; redo if c2 == 1 }
p c2
#==#
# ── redo keeps the block's locals: they are not rebound on the re-run ──
r = []
c = 0
[10].each do |x|
  y = (y || 0) + 1
  r << [x, y]
  c += 1
  redo if c < 3
end
p r
#==#
# ── redo in a while re-runs the body without re-testing the condition ──
i = 0
c = 0
while i < 3
  c += 1
  if c == 2
    i += 1
    redo
  end
  i += 1
end
p [i, c]
j = 0
d = 0
until j >= 2
  d += 1
  redo if d == 1
  j += 1
end
p [j, d]
#==#
# ── redo in a for, and through a begin nested in a loop or a block ──
c = 0
for x in 1..3
  c += 1
  redo if x == 2 && c < 5
end
p c
i = 0
n = 0
while i < 2
  begin
    n += 1
    redo if n == 1
  end
  i += 1
end
p [i, n]
m = 0
out = []
[1, 2].each do |v|
  begin
    m += 1
    redo if m == 1
  end
  out << [v, m]
end
p out
#==#
# ── redo runs a block's ensure once per attempt ──
log = []
c = 0
[1].each do |x|
  begin
    c += 1
    redo if c < 3
  ensure
    log << c
  end
end
p log
#==#
# ── `for` introduces no scope: body locals outlive the loop too ──
for i in 1..3
  sq = i * i
end
p [i, sq, defined?(sq)]
for j in []
  z = 1
end
p [j, z, defined?(z)]
#==#
# ── every closure a `for` body makes shares the one binding ──
ps = []
for i in 0..2
  t = i * 2
  ps << -> { [i, t] }
end
p ps.map(&:call)
p [i, t]
#==#
# ── for body locals leak out of nested control flow and nested loops ──
for i in 1..2
  if i == 2
    m = 9
  end
  while false
    w = 1
  end
  begin
    g = i
  end
  case i
  when 1 then c1 = 1
  end
end
p [m, defined?(w), w, g, c1]
for a in 1..2
  for b in 1..2
    k = a * b
  end
end
p [a, b, k]
#==#
# ── `for k, v in pairs` destructures into enclosing locals ──
for k, v in {a: 1, b: 2}
  s = "#{k}=#{v}"
end
p [k, v, s]
for x, y in [[1, 2], [3, 4]]
  t = x + y
end
p [x, y, t]
for p1, p2, p3 in [[1, 2]]
  q = 1
end
p [p1, p2, p3]
#==#
# ── Hash#each yields the whole [k, v] pair as ONE value (MRI each_pair_i) ──
h = {a: 1, b: 2}
got = []
h.each { |x| got << x }
p got
got2 = []
h.each_pair { |x| got2 << x }
p got2
p h.map { |x| x }
p h.collect { |x| x }
p h.each { |k, v| }.equal?(h)
#==#
# ── so does every Enumerable method Hash derives from `each` ──
h = {a: 1, b: 2}
p h.find { |x| x.is_a?(Array) }
p h.detect { |x| x[1] == 2 }
p h.count { |x| x.is_a?(Array) }
p h.sum(0) { |x| x[1] }
p h.flat_map { |x| x }
p h.filter_map { |x| x[0] }
p [h.any? { |x| x.is_a?(Array) }, h.all? { |x| x.size == 2 }, h.none? { |x| x.nil? }]
p h.take_while { |x| x.is_a?(Array) }
p h.drop_while { |x| x.is_a?(Array) }
p h.find_index { |x| x[1] == 2 }
#==#
# ── Hash's own methods still yield key and value separately ──
h = {a: 1, b: 2}
p h.select { |k, v| v > 1 }
p h.reject { |k, v| v > 1 }
p h.transform_values { |v| v * 10 }
p h.transform_keys { |k| k.to_s }
ks = []
h.each_key { |k| ks << k }
vs = []
h.each_value { |v| vs << v }
p [ks, vs]
p h.to_h { |k, v| [k.to_s, v * 2] }
p h.to_h
#==#
# ── Hash reaches the rest of Enumerable through its pair sequence ──
h = {a: 1, b: 2}
p [h.first, h.min, h.max, h.sort]
p h.take(1)
p h.drop(1)
p h.reverse_each.to_a
p h.zip([9, 8])
p h.tally
p h.uniq
p h.each_entry { |x| }.class
#==#
# ── Struct#each_pair yields one [member, value] pair, like Hash#each ──
SP = Struct.new(:a, :b)
s = SP.new(1, 2)
one = []
s.each_pair { |x| one << x }
p one
two = []
s.each_pair { |k, v| two << [k, v] }
p two
vals = []
s.each { |v| vals << v }
p vals
#==#
# ── Enumerator.new runs its block on a fiber: one `y <<` per `next` ──
log = []
e = Enumerator.new do |y|
  log << :a
  y << 1
  log << :b
  y << 2
  log << :c
end
p log
p e.next
p log
p e.next
p log
begin
  e.next
rescue StopIteration => x
  p [:stop, x.class]
end
p log
#==#
# ── a raise inside a generator surfaces at the `next` that reaches it ──
e = Enumerator.new do |y|
  y << 1
  y << 2
  raise "boom"
end
p e.next
p e.next
begin
  e.next
rescue => ex
  p [ex.class, ex.message]
end
g = Enumerator.new { |y| y << 1; raise ArgumentError, "bad" }
p g.next
begin
  g.next
rescue ArgumentError => ex
  p [ex.class, ex.message, ex.is_a?(StandardError)]
end
#==#
# ── an endless generator answers `next` instead of running forever ──
e = Enumerator.new do |y|
  i = 0
  loop { y << i; i += 1 }
end
p e.next
p e.next
p e.take(3)
p e.first(4)
p e.lazy.map { |x| x * 2 }.first(3)
p e.next
#==#
# ── peek does not advance; rewind restarts the block ──
e = Enumerator.new { |y| y << 1; y << 2 }
p e.peek
p e.next
p e.peek
p e.next
begin
  e.peek
rescue StopIteration
  p :stopped
end
e.rewind
p e.next
p e.to_a
#==#
# ── independent generators keep independent positions ──
a = Enumerator.new { |y| 3.times { |i| y << "a#{i}" } }
b = Enumerator.new { |y| 3.times { |i| y << "b#{i}" } }
p [a.next, b.next, a.next, b.next, a.next, b.next]
begin
  a.next
rescue StopIteration
  p :a_done
end
r = []
c = Enumerator.new { |y| y << 1; y << 2 }
loop { r << c.next }
p r
d = Enumerator.new { |y| y.yield(1, 2); y << 3 }
p [d.next, d.next]
#==#
# ── a wrong positional count raises ArgumentError before the body runs ──
def two(x, y) = [x, y]
begin
  two(1)
rescue ArgumentError => e
  p e.message
end
begin
  two(1, 2, 3)
rescue ArgumentError => e
  p e.message
end
def opt(x, y = 1) = [x, y]
begin
  opt
rescue ArgumentError => e
  p e.message
end
p opt(5)
def sp(x, *r) = [x, r]
begin
  sp
rescue ArgumentError => e
  p e.message
end
p sp(1, 2, 3)
def mid(x, y = 1, z = 2, *r, w) = [x, y, z, r, w]
begin
  mid(1)
rescue ArgumentError => e
  p e.message
end
#==#
# ── unknown and missing keywords raise, and name every offender ──
def kw(x:, y: 1) = [x, y]
begin
  kw(x: 1, z: 2)
rescue ArgumentError => e
  p e.message
end
begin
  kw(x: 1, z: 2, w: 3)
rescue ArgumentError => e
  p e.message
end
begin
  kw
rescue ArgumentError => e
  p e.message
end
def kw2(x:, y:) = [x, y]
begin
  kw2
rescue ArgumentError => e
  p e.message
end
def poskw(a, x:) = [a, x]
begin
  poskw(x: 1)
rescue ArgumentError => e
  p e.message
end
begin
  poskw(1, 2, x: 1)
rescue ArgumentError => e
  p e.message
end
def anykw(**o) = o
p anykw(a: 1, b: 2)
p kw(x: 1)
p poskw(1, x: 2)
#==#
# ── singleton_methods lists what is defined on the object alone ──
o = Object.new
def o.m = 1
def o.n = 2
p o.singleton_methods.sort
o2 = Object.new
o2.define_singleton_method(:k) { 3 }
p [o2.singleton_methods.sort, o2.k]
class SingHost
  def self.cm = 1
  def im = 2
end
p SingHost.singleton_methods.sort
p SingHost.new.singleton_methods
p 1.singleton_methods
#==#
# --- lambda arity: strict, unlike a block ---
begin
  ->(x, y) { [x, y] }.call(1)
rescue ArgumentError => e
  p e.message
end
#==#
begin
  ->(x, y) { [x, y] }.call(1, 2, 3)
rescue ArgumentError => e
  p e.message
end
#==#
begin
  ->(x, y = 5) { [x, y] }.call
rescue ArgumentError => e
  p e.message
end
#==#
p ->(x, y = 5) { [x, y] }.call(1)
#==#
begin
  ->(x, *r) { [x, r] }.call
rescue ArgumentError => e
  p e.message
end
#==#
p ->(x, *r) { [x, r] }.call(1, 2, 3)
#==#
begin
  ->(k:) { k }.call
rescue ArgumentError => e
  p e.message
end
#==#
begin
  ->(k:) { k }.call(k: 1, j: 2)
rescue ArgumentError => e
  p e.message
end
#==#
p ->(k:, j: 7) { [k, j] }.call(k: 1)
#==#
p ->(x, **o) { [x, o] }.call(1, z: 3)
#==#
begin
  lambda { |x, y| [x, y] }.call(1)
rescue ArgumentError => e
  p e.message
end
#==#
# A plain proc stays lenient on both sides.
p [proc { |x, y| [x, y] }.call(1), proc { |x, y| [x, y] }.call(1, 2, 3)]
#==#
# A lambda does NOT auto-splat a single array argument; a block does.
begin
  [[1, 2]].map(&->(x, y) { x + y })
rescue ArgumentError => e
  p e.message
end
#==#
p [[1, 2]].map { |x, y| x + y }
#==#
p [->() {}.arity, ->(x) {}.arity, ->(x, y) {}.arity, ->(x, y = 1) {}.arity]
#==#
p [->(*a) {}.arity, ->(x, *a) {}.arity, ->(*a, z) {}.arity]
#==#
p [->(k:) {}.arity, ->(k:, j:) {}.arity, ->(x, k:) {}.arity, ->(k: 1) {}.arity, ->(x, k: 1) {}.arity]
#==#
p [->(**o) {}.arity, ->(x, **o) {}.arity, ->(&b) {}.arity, ->(x, &b) {}.arity]
#==#
p [proc {}.arity, proc { |x| }.arity, proc { |x, y = 1| }.arity, proc { |*a| }.arity, proc { |k: 1| }.arity]
#==#
p [->(x, y) {}.lambda?, proc { |x, y| }.lambda?, lambda { |x, y| }.lambda?]
#==#
p ->(x, y) { x + y }.curry[2][3]
#==#
begin
  ->(x, y) { x + y }.curry.call(1, 2, 3)
rescue ArgumentError => e
  p e.message
end
#==#
f = ->(x) { x * 2 } >> ->(y) { y + 1 }
p [f.call(3), f.lambda?]
#==#
# A lambda's `&blk` captures the block `call` was given.
p ->(&b) { b.call(4) }.call { |v| v * 2 }
#==#
# `->(x; t)` block-locals: `t` is a fresh nil local, not a parameter.
p ->(x; t) { [x, t] }.call(1)
#==#
p ->(x; t) { }.arity
#==#
# `Proc#===` calls the proc, so a lambda works as a `case` guard.
p [(->(x) { x > 2 } === 3), (case 5 when ->(x) { x > 2 } then :big else :small end)]
#==#
# `define_method` bodies get method (strict) arity, from a block or a lambda.
class DMArity
  define_method(:g) { |x, y| [x, y] }
end
begin
  DMArity.new.g(1)
rescue ArgumentError => e
  p e.message
end
#==#
class DMArity2
  define_method(:g, ->(x, y) { [x, y] })
end
begin
  DMArity2.new.g(1)
rescue ArgumentError => e
  p e.message
end
#==#
class DMArity3
  define_method(:g) { |x, y| [x, y] }
end
p [DMArity3.new.g(1, 2), DMArity3.new.method(:g).arity, DMArity3.instance_method(:g).arity]
#==#
# A `Method` is a lambda: strict arity, `to_proc`, `curry`, and real `arity`.
def marity(x, y) = [x, y]
begin
  method(:marity).call(1)
rescue ArgumentError => e
  p e.message
end
#==#
def marity2(x, y) = [x, y]
p [method(:marity2).arity, method(:marity2).to_proc.lambda?, method(:marity2).to_proc.call(1, 2)]
#==#
def marity3(x, y) = [x, y]
p method(:marity3).curry[1][2]
#==#
def m_shapes0; end
def m_shapes1(x); end
def m_shapes2(x, y = 1); end
def m_shapes3(*a); end
def m_shapes4(x, *a); end
p [method(:m_shapes0).arity, method(:m_shapes1).arity, method(:m_shapes2).arity, method(:m_shapes3).arity, method(:m_shapes4).arity]
#==#
def m_kwshapes1(k:); end
def m_kwshapes2(x, k:); end
def m_kwshapes3(k: 1); end
def m_kwshapes4(**o); end
def m_kwshapes5(&b); end
p [method(:m_kwshapes1).arity, method(:m_kwshapes2).arity, method(:m_kwshapes3).arity, method(:m_kwshapes4).arity, method(:m_kwshapes5).arity]
#==#
class UMArity
  def self.s(x) = x
  def g(a, b) = [a, b]
end
p [UMArity.method(:s).arity, UMArity.instance_method(:g).arity, UMArity.instance_method(:g).bind_call(UMArity.new, 1, 2)]
#==#
# A Hash hands `map`/`find` two values to a fixed-arity-above-one block, and the
# packed pair to anything else — MRI's `rb_block_pair_yield_optimizable`.
p [{ a: 1 }.map(&->(k, v) { [k, v] }), { a: 1 }.map(&->(kv) { kv }), { a: 1 }.map(&:first)]
#==#
p [{ a: 1, b: 2 }.find(&->(k, v) { v == 2 }), { a: 1, b: 2 }.map { |k, v| [k, v] }]
#==#
# --- Enumerator shape: the grouping methods answer an Enumerator ---
p [[1, 2, 3].each_slice(2).class, [1, 2, 3].each_cons(2).class]
#==#
p [[1, 2, 4, 5].chunk_while { |a, b| b == a + 1 }.class, [1, 2, 4, 5].slice_when { |a, b| b > a + 1 }.class, [1, 1, 2].chunk { |x| x }.class]
#==#
p [[1, 2, 4, 5].chunk_while { |a, b| b == a + 1 }.to_a, [1, 2, 4, 5].slice_when { |a, b| b > a + 1 }.to_a]
#==#
p [1, 1, 2, 3, 3].chunk { |x| x.odd? }.to_a
#==#
p({ a: 1, b: 2 }.chunk_while { |x, y| true }.to_a)
#==#
begin
  [1, 2, 3].chunk_while
rescue ArgumentError => e
  p e.message
end
#==#
begin
  [1, 2, 3].slice_when
rescue ArgumentError => e
  p e.message
end
#==#
p [[1, 2, 3].each_slice(2).next, [1, 2, 3].each_cons(2).next, [1, 2, 3].each_slice(2).size]
#==#
p [1, 2, 4].chunk_while { |a, b| b == a + 1 }.map(&:size)
#==#
# --- laziness: a block-less enumerator method over an INFINITE source ---
e = Enumerator.new { |y| i = 0; loop { y << i; i += 1 } }
p [e.first(3), e.take(2)]
#==#
e = Enumerator.new { |y| i = 0; loop { y << i; i += 1 } }
p e.each_slice(2).first(2)
#==#
e = Enumerator.new { |y| i = 0; loop { y << i; i += 1 } }
p e.each_cons(2).first(2)
#==#
e = Enumerator.new { |y| i = 0; loop { y << i; i += 1 } }
p [e.each_with_index.first(2), e.with_index.first(2)]
#==#
e = Enumerator.new { |y| i = 0; loop { y << i; i += 1 } }
p [e.map.first(2), e.select.first(2), e.each_entry.first(2)]
#==#
e = Enumerator.new { |y| i = 0; loop { y << i; i += 1 } }
p e.each_with_object([]).first(2)
#==#
c = [1, 2].cycle
p [c.map.first(3), c.each_slice(3).first(2), c.each_with_index.first(3)]
#==#
p [(1..).each_slice(2).first(2), (1..).each_cons(2).first(2)]
#==#
p [(1..).map.first(2), (1..).select.first(2), (1..).each_entry.first(2), (1..).to_enum.first(2)]
#==#
p [(1..).each_with_index.first(2), (1..).each_with_object([]).first(2)]
#==#
p [(1..Float::INFINITY).each_slice(2).first(2), (1..Float::INFINITY).each_slice(2).class]
#==#
# A finite generator still ends where it ends.
g = Enumerator.new { |y| y << 1; y << 2; y << 3 }
p [g.each_slice(2).to_a, g.each_cons(2).to_a, g.each_with_index.to_a]
#==#
# --- Data.define is strict about its members ---
DPoint = Data.define(:x, :y)
begin
  DPoint.new(1)
rescue ArgumentError => e
  p e.class
end
#==#
DPoint2 = Data.define(:x, :y)
begin
  DPoint2.new(1, 2, 3)
rescue ArgumentError => e
  p e.class
end
#==#
DPoint3 = Data.define(:x, :y)
begin
  DPoint3.new(x: 1, z: 2)
rescue ArgumentError => e
  p e.class
end
#==#
DPoint4 = Data.define(:x, :y)
p [DPoint4.new(1, 2).to_h, DPoint4.new(x: 3, y: 4).to_h, DPoint4.new(1, 2).with(y: 9).to_h]
#==#
DPoint5 = Data.define(:x, :y)
p [DPoint5.new(1, 2) == DPoint5.new(1, 2), DPoint5.new(1, 2).hash == DPoint5.new(1, 2).hash]
#==#
# A Struct is a value key too.
SPair = Struct.new(:a, :b)
h = { SPair.new(1, 2) => :hit }
p [h[SPair.new(1, 2)], SPair.new(1, 2).hash == SPair.new(1, 2).hash]
#==#
# --- freeze / clone ---
s = "abc".freeze
p [s.frozen?, s.dup.frozen?, s.clone.frozen?, s.clone(freeze: false).frozen?]
#==#
a = [1, 2].freeze
begin
  a << 3
rescue => e
  p e.class
end
#==#
# --- introspection: the private-by-definition hooks stay out ---
class IntroHost
  def initialize; @x = 1; end
  def m(z) = z
end
p [IntroHost.instance_methods(false).sort, IntroHost.new.public_methods(false).sort]
#==#
class IntroHost2
  def initialize; @x = 1; @y = "s"; end
end
p [IntroHost2.new.instance_variables.sort, IntroHost2.new.instance_variable_get(:@x)]
#==#
# --- Complex: exact division, negation, and MRI's inspect shape ---
p [Complex(1, 2) / Complex(3, 4), Complex(4, 2) / 2, Complex(1, 2) / Complex(1, 0)]
#==#
p [Complex(1.5, 2.5) * Complex(2, 0), Complex(1.5, 2.5) / Complex(2, 0), Complex(1.5, 2.5) + Complex(2, 0)]
#==#
p [-Complex(1, 2), (3 + -2i), Complex(-3, -4) / Complex(4, 4)]
#==#
p [Complex(1, 2).zero?, Complex(0, 0).zero?, Complex(1, 2).nonzero?]
#==#
# --- String codepoints ---
p ["日本語".codepoints, "héllo".codepoints.size, "héllo".each_codepoint.to_a.size]
#==#
# --- break out of a block is the value of the call the LITERAL was written on ---
p [[1, 2, 3].find { break 99 }, [1, 2, 3].sort_by { break 7 }, [1, 2, 3].sum { break 5 }]
#==#
p [[1, 2, 3].each_with_index { |x, i| break [x, i] if i == 1 }, [1, 2, 3, 4].each_slice(2) { break :s }]
#==#
p [{a: 1, b: 2}.each { break :h }, {a: 1, b: 2}.each_key { break :k }, {a: 1}.transform_values { break :t }]
#==#
p ["abc".each_char { break :c }, "a\nb".each_line { break :l }, (1..5).each_with_index { break :r }]
#==#
p [[1, 2, 3].each_with_object([]) { |x, a| break :o }, [1, 2, 3].take_while { break :w }, [1, 2].zip([3, 4]) { break :z }]
#==#
# `break` crossing a user-defined `yield` ends the method and is its call's value.
def brk_yielder; yield 1; :after; end
p [(brk_yielder { break :broke }), (brk_yielder { :body })]
#==#
# A forwarded `&blk` is NOT the break target — the literal's call site is.
def brk_fwd(&b); r = [1, 2].each(&b); $stdout.print "reached "; r; end
p(brk_fwd { break 7 })
#==#
# Nested two deep: the inner call owns the inner break.
def brk_nest; [1, 2].each { |a| [3, 4].each { |b| break 8 } }; end
p [brk_nest, [1, 2].map { |a| [3, 4].each { break 9 } }]
#==#
# `it` is the implicit single block parameter; a real local named `it` wins.
p [[1, 2].map { it * 3 }, [[1, 2]].map { it }, {a: 1}.map { it }]
#==#
it = 5
p [[1, 2].map { it }, [1, 2].map { _1 * 2 }, [1, 2].each_with_index.map { _1 + _2 }]
#==#
# `reject!` answers nil when it removed nothing; `delete_if` always answers self.
p [[1, 2].reject! { false }, [1, 2].reject! { |x| x == 1 }, [1, 2].delete_if { false }]
#==#
# each_with_index yields TWO values: a one-parameter block binds only the first.
p [[10, 20].each_with_index.map { |x| x }, [10, 20].each_with_index.map { |x, i| [x, i] }, [10, 20].each_with_index.to_a]
#==#
# A built-in's arity is what MRI DECLARES for it: the count when every parameter
# is required, and -(required+1) once anything is optional or variadic.
p [3.method(:*).arity, 3.method(:divmod).arity, 3.method(:times).arity, 3.method(:round).arity, [1, 2].method(:push).arity]
#==#
# `#owner` names the module that DEFINES the method, not the receiver's class.
p [3.method(:between?).owner, 3.method(:puts).owner, [1, 2].method(:each_slice).owner, [1, 2].method(:map).owner, {a: 1}.method(:map).owner]
#==#
# A built-in's parameters have no written names, so MRI reports one-element entries.
p [3.method(:+).parameters, 3.method(:round).parameters, [1, 2].method(:each_slice).parameters]
#==#
# A class receiver resolves class methods; the owner is the singleton class.
p [Integer.method(:sqrt).arity, Integer.method(:sqrt).owner.to_s, Math.method(:hypot).arity, Math.method(:hypot).owner.to_s, Integer.method(:name).owner.to_s]
#==#
# An UnboundMethod looks its name up as an INSTANCE method of the class it holds.
p [3.method(:to_s).unbind.owner, Integer.instance_method(:to_s).owner, Integer.method(:to_s).owner, Array.instance_method(:each).arity]
#==#
# A written method reports its own shape, with the module it was defined in.
class ArOwner
  def m(a, b = 1, *c, d:, e: 2, **f, &g); end
end
module ArMod
  def mm(a); end
end
class ArInc
  include ArMod
end
p [ArOwner.new.method(:m).arity, ArOwner.new.method(:m).parameters, ArOwner.new.method(:m).owner, ArInc.new.method(:mm).owner]
#==#
# A subclass of a built-in inherits the built-in's owners.
class ArSub < Array
end
p [ArSub.new.method(:each).owner, ArSub.new.method(:size).arity, ArSub.new.method(:frozen?).owner, ArSub.new.method(:each_slice).owner]
#==#
# A `define_method` body reports the block's shape, checked strictly.
class ArDm
  define_method(:d) { |x, y = 1| }
  define_method(:e) { || }
end
p [ArDm.new.method(:d).arity, ArDm.new.method(:d).parameters, ArDm.new.method(:d).owner, ArDm.new.method(:e).arity]
#==#
# `|| ` is an EMPTY block parameter list, not the or-operator.
p [proc { || 1 }.call, proc { || }.arity, [1, 2].map { || 5 }]
#==#
# `curry` gathers exactly as many arguments as the method's arity.
p [3.method(:+).curry[4], 3.method(:gcd).curry[6], 3.method(:+).to_proc.arity]
#==#
# An included module's methods are owned by the module, whichever way it came in.
class ArCmp
  include Comparable
  def <=>(o) = 0
end
class ArEnum
  include Enumerable
  def each; yield 1; end
end
p [ArCmp.new.method(:between?).owner, ArCmp.new.method(:between?).arity, ArEnum.new.method(:sort_by).owner, ArEnum.new.method(:first).arity]
#==#
# A source that yields TWO values per iteration reshapes the block argument and
# the collected element INDEPENDENTLY: the block binds the first value, the
# element kept is still the packed pair.
e = [10, 20].each_with_index
p [e.take_while { |x| x == 10 }, e.count { |x| x.is_a?(Array) }, e.find_index { |x| x.is_a?(Array) }]
#==#
e = [10, 20].each_with_index
p [e.any? { |x| x.is_a?(Array) }, e.all? { |x| x.is_a?(Array) }, e.none? { |x| x.is_a?(Array) }, e.one? { |x| x == 10 }]
#==#
# The consumers whose block sees the PACKED pair — the other half of the split.
e = [10, 20].each_with_index
p [e.select { |x| x.is_a?(Array) }, e.drop_while { |x| x == 10 }, e.find { |x| x == 20 }, e.sort_by { |x| -x[0] }]
#==#
# Ruby's own binding rules do the reshaping, so a splat collects both values.
e = [10, 20].each_with_index
p [e.map { |*a| a }, e.map { |x| x }, e.map { |x, i| [i, x] }, e.take_while { |*a| a[0] == 10 }]
#==#
# `y.yield a, b` yields two values; `y << [a, b]` yields one that is an array.
two = Enumerator.new { |y| y.yield 1, 2; y.yield 3, 4 }
one = Enumerator.new { |y| y << [1, 2]; y << [3, 4] }
p [two.take_while { |a| a < 3 }, two.map { |a| a }, one.take_while { |a| a[0] < 3 }, one.map { |a| a }]
#==#
# Block-less `each_with_object` is an Enumerator of `[elem, memo]` pairs.
p [[10, 20].each_with_object([]).to_a, [10, 20].each_with_object([]).map { |x| x }]
#==#
# An Enumerator answers the object it iterates, which its buffer cannot
# reconstruct — `each_cons` windows overlap.
p [[1, 2, 3, 4].each_slice(2).each { |x| x }, [1, 2, 3].each_cons(2).each { |x| x }, [10, 20].each_with_index.each { |x| x }]
#==#
p [[1, 2, 3, 4].each_slice(2).inspect, [1, 2, 3].each_cons(2).inspect, [10, 20].each_with_index.inspect, [10, 20].each_with_object([]).inspect]
#==#
# `.lazy` over a source that is not an Array: a Hash, an Enumerator and a
# multi-yield Enumerator all have to feed the pipeline.
h = {a: 1, b: 2}
p [h.lazy.map { |k, v| [k, v] }.to_a, h.lazy.select { |k, v| v < 2 }.to_a, h.lazy.take_while { |pair| pair[1] < 2 }.to_a]
#==#
# The LAZY split is not the eager one: lazy `drop_while` sees the first value,
# eager `drop_while` sees the pair.
e = [10, 20].each_with_index
p [e.lazy.map { |x| x }.to_a, e.lazy.take_while { |x| x == 10 }.to_a, e.lazy.drop_while { |x| x == 10 }.to_a, e.lazy.select { |x| x.is_a?(Array) }.to_a]
#==#
# `each_entry` is the one that always packs, and answers the enumerator.
e = [10, 20].each_with_index
got = []
r = e.each_entry { |x| got << x }
p [got, r.inspect]
#==#
# A `break` in a block a lazy pipeline STORED has no call left to break out of —
# the `.map` it was written on returned the moment it was written.
r = begin
  [1, 2].lazy.map { break 7 }.to_a
rescue LocalJumpError => e
  e.message
end
r2 = begin
  [1, 2].lazy.select { break }.first(1)
rescue LocalJumpError => e
  e.message
end
p [r, r2, [1, 2].map { break 7 }]
#==#
# A lazy pipeline inspects as one wrapper per stage around the object `.lazy`
# was called on.
p [[1, 2].lazy.inspect, [1, 2].lazy.map { }.inspect, [1, 2].lazy.map { }.select { }.inspect]
#==#
p [[1, 2].lazy.take(2).inspect, [1, 2].lazy.drop(1).inspect, [1, 2].lazy.zip([3, 4]).inspect, {a: 1}.lazy.inspect]
#==#
# An Enumerator names the object it iterates, whatever kind of receiver it was.
p [(1..3).each_with_index.inspect, (1..3).each_slice(2).inspect, [1, 2].each.map.inspect, [1, 2].reverse_each.inspect]
#==#
p [(1..3).each_with_index.each { |x| x }, (1..3).each_with_index.lazy.map { |x| x }.to_a, [1, 2].each.map { |x| x * 2 }]
#==#
# `method` on a name nothing defines raises NameError rather than handing back a
# Method object that only fails when called. The message names the class the
# lookup ran against, and `NameError#name` is the missing name.
def miss
  yield
rescue NameError => e
  [e.class, e.message, e.name]
end
p miss { 1.method(:no_such) }
p miss { "s".method(:no_such) }
p miss { Object.new.method(:no_such) }
p miss { String.method(:no_such) }
p miss { String.instance_method(:no_such) }
#==#
# A class receiver's bound `method` names a CLASS method: the instance-side
# surface must not answer it, but a top-level `def` (private on Object) does.
def helper_for_parity_probe; end
class MethodProbe; def inst; end; def self.klass; end; end
def miss2
  yield.class
rescue NameError
  :NameError
end
p [miss2 { MethodProbe.method(:klass) }, miss2 { MethodProbe.method(:inst) },
   miss2 { MethodProbe.method(:helper_for_parity_probe) },
   miss2 { MethodProbe.instance_method(:inst) }, miss2 { String.method(:upcase) },
   miss2 { String.instance_method(:upcase) }]
#==#
# Every way a method can come to exist still answers `method` — a per-object
# singleton, an alias whose target is a built-in, an attr accessor, a Struct
# member, and a name only `respond_to_missing?` claims.
class Aliased < Hash; alias_method :as_hash, :to_h; attr_accessor :tag; end
Pointy = Struct.new(:x)
class Ghosted
  def respond_to_missing?(n, _p = false) = n == :ghost
  def method_missing(n, *a) = n == :ghost ? :spooked : super
end
solo = Object.new
def solo.only_mine; end
solo.define_singleton_method(:also_mine) { }
p [solo.method(:only_mine).class, solo.method(:also_mine).class,
   Aliased.new.method(:as_hash).class, Aliased.new.method(:tag).class,
   Aliased.new.method(:tag=).class, Pointy.new(1).method(:x).class,
   Ghosted.new.method(:ghost).call]
#==#
# A `method_missing` WITHOUT `respond_to_missing?` does not make the name exist.
class OnlyMissing; def method_missing(n, *a) = :anything; end
begin
  OnlyMissing.new.method(:whatever)
rescue NameError => e
  p e.message
end
#==#
# An UnboundMethod is its own class, not a Method: it has `bind`/`bind_call` and
# no `receiver`, and it describes the class it was looked up on.
class Bindable; def takes(a, b = 1) = [a, b]; end
um = Bindable.instance_method(:takes)
recv = begin
  um.receiver
rescue NoMethodError => e
  e.message
end
p [um.class, um.name, um.arity, um.owner, um.parameters, recv,
   um.bind(Bindable.new).call(3), um.bind_call(Bindable.new, 4, 5),
   um.is_a?(UnboundMethod), um.is_a?(Method),
   Bindable.new.method(:takes).unbind.class]
#==#
# A `define_method` body's `**rest` keeps its NAME. The parser desugars the
# collector into a synthetic capture param, so only the recorded arity can say
# what it was written as.
kls = Class.new do
  define_method(:m) { |a, *b, **rest, &blk| }
  define_method(:n) { |a, b = 1, *c, d:, e: 2, **opts, &bl| }
  define_method(:plain) { |x| }
end
p kls.instance_method(:m).parameters
p kls.instance_method(:n).parameters
p kls.instance_method(:plain).parameters
p [kls.instance_method(:m).arity, kls.instance_method(:n).arity]
#==#
# `Hash#each_with_index` without a block is an Enumerator, exactly as the Array
# one is — not the bare Array of pairs.
h = {a: 1, b: 2}
p h.each_with_index.class
p h.each_with_index.to_a
p h.each_with_index.next
p h.each_with_index.inspect
p h.each_with_index.map { |kv, i| [kv, i] }
#==#
# `Enumerator#each` on a generator answers what the generator BODY evaluated to,
# not the enumerator. `y << v` answers the yielder, so a body ending in a push
# reports one.
p (Enumerator.new { |y| y << 1; y << 2 }.each { |x| x }).class
p (Enumerator.new { |y| y << 1; 42 }.each { |x| x })
p (Enumerator.new { |y| y << 1 }.each { |x| x }).equal?(nil)
p [1, 2].each.each { |x| x }
p [1, 2, 3].each_slice(2).each { |x| x }
#==#
# `private def m` / `protected def m` / `module_function def m` define the method
# ON THE CLASS. Left to the runtime class body the `def` landed in the top-level
# method table instead, making it callable as a bare name from anywhere.
class Visible
  def open_one = 1
  private def shut = 2
  protected def guarded = 3
  public def opened = 4
end
module Functional; module_function def helper = 5; end
class Bystander; end
leaked = begin
  Bystander.new.method(:shut)
rescue NameError
  :NameError
end
p [Visible.new.send(:shut), Visible.new.send(:guarded), Visible.new.opened,
   Visible.new.open_one, Functional.helper, leaked,
   Visible.instance_method(:shut).name]
#==#
# A `Struct.new` class keeps `Struct` (and the `Enumerable` it mixes in) in its
# ancestry; a `Data.define` class keeps `Data` and does NOT get Enumerable.
Trio = Struct.new(:a, :b)
Duo = Data.define(:a)
p Trio.ancestors
p Duo.ancestors
p [Trio.new(1, 2).is_a?(Struct), Trio.new(1, 2).is_a?(Enumerable),
   Duo.new(a: 1).is_a?(Data), Duo.new(a: 1).is_a?(Enumerable)]
p [Trio.members, Trio.new(1, 2).map { |v| v }, Duo.members]
#==#
# `yield` starts a paren-less command argument: `p yield` passes the yielded
# value. Excluded from the argument-start set, the argument was dropped and the
# call printed nothing at all.
def shows = p yield
def prints = puts yield
def two = p yield, 1
def forwards(x) = x
def hands_on = forwards yield
shows { 42 }
prints { "hi" }
two { 7 }
p hands_on { 5 }
#==#
# The required argument of `each_with_object` is checked rather than indexed, and
# an argument-less `index`/`rindex` is an Enumerator — both crashed the process.
def arity_err
  yield
rescue ArgumentError => e
  e.message
end
p arity_err { [1, 2].each_with_object }
p arity_err { {a: 1}.each_with_object }
p arity_err { [1, 2].include? }
p [[1, 2, 3].index.class, [1, 2, 3].index.to_a, [1, 2, 3].rindex.class,
   [1, 2, 3].find_index.to_a, [1, 2, 3].index(2), [1, 2, 3].rindex(2)]
#==#
# A Hash key is looked up by `hash`/`eql?`, and five kinds of value had no
# structural key at all — they fell back to their heap-object index, so every
# lookup missed and `keys` printed the raw handle (`"Obj(70)"`). A Hash and a
# Set key by their entries (order-independently, so `{a: 1, b: 2}` and
# `{b: 2, a: 1}` are one key), and a BigInt/Rational/Complex keys by value while
# staying a distinct class from an equal Integer. `0.0` and `-0.0` are one key.
require "set"
h = {}
h[{a: 1}] = :hash
h[Set[1, 2]] = :set
h[2**64] = :big
h[Rational(1, 2)] = :rat
h[Complex(1, 2)] = :cpx
p [h[{a: 1}], h[Set[2, 1]], h[2**64], h[Rational(1, 2)], h[Complex(1, 2)]]
p h.keys
p [{a: 1, b: 2}.hash == {b: 2, a: 1}.hash, {a: 1}.hash == {a: 1.0}.hash]
p [Set[1, 2].hash == Set[2, 1].hash, (2**64).hash == (2**64).hash]
p [{0.0 => :z}[-0.0], {-0.0 => :z}[0.0], {1 => :i, 1.0 => :f}.size]
p [{a: 1}, {a: 1}, {a: 2}].uniq.size
s = Set.new
s << {a: 1}
s << {a: 1}
p s.size
p({[1, {b: 2}] => :nested}[[1, {b: 2}]])
#==#
# Ruby has two equalities and they disagree: `==` coerces across the numeric
# classes, `eql?` does not — and `eql?` is the one `uniq`, the Array set
# operators and every `Set` predicate are defined in terms of. The rule is
# recursive, so a container is `eql?` only when its elements are. Each line
# pairs the strict answer with the loose one so neither equality can serve both.
require "set"
p [1.eql?(1), 1.eql?(1.0), 1.eql?(1r), 1 == 1.0]
p [[1].eql?([1]), [1].eql?([1.0]), [1] == [1.0]]
p [[[1]].eql?([[1.0]]), [1, [2, [3]]].eql?([1, [2, [3.0]]])]
p [{a: 1}.eql?({a: 1}), {a: 1}.eql?({a: 1.0}), {a: 1} == {a: 1.0}]
p [{1 => :x}.eql?({1.0 => :x}), Complex(1, 2).eql?(Complex(1.0, 2))]
p [[1, 1.0, 1].uniq, [1, 2, 1.0].uniq { |x| x }]
p [[1] | [1.0], [1, 2] & [1.0], [1, 1.0] - [1], [1].difference([1.0])]
p [[1].intersect?([1.0]), [1].intersect?([1])]
p [(Set[1] & Set[1.0]).to_a, (Set[1] - Set[1.0]).to_a, (Set[1] ^ Set[1.0]).to_a]
p [Set[1].subset?(Set[1.0]), Set[1].superset?(Set[1.0]), Set[1] <= Set[1, 2]]
p [Set[1].disjoint?(Set[1.0]), Set[1].intersect?(Set[1.0])]
p [Set[1, 2].proper_subset?(Set[1.0, 2, 3]), Set[1, 2] < Set[1, 2, 3]]
p [[1] - [1.0], (Set[1] - Set[1.0]).to_a]
Pair = Struct.new(:a)
Rec = Data.define(:a)
p [Pair.new(1).eql?(Pair.new(1)), Pair.new(1).eql?(Pair.new(1.0)),
   Pair.new(1) == Pair.new(1.0)]
p [Rec.new(a: 1).eql?(Rec.new(a: 1)), Rec.new(a: 1).eql?(Rec.new(a: 1.0))]
# The `==`-defined scanning lookups must NOT pick up the strictness.
p [[1].include?(1.0), [1].index(1.0), [1, 1.0].count(1), [1].delete(1.0)]
p [{a: 1}.value?(1.0), [[1, :x]].assoc(1.0), [[:x, 1]].rassoc(1.0)]
#==#
# A `module` and a superclass-less `class` are indistinguishable in the compiled
# ClassDef unless the opening keyword is recorded, so every module reported
# itself as a Class: `M.class` was `Class`, `M.is_a?(Class)` was true, and
# `M.ancestors` carried a class's `Object`/`Kernel`/`BasicObject` tail.
module Only; end
module Mixed; include Comparable; end
module Reopened; end
module Reopened; def m; end; end
class Plain; end
class Sub < Plain; end
p Only.class, Plain.class, Sub.class
p Mixed.class, Reopened.class
p Only.is_a?(Module), Only.is_a?(Class), Plain.is_a?(Module), Plain.is_a?(Class)
p Only.instance_of?(Module), Plain.instance_of?(Class)
p Module.new.class, Class.new.class
p Comparable.class, Enumerable.class, Kernel.class, Math.class
p Module.class, Class.class, Object.class
p Only.ancestors, Mixed.ancestors, Sub.ancestors
module Outer
  module Inner; end
  class Nested; end
end
p Outer.class, Outer::Inner.class, Outer::Nested.class
#==#
# The receiver word in a NoMethodError/NameError is `module` for a module and
# `class` for a class; every module said `class`. `Module#superclass` does not
# exist at all — it answered `Object` instead of raising.
module NoSuper; end
class HasSuper; end
def msg
  yield
rescue NoMethodError, NameError => e
  [e.class, e.message]
end
p msg { NoSuper.nope }
p msg { HasSuper.nope }
p msg { NoSuper.superclass }
p msg { HasSuper.superclass }
p msg { NoSuper.instance_method(:nope) }
p msg { HasSuper.instance_method(:nope) }
#==#
# Visibility was not modeled at all: `private`/`protected` were inert, so an
# explicit-receiver call reached a private method, `instance_methods` listed it,
# and `private_instance_methods` listed everything.
class Vis
  def initialize(n) = @n = n
  def bigger?(o) = value > o.value
  def via_self = self.secret
  def implicit = secret
  protected
  def value = @n
  private
  def secret = "s#{@n}"
end
def caught
  yield
rescue NoMethodError => e
  e.message
end
a = Vis.new(2)
b = Vis.new(1)
p a.bigger?(b), a.via_self, a.implicit
p caught { a.value }, caught { a.secret }
p a.send(:secret), a.respond_to?(:secret), a.respond_to?(:secret, true)
p Vis.instance_methods(false).sort
p Vis.public_instance_methods(false).sort
p Vis.protected_instance_methods(false).sort
p Vis.private_instance_methods(false).sort
p Vis.method_defined?(:secret), Vis.private_method_defined?(:secret)
p Vis.method_defined?(:value), Vis.protected_method_defined?(:value)
class Heir < Vis
  def peek(o) = o.value
end
class Alien
  def snoop(o) = o.value
end
p Heir.new(5).peek(a)
p caught { Alien.new.snoop(a) }
#==#
# The visibility modifier applies to `attr_*`, `define_method` and a later
# `private :name`, not only to a following `def`; `initialize` and the other
# hook methods are private however they were declared.
class Attrs
  private
  attr_accessor :x
  define_method(:dm) { 1 }
  public
  def show = [x, dm]
  def setx(v) = self.x = v
end
class Named
  def m = 1
  def n = 2
  private :m
end
class Hook
  def initialize = @v = 1
end
def caught
  yield
rescue NoMethodError => e
  e.message
end
a = Attrs.new
a.setx(3)
p a.show, caught { a.x }, caught { a.dm }
p Attrs.instance_methods(false).sort, Attrs.private_instance_methods(false).sort
p caught { Named.new.m }, Named.new.send(:m), Named.new.n
p Named.instance_methods(false).sort, Named.private_instance_methods(false).sort
h = Hook.new
p caught { h.initialize }
p h.respond_to?(:initialize), h.respond_to?(:initialize, true)
p Hook.instance_methods(false), Hook.private_instance_methods(false)
module MF
  def helper = 1
  module_function :helper
end
p MF.helper, MF.private_instance_methods(false)
#==#
# A visibility directive sent to the class at run time — `Klass.send(:private,
# :m)` and `class_eval { private :m }` — writes the same per-entry map the
# class-body compiler fills, so both are enforced.
class Sent
  def m = 1
end
Sent.send(:private, :m)
class Evaled
  def m = 1
end
Evaled.class_eval { private :m }
def caught
  yield
rescue NoMethodError => e
  e.message
end
p caught { Sent.new.m }, Sent.private_instance_methods(false), Sent.new.send(:m)
p caught { Evaled.new.m }, Evaled.private_instance_methods(false)
Sent.send(:public, :m)
p Sent.new.m, Sent.private_instance_methods(false)
# Comparison ACROSS the numeric classes. Ruby's `Integer == Float` is EXACT —
# it converts the FLOAT to an integer, never the other way — so `(10**23)`
# and `1e23` are NOT equal even though `(10**23).to_f == 1e23`. Every arm here
# demanded both sides convert to its own type and answered false/nil otherwise.
big = 2**64
p [big == big.to_f, big.to_f == big, big != big.to_f, (big + 1) == big.to_f]
p [(10**23) == 1e23, (10**23).to_f == 1e23, 10**20 == 1e20]
p [big <=> big.to_f, (big + 1) <=> big.to_f, (big - 1) <=> big.to_f]
p [big <=> Float::INFINITY, big <=> -Float::INFINITY, big <=> Float::NAN]
p [big == Float::NAN, big == Float::INFINITY, (big <=> "x")]
p [Rational(1, 2) == 0.5, 0.5 == Rational(1, 2), Rational(1, 3) == 1.0 / 3]
p [Rational(1, 2) <=> 0.5, Rational(1, 2) <=> Float::NAN, Rational(1, 2) == 1]
p [big == Rational(big, 1), Rational(big, 1) == big.to_f]
p [Complex(1, 0) == 1.0, 1.0 == Complex(1, 0), Complex(1, 1) == 1.0]
p [Complex(1.0, 0) == 1, Complex(1, 0) == "x"]
p [big.coerce(1.0), big.coerce(1)]
p [Rational(1, 2).coerce(1.0), Rational(1, 2).coerce(1)]
# `max`/`min` rounded both sides to a double first, so two integers one apart
# beyond 2**53 compared EQUAL and the first one won.
p [[big, big + 1].max, [big, big + 1].min, [big + 1, big].max]
p [[big, big + 1].minmax, [big, 1e20].max, [big, 1e20].min]
# Ordering against a Float is exact too — rounding `big` to a double lands it
# exactly on `big.to_f`, which would make `<=` and `>=` both true.
p [big <= big.to_f, big >= big.to_f, big < big.to_f, big > big.to_f]
p [(10**52) <= (10**52).to_f, (10**52) >= (10**52).to_f]
p [big > 1.0, big < Float::INFINITY, 1.0 < big, Rational(1, 2) < 0.6]
# `eql?` stays class-strict, and the two remain distinct Hash keys.
p [big.eql?(big.to_f), big.eql?(big), [big, big.to_f].uniq.size]
p({big => :i}[big.to_f])
#==#
# `%f`/`%e`/`%g` round through MRI's `dtoa`, not through correct rounding of the
# exact value. Below `Quick_max` (14) digits a floating-point shortcut runs and
# ties in ITS digits break to even; past it the exact big-integer path takes
# over, so one more requested digit can flip the answer. A libc `printf` gives
# 2.35 / 2.67 / 0.3 for the first three.
p ["%.2f" % 2.345, "%.2f" % 2.675, "%.1f" % 0.35, "%.2f" % 1.005]
p ["%.2f" % 8.835, "%.1f" % 0.25, "%.0f" % 0.5, "%.0f" % 1.5, "%.0f" % 2.5]
p ["%.2e" % 2.345, "%.20f" % 0.1, "%.17g" % 0.1]
v = 0.8730584682565505
p ["%.14f" % v, "%.15f" % v]
# The shortcut's accumulated error carries a digit the exact value would not
# (647003.6098933348 is exactly 647003.60989333479…), and when it stops within
# its error bound of a tie it leaves `half` set, which suppresses the exact
# path's increment on an even last digit.
p ["%.8f" % 647003.6098933348, "%.13e" % 8.061175494477254e42]
# `%g` shows exactly the digits `dtoa` returned: no ALT flag pads them back, so
# suppression happens where dtoa suppresses and nowhere else.
p ["%.14G" % 8.511594981705056e17, "%.10g" % 1.5, "%.9G" % 5531451705.0]
p ["%.2f" % 1e23, "%.5e" % 1e23, "%g" % 1e-5, "%.3f" % 0.0]
#==#
# `%f` on an Integer or Rational is exact integer arithmetic — it never round
# trips through a double — and `#` does not apply on that path.
p ["%f" % 98335312630379694749, "%f" % 98335312630379694749.0]
p ["%.3f" % (2**70), "%f" % Rational(1, 3), "%20.2f" % (10**30 + 1)]
p ["%#.0f" % 122, "%#.0f" % 122.5]
# Integer base conversions span promoted Integers, in both signs, and the `..`
# two's-complement notation counts its own marker toward the precision.
p ["%d" % (2**70), "%x" % (2**70), "%o" % (2**70), "%#x" % (2**70)]
p ["%d" % (-2**70), "%x" % (-2**70), "%.30d" % (2**70)]
p ["%.11x" % -137, "%.5x" % -255, "%.10b" % -5, "%#.0o" % 0, "%.0o" % 0]
#==#
# Every way a format string can disagree with its operands raises rather than
# substituting a 0 or an empty string.
def caught
  yield
rescue StandardError => e
  [e.class.to_s, e.message]
end
p ["%d" % "0x1f", "%d" % "1_0", "%x" % "12"]
p caught { "%d" % "x" }, caught { "%f" % "x" }, caught { "%d" % nil }
p caught { "%d" % :sym }, caught { "%s %s" % ["a"] }, caught { "%*d" % [5] }
p caught { "%" % [] }, caught { "%q" % 1 }, caught { "%0$s" % ["a"] }
p caught { "%<a>s" % {b: 1} }, caught { "%{a}" % {b: 1} }
p caught { "%1$s %s" % ["a", "b"] }, caught { "%s %1$s" % ["a", "b"] }
p caught { "%s %<a>s" % {a: 1} }, caught { "%1$s %{a}" % {a: 1} }
p ["%1$s %2$s" % ["a", "b"], "%1$s %1$s" % ["a"], "%1$*2$d" % [5, 8]]
p caught { "%c" % :sym }, caught { "%c" % nil }, caught { "%c" % (2**70) }
p caught { "%c" % (2**40) }, caught { "%c" % 1114112 }
p ["%c" % 65, "%c" % "hello"]
#==#
# `Numeric#step` reads `to:`/`by:` keywords. Arriving as one trailing Hash they
# measured as a limit of 0 and produced an EMPTY enumeration — a wrong answer
# with no error raised anywhere.
p 1.step(by: 2, to: 7).to_a, 1.step(to: 5).to_a, 10.step(by: -2, to: 4).to_a
p 1.0.step(by: 0.5, to: 2.5).to_a, 1.step(to: 10.0, by: 3).to_a
p 1.step(by: 2.0, to: 7).to_a, 1.step(1, by: 2).to_a
a = []
1.step(by: 2, to: 7) { |i| a << i }
p a, 1.step(by: 2, to: 7).size, 1.step(by: 2, to: 7).each_slice(2).to_a
def caught
  yield
rescue StandardError => e
  [e.class.to_s, e.message]
end
p caught { 1.step(5, to: 7).to_a }, caught { 1.step(5, 2, by: 3).to_a }
#==#
# A limitless step is INFINITE, so it has to stay a generator the consumer
# bounds; materializing it hung. A Float sequence is `i*by + from`, not the
# running sum, so the seventh value is `6 * 0.1`.
p 1.step(by: 3).first(4), 1.step(by: 1).take(3)
p 1.step(by: 3).lazy.map { |x| x * 2 }.first(3)
b = []
1.step(by: 3) { |i| b << i; break if b.size == 4 }
d = []
5.step(by: -2) { |i| d << i; break if d.size == 3 }
p b, d
p 1.step(Float::INFINITY, 3).first(4), 1.step(-Float::INFINITY, 3).first(3)
p 1.step(Float::INFINITY, -3).first(3), 0.0.step(by: 0.1).first(8)
#==#
# `Proc#parameters` reports a NON-lambda proc's required positionals as `:opt`,
# and a destructuring parameter as a one-element entry (it has no written name,
# so the synthetic one the parser binds it to must not leak).
p ->(a, b = 1, *c, d:, e: 2, **f, &g) {}.parameters
p proc { |a, b| }.parameters, lambda { |a, b| }.parameters
p proc { |a, b = 1, *c, d:| }.parameters, proc {}.parameters
p ->(*a) {}.parameters, ->(**k) {}.parameters
p proc { |a, b| }.parameters(lambda: true), ->(a, b) {}.parameters(lambda: false)
p ->(a, (b, c)) {}.parameters, proc { |a, (b, c)| }.parameters
p :upcase.to_proc.parameters, 1.method(:+).to_proc.parameters
p ->(a, b) {}.curry.parameters, (->(a) {} >> ->(b) {}).parameters
#==#
# Onigmo's `ONIG_SYN_CAPTURE_ONLY_NAMED_GROUP`: a pattern holding ANY named
# group stops numbering its plain `(…)` groups — regcomp.c splices the unnamed
# node out of the AST and hard-sets `num_mem = num_named`, so the group COUNT
# shrinks. Every unnamed group used to keep capturing, so `to_a` carried an
# extra element, `size` was one too many, and `$2` answered text MRI calls nil.
m = /(?<a>b)(c)/.match("abcd")
p m.to_a, m.captures, m.size, m[1], m[2], m[:a]
p /(?<a>b)(c)(?<d>e)/.match("bce").to_a, /(?<a>b)(c)(?<d>e)/.named_captures
p /(x)(?<a>b)/.match("xb").to_a, /(?'a'b)(c)/.match("bc").to_a
p /(?<=x)(?<a>b)(c)/.match("xbc").to_a, /(?#z)(?<a>b)(c)/.match("bc").to_a
p /[(](?<a>b)(c)/.match("(bc").to_a, /\((?<a>b)(c)/.match("(bc").to_a
p Regexp.new("(?<a>b)(c)").match("bc").to_a, /(?<a>b)|(c)/.match("c").to_a
p "abc" =~ /(?<a>b)(c)/, $~.to_a, $1, $2, $+
p "bcbc".scan(/(?<a>b)(c)/), "bcbc".scan(/(b)(c)/), "a-b".split(/(?<d>-)/)
p /(?<a>b)(c)/.source, /(?<a>b)(c)/.names, /(a)(b)/.names
#==#
# Plain patterns keep every numbered group: the rule above is conditional on a
# named group being present, so an all-unnamed pattern must be untouched.
p /(a)(b)/.match("ab").to_a, /(a)(b)/.match("ab").size
p /(a)(b)\1/.match("aba").to_a, /(?<a>x)\k<a>/.match("xx").to_a
p /(?<a>x)(?<b>y)/.match("xy").to_a, /(?<a>x)(?<b>y)/.match("xy")[2]
p /((?<a>b))/.match("b").to_a, /(?<a>(b))/.match("b").to_a
p "bc"[/(?<a>b)(c)/, 1], "bc"[/(b)(c)/, 2], /(?<a>b)(c)/i.match("BC").to_a
#==#
# The replacement mini-language of `sub`/`gsub` is larger than `\1`..`\9`, and
# every escape it does not define keeps its backslash. `\&`, `` \` ``, `\'`,
# `\+`, `\\` and `\k<name>` were all passed through as literal text.
p "abcd".sub(/(b)(c)/, '<\0|\1|\2|\&>')
p "abcd".sub(/(b)(c)/, "<#{'\\`'}|#{"\\'"}>")
p "bc".sub(/(b)(c)?/, '<\+>'), "b".sub(/(b)(c)?/, '<\+>')
p "bc".sub(/(b)(c)/, '<\9>'), "bc".sub(/(b)(c)/, '<\q>')
p "bc".sub(/(b)(c)/, '<\\\\1>'), "bc".sub(/(b)(c)/, '<\\\\>')
p "bc".sub(/(?<a>b)(c)/, '<\k<a>>'), "bce".sub(/(?<a>b)(c)(?<d>e)/, '<\k<a>|\k<d>>')
p "bc".sub(/(?<a>b)/, '<\k>'), "bc".sub(/(?<a>b)/, "<\\k'a'>")
#==#
# The same Onigmo rule on the replacement side: with a named capture anywhere in
# the pattern the NUMBERED refs expand to nothing, even when every group is
# named and the number would have resolved. `\0`/`\&` are the whole match and
# are never suppressed. A `\k<name>` naming no group is an IndexError.
p "bc".sub(/(?<a>b)(c)/, '<\1|\2>'), "bc".sub(/(?<a>b)(?<d>c)/, '<\1|\2>')
p "bc".sub(/(?<a>b)(?<d>c)/, '<\k<a>|\k<d>>'), "bc".sub(/(?<a>b)(c)/, '<\0|\&>')
begin
  "bc".sub(/(?<a>b)/, '<\k<zz>>')
rescue IndexError => e
  p [e.class.to_s, e.message]
end
#==#
# MRI's math.c is a thin wrapper over the C library's own entries, so the only
# way to agree with it to the last bit is to call the same libm. An Abramowitz &
# Stegun 7.1.26 series answered `Math.erf(1.0)` as 0.8427006897475899 where the
# reference says 0.8427007929497148, and `erfc` was computed as `1 - erf(x)`,
# which cancels catastrophically for large x.
# The LAST BIT of an erf/erfc is the platform libm's, not MRI's: glibc answers
# erf(1.0) as 0.8427007929497149 and erfc(1.0) as 0.15729920705028513 where
# Apple's libm says ...148 and ...516, and MRI prints whichever its own libm
# produced. Twelve significant digits sit far inside that spread and far
# outside a series approximation's error — A&S 7.1.26 is wrong from the
# seventh digit — so the value stays pinned without freezing one platform's
# ulp into the corpus. The arguments that agreed on both are printed raw.
p "%.12g" % Math.erf(1.0), Math.erf(-2.5), Math.erf(0.0)
p "%.12g" % Math.erfc(1.0), "%.12g" % Math.erfc(5.0), Math.erfc(-3.0)
p Math.log1p(0.0), Math.log1p(1e-16), Math.expm1(0.0), Math.expm1(1e-16)
p Math.frexp(8.0), Math.frexp(0.0), Math.frexp(-1.5)
p Math.ldexp(0.5, 4), Math.ldexp(1.0, -1074)
#==#
# `Math.lgamma` answers `[log|Γ(x)|, sign]`, where the sign is `lgamma_r`'s own
# out-parameter — MRI does not derive it. Only the infinities and the two signed
# zeroes are special-cased in math.c itself.
# lgamma(5.0) and gamma(-2.5) are the two values in this snippet whose last
# bit differs between glibc and Apple's libm, so they print to twelve
# significant digits for the same reason as the erf snippet above; the sign
# out-parameter and every other argument are exact and print raw.
lg5 = Math.lgamma(5.0)
p ["%.12g" % lg5[0], lg5[1]], Math.lgamma(-0.5), Math.lgamma(0.0), Math.lgamma(-0.0)
p Math.lgamma(Float::INFINITY)
begin
  Math.lgamma(-Float::INFINITY)
rescue Math::DomainError => e
  p [e.class.to_s, e.message]
end
# `Math.gamma` answers the small integer arguments from an EXACT factorial
# table, which no series lands on: a Lanczos approximation made `Math.gamma(5.0)`
# 23.999999999999996. The table stops at fact(22) because fact(23) needs a
# 56-bit mantissa and a double has 53.
p (1..23).map { |i| Math.gamma(i) }
p "%.12g" % Math.gamma(-2.5), Math.gamma(0.5), Math.gamma(0.0), Math.gamma(-0.0)
#==#
# MRI's parse.y takes a trailing `?`/`!` into a method name only when the next
# character is not `=` (`if ((c == '!' || c == '?') && !peek(p, '=')) tokadd`).
# Without that guard `b!=a` lexed as the bang-method name `b!` followed by `=`,
# so a COMPARISON silently became an ASSIGNMENT: `p b!=a` printed the assigned
# value instead of true, and `arr.size!=1` raised NoMethodError for a method
# named `size!=`. A space always hid it, so only the unspaced form — the one
# most Ruby is written in — was wrong.
a = 1
b = 2
p b!=a, b!=a+1, (b!=a), a!=b, a!=1&&true
arr = [1]
p arr.size!=1, arr.empty?!=true, :b!=:a, :b! == :b!, :b?
p [1, 2, 4].slice_when { |x, y| y!=x+1 }.to_a
p [1, 2, 3].map { |v| v!=1 }, (1..3).select { |v| v!=2 }
n = 0
n += 1 while n!=3
p n
#==#
# `pop`/`shift` take an optional COUNT, and it changes the return type: bare
# they answer one element, with a count an Array of up to that many. The count
# was ignored, so `[1,2,3].pop(2)` answered `3` and removed ONE element where
# MRI answers `[2, 3]` and removes two — wrong value and wrong mutation.
p [1, 2, 3].pop(2), [1, 2, 3].pop(0), [1, 2, 3].pop(9), [1, 2, 3].pop
p [1, 2, 3].shift(2), [1, 2, 3].shift(0), [1, 2, 3].shift(9), [1, 2, 3].shift
p [].pop, [].pop(2), [].shift, [].shift(1)
x = [1, 2, 3]
x.pop(2)
y = [1, 2, 3]
y.shift(2)
p x, y
#==#
# `intersection`, `union` and `difference` are VARIADIC where `&`, `|` and `-`
# are binary, and they accept zero arguments. Only the first argument was read,
# so every later one was silently discarded.
p [1, 2, 3].intersection([2, 3], [3]), [1, 2, 3].intersection([2, 3])
p [1, 2].intersection, [1, 2, 3].union([4], [5]), [1, 2, 2].union
p [1, 2, 3].difference([1], [2]), [1, 2, 3].difference
p([1, 2, 3] & [2, 3], [1, 2, 3] | [4], [1, 2, 3] - [1])
#==#
# The n-argument forms of the extreme finders answer n ELEMENTS as an Array.
# `min_by(n)`/`max_by(n)` ignored the count and answered the single extreme,
# and `min(n)`/`max(n)` honoured it only WITHOUT a block — with one they fell
# through to the single-extreme scan and answered a scalar too.
p [1, 2, 3].max_by(2) { |x| -x }, [1, 2, 3].min_by(2) { |x| -x }
p [1, 2, 3].max_by(0) { |x| -x }, [1, 2, 3].max_by(9) { |x| -x }
p %w[aa b ccc].max_by(2) { |s| s.size }, %w[aa b ccc].min_by(2) { |s| s.size }
p [3, 1, 2, 4].min(2) { |x, y| x <=> y }, [3, 1, 2, 4].max(2) { |x, y| x <=> y }
p %w[bb a ccc].min(2) { |x, y| x.size <=> y.size }
p [].min(2) { |x, y| x <=> y }, [3, 1, 2, 4].max(0) { |x, y| x <=> y }
p [1, 2, 3].max_by { |x| -x }, [1, 2, 3].minmax_by { |x| -x }
#==#
# A MatchData kept only the captured TEXT, which cannot answer the position
# methods: two equal substrings differ only in where they sat, so the offset is
# not recoverable by searching for the text afterwards. Byte spans are now kept
# alongside. `#begin`/`#end`/`#offset` count CHARACTERS and the byte-named forms
# count BYTES — the two agree only while the subject is all-ASCII.
m = /l(l)/.match("hello")
p m.begin(0), m.end(0), m.begin(1), m.end(1), m.offset(0), m.offset(1)
p m.bytebegin(0), m.byteend(0), m.byteoffset(1)
n = /é(l)/.match("héllo")
p n.begin(0), n.bytebegin(0), n.end(0), n.byteend(0), n.offset(0), n.byteoffset(0)
o = /(x)?l/.match("hello")
p o.begin(1), o.end(1), o.offset(1)
q = /(?<a>b)/.match("abcd")
p q.begin(:a), q.end(:a), q.offset(:a)
begin
  q.begin(:zz)
rescue IndexError => e
  p [e.class.to_s, e.message]
end
#==#
# `#regexp` answered nil unconditionally — a MatchData shape that exists nowhere
# in MRI. The Regexp is retained when the match is built, including for the
# `$~` a sub/gsub block sees. `#values_at` was missing entirely.
p(/l(l)/.match("hello").regexp)
p(/(?<x>l)/.match("hello").regexp)
p("hello".sub(/l(l)/) { $~.regexp })
p(/(?<a>b)(c)/.match("abcd").values_at(0, 1))
p(/(b)(c)?/.match("abcd").values_at(1, 2))
p(/(a)(b)(c)/.match("abc").values_at(0, 1, 2, 3))
"hello" =~ /l(l)/
p $~.begin(0), $~.regexp
#==#
# Hash in-place transforms, `#shift` and `#rehash`, and the Array selectors that
# were absent: `bsearch_index`, `fetch_values`, `sort_by!`, `slice_before` and
# `slice_after`.
h = {a: 1}
h.transform_values! { |v| v + 1 }
g = {a: 1, b: 2}
g.transform_keys!(&:to_s)
p h, g, {a: 1}.rehash
k = {a: 1, b: 2}
p k.shift, k, {}.shift
p [1, 2, 3, 4].bsearch_index { |x| x >= 3 }, [1, 2, 3, 4].bsearch_index { |x| x >= 9 }
p [1, 2, 3, 4].bsearch_index { |x| 3 <=> x }
p [1, 2, 3].fetch_values(0, 2), [1, 2, 3].fetch_values, [1, 2, 3].fetch_values(-1)
p [1, 2, 3].fetch_values(9) { |i| i * 2 }
begin
  [1, 2, 3].fetch_values(9)
rescue IndexError => e
  p [e.class.to_s, e.message]
end
z = [3, 1, 2]
z.sort_by! { |x| x }
p z
p [1, 2, 3, 4].slice_before { |x| x.even? }.to_a
p [1, 2, 3, 4].slice_after { |x| x.even? }.to_a
p [1, 2, 3, 4].slice_before(2).to_a, [1, 2, 3, 4].slice_after(2).to_a
p %w[a b c].slice_before(/b/).to_a, [1, 2, 3].slice_after { false }.to_a
p [].slice_before { true }.to_a, [1, 2, 3].slice_before { true }.to_a
#==#
# String byte-addressed methods and the aliases that were missing. `byteindex`
# reports a BYTE offset where `index` reports a character one, so the two part
# company on any multi-byte subject. Searching backwards defaults its start to
# the END of the string, and that start bounds where a match may BEGIN.
p "hello".byteindex("l"), "hello".byteindex("z"), "héllo".byteindex("l")
p "hello".byteindex("l", 3), "hello".byterindex("l"), "héllo".byterindex("l")
p "hello".byteindex(/l+/), "hello".byterindex(/l/)
p "hello".byterindex("l", 2), "hello".byterindex(/l/, 2)
p "hellolo".byterindex("lo"), "abc".byterindex("a", 0)
w = "hello"
p w.bytesplice(1, 2, "XY"), w
v = "abc"
p v.setbyte(0, 98), v
p "a".dedup, "a".dedup.frozen?, "abc".scrub
p "\"a\\nb\"".undump, "\"\\u00e9\"".undump
p "abc".intern, "abc".intern.class, "abc".to_sym == "abc".intern
p :abc.casecmp(:ABC), :abc.casecmp(:abd), :abc.casecmp?(:ABC), :abc.casecmp("ABC")
#==#
# The bit-mask predicates, the adjacent-double steppers, exact `quo`, the
# argument of a real number, and `Range#overlap?`.
p 0b1010.allbits?(0b1000), 0b1010.anybits?(0b0100), 0b1010.nobits?(0b0101)
p 0b1010.allbits?(0b1010), 0b1010.anybits?(0b1000), 0b1010.nobits?(0b1000)
p 1.0.next_float, 1.0.prev_float, 0.0.next_float, 0.0.prev_float
p(-0.0.next_float, (-1.0).next_float, (-1.0).prev_float)
p Float::INFINITY.prev_float, 1e308.next_float
# `quo` is EXACT division, so two Integers answer a Rational and never truncate.
p 1.quo(3), 1.0.quo(3), 4.quo(2), 1.quo(3.0)
begin
  1.quo(0)
rescue ZeroDivisionError => e
  p e.class.to_s
end
# The argument test is on the SIGN BIT, not `< 0`: `-0.0` is negative and `-0.0 < 0`
# is false, so `-0.0.angle` is π.
p 1.0.angle, (-1.0).angle, 1.angle, (-1).angle, 0.0.angle, (-0.0).angle
p 1.0.arg, (-1.0).phase
p (1..5).overlap?(4..9), (1..5).overlap?(6..9), (1..5).overlap?(5..9)
p (1...5).overlap?(4..9), (1...5).overlap?(5..9), (1..5).overlap?(0..0)
p (1..5).overlap?(1..5), (1..0).overlap?(1..5)
#==#
# Ruby's `^`/`$` are LINE anchors with no flag that turns that off (`\A`/`\z` are
# the string anchors), and its inline `(?m)` is dot-matches-newline — both differ
# from the Perl spellings the regex engine underneath uses.
p "a\nb" =~ /^b/, "a\nb" =~ /a$/, "a\nb" =~ /\Ab/
p "a\nb".scan(/^./), "a\nb".gsub(/^/, ">"), "abc\n".sub(/$/, "X")
p "a\nb" =~ /(?m)a.b/, "a\nb" =~ /(?m:a.b)/, "a\nb" =~ /a.b/m, "a\nb" =~ /a.b/
p "ab" =~ /(?m)a.b/, "A" =~ /(?i)a/, "hello" =~ /(?ix) H E L L O /
p "a\nb\n".split(/^/), "foo\nbar".split(/$/)
p(/(?<a>b)(c)/.match("bc").to_a)
#==#
# A zero-width match is a match: MRI advances one CHARACTER past it rather than
# skipping it, which is what makes an empty-capable pattern walk the string.
p "abc".split(//), "hello".split(/l*/), "abc".split(/x*/), "abc".split(/(?=b)/)
p "abc".split(//, 2), "abc".split(//, -1), "abc".split(//, 1), "abc".split(/b*/, -1)
p "abc".split("", 2), "abc".split("", -1), "abc".split("", 1), "café".split(//)
p "aaa".gsub(/a*/, "X"), "hello".gsub(/l*/, "[\0]"), "abc".gsub(//, "-")
p "aXbXXc".scan(/X*/), "abc".scan(//), "abc".gsub(/b*/) { |m| "<#{m}>" }
p "a,b,,c,".split(","), "a,b,,c,".split(",", -1), "a1b2c".split(/(\d)/)
#==#
# `break` out of a comparator or a key block ends the call and its operand is the
# call's value — it is not a "these cannot be ranked" nil.
p [1, 2, 3, 4].max_by { |x| break x * 10 if x == 2; x }
p [1, 2, 3].min_by { |x| break 9 if x == 2; x }
p [1, 2, 3].sort_by { |x| break 9 if x == 2; x }
p [3, 1, 2].sort { |a, b| break 8 }
p [3, 1, 2].min { |a, b| break 5 }, [3, 1, 2].max { |a, b| break 5 }
p [3, 1, 2].minmax { |a, b| break 5 }, [3, 1, 2].max_by(2) { |x| break 5 }
p [1, 2].to_h { break 4 }
a = [3, 1, 2]
p a.sort! { |x, y| break 8 }, a
b = [3, 1, 2]
p b.sort_by! { |x| break 8 }, b
#==#
# Comparable and Enumerable are mixins, so what they provide has to show up in
# reflection as well as in dispatch.
class ParityCmp
  include Comparable
  def initialize(v); @v = v; end
  attr_reader :v
  def <=>(o); v <=> o.v; end
end
x = ParityCmp.new(1)
p x.respond_to?(:<), x.respond_to?(:between?), x.respond_to?(:clamp)
p x.respond_to?(:==), x.respond_to?(:no_such_thing)
p ParityCmp.method_defined?(:<=), ParityCmp.instance_methods.include?(:>)
p Comparable.instance_methods.sort
class ParityEnum
  include Enumerable
  def each; yield 1; yield 2; end
end
y = ParityEnum.new
p y.respond_to?(:map), y.respond_to?(:sort), y.respond_to?(:no_such_thing)
p y.map { |n| n * 2 }, y.sort
#==#
# Ruby hoists a local to nil from the parse position of its first assignment,
# whether or not that assignment runs; every other bareword is a NameError.
[10].each { |q| r = (r || 0) + 1; p r }
[10].each { |q| if false then s = 1 end; p s }
p(t = t)
[1].each { p(u = u) }
def parity_hoist; w = (w || 0) + 1; w; end
p parity_hoist
begin
  no_such_local_or_method
rescue NameError => e
  p e.class, e.message, e.name
end
begin
  "a".no_such_method
rescue NoMethodError => e
  p e.class, e.receiver, e.name
end
#==#
# `Range#step` / `Range#%` / `Numeric#step` answer an
# Enumerator::ArithmeticSequence, not an Array: it carries its own class, the
# four readers, and an `inspect` that reproduces the call that built it.
a = (1..10).step(3)
p a, a.class, a.to_a, a.size
p a.begin, a.end, a.step, a.exclude_end?
p (1...10).step(3).exclude_end?, (1...10).step(3).to_a, (1...10).step(3).size
p (1..10) % 3
p ((1..10) % 3).class, ((1..10) % 3).to_a
p a == (1..10) % 3, a.eql?((1..10) % 3), a.hash == ((1..10) % 3).hash
p a == (1..10).step(4), a == [1, 4, 7, 10]
p a === 4
p (1..10).step, (1..10).step.to_a
p a.is_a?(Enumerator), a.instance_of?(Enumerator), a.is_a?(Enumerable)
p Enumerator.ancestors
p a.first, a.first(2), a.last, a.last(2), a.min, a.max, a.sum
p a.map { |x| x * 2 }, a.select { |x| x > 3 }, a.include?(4), a.include?(5)
p a.each_slice(2).to_a, a.reverse_each.to_a, a.each_with_index.to_a
p a.lazy, a.lazy.map { |x| x * 2 }.first(2)
p a.next, a.next
p a.each { |x| }.class
b = []
(1..10).step(3) { |x| b << x }
p b, ((1..10).step(3) { |x| })
h = { (1..10).step(3) => :hit }
p h[(1..10) % 3], h.keys.first
p [(1..10).step(3), (1..10) % 3].uniq.size
#==#
# The same for the Float, endless and beginless forms, and for `Numeric#step`.
p (1.0..2.0).step(0.5), (1.0..2.0).step(0.5).to_a, (1.0..2.0).step(0.5).size
p (1.0..2.0).step(0.5).begin, (1.0..2.0).step(0.5).step
p (1..10).step(2.5), (1..10).step(2.5).to_a, (1..10).step(2.5).class
p (1..10).step(-1).to_a, (10..1).step(3).to_a
begin
  (1..10).step(0)
rescue ArgumentError => e
  p e.class, e.message
end
e = (1..).step(3)
p e, e.class, e.begin, e.end, e.exclude_end?, e.size
p e.first(4), (1..).step(2).take(3), (1..).step(2.5).first(3)
p (1..).step(3).each_slice(2).first(2), (1..).step(3).lazy.first(3)
begin
  (1..).step(3).last
rescue RangeError => e2
  p e2.class, e2.message
end
f = (..10).step(3)
p f, f.begin, f.end, f.step, f.exclude_end?, f.first
begin
  f.to_a
rescue TypeError => e3
  p e3.class, e3.message
end
p 1.step(10, 3), 1.step(10, 3).class, 1.step(10, 3).to_a, 1.step(10, 3).size
p 1.step(10, 3).begin, 1.step(10, 3).end, 1.step(10, 3).step
p 1.step(by: 3, to: 10), 1.step(by: 3, to: 10).to_a
p 1.step(by: 3), 1.step(by: 3).first(4), 1.step.size
p 1.0.step(2.0, 0.5), 1.0.step(2.0, 0.5).to_a
p 1.step(Float::INFINITY, 3).first(4), 1.step(-Float::INFINITY, 3).first(3)
#==#
# An endless / beginless Range renders its open side as NOTHING, not as the
# i64 sentinel the implementation stores it as.
p (1..), (..10), (1...), (...10)
p (1..).inspect, (..10).to_s
p [(1..), (..10)]
p({ (1..) => 1 })
#==#
# Ruby 3 keyword/positional separation: only a hash written in KEYWORD syntax
# (`k: v`, `**h`) binds to keyword parameters. One written positionally is the
# last positional argument, and the callee's arity judges it as one.
def sep_kw(a, b: 2, **opts); [a, b, opts]; end
p sep_kw(1), sep_kw(1, b: 3), sep_kw(1, b: 3, c: 4)
sep_h = { b: 5, c: 6 }
p sep_kw(1, **sep_h)
begin
  sep_kw(1, { b: 3 })
rescue ArgumentError => e
  p e.class, e.message
end
def sep_splat(*a, **k); [a, k]; end
p sep_splat(1, { a: 2 }), sep_splat(1, a: 2), sep_splat({ a: 2 })
def sep_kwrest(**k); k; end
p sep_kwrest(a: 1), sep_kwrest
begin
  sep_kwrest({ a: 1 })
rescue ArgumentError => e
  p e.message
end
def sep_opt(h = {}); h; end
p sep_opt(a: 1), sep_opt({ a: 1 }), sep_opt
def sep_mixed(a, b = 1, *rest, c:, d: 4, **o); [a, b, rest, c, d, o]; end
p sep_mixed(1, c: 3), sep_mixed(1, 2, 3, 4, c: 5, e: 6)
p ->(a, b: 1) { [a, b] }.call(1, b: 2)
def sep_blk(&f); f.call(1, x: 2); end
p sep_blk { |a, x:| [a, x] }
def sep_fwd(...) = sep_kw(...)
p sep_fwd(1, b: 9)
p method(:sep_kw).parameters
def sep_req(x:); x; end
begin; sep_req(a: 1); rescue ArgumentError => e; p e.message; end
begin; sep_req(x: 1, a: 2); rescue ArgumentError => e; p e.message; end
def sep_req2(x:, y:); [x, y]; end
begin; sep_req2(a: 1); rescue ArgumentError => e; p e.message; end
begin; sep_req2; rescue ArgumentError => e; p e.message; end
#==#
# A top-level `def` is a private method on Object, so `send` reaches it from any
# receiver; `dup`/`clone` fire the copy hook; freezing an object freezes its
# instance variables; and the Struct surface answers `each_pair` without a block
# and the tri-state `keyword_init?`.
def par_top; :top; end
p send(:par_top), 42.send(:par_top), [].__send__(:par_top), method(:par_top).call
def par_kw(a, b:); [a, b]; end
p send(:par_kw, 1, b: 2)
class ParOwn; def par_top; :own; end; end
p ParOwn.new.send(:par_top)
class ParCopy
  attr_accessor :v
  def initialize_copy(o); @v = o.v.dup; end
end
pc = ParCopy.new
pc.v = [1]
p pc.dup.v, pc.dup.v.equal?(pc.v), pc.clone.v.equal?(pc.v)
class ParShare; attr_accessor :v; end
ps = ParShare.new
ps.v = [1]
p ps.dup.v.equal?(ps.v)
class ParBoth
  attr_accessor :v
  def initialize_dup(o); @v = :dup; end
  def initialize_copy(o); @v = :copy; end
end
p ParBoth.new.dup.v, ParBoth.new.clone.v
class ParSuper; def initialize_copy(o); super; end; end
p ParSuper.new.dup.class
class ParFrozen; attr_accessor :v; end
pf = ParFrozen.new
pf.v = 1
pf.freeze
p pf.v, pf.frozen?
begin
  pf.v = 2
  p :no_raise
rescue FrozenError => e
  p e.class
end
ParS = Struct.new(:a, :b)
p ParS.new(1, 2).each_pair.to_a
p ParS.new(1, 2).each_pair.map { |k, v| [k, v] }
p ParS.keyword_init?
p Struct.new(:x, keyword_init: true).keyword_init?
p Struct.new(:x, keyword_init: false).keyword_init?
ParK = Struct.new(:a, :b, keyword_init: true)
p ParK.new(a: 1, b: 2).to_a
#==#
# Enumerator::Lazy — the stages that stay lazy (so they work on an endless
# source) and the terminals that run the pipeline out.
lz = (1..10).lazy
p lz.each_slice(3).to_a, lz.each_slice(3).first(2)
p lz.each_cons(3).first(2), lz.each_cons(3).to_a.size
p [1, 2, 4, 5, 7].lazy.chunk_while { |x, y| y == x + 1 }.to_a
p [1, 2, 4, 5, 7].lazy.slice_when { |x, y| y != x + 1 }.to_a
p [1, nil, 2].lazy.compact.to_a
p lz.grep(2..4).to_a, lz.grep_v(2..9).to_a
p lz.with_index.first(2), lz.with_index(3).first(2)
p lz.each_with_index.first(2), lz.with_object([]).first(1)
p lz.each_with_object([]).first(1)
p lz.uniq.first(2), lz.each_entry.first(2)
inf = (1..Float::INFINITY).lazy
p inf.each_slice(2).first(2)
p inf.map { |x| x * 2 }.each_slice(2).first(2)
p inf.compact.first(2), inf.with_index.first(2)
p inf.include?(3), lz.include?(99)
p lz.sum, lz.reduce(:+), lz.min, lz.count
p lz.eager.class, [3, 1, 2].lazy.sort
p lz.each_slice(2).inspect
p lz.each_cons(2).inspect
p lz.compact.inspect
p lz.grep(1..2).inspect
p lz.grep_v(1..2).inspect
p lz.with_index.inspect
p lz.with_index(3).inspect
p lz.each_with_index.inspect
p lz.with_object([]).inspect
p lz.each_with_object([]).inspect
#==#
# `min(n)` / `max(n)` run MRI's `nmin_run` SELECTION, not a whole sort: the two
# are different permutations of the same elements whenever two of them rank
# equal but differ. Bounded to seven survivors, past which the order among
# equals is the host C library's — see BUGS.md.
p [1, 1r, 2.5].min(2), [1r, 1, 2.5].min(2), [1, 1r, 2.5].max(2)
p [1, 1.0, 1r].min(2), [1, 1.0, 1r].max(2)
p [1, 1r, 2.5, 2.5r].min(3), [1, 1r, 1.0, 2.5, 2.5r].min(3)
p [1, 1, 1].min(2), [1, 1, 1, 1, 1].min(3)
p [1, 1r, 2.5].min(3), [1, 1r, 2.5].max(3)
p [3, 1, 2].min(2), [3, 1, 2].max(2), [3, 1, 2].max(5), [5].min(3)
p [].min(2), [3, 1, 2].min(0)
p [3, 1, 2, 4].min(3) { |a, b| (a % 2) <=> (b % 2) }
p [1, 2, 3].min(2) { |a, b| b <=> a }
p [2.5, 1, 1r].max(2), [1r, 2.5, 1].max(2)
p((1..10).min(3), (1..10).max(3))
p((1..10).min { |a, b| b <=> a }, (1..10).max { |a, b| b <=> a })
p((1..10).min(3) { |a, b| b <=> a })
p((1..10).min, (1..10).max, (1...10).max)
p %w[pear fig apple].min(2), %w[pear fig apple].max(2)
begin; [1, 2, 3].min(-1); rescue ArgumentError => e; p e.message; end
# An unrankable pair names its operands IN THE ORDER COMPARED, so the message
# depends on the count: `min(1)` reaches the selection, `min(2)` does not.
begin; [1, "a"].min(1); rescue ArgumentError => e; p e.message; end
begin; [1, "a"].min(2); rescue ArgumentError => e; p e.message; end
begin; ["a", 1].min(1); rescue ArgumentError => e; p e.message; end
begin; [1, 2, "a"].min(2); rescue ArgumentError => e; p e.message; end
begin; [1, "a"].max(2); rescue ArgumentError => e; p e.message; end
#==#
# `Enumerable#sum` is Kahan-Babuska COMPENSATED summation once a Float joins the
# total — not `inject(:+)` — and `Range#sum` takes the Gauss closed form only
# when it really is the plain integer sum.
p [0.1, 0.2, 0.3].sum, ([0.1] * 10).sum
p [0.1, 0.2, 0.3].sum(0.0), [0.1, 0.2, 0.3].sum(0)
p [0.1, 0.2, 0.3].sum { |x| x }
p [1e100, 1.0, -1e100].sum, [1e100, 1.0, -1e100, -1.0].sum, [1, 1e100, 1, -1e100].sum
p [0.1, 0.2, 0.3].inject(:+), [1, 2, 3].sum { |x| x * 0.1 }
p [1, 2].sum, [1, 2].sum(0.0), [1r, 2r].sum, [1r, 0.5].sum, [1, 0.1].sum
p [[1, 2], [3, 4]].sum([]), ["a", "b"].sum("")
p [].sum, [].sum(0.0), [].sum("")
p [Float::INFINITY, 1.0].sum, [Float::INFINITY, -Float::INFINITY].sum.nan?
p [Float::NAN].sum.nan?
p((1..10).sum { |x| x * 0.5 }, (1..10).sum { |x| x * 2 })
p((1..4).sum, (1..4).sum(10), (1..4).sum(10) { |x| x }, (1..0).sum)
p((1..3).sum(0.5))
p({ a: 0.1, b: 0.2 }.sum { |_k, v| v })
p (1..3).map { |i| i / 10.0 }.sum
#==#
# A metaclass chain interleaves each `#<Class:X>` with the modules X was
# EXTENDED with, walks the superclass chain of metaclasses, and closes with
# `Class, Module, Object, Kernel, BasicObject`. A module has no superclass, so
# its metaclass closes straight into `Module`.
module ParE1; end
module ParE2; end
class ParA; extend ParE1; end
class ParB < ParA; extend ParE2; end
class ParPlain; end
module ParM; extend ParE1; end
p ParA.singleton_class.ancestors
p ParB.singleton_class.ancestors
p ParPlain.singleton_class.ancestors
p ParM.singleton_class.ancestors
p Object.singleton_class.ancestors
p BasicObject.singleton_class.ancestors
p ParA.singleton_class.include?(ParE1), ParB.singleton_class.include?(ParE1)
p ParPlain.singleton_class.include?(ParE1)
p ParA.singleton_class.ancestors.include?(ParE1)
module ParHi; def hello; :hi; end; end
class ParC; extend ParHi; end
p ParC.hello
#==#
# The built-in ancestor chain a method call resolves against is memoized, so
# reopening a class after a dispatch has captured it must invalidate the memo.
# Every line below depends on the chain AFTER the reopen.
class MemoPA < Array; end
memo_a = MemoPA.new
memo_a.push(1)
p memo_a.size
module MemoPM; def tag; :tagged; end; end
class MemoPA; include MemoPM; end
p memo_a.tag
begin; memo_a.tag(1); rescue ArgumentError => e; p e.message; end
p "s".upcase
module MemoPS; def shout3; upcase; end; end
class String; include MemoPS; end
p "t".shout3
begin; "t".shout3(1); rescue ArgumentError => e; p e.message; end
class MemoPD; end
memo_d = MemoPD.new
p memo_d.frozen?
class MemoPD; def only_now; :yes; end; end
p memo_d.only_now
p MemoPD.instance_methods(false)
#==#
# `Complex()` and `String#to_c` parse a Complex literal: a real alone, a bare
# imaginary, or a signed pair, each component Integer / Float / Rational.
p Complex("1+2i"), Complex("1-2i"), Complex("3"), Complex("-3"), Complex("+5")
p Complex("2i"), Complex("-2i"), Complex("i")
p Complex("1+2j"), Complex("1_000+2i"), Complex(" 1+2i ")
p Complex("1/2+3i"), Complex("1.5+2.5i"), Complex("1e2+1i")
p Complex("1+2i", 3), Complex("3", "4")
p Complex(1, 2), Complex(3), 5.to_c, 1.5.to_c, Rational(1, 2).to_c
begin; Complex("abc"); rescue ArgumentError => e; p e.message; end
begin; Complex(""); rescue ArgumentError => e; p e.message; end
p "1+2i".to_c, "abc".to_c, "".to_c, "1/2".to_c, "5".to_c, "-i".to_c
p "1.5+2i".to_c, "3".to_r
p Complex("1+2i") + Complex("2-1i")
p Complex("1+2i") * 2
p Complex("1+2i").real, Complex("1+2i").imaginary
#==#
# Source that does not parse is a SyntaxError — a ScriptError, so deliberately
# outside StandardError, which is why a bare `rescue` must NOT catch it.
begin; eval("1+"); rescue SyntaxError; p :caught; end
begin; Object.class_eval("1+"); rescue SyntaxError; p :caught; end
begin; "".instance_eval("1+"); rescue SyntaxError; p :caught; end
p SyntaxError.superclass, SyntaxError.ancestors.include?(StandardError)
p eval("1+1"), eval("[1,2].map { |x| x * 2 }")
begin; 42.zzz_undefined; rescue NoMethodError => e; p e.message; end
begin; "a".zzz_undefined; rescue NoMethodError => e; p e.receiver, e.name; end
#==#
# `Enumerator.produce` — an endless enumerator whose block computes the NEXT
# value from the previous one — and the generated surface a Struct / Data
# instance reports itself as responding to.
p Enumerator.produce(1) { |x| x * 2 }.first(5)
p Enumerator.produce(1) { |x| x + 1 }.take(3)
p Enumerator.produce(1) { |x| x * 3 }.first(4)
p Enumerator.produce("a") { |s| s + "a" }.first(3)
p Enumerator.produce { |_x| 3 }.first(2)
p Enumerator.produce(5) { |x| raise StopIteration if x > 7; x + 1 }.to_a
p Enumerator.produce(2) { |x| raise StopIteration if x > 20; x * x }.to_a
p Enumerator.produce(1) { |x| x + 1 }.lazy.map { |v| v * 2 }.first(3)
p Enumerator.produce(1) { |x| x + 1 }.lazy.select(&:even?).first(3)
p Enumerator.produce(1) { |x| x + 1 }.each_slice(2).first(2)
p Enumerator.produce(1) { |x| x + 1 }.each_cons(2).first(2)
p Enumerator.produce([0, 1]) { |a, b| [b, a + b] }.first(3)
p Enumerator.produce(1) { |x| x + 1 }.class
par_e = Enumerator.produce(1) { |x| x + 1 }
p par_e.next, par_e.next, par_e.next
begin; Enumerator.produce; rescue ArgumentError => e; p e.message; end
ParSRt = Struct.new(:x, :y)
par_s = ParSRt.new(1, 2)
p par_s.respond_to?(:each), par_s.respond_to?(:each_pair), par_s.respond_to?(:size)
p par_s.respond_to?(:x), par_s.respond_to?(:x=), par_s.respond_to?(:nope)
p par_s.respond_to?(:map), par_s.respond_to?(:to_h), par_s.respond_to?(:deconstruct)
ParDRt = Data.define(:a)
par_d = ParDRt.new(a: 1)
p par_d.respond_to?(:a), par_d.respond_to?(:to_h), par_d.respond_to?(:with)
p par_d.respond_to?(:a=), par_d.respond_to?(:each), par_d.respond_to?(:nope)
#==#
# `Thread#[]` storage belongs to THAT thread — it does not leak from parent to
# child, nor from child back to parent.
Thread.current[:tv] = 1
p Thread.current[:tv]
p Thread.new { Thread.current[:tv] }.value
p Thread.new { Thread.current[:tw] = 9; Thread.current[:tw] }.value
p Thread.current[:tw]
p Thread.current.keys
p Thread.new { Thread.current.keys }.value
p Thread.current.key?(:tv), Thread.current.key?(:never_set_anywhere)
par_a = Thread.new { Thread.current[:x] = :a; Thread.current[:x] }
par_b = Thread.new { Thread.current[:x] = :b; Thread.current[:x] }
p par_a.value, par_b.value
p Thread.current[:x]
#==#
# Which operand an unrankable comparison names is a property of the METHOD, not
# just of the pair: `sort_by` ranks (key, value) pairs with the float as the
# `<=>` receiver, so it disagrees with `sort` on an Integer-against-Float pair
# and agrees with it on every other.
def why(&b)
  b.call
  "no raise"
rescue ArgumentError => e
  e.message
end
p why { [1, Float::NAN].sort_by { |x| x } }
p why { [1, Float::NAN].sort }
p why { [Float::NAN, 1].sort_by { |x| x } }
p why { [Float::NAN, 1].sort }
p why { [1.5, Float::NAN].sort_by { |x| x } }
p why { [1r, Float::NAN].sort_by { |x| x } }
p why { ["a", Float::NAN].sort_by { |x| x } }
p why { [1, nil].sort_by { |x| x } }
p why { [nil, 1].sort_by { |x| x } }
p why { [true, 1].sort_by { |x| x } }
p why { [1, Float::NAN].min_by { |x| x } }
p why { [1, Float::NAN].max_by { |x| x } }
p why { [1, Float::NAN].minmax_by { |x| x } }
#==#
# A key tie keeps SOURCE order for every extreme-picking form, and `max_by(n)`
# must sort descending outright rather than sort ascending and reverse — the
# latter flips tied elements too.
p [1, 1, 2].max_by(2) { 0 }
p [1, 1, 2].min_by(2) { 0 }
p [3, 1, 2].max_by(2) { |x| x }
p [3, 1, 2].min_by(2) { |x| x }
p [1, 1r, 2.5].min(2)
p [1, 1r, 2.5].max(2)
p [[1, :a], [1, :b], [0, :c]].sort_by { |k, _| k }
p [[1, :a], [1, :b], [0, :c]].min_by { |k, _| k }
p [[1, :a], [1, :b], [0, :c]].max_by { |k, _| k }
#==#
# `break` out of a block whose result the method uses as a SORT KEY ends the
# call and becomes its value, exactly as it does for the methods that use the
# result as a mapping or a predicate.
p([1, 2, 3, 4].max_by { |x| break x * 10 if x == 2; x })
p([1, 2, 3, 4].min_by { |x| break 99 if x == 2; x })
p([1, 2, 3, 4].sort_by { |x| break 7 if x == 2; x })
p([1, 2, 3, 4].map { |x| break 8 if x == 2; x })
p([1, 2, 3, 4].select { |x| break 4 if x == 2; true })
p([1, 2, 3, 4].find { |x| break 6 if x == 2; false })
p([1, 2, 3, 4].group_by { |x| break 5 if x == 2; x })
p([1, 2, 3, 4].each_with_object([]) { |x, a| break 3 if x == 2; a << x })
# A break on the FIRST element leaves the accumulator empty, which is a
# different path through the same machinery.
p([1, 2, 3].max_by { |x| break :first })
p([1, 2, 3].sort_by { |x| break :first })
#==#
# `p` renders a user object through the class's own `inspect`, at the top level
# and at any depth inside a container — and an `inspect` that raises propagates
# rather than falling back to the default rendering.
class Odd
  def initialize(n) = @n = n
  def inspect = "Odd(#{@n})"
end
class Boom
  def inspect = raise("boom")
end
p Odd.new(1)
p [Odd.new(1), Odd.new(2)]
p({ a: Odd.new(1), "k" => Odd.new(2), 1 => Odd.new(3) })
p [[Odd.new(1)]]
p({ "q w" => Odd.new(4) })
begin
  p Boom.new
rescue RuntimeError => e
  p e.message
end
begin
  p [Boom.new]
rescue RuntimeError => e
  p e.message
end
# A value with no user `inspect` keeps every default rendering: the `name:`
# shorthand for a symbol key, the cycle marker, Struct, Set, Range.
p [1, "s", :sym, nil, true, 2.5, [1, 2], { a: 1 }]
p({ 1 => 2, "k" => [3], :s => { n: nil } })
cyc = [1]
cyc << cyc
p cyc
h = {}
h[:x] = h
p h
SP1 = Struct.new(:x)
p SP1.new(1)
p(1..5)
#==#
# catch/throw: a non-local exit that is NOT an exception while a catch is open,
# and is one — raised at the throw site — when none is.
p(catch(:done) { 10.times { |i| throw :done, i if i == 3 }; :never })
p(catch(:x) { throw :x })
p(catch { |t| throw t, 5 })
p(catch(:a) { catch(:b) { throw :a, 1 }; 2 })
p(catch(:a) { catch(:b) { throw :b, 1 }; 2 })
#==#
# With no catch for the tag, throw raises UncaughtThrowError where it stands, so
# an enclosing rescue sees it and an ensure above it still runs.
begin
  throw :nope
rescue UncaughtThrowError => e
  p e.class, e.message, e.tag, e.value
end
begin
  throw :nope, 7
rescue UncaughtThrowError => e
  p e.tag, e.value
end
# It is an ArgumentError, so the broader rescues catch it too.
begin; throw :nope; rescue ArgumentError => e; p e.class; end
begin; throw :nope; rescue => e; p e.class; end
# A throw for a tag no OPEN catch names is uncaught even inside another catch.
begin
  catch(:a) { throw :b }
rescue UncaughtThrowError => e
  p e.tag
end
# ensure still runs on the way out.
def ensured
  yield
ensure
  puts "ensured"
end
begin
  ensured { throw :gone }
rescue UncaughtThrowError => e
  p e.tag
end
#==#
# retry re-runs the begin body; ensure and else order around it.
n = 0
begin
  n += 1
  raise "again" if n < 3
  p n
rescue
  retry
end
def order
  yield
rescue => e
  "rescue:#{e.message}"
else
  "else"
ensure
  puts "ensure"
end
p(order { 1 })
p(order { raise "boom" })
#==#
# `exit` raises SystemExit rather than leaving the process where it stands, so
# an `ensure` above it runs and a handler can stop it. It is under Exception,
# NOT StandardError, so a bare `rescue` does not see it.
begin
  exit(3)
rescue SystemExit => e
  p e.class, e.status, e.success?
end
begin
  exit
rescue SystemExit => e
  p e.status, e.success?
end
begin
  exit(false)
rescue SystemExit => e
  p e.status, e.success?
end
begin
  exit(true)
rescue SystemExit => e
  p e.status, e.success?
end
# A bare rescue must NOT catch it; `rescue Exception` must.
begin
  begin
    exit(2)
  rescue => e
    puts "bare rescue caught"
  end
rescue Exception => e
  p ["outer", e.class, e.status]
end
# `ensure` runs on the way out, and the handler above it still sees the exit.
def exits
  exit(5)
ensure
  puts "ensure ran"
end
begin
  exits
rescue SystemExit => e
  p e.status
end
# Stopping it lets the program carry on.
begin
  exit(9)
rescue SystemExit
  puts "swallowed"
end
puts "still running"
#==#
# SystemExit.new takes the STATUS first — unlike every other exception, whose
# first argument is the message — and only a true/false or an Integer is one.
e = SystemExit.new(7)
p e.status, e.success?, e.message
e2 = SystemExit.new(2, "bye")
p e2.status, e2.message
e3 = SystemExit.new
p e3.status, e3.message
e4 = SystemExit.new("just a message")
p e4.status, e4.message
e5 = SystemExit.new(false)
p e5.status, e5.success?
begin
  raise SystemExit.new(5, "raised")
rescue SystemExit => e
  p e.status, e.message
end
#==#
# Integer#chr is a BYTE: US-ASCII below 128, ASCII-8BIT above, and a non-UTF-8
# string inspects by byte (\xNN) rather than by codepoint (\uXXXX).
p 0.chr, 1.chr, 65.chr, 127.chr, 128.chr, 200.chr, 255.chr
p 0.chr.encoding.to_s, 127.chr.encoding.to_s, 128.chr.encoding.to_s
p 10.chr, 9.chr, 27.chr, 34.chr, 92.chr
#==#
# Array#pack always answers ASCII-8BIT, whatever the template.
p [65, 66].pack("C*"), [0, 255].pack("C*"), [1].pack("N")
p [104, 105].pack("C*").encoding.to_s
p [11, 169].pack("C*").unpack("C*")
p 200.chr.ord, 255.chr.ord
#==#
# The encoding tag rides along to every derived string.
b = "abc".b
p b.encoding.to_s, b.dup.encoding.to_s, b.upcase.encoding.to_s
p b.reverse.encoding.to_s, b[1].encoding.to_s, (b * 2).encoding.to_s
p (b + b).encoding.to_s, b.to_s.encoding.to_s
p "a,b".b.split(",").map { |x| x.encoding.to_s }
p "abc".b.chars.map { |x| x.encoding.to_s }
#==#
# Two byte strings concatenate to a byte string however high their bytes go;
# an ASCII-only byte string combined with UTF-8 TEXT upgrades to UTF-8.
p 110.chr + 248.chr
p (110.chr + 248.chr).encoding.to_s
p ("abc".b + "é").encoding.to_s
p ([255].pack("C*") + "a").encoding.to_s
p "abc".b.gsub("a", "é").encoding.to_s
#==#
# force_encoding records the tag; String#inspect is UTF-8 even for a byte string.
p "abc".force_encoding("US-ASCII").encoding.to_s
p "abc".force_encoding("BINARY").encoding.to_s
p "abc".b.force_encoding("UTF-8").encoding.to_s
p "abc".b.inspect.encoding.to_s
p "abc".encoding.to_s, "".encoding.to_s
#==#
# A bare `*` in a parallel assignment absorbs the middle without a name.
first, *, last = [1, 2, 3, 4]
p first, last
*, z = 7, 8, 9
p z
(m, *), n = [1, 2], 3
p m, n
#==#
# An empty keyword splat passes no argument at all, including through `...`
# and anonymous `**` forwarding.
h = {}
def f(*a) = a
p f(**h), f(1, **h), f(**{}, **h)
def g(**) = f(**)
p g, g(k: 1)
def d(...) = f(...)
p d(3, 4), d(1, z: 2)
def q(a, b = 2) = [a, b]
p q(1, **h)
def kw(a:, **o) = [a, o]
p kw(**{a: 1}), kw(**{a: 1, b: 2})
#==#
# An anonymous Struct / Data inspects without a class name.
p Struct.new(:a, :b).new(1, 2), Struct.new(:a, keyword_init: true).new(a: 1).to_s
p Data.define(:x).new(x: 1)
S1 = Struct.new(:q)
p S1.new(1)
#==#
# `method_missing` / `respond_to_missing?` defined on one object's singleton.
o = Object.new
def o.method_missing(n, *a) = n.to_s.start_with?("get_") ? n.to_s.sub("get_", "") : super
def o.respond_to_missing?(n, p = false) = n.to_s.start_with?("get_") || super
p o.get_x, o.respond_to?(:get_y), o.respond_to?(:zz)
begin; o.zzz; rescue NoMethodError => e; p e.name; end
#==#
# `to_enum(:m)` drives a private top-level method, as `send` would.
def gen
  return to_enum(:gen) unless block_given?
  yield 1
  yield 2
end
p gen.map { _1 + 1 }, gen.to_a
#==#
# Methods registered through the metaclass are singleton methods.
obj = Object.new
class << obj
  def greet = "hi"
  attr_accessor :name
end
p obj.singleton_methods.sort
#==#
# Value objects with their own `hash`/`eql?` are one Hash key, one Set member,
# and one element under `uniq` and the Array set operators.
class VK
  attr_reader :n
  def initialize(n) = @n = n
  def ==(o) = o.is_a?(VK) && n == o.n
  alias eql? ==
  def hash = n.hash
  def inspect = "VK#{n}"
end
a, b, c = VK.new(1), VK.new(1), VK.new(2)
p [a, b, c].uniq, [a, b, c].tally, {a => 1}[b], {a => 1}.key?(b)
hh = {}
hh[a] = :x
hh[b] = :y
p hh, [a, c] - [b], [a] & [b], [a] | [b, c]
p Set[a, b, c].size, Set.new([a, b]).include?(VK.new(1)), [a, b].to_set.size
p({VK.new(3) => 1, VK.new(3) => 2})
class OnlyHash
  def hash = 1
end
p [OnlyHash.new, OnlyHash.new].uniq.size
#==#
# Comparable is mixed into every built-in ordered class.
p [:a, Rational(1, 2), Complex(1, 1), Time.at(0), 1, 1.0, "s"].map { _1.is_a?(Comparable) }
p Comparable === :s, Numeric.is_a?(Comparable)
#==#
# Unary operator methods: user `-@`/`~`, and the built-ins reached by name.
class UN
  def -@ = :neg
  def ~ = :inv
end
p(-UN.new, ~UN.new)
p [1, 2].map(&:-@), 5.send(:~), 2.5.send(:-@), nil.send(:!), 3.send(:!)
p ~(2**70), (2**70).send(:~), ~5, ~-1
#==#
# Enumerator#with_object without a block.
e = [4, 5].each.with_object([])
p e.to_a, e.each { |x, acc| acc << x }
p [1, 2].map.with_object(:m).to_a
#==#
# Module#constants lists a module's own (and inherited) constants, unqualified.
class CM; X = 1; Y = 2; class I; end; module J; end; end
p CM.constants.sort
class CN < CM; const_set(:Z, 3); end
p CN.constants.sort, CN.constants(false), CN::Z
module CQ; W = 1; end
class CR; include CQ; end
p CR.constants, CQ.constants, Class.new.constants
#==#
# A class or module never bound to a constant has no name.
k = Class.new
p k.name, Module.new.name, Struct.new(:a).name, k.new.class.name
p Class.new(StandardError).name, String.singleton_class.name
K2 = Class.new
p K2.name
#==#
# Each ternary branch is an `arg`, so it may be an assignment.
def memo_g(g = nil) = g ? @g = g : @g
p memo_g(4), memo_g, memo_g(7)
x = 3
y = x > 2 ? z = 10 : 0
w = x > 5 ? 1 : v = 2
a = 0
p y, z, w, v, (true ? a += 5 : 0), a
#==#
# `curry` waits for the MINIMUM arity; `curry(n)` overrides it, and a lambda
# refuses an `n` outside its own min..max.
p ->(a, b = 1) { a + b }.curry[1], ->(a, b = 1) { a + b }.curry(2)[1][5]
p ->(*a) { a }.curry[], ->(*a) { a }.curry(3)[1][2][3], ->(a, b: 2) { [a, b] }.curry[1]
p proc { |a, b| [a, b] }.curry[1][2], proc { |a, b| [a, b] }.curry(3)[1][2][3]
begin; ->(a, b) {}.curry(3); rescue ArgumentError => e; p e.message; end
begin; ->(a, b = 1) {}.curry(0); rescue ArgumentError => e; p e.message; end
def cm(a, b = 2) = a + b
def cs(a, *r) = [a, r]
p method(:cm).curry[1], method(:cs).curry[1], method(:cs).curry(3)[1][2][3]
begin; method(:cm).curry(3); rescue ArgumentError => e; p e.message; end
#==#
# A Time keeps its exact Rational instant: a Float's own binary value, a third
# of a second, nanoseconds from `Time.at(s, n, :nsec)`.
t = Time.at(1700000000, 123456789, :nsec).utc
p t, t.usec, t.nsec, t.subsec, t.to_r, t.to_i, t.round(3), t.floor(1), t.ceil(2)
p Time.at(1.1).utc, Time.at(1.1).nsec, Time.at(1.5).utc, Time.at(Rational(1, 3)).utc
p Time.at(1, 500, :millisecond).utc, Time.at(1, 5).utc.usec, Time.at(0).utc.subsec
p Time.at(2.5).utc.round, Time.at(-1.5).utc.round, Time.utc(2000) + Rational(1, 3)
p Time.utc(2000) - Time.utc(1999), (Time.utc(2000) + 1.5).usec
begin; Time.at(1, 5, :foo); rescue ArgumentError => e; p e.message; end
begin; Time.at(nil); rescue TypeError => e; p e.message; end
begin; Time.utc(2000) + Time.utc(2000); rescue TypeError => e; p e.message; end
begin; Time.utc(2000) - "x"; rescue TypeError => e; p e.message; end
begin; Time.utc(2000) < 5; rescue ArgumentError => e; p e.message; end
#==#
# Fixed offsets and the zone-mode readers; `utc`/`localtime` convert in place.
f = Time.new(2024, 1, 2, 3, 4, 5.5r, "+09:30")
p f, f.to_s, f.utc_offset, f.zone, f.utc?, f.to_a, f.iso8601, f.xmlschema(2)
p Time.at(0, in: "-03:00"), Time.at(0, in: "Z").utc?, Time.at(0, in: 3600), Time.at(0, in: "C")
p Time.at(0).getlocal("+05:45").asctime, Time.utc(2000).localtime("-02:00"), f.getutc
g = Time.new(2000, 1, 1, 0, 0, 0, "+01:00")
g.utc
p g, g.utc?, g.zone, Time.utc(2000).to_a, Time.utc(2000).deconstruct_keys([:year, :zone])
p Time.utc(2000) == Time.new(2000, 1, 1, 9, 0, 0, "+09:00"), Time.utc(2000).eql?(Time.at(946684800).utc)
p Time.utc(2000).hash == Time.at(946684800).hash, [Time.utc(2001), Time.utc(2000)].max
begin; Time.at(0, in: "bad"); rescue ArgumentError => e; p e.message; end
begin; Time.new(2000, 1, 1, 0, 0, 0, "+09:00", in: "Z"); rescue ArgumentError => e; p e.message; end
#==#
# Time.utc / Time.gm field arguments, as MRI's time_arg reads them.
[[2024, "feb", 29, 1, 2, 3.25], [2024, 2, 30], [2024, 4, 31], [2024, 1, 1, 24], [2024, 1, 1, 0, 0, 60],
 [2024, "3", 4], ["2024"], [2024, 1, 1, 0, 0, 0, 5], [2024, 1, 1, 0, 0, 1.5r],
 [2024, 1, 0], [2024, 1, 32], [2024, 13], [2024, 1, 1, 24, 1], [2024, "xyz"], [2024, 1, 1, 0, 0, "1.5"]].each do |a|
  p Time.utc(*a)
rescue ArgumentError => e
  p e.message
end
#==#
# strftime, ported from MRI strftime.c: widths, flags, colons, %N digits.
t = Time.at(1700000000, 123456789, :nsec).utc
f = Time.new(2024, 1, 2, 3, 4, 5.5r, "-03:30")
%w[%N %3N %12N %L %5L %z %:z %::z %:::z %Z %^a %#b %#p %^#p %10Y %-10Y %_5m %05d %^c %-I %s
   %+ %-z %_z %010z %_10z %-10z %10:z %#Z %10Z %5% %E %Ey %Od %EQ %3:z %: %v %G %g %C %U %W %V].each do |d|
  p [d, t.strftime(d), f.strftime(d)]
end
%w[abc% %- %5].each { |d| begin; t.strftime(d); rescue ArgumentError => e; p e.message; end }
#==#
# The local zone follows ENV["TZ"]; a repeated fall-back hour is the later one.
ENV["TZ"] = "America/New_York"
w = Time.local(2024, 1, 15, 12, 30)
s = Time.local(2024, 7, 4, 9, 0, 0.25r)
p w, s, w.zone, s.zone, w.utc_offset, s.isdst, s.to_a, Time.at(0), Time.new(2000, 6, 1)
p Time.local(2024, 3, 10, 2, 30), Time.local(2024, 11, 3, 1, 30), Time.utc(2000, 6, 1).localtime
p s.strftime("%Z %z %:z %s"), w.getutc
#==#
# `\` in a %w/%i body: escaped whitespace joins a word, an escaped delimiter
# is the delimiter itself, and nothing escaped nests or closes.
p %w[a\ b c\] d\\e f\ng h\[i], %W[a\ b x#{1}\ y z\]], %i[a\ b c], %w(a\(b), %w<a\>b>
#==#
# Time.new(string), as MRI's time_init_parse reads it; a zone in the string
# overrides in:.
ENV["TZ"] = "America/New_York"
["2024-01-02 03:04:05", "2024-01-02T03:04:05.5 +09:00", "2024-01-02 03:04:05.123456789123", "2024",
 "2024-01-02 03:04:05 UTC", " 2024", "abc", "24-01-01 00:00:00", "2024-1-02 00:00:00", "2024-01-02",
 "2024-01-02 03:04", "2024-01-02 03.5", "2024-01-02 03:04:05.", "2024-01-02 03:04:05 +09:00 x",
 "2024-16-02 00:00:00", "2024-01-02 03:04:05 EST", "2024-01-02 24:00:00", "2024-01-02x"].each do |s|
  t = Time.new(s)
  p [s, t, t.zone, t.subsec]
rescue ArgumentError => e
  p [s, e.message]
end
p Time.new("2024-01-02 03:04:05", in: "+01:00"), Time.new("2024-01-02 03:04:05 +02:00", in: "+01:00")
p Time.new("2024-01-02 03:04:05.987654", precision: 3), Time.new("2024", in: "Z")
#==#
# A Time keys a Hash / Set / uniq by its instant, whatever zone it is viewed in.
h = {Time.utc(2000) => 1}
p h[Time.utc(2000)], h.key?(Time.at(946684800)), [Time.utc(2000), Time.at(946684800, in: "+01:00")].uniq
p [Time.utc(2000), Time.utc(2000)].tally, {Time.utc(2000) => 1, Time.at(946684800, in: "Z") => 2}
require "set"
p Set[Time.utc(2000)].include?(Time.utc(2000)), (Set[Time.utc(2000)] | Set[Time.utc(2000)]).size
require "date"
dt = DateTime.new(2024, 1, 2, 3, 4, 5).to_time
p dt, dt.utc?, dt.zone, dt.utc_offset
#==#
# Required params after the optional ones bind from the END of the arguments;
# the optionals take what is left, left to right, before a *rest does.
def po1(a, b = 5, d) = [a, b, d]
def po2(a, b = a * 2, *c, d) = [a, b, c, d]
def po3(a, b = 1, c = 2, d, e) = [a, b, c, d, e]
def po4(b = 1, c = 2, *r, d, e:, **k) = [b, c, r, d, e, k]
p po1(1, 2), po1(1, 2, 3), po2(1, 2), po2(1, 2, 3), po2(1, 2, 3, 4, 5)
p po3(1, 2, 3), po3(1, 2, 3, 4), po3(1, 2, 3, 4, 5), po4(9, e: 1), po4(1, 2, 3, 4, 5, e: 0, z: 1)
p method(:po1).parameters, method(:po3).parameters, method(:po3).arity, method(:po4).parameters
#==#
# A block's keyword params take only a hash passed AS keywords, and do not
# count as a positional slot for auto-splat or a *rest's trailing params.
pr = proc { |a, k: 1| [a, k] }
p pr.call(1, {k: 2}), pr.call(1, k: 3), pr.call([1, {k: 4}]), pr.call(1), pr.call
pr2 = proc { |a, *d, e: 5, **o| [a, d, e, o] }
p pr2.call(1, 4), pr2.call(1, 4, e: 6, z: 1), pr2.call([1, 2, 3])
pr3 = proc { |a, (b, c), *d, e: 5| [a, b, c, d, e] }
p pr3.call(1, [2, 3], 4), pr3.(1)
[[1, 2]].each { |a, b, k: 0| p [a, b, k] }
def yk = yield(1, 2, k: 3)
yk { |a, b, k:| p [a, b, k] }
yk { |*a, **kw| p [a, kw] }
#==#
# compare_by_identity rehashes the entries already present; Symbols and
# immediates are their own identity.
h = {a: 1, "k" => 2, 3 => 4, nil => 5}
h.compare_by_identity
p h[:a], h.values_at(:a), h.key?(:a), h.fetch(:a), h["k"], h[3], h[nil], h, h.keys
g = {}.compare_by_identity
s = "x"
g[s] = 1
g["x"] = 2
g[:sym] = 3
p g[s], g["x"], g[:sym], g, g.size
#==#
# A top-level define_method defines a public method of Object.
define_method(:tdm) { |a, k: 0| [a, k] }
self.define_method(:tdm2) { 9 }
p tdm(1, k: 2), tdm(1), tdm2, Object.public_method_defined?(:tdm), Object.new.tdm(4)
#==#
# `Const(key: …)` deconstructs through deconstruct_keys, like `{key: …}`.
Pt = Struct.new(:x, :y)
case Pt.new(1, 2)
in Pt(x:, y: 2) then p [:const, x]
end
case Pt.new(1, 2)
in Pt[x:, y: String] then p :no
in Pt(**rest) then p rest
end
Dd = Data.define(:a, :b)
case Dd.new(a: 1, b: 2)
in Dd(a:, b: Integer => bb) then p [a, bb]
end
case {k: 1}
in Hash(k:) then p k
end
#==#
# Range#=== is cover? for String and object ranges too, nil ends included.
class Tmp
  include Comparable
  attr_reader :d
  def initialize(d) = @d = d
  def <=>(o) = d <=> o.d
end
r = Tmp.new(1)..Tmp.new(4)
p r === Tmp.new(3), r === Tmp.new(9), (Tmp.new(1)...Tmp.new(3)) === Tmp.new(3)
p ("a".."z") === "c", ("a".."z") === "cc", ("a".."z") === 5, (Time.at(0)..Time.at(10)) === Time.at(5)
p (case "c" when "a".."z" then 1 else 2 end), (case "zz" when ("y"..) then :yes else :no end)
p Range.new("a", nil), ("a"..).cover?("zz"), (nil.."m"), (nil.."m") === "c", ("a"..).end, (nil..nil)
p ("a"..).to_s, (.."m").to_s, ("a"..).inspect, [("a"..)], ("a"..).size
p((nil..nil).size) rescue p $!.message
p((Time.at(0)..Time.at(5)).size) rescue p $!.message
#==#
# Struct#to_h and Hash#to_h with a block map each pair; a non-pair raises.
St = Struct.new(:a, :b)
p St.new(1, 2).to_h { |k, v| [k.to_s, v * 2] }, Data.define(:x).new(x: 1).to_h { |k, v| [v, k] }
[-> { St.new(1, 2).to_h { 5 } }, -> { {a: 1}.to_h { [1] } }, -> { {a: 1}.to_h { nil } }].each do |f|
  f.call
rescue TypeError, ArgumentError => e
  p [e.class, e.message]
end
#==#
# A rescue-modifier fallback may itself assign.
c = Integer("x") rescue c = :none
a = (raise "q" rescue b = 5)
x = [1].fetch(9) rescue y = 2
p c, a, b, x, y
#==#
# Kernel#loop answers StopIteration#result: the each value, or what a
# generator block returned.
e = [1, 2].each
p (loop { e.next }), (loop { raise StopIteration }), (loop { e.next; break :early })
h = {a: 1}.each
p loop { h.next }
g = Enumerator.new { |y| y << 1; :done }
p loop { g.next }
begin
  g.next
rescue StopIteration => ex
  p ex.result, ex.message
end
#==#
# Binding: locals and self of the captured scope.
x = 1
b = binding
p b.local_variable_get(:x), b.local_variable_defined?(:x), b.local_variable_defined?(:q)
p b.receiver, b.eval("x + 1"), eval("x * 3", b), b.class
b.local_variable_set(:x, 9)
p x
begin
  b.local_variable_get(:nope)
rescue NameError => e
  p e.name, e.message.include?("local variable 'nope' is not defined for #<Binding")
end
def bnd(a) = binding
bb = bnd(7)
p bb.local_variables, bb.local_variable_get(:a), bb.receiver
class Vw
  def initialize(n) = @n = n
  def get_binding = (title = "T#{@n}"; binding)
end
require "erb"
p ERB.new("<%= title %>:<%= @n %>").result(Vw.new(3).get_binding)
[1].each { |z| p local_variables.first(2) }
#==#
# A single-pattern match that fails says why; a missing key raises
# NoMatchingPatternKeyError. `in ^x` matches with ===.
srcs = ['99 => String', 'case 99; in String then 1; in Symbol then 2; end', '[1, 2] => [a]',
        '{a: 1} => {b:}', '5 => String | Symbol', '[1, 2] => [*, 3, *]', '[1] => [*, 1, 2, *]',
        '{a: 1, b: 2} => {a: 1, **nil}', '5 => [x]', '5 => {a:}', '[1, [2, 3]] => [_, [_, String]]',
        '{a: {b: 1}} => {a: {b: String}}', '[1, 2, 3] => [_, *, 4]', '[1] => [_, _, *]',
        'x = 1; 2 => ^x', 'nil => Integer => n', 'case 5; in Integer if false; end',
        'case 5; in x unless true; end', '{a: 1} => {}', '[{a: 1}] => [{b:}]', '[1] => []',
        'x = (1..3); 5 => ^x', 'Struct.new(:x).new(1) => {x: String}']
srcs.each do |s|
  eval(s)
rescue NoMatchingPatternKeyError => e
  p [e.class, e.message, e.key, e.matchee]
rescue NoMatchingPatternError => e
  p [e.class, e.message]
end
r = (1..10)
c = Integer
case 5
in ^r then p :pinrange
end
case 3
in ^c then p :pinclass
end
#==#
# StringIO writes at the cursor (overwriting), or at the end in "a" mode.
require "stringio"
io = StringIO.new
io.puts "a", [1, [2]]
io.print "b"
io << "c\n"
io.printf("%d|%s", 5, "x")
io.putc "A"
io.putc 66
p io.string, io.pos
r = StringIO.new("ab\ncd")
p r.readline, r.readline
begin
  r.readline
rescue EOFError => e
  p e.message
end
r.string = "zz"
p r.read, r.pos, StringIO.new("héllo").each_char.to_a, StringIO.new("x").closed?
s = StringIO.new("q")
s.close
p s.closed?
s2 = StringIO.new("hello")
s2.write("J")
s3 = StringIO.new("ab", "a")
s3.write("c")
s4 = StringIO.new("hello")
s4.read(2)
s4 << "XY"
p s2.string, s3.string, s4.string, s4.pos
#==#
# Kernel output goes through $stdout / $stderr, so a StringIO captures it.
require "stringio"
$stdout = StringIO.new
puts "captured"
print "x"
p 1
printf("%d\n", 2)
putc ?Z
out = $stdout.string
$stdout = STDOUT
p out
$stderr = StringIO.new
warn "w1"
warn "a", ["b", "c\n"]
err = $stderr.string
$stderr = STDERR
p err
def capture_out
  old = $stdout
  $stdout = StringIO.new
  yield
  $stdout.string
ensure
  $stdout = old
end
p capture_out { puts "in"; print 1, 2 }
puts "back"
#==#
# ── Proc/Method/Symbol#to_proc composition with any callable (proc_compose_to_*) ──
class Hundred; def call(x) = x * 100; end
f = ->(x) { x + 1 }
m = 2.method(:+)
p (f >> Hundred.new).(1), (f << Hundred.new).(1), (m >> f).(1), (m << f).(1), (m >> Hundred.new).(1)
p (proc { |x| x } >> f).lambda?, (proc { |x| x } << f).lambda?, (f << proc { |x| x }).lambda?
p (m >> f).lambda?, (m << proc { |x| x }).lambda?, (proc { |x| x } << m).lambda?
u = :upcase.to_proc
p u.lambda?, u.arity, (u >> :reverse.to_proc).("ab"), (u << ->(x) { x * 2 }).("a")
p((f >> 5 rescue $!), (m << nil rescue $!))
#==#
# ── superclass skips user modules; anonymous classes are classes, not metaclasses ──
module Mixed; end
class WithMixin; include Mixed; end
class Below < WithMixin; end
p WithMixin.superclass, Below.superclass, WithMixin.ancestors.take(3)
anon = Class.new(StandardError)
p anon.ancestors.take(3) == [anon, StandardError, Exception], anon.singleton_class?
begin; raise anon, "m"; rescue => e; p [e.message, e.class == anon]; end
begin; raise Class.new(KeyError), "k"; rescue IndexError => e; p e.message; end
#==#
# ── a user method_missing is public; BasicObject's stays private ──
class Ghost; def method_missing(m, *a) = [m, a]; def respond_to_missing?(*) = true; end
p Ghost.new.method_missing(:zz, 1), Ghost.public_method_defined?(:method_missing)
p Ghost.instance_methods(false), Ghost.private_instance_methods(false)
p((Object.new.method_missing(:x) rescue $!.message))
#==#
# ── singleton_methods lists no synthetic class-body entry ──
class SingOrder
  def self.b = 1
  [1].each { }
  def self.a = 2
  class << self; attr_accessor :c; end
end
o = Object.new
def o.z = 1
def o.y = 2
p SingOrder.singleton_methods.sort, o.singleton_methods.sort
#==#
# ── any?/all?/none?/one? with a pattern, and without a block ──
p [nil, 1].all?, [false].all?, [].all?, [1, "a"].all?(Integer), [1, 2].all?(1..2)
p [1, 2].any?(2..3), [1, 2].any?(String), [nil].any?, [nil].none?, [1, 2].none?(3), [1, 2].none?(2)
p [1, nil].one?, [1, 1].one?, [1, 2].one?(1), %w[ab cd].one?(/a/), %w[ab cd].all?(/\w/)
p (1..3).all?(Integer), (1..3).none?(5), {a: 1}.any?([:a, 1]), {a: 1}.all?(Array)
#==#
# ── short-circuiting Enumerable over an infinite generator / endless range ──
g = Enumerator.new { |y| a = 0; loop { y << a; a += 1 } }
p g.take_while { _1 < 5 }, g.find { _1 > 5 }, g.include?(4), g.any? { _1 > 3 }, g.any?(3)
p g.all? { _1 < 3 }, g.none? { _1 > 3 }, g.one?(2..3), g.find_index(3), g.find_index { _1 > 2 }
p g.each { |x| break x if x > 3 }, g.each_with_index { |x, i| break [x, i] if x > 3 }
p g.each_slice(2) { |s| break s if s[0] > 2 }, g.each_cons(3) { |s| break s if s[0] > 2 }
p g.find(-> { :none }) { _1 > 2 }, g.lazy.take_while { _1 < 3 }.to_a, g.each_slice(2).find { _1[0] > 3 }
p (1..).find { _1 > 3 }, (1..).take_while { _1 < 3 }, (1..).find_index(3), (1..).any?(5), (1..).member?(4)
p (1..).each_with_index { |x, i| break i if x > 3 }, (1..).each_slice(2).find { _1[0] > 3 }
#==#
# ── the streamed walk interleaves the generator with the block, once ──
log = []
g = Enumerator.new { |y| 3.times { |i| log << "g#{i}"; y << i }; log << "end"; :r }
p g.each { |x| log << "b#{x}" }, log
log.clear; p g.find { |x| log << "f#{x}"; x == 1 }, log
log.clear; p g.lazy.map { log << "m#{_1}"; _1 }.first(2), log
e = Enumerator.new { |y| y << 1; y.yield 2, 3; y << [4, 5]; :done }
p e.take_while { |a| true }, e.find_index { |a, b| b == 3 }, e.any? { |a, b| b == 3 }
p e.include?([2, 3]), e.each_with_index { |x, i| }, e.each_with_object([]) { |x, m| m << x }
#==#
# ── %a hex floats, Integer#ord, Exception#message via to_s, bare native self-calls ──
puts "%a" % 1.5, "%.0a" % 1.5, "%A" % 0.1, "%a" % 5e-324, "%+a" % 0.0, "%10.2a|" % -3.25, "%#.0a" % 1.0
p 65.ord
class E < StandardError; def to_s = "custom"; end
e = E.new; p e.message, e, e.full_message(highlight: false).lines.first.include?("custom (E)")
p [1, 2, 3].each_slice(2).each_with_index { |a, i| }, {a: 1}.each_with_object([]).to_a
S = Struct.new(:a, :b) do
  def go = [members, to_a, to_h]
end
p S.new(1, 2).go
#==#
# ── an undefined constant raises NameError (after const_missing); X ||= v guards with defined? ──
module A; class Foo; def m = Bar; end; end
begin; A::Foo.new.m; rescue NameError => e; p e.message, e.name, e.receiver; end
begin; Nope; rescue NameError => e; p e.message, e.name, e.receiver; end
p((Missing rescue :rescued))
Lazy ||= 3; p Lazy
module M; end; M::Q ||= 4; p M::Q
Z = nil; p Z, defined?(Z)
#==#
# ── const_missing on Object answers a bare missing constant ──
class Object; def self.const_missing(n) = "cm:#{n}"; end
p Zed
#==#
# ── defined? of nil-valued variables and of super ──
@x = nil; $g = nil
p defined?(@x), defined?(@y), defined?($g), defined?($nope), defined?(super)
class Base; def m = 1; def self.k = 1; end
class Sub < Base
  def m = defined?(super)
  def n = defined?(super)
  def to_s = defined?(super)
  def self.k = defined?(super)
  def self.j = defined?(super)
  def initialize; @q = nil; end
  def iv = [defined?(@q), defined?(@r)]
end
p Sub.new.m, Sub.new.n, Sub.new.to_s, Sub.k, Sub.j, Sub.new.iv
module Mo; def m = defined?(super); end
class C1; include Mo; end
p C1.new.m
#==#
# ── Hash.new argument checks; endless range before => / | in a pattern ──
begin; Hash.new(1) { }; rescue => e; p e.message; end
begin; Hash.new(1, 2); rescue => e; p e.message; end
p Hash.new(capacity: 3), Hash.new(capacity: 3)[:x], Hash.new(3, capacity: 2)[:x]
case {major: 3}
in {major: 2.. => mj} then p mj
end
[nil, 7, 0].each { |v| case v; in 1.. | nil then p [:a, v]; in Integer => i if i.zero? then p [:z, i]; end }
#==#
# ── pp breaks at 80 columns (PrettyPrint) ──
pp (1..30).to_a
pp({a: "x" * 50, b: "y" * 50, "str" => [1] * 30, 2 => nil, :"a b" => 1, :+ => 2, :a? => 3})
pp [{name: "alpha" * 5, list: (1..20).to_a}, "z" * 40]
S2 = Struct.new(:aaaaaaaaaaaaaaa, :bbbbbbbbbbbbbbbbbbbbb, :ccccccccccccccccc)
pp S2.new("x" * 30, "y" * 30, [1] * 10), Struct.new(:a).new(1), Data.define(:z).new(z: 1)
D2 = Data.define(:width, :height); pp D2.new(width: "w" * 40, height: "h" * 40)
pp "line one\nline two\n" * 3
pp (1..10), (1...), ("a".."c"), (1.0..2.5), (..5)
a = [1, 2]; a << a; pp a
h = {k: 1}; h[:self] = h; pp h
x = pp({a: 1}, [2]); p x, pp
pp "abc".match(/(?<x>a)(b)?(z)?/), Set[*1..30]
pp({deep: {deeper: {deepest: ["x" * 20, "y" * 20, "z" * 20, "w" * 20]}}})
#==#
# ── require of a native library: true once, then false; preloaded and dependency-loaded ones false ──
%w[json json.rb thread rbconfig pp prettyprint time date digest/md5 digest tempfile tmpdir fileutils].each do |l|
  puts "#{l} #{require(l)}"
end
p((begin; require "comparable"; rescue LoadError => e; e.class; end))
#==#
# ── pretty_inspect exists once pp is loaded ──
p 1.respond_to?(:pretty_inspect)
begin; 1.pretty_inspect; rescue NoMethodError => e; p e.class; end
pp :loaded
p [1, {a: 2}].pretty_inspect, "x".pretty_inspect
#==#
# ── to_enum over a user method: each / StopIteration#result answer its return; size is nil or the size block's ──
def gen
  return to_enum(:gen) unless block_given?
  yield 1; yield 2; r = yield 3; [:ret, r]
end
e = gen
p e.next, e.next, e.next
begin; e.next; rescue StopIteration => x; p x.result; end
p e.each { }, e.to_a, e.map { _1 * 2 }, e.size, e.first(2), e.include?(2)
class C; include Enumerable; def each; yield 1; yield 2; :done; end; end
c = C.new.to_enum
p c.each { }, c.to_a, c.next, c.with_index.to_a, c.each_with_index { }, c.select(&:odd?)
begin; c.next; c.next; rescue StopIteration => x; p x.result; end
p [1, 2].to_enum.size, [1, 2].to_enum(:map).size, [1, 2].each.size, {a: 1}.to_enum.size, [1, 2].to_enum { 9 }.size
p [1, 2, 3].enum_for(:each_slice, 2) { |n| n * 10 }.size, [1, 2].to_enum.each { }
#==#
# ── an infinite Float orders against a Bignum past the double range ──
big = 10**400
p Float::INFINITY > big, big < Float::INFINITY, -Float::INFINITY < -big, Float::INFINITY <=> big, big <=> Float::INFINITY
p [big, Float::INFINITY, 1.0].max, [big, -Float::INFINITY].min, (Float::NAN <=> big), Float::INFINITY == big
#==#
# ── a Float answers none of the Integer-only methods ──
%i[gcd lcm ceildiv chr digits bit_length times even? odd? pred succ pow allbits? size next].each do |m|
  a = %i[gcd lcm ceildiv pow allbits?].include?(m) ? [2] : []
  r = begin; 6.0.public_send(m, *a); rescue NoMethodError => e; e.message; end
  puts "#{m}: #{r.inspect}"
end
#==#
# ── a negative base to a non-integral power is Complex (on-axis results are exact) ──
p (-8.0) ** 0.5, (-1.5) ** -0.5, (-4) ** 1.5, (-4) ** 2.5, (-2) ** 2.0, (-8.0) ** 3.0, (-9) ** 0.5
#==#
# ── Module#<=> ──
module W; end; class A; end; class B < A; include W; end
p B <=> A, A <=> B, A <=> A, A <=> String, B <=> W, W <=> B, A <=> 3, Integer <=> Comparable, String <=> Integer
#==#
# ── Hash#<= < >= > are the sub-/superset predicates ──
p({a: 1} <= {a: 1, b: 2}, {a: 1} < {a: 1}, {a: 1} >= {}, {a: 2} <= {a: 1, b: 2}, {a: 1} > {}, {a: 1.0} <= {a: 1}, {} < {x: nil})
begin; {a: 1} <= 3; rescue TypeError => e; p e.message; end
begin; [1] <= 3; rescue NoMethodError => e; p e.message, e.receiver; end
#==#
# ── string escapes: octal, control, unknown, line continuation, multibyte; regexp backreferences untouched ──
x = "b"
p "\101\0\012\7a\08", "#{x}\101", "aa".gsub(/(a)\1/, "Z"), "abab".match?(/(ab)#{"\\1"}/), "\1".bytes, :"\101", %Q(\101)
p "\q\w\(", "a\
b", "\C-a", "\ca", "\c?", "\u00e9\x41", :"a\qb", "\é", %q(\é), %w[\é a\ b], "x\#{y}", "\s\a", "#{x}\é", "é\\"
puts <<~E
  t\101\q
E
#==#
# ── find(ifnone) on Array and Hash ──
p [1, 2, 3].detect(-> { :none }) { _1 > 5 }, [nil].find(-> { :x }) { true }, [1].find(proc { 7 }) { false }
p({a: 1}.find(-> { :h }) { false }, {a: 1}.find(-> { :h }) { true }, (1..3).find(-> { :r }) { _1 > 9 })
#==#
# ── Struct/Data construction and Struct#[] bounds ──
D = Data.define(:a, :b, :c)
[{}, {a: 1}, {a: 1, b: 1, x: 1}, {a: 1, b: 2, c: 3, x: 4}, {x: 1, y: 2}].each { |h| puts((D.new(**h).inspect rescue $!.message)) }
puts((D.new({a: 1}) rescue $!.message), (D.new(1, 2, 3, 4) rescue $!.message), D.new(1, 2, 3).inspect)
K = Struct.new(:a, :b, keyword_init: true)
N = Struct.new(:a, :b)
[[1, 2], [{a: 1}], [{a: 1, c: 2, d: 3}], [], [{a: 1}, 2], [{"a" => 1}]].each do |a|
  [K, N].each { |s| puts "#{s} #{a.inspect} -> #{(s.new(*a).inspect rescue "#{$!.class}: #{$!.message}")}" }
end
p N.new(a: 1, b: 2), N.new({a: 1, b: 2}), K.new(a: 1, b: 2)
s = N.new(1, 2)
[5, -3, 2, -2, :z, "b", 1.9, nil].each { |i| puts "[#{i.inspect}] #{(s[i].inspect rescue "#{$!.class}: #{$!.message}")}" }
[5, :z].each { |i| r = begin; s[i] = 0; rescue => e; "#{e.class}: #{e.message}"; end; puts "[#{i.inspect}]= #{r}" }
s[:a] = 9; s[-1] = 8; p s
#==#
p (1..5).each_slice(2).to_h rescue p $!
p [[1]].to_h rescue p $!
p (1..2).to_h rescue p $!
p (1..2).to_h { [_1] } rescue p $!
p (1..2).to_h { nil } rescue p $!
p (1..2).to_h { [_1, _1 * 2] }, [3, 4].each_with_index.to_h, ('a'..'b').to_h { [_1, 1] }
p({a: 1}.to_h { true }) rescue p $!
class ToHE; include Enumerable; def each; yield [1, 2]; yield 3; end; end
p ToHE.new.to_h rescue p $!
#==#
p "abc".gsub("b", '\\\\'), "abc".sub("b", '<\0>'), "abc".sub("b", '<\&\&>'), "abc".gsub("b", '\`|\''), "a.c".sub(".", '[\0]'), "abc".sub("b", '\1x')
p "abc".gsub("", "-"), "aXbX".gsub("X", "X" => "1"), "a.b.c".gsub(".", "\\&\\&"), "a+b".sub("+", "\\\\+")
p "ab".gsub(/./, Hash.new("z")), "ab".gsub(/a/, Hash.new { |h, k| k * 3 }), "ab".gsub(/a/, {"a" => 1})
p(("x".gsub("x", 1) rescue $!), ("a".sub("a", :b) rescue $!))
o = Object.new; def o.to_str = "S"; p "a".sub("a", o)
#==#
"xaxbx".gsub(/x/, "y"); p $~
"xaxbx".gsub("x", "y"); p $~, $~.pre_match, $~.begin(0)
"abc" =~ /a/; "q".gsub(/z/, "y"); p $~
"abc" =~ /a/; "q".sub("z", "y"); p $~
"xx".sub("x", "y"); m = $~; p m; p m.regexp; p m, m.to_s, m.captures
"a.c".sub(".", "-"); p $~.regexp
"abc".sub("b") { p $~; 1 }
"xaxbx".scan("x"); p $~, $~.pre_match
"xaxbx".scan(/x/); p $~
"xaxbx".scan("q"); p $~
#==#
s = +"abc"; s["b"] = "BB"; p s
s = +"hello"; s[/l+/] = "L"; p s, $~
s = +"John Smith"; s[/(\w+) (\w+)/, 2] = "Doe"; p s
s = +"John Smith"; s[/(?<f>\w+) (?<l>\w+)/, "f"] = "Jane"; p s
s = +"John Smith"; s[/(?<f>\w+) (?<l>\w+)/, :l] = "X"; p s
[["z"], [/z/], [/(a)/, 2], [/(a)/, -3], [/(a)|(b)/, 2], [/(a)/, "zz"]].each do |idx|
  s = +"ab"
  begin; s[*idx] = "q"; rescue => e; p e; end
end
s = +"ab"; (s[/(a)/] = 5) rescue p $!
s = +"日本語"; s["本"] = "x"; p s; s[/語/] = "yy"; p s
s = +"ab"; r = (s[/(a)/, -1] = "Q"); p r, s
#==#
p "abc".match("b"), $~, "abc".match?("b"), "a.c".match("."), "abc" =~ /(?<x>b)(c)/, $~, /(?<x>b)(?<y>z)?/.match("b")
p(/b/.match("abcb") { |m| m.pre_match }, /b/.match("abcb", 2).pre_match, /b/.match("abcb", -1).begin(0), /b/.match("abc", -5), /\Ab/.match("ab", 1), /(?<=a)b/.match("ab", 1))
p /b/.match?("abc", 2), /b/.match?(nil), /b/.match(nil), $~
p "abcb".match("b", 2).begin(0), "abc".match("b") { 5 }, "abc".match?("b", 1), ("abc".match(1) rescue $!), ("abc".match?(nil) rescue $!)
p "a.c".scan("."), "a b#c-d".scan(" "), "x?y".scan("?"), ("ab".scan(1) rescue $!), :abc.match?("b"), :abc.match?(/z/), "ab".match(/(?<a>a)/) { |m| m[:a] }
#==#
a = [1, 2, 3]; a[0..1] = 9; p a; a[5] = 1; p a; a[1, 0] = [7, 8]; p a
a = [1, 2, 3]; a[0, 2] = 9; p a; a[1..] = []; p a; a[..0] = [4, 5]; p a; a[10..12] = 0; p a
a = [1, 2]; a[-1, 1] = [:x, :y]; p a; a[1...-1] = :z; p a; a[-1..] = nil; p a
[[-9], [-9, 1], [0, -1], [-9..1]].each { |i| b = [1, 2]; begin; b[*i] = 0; rescue => e; p e; end }
a = [1, 2]; (a[nil] = 1) rescue p $!; a[1.9] = :f; p a
o = Object.new; def o.to_ary = [:t, :u]; a = [1, 2]; a[0, 1] = o; p a
x = [1, 2, 3]; p(x[0, 2] = 5); p x
a = [1, 2].freeze; (a[0, 1] = 3) rescue p $!
#==#
a = [1, 2, 3]; i = [0, 2]; a[*i] = 9; p a
h = {}; k = [:x]; h[*k] = 1; p h
class SplatAset; def []=(*a); p(a); end; end; SplatAset.new[*[1, 2]] = 3
s = +"ab"; idx = ["a"]; s[*idx] = "q"; p s
s = +"ab"; (s[nil] = "x") rescue p $!
s = +"ab"; s[1.5] = "x"; p s
#==#
p global_variables.sort.first(8), global_variables.size, global_variables.include?(:$stdout)
$gv_probe = 1; $gv_nil = nil; p global_variables.include?(:$gv_probe), global_variables.include?(:$gv_nil), global_variables.size
"ab" =~ /(a)(b)/; p global_variables.grep(/\d/).sort, global_variables.size
"ab" =~ /x/; p global_variables.grep(/\d/).sort
#==#
p (1..3).lazy.class == Enumerator::Lazy, Enumerator::Lazy.ancestors.first(3), 1.step(3).instance_of?(Enumerator::ArithmeticSequence), Enumerator::Yielder.ancestors.first(2)
Enumerator.new { |y| p y.class == Enumerator::Yielder; y << 1 }.to_a
p Enumerator::Lazy, Enumerator::ArithmeticSequence, Enumerator::Yielder
#==#
p :$!, :"$-w", :"$-", :"$12", :"$1a", :"$a1", :"$~x", :"$-ww", :"$0", :"$-0", :"$\"", :"$_", :"$__a", :"$9", :"@1", :"$", :"$?"
p %i[$! $; $,].map(&:inspect)
#==#
r = Rational(7, 3)
p r.floor(1), r.ceil(1), r.truncate(1), r.round(1), r.floor(-1), r.ceil(-1), r.round(0), r.floor(0), r.truncate, (-r).truncate, (-r).truncate(2)
p Rational(5, 2).round, Rational(-5, 2).round, Rational(5, 2).round(half: :even), Rational(5, 2).round(half: :down), Rational(-5, 2).round(half: :down), Rational(25, 100).round(1, half: :even), Rational(35, 100).round(1, half: :down)
p Rational(4, 1).floor(1), Rational(123, 1).round(-1), Rational(125, 1).round(-1, half: :even), Rational(1, 3).ceil(3), (r.floor(1.5) rescue $!), (r.round(half: :foo) rescue $!), (r.floor(nil) rescue $!)
#==#
o = Object.new; def o.hi = 1; c = o.clone; p c.respond_to?(:hi), c.hi, c.singleton_methods, o.dup.respond_to?(:hi)
module CloneExt; def ext = 2; end
o2 = Object.new; o2.extend(CloneExt); p o2.clone.ext, o2.dup.respond_to?(:ext), o2.clone.singleton_class.include?(CloneExt), o2.clone.is_a?(CloneExt), o2.dup.is_a?(CloneExt)
s = +"str"; def s.shout = upcase; p s.clone.shout, (s.dup.shout rescue $!.class)
#==#
def anon_norm(s) = s.to_s.gsub(/0x\h{16}/, "X")
c = Class.new; m = Module.new
p anon_norm(c.inspect), c.name, anon_norm(c.to_s), anon_norm(m.inspect), anon_norm(c.new.inspect), anon_norm(Class.new(StandardError).new("hi").inspect), anon_norm(c.ancestors.first(2).inspect)
AnonNamed = c; p AnonNamed.name, AnonNamed.inspect, AnonNamed.new.class
o = Object.new; p o.singleton_class.inspect == "#<Class:#{o.inspect}>"
ac = Class.new { def hi = 1 }; p ac.new.hi, ac.instance_methods(false), ac.superclass, anon_norm(ac.new.singleton_class), ac.new.singleton_class.superclass == ac
#==#
class EndlessOps; def ==(o) = true; def <=(o) = 1; def !=(o) = 2; def ===(o) = 3; def >=(o) = 4; def ok! = 5; end
e = EndlessOps.new; p e == 1, e <= 1, e != 1, e === 1, e >= 1, e.ok!
p((begin; eval("def bad_setter=(v) = 1"); rescue SyntaxError; $!.class; end), (begin; eval("def []=(k, v) = 1"); rescue SyntaxError; $!.class; end))
#==#
x = 10.0; y = 3.3
p x % y, x.divmod(y), -10.0 % 3.3, 10 % 3.3, 10.0.modulo(-3.3), [10.0, 3.3].inject(:%), 7.5.divmod(2), 2.divmod(0.7)
p 5.0 % Float::INFINITY, -5.0 % Float::INFINITY, 5.0.divmod(Float::INFINITY), -0.0 % 5.0, 1e20.divmod(3.0)
p((Float::INFINITY.divmod(2.0) rescue $!), (5.0.divmod(Float::NAN) rescue $!), (1e300.divmod(1e-300) rescue $!), ([1.0, 0.0].inject(:%) rescue $!))
#==#
r = Rational(7, 3)
p r.divmod(Rational(1, 2)), r.divmod(-2), r.divmod(0.5), r.div(-0.5), r.modulo(-2), r % -0.5, r.remainder(-2), Rational(-7, 3).remainder(2), r.remainder(-0.5)
p r.fdiv(2), r.fdiv(-0.5), r.fdiv(0), Rational(-1, 3).fdiv(0), Rational(0).fdiv(0), r.remainder(Float::INFINITY), (2**70).to_r.divmod(Rational(3, 7))
p((r.divmod(0) rescue $!), (r.div(0.0) rescue $!), (r % 0.0 rescue $!), (r.remainder(0) rescue $!), (5 % Rational(0) rescue $!))
p 5 % Rational(2, 3), -5.divmod(Rational(2, 3)), 5.remainder(Rational(2, 3)), (2**70).div(Rational(3, 2)), 5.3 % Rational(1, 2), 2.5.divmod(Rational(1, 3))
#==#
p((2**62).send(:+, 2**62), (-(2**62)).send(:-, 2**62), 3.send(:*, 2**63), 1.+(Rational(1, 4)), 2.*(Rational(1, 4)), 2.-(Rational(1, 4)), 1.0.+(1r), 3.send(:*, Complex(1, 2)))
p((1.send(:+, "a") rescue $!), (1.send(:<, "a") rescue $!), 1.send(:<, 2**64), 2.5.send(:>=, 2), (1.0.send(:<, nil) rescue $!))
#==#
c = Complex(1, 1)
p 2 / c, 2.0 / c, (2**70) / c, 1.send(:/, c), 2.quo(c), 2.0.quo(c), Rational(1, 3) / c, Rational(1, 3).quo(c), c / Rational(1, 3), c.fdiv(2)
p Complex(3, 4) / Complex(1, 2), Complex(-2, 9) / Complex(-9, 2), Complex(1, 2) / Complex(3.0, 4), Complex(9, 8) / 4, Complex(20, 9) / 9.8, Complex(11, 22).fdiv(3), Complex(1, 2).quo(Complex(1, 2))
p Complex(2**70, 1) / Complex(1, 2**65), Complex(-0.0, 2) / Complex(1, 0), Complex(1, 2) / 0.0, 4.quo(2), 4.quo(2.0), 7.quo(Rational(1, 2)), 2.5.quo(2), 1.0.quo(0)
p((Complex(1, 2) / Complex(0, 0) rescue $!), (Complex(1, 2) / 0 rescue $!), (Complex(1, 1) / "x" rescue $!), (1.quo(0) rescue $!))
#==#
o = Object.new; def o.method_missing(n, *a) = n.to_s.start_with?("x") ? [n, a] : super; def o.respond_to_missing?(n, p = false) = n.to_s.start_with?("x") || super
m = o.method(:xq); p m.call(2), m.arity, m.name, m.owner == o.singleton_class, m.receiver.equal?(o), (o.method(:zz) rescue $!.class), o.respond_to?(:xa), o.respond_to?(:za)
class RM; def respond_to_missing?(n, ip) = 1; def method_missing(n, *a) = :mm; end
p RM.new.respond_to?(:q), RM.new.method(:q).call, RM.new.method(:q).owner, RM.new.method(:q).unbind.class
o2 = Object.new; def o2.respond_to_missing?(n, ip) = false; p((o2.method(:x) rescue $!.class))
class CR; def self.respond_to_missing?(n, ip) = "yes"; end; p CR.respond_to?(:zz)
class CR2 < CR; end; p CR2.respond_to?(:zz), CR.respond_to?(:new)
module RMx; def respond_to_missing?(n, ip) = n == :mx; end; class CR3; extend RMx; end; p CR3.respond_to?(:mx), CR3.respond_to?(:my)
class CR4; class << self; def respond_to_missing?(n, ip) = n == :c4; end; end; p CR4.respond_to?(:c4), CR4.respond_to?(:c5)
#==#
c = Complex(1, 1)
p c ** 2, c ** 3, c ** 8, c ** -1, c ** -3, c ** 0, c ** 0.0, c ** 1, c ** Complex(2, 0), c ** Rational(4, 2), Complex(0, 1) ** 2
p c ** 0.5, c ** Rational(1, 2), c ** c, Complex(1, 1) ** Complex(0, 1), Complex(-8) ** Rational(1, 3), Complex(1.5, 2) ** 2.5, Complex(0, 0) ** 0.5, Complex(0, 0) ** Complex(1, 1)
p Complex(1, 2) ** 5, Complex(1, 2) ** -2, Complex(0, 3) ** 3, Complex(0, 3) ** 4, Complex(-2, 0) ** 3, Complex(2, -2) ** 3, Complex(1.5, 2) ** 3, Complex(Rational(1, 2), 1) ** 3, Complex(0.0, 2) ** 3, Complex(-0.0, -2) ** 2
p 2 ** c, 2.0 ** c, 1 ** c, 0 ** c, 1.0 ** c, (-8) ** Complex(1, 0), Complex(1e300, 1e300) ** 2, Complex(3, 4) ** 2**3
p((c ** "x" rescue $!), (c ** (2**64) rescue $!), (Complex(1, 2).pow(3) rescue $!.class))
#==#
r = Rational(2, 3); c = Complex(1, 1)
p r ** 2, r ** -2, r ** 0, r ** 0.0, r ** 0.5, r ** Rational(1, 2), r ** Rational(4, 2), r ** Rational(0), Rational(-2, 3) ** -3, Rational(4) ** -2, r.send(:**, 3), [r, 2].reduce(:**)
p Rational(0) ** -1.0, Rational(0) ** 2, Rational(0) ** 0.5, Rational(1) ** (2**70), Rational(-1) ** (2**70 + 1), Rational(-1) ** -3, Rational(-1) ** Rational(1, 2), Rational(-8, 27) ** Rational(1, 3), Rational(-8, 27) ** 0.5
p Rational(1, 3) ** c, Rational(1) ** c, Rational(5) ** Complex(0, 0), Rational(2, 3) ** 1000 == Rational(2**1000, 3**1000), Rational(1, 10) ** -400 == 10**400, r ** 1e400
p((Rational(0) ** -1 rescue $!), (Rational(0) ** Rational(-1, 2) rescue $!), (Rational(0) ** -2**70 rescue $!), (r ** (2**70) rescue $!), (Rational(0) ** c rescue $!), (r ** "x" rescue $!), (r.pow(2) rescue $!.class))
#==#
p [1, 2, 3].map.each { _1 * 2 }, [1, 2, 3].select.each { _1.odd? }, [1, 2, 3].reject.each { _1.odd? }, [3, 1, 2].sort_by.each { -_1 }, [1, 2, 3].flat_map.each { [_1, _1] }
p [1, 2, 3].each_with_index.each { |x, i| }, [1, 2].each.each { }, {a: 1}.map.each { |k, v| [v, k] }, [1, 2, 3].group_by.each(&:odd?), [1, 2, 3].min_by.each { -_1 }, [1, 2, 3].partition.each(&:odd?)
p [1, 2, 3].find_index.each { _1 == 2 }, {a: 1, b: 2}.select.each { |k, v| v > 1 }, {a: 1, b: 2}.min_by.each { |k, v| -v }, (1..4).map.each { _1 + 1 }, (1..4).select.each(&:even?), [4, 5].filter_map.each { _1 if _1 > 4 }
p [1, 2, 3].take_while.each { _1 < 3 }, [1, 2, 3].detect.each { _1 > 1 }, %w[a b].each_with_index.map.each { |s, i| s * (i + 1) } rescue p $!
o = Object.new; def o.each; yield 3; yield 1; end; o.extend(Enumerable); p o.map.each { _1 * 2 }, o.sort_by.each { _1 }
e = [1, 2, 3].map; p e.each { _1 * 3 }, e.next, e.each { _1 }
#==#
o = Object.new; def o.each; yield 3; yield 1; end; o.extend(Enumerable)
p o.select { _1 > 2 }, o.select.class, o.filter.class, o.select.each { _1 > 2 }, o.method(:select).owner, o.method(:map).arity, o.respond_to?(:select)
v = Object.new; def v.<=>(o) = 0; v.extend(Comparable); p v.clamp(1, 2).equal?(v), v.method(:clamp).owner
#==#
o = Object.new
p((o.select rescue $!), (o.puts("x") rescue $!), (o.format("%d", 1) rescue $!), (o.sleep(0) rescue $!), (o.rand rescue $!), (o.Integer("1") rescue $!), (o.raise rescue $!), (1.puts rescue $!), (o.loop rescue $!))
self.puts "self ok"; p self.format("%d", 3), (nil.rand rescue $!), Kernel.format("%d", 4)
class Sel; def select = :mine; end; p Sel.new.select
class MM; def method_missing(n, *a) = [:mm, n]; end; p MM.new.puts
o2 = Object.new; def o2.format(*) = :own; p o2.format, (o2.tap { } .equal?(o2)), o2.then { 1 }, o2.frozen?
p Object.new.send(:format, "%d", 1), 5.send(:format, "%x", 255), "s".__send__(:Integer, "7"), [].send(:rand, 1)
Object.new.send(:puts, "hi")
#==#
class KF; end; module KM; end
p((String.puts("x") rescue $!), (Integer.format("%d", 1) rescue $!), (KF.rand rescue $!), (KM.sleep(0) rescue $!), (Comparable.Integer("1") rescue $!), (Class.raise rescue $!))
p Kernel.format("%d", 2), String.send(:format, "%d", 3), String.method(:format).call("%d", 4), [1].flat_map(&String.method(:Array))
class KF; puts "body"; self.puts "self"; end
class KMM; def self.method_missing(n, *a) = [:mm, n, a]; end; p KMM.puts(1)
p((5.public_send(:puts, "x") rescue $!), (String.public_send(:puts, "x") rescue $!), (self.public_send(:format, "%d", 1) rescue $!), Kernel.public_send(:format, "%d", 1), String.public_send(:new, "a"))
p Random.rand(1), Random.public_send(:rand, 1), (Random.srand(1); Random.rand(1))
#==#
s = +"abc"; def s.method_missing(n, *a, &b) = [:mm, n, a, b&.call]
p s.zap(1), s.upcase, s.zip { 2 }
a = [1]; def a.method_missing(n, *args) = "amm:#{n}:#{args.size}"
p a.bar(1, 2), a.size
h = {k: 1}; def h.method_missing(n, *) = n == :x ? :x_ok : super
p h.x, h[:k], (h.y rescue $!.class)
class Object; def zork = :object_zork; end
z = "z"; def z.method_missing(n, *) = :mm
p z.zork, z.other
#==#
p "secret".crypt("ab"), "".crypt("zz"), "longpassword123".crypt("Xy"), "x".crypt("abc"), "pw".crypt("./")
p(("x".crypt("a") rescue $!), ("x".crypt("") rescue $!), ("x".crypt(1) rescue $!), ("a\0b".crypt("ab") rescue $!), ("x".crypt("a\0") rescue $!))
#==#
h = {:< => 1, :! => 1, :[] => 1, :a= => 1, :@a=>1, :$a=>1, :"!="=>1, :<=> => 1, :** => 1, :-@ => 1, :` => 1, :=~ => 1, :[]= => 1, :Ab => 1, :@@x => 1, :"9a" => 1, :"" => 1, :a? => 1, :b! => 1, :+ => 1, :% => 1, :"a b" => 1, :_x => 1, :$1 => 1, :"$-w" => 1}
p h
puts h.to_s
#==#
e = KeyError.new("k", receiver: {a: 1}, key: :z); p e.message, e.key, e.receiver
p((KeyError.new("k").key rescue $!), (KeyError.new.receiver rescue $!), KeyError.new(receiver: 1).message)
n = NameError.new("nm", :foo, receiver: 5); p n.message, n.name, n.receiver, (NameError.new("x").receiver rescue $!), NameError.new("undefined method 'q'").name
m = NoMethodError.new("nme", :bar, [1, 2], receiver: "r"); p m.name, m.args, m.receiver, m.private_call?, NoMethodError.new("nme", :bar, [1], true).private_call?, NoMethodError.new("x").args
f = FrozenError.new("fz", receiver: [1]); p f.receiver, f.message, (FrozenError.new("x").receiver rescue $!)
k = NoMatchingPatternKeyError.new("m", matchee: {a: 1}, key: :b); p k.matchee, k.key, (NoMatchingPatternKeyError.new("m").matchee rescue $!)
p((KeyError.new("a", bogus: 1) rescue $!), (KeyError.new("a", "b") rescue $!), (NameError.new("a", :b, :c) rescue $!), (Exception.new(1, 2) rescue $!))
p RuntimeError.new(a: 1).message, Exception.new(5).message, Exception.new(nil).message
p UncaughtThrowError.new(:t, 3, "msg %p").message, UncaughtThrowError.new(:t, 3, "m").value, (UncaughtThrowError.new(:t) rescue $!)
class MyKey < KeyError; def initialize(m) = super(m, receiver: 1, key: 2); end
mk = MyKey.new("mm"); p mk.message, mk.key, mk.receiver
p((5.foo rescue $!.receiver), ({a: 1}.fetch(:b) rescue [$!.key, $!.receiver]), (RuntimeError.new.key rescue $!.class), (KeyError.new.name rescue $!.class))
#==#
p Exception.new("a") == Exception.new("a"), Exception.new("a") == Exception.new("b"), RuntimeError.new("a") == StandardError.new("a"), Exception.new("a") == "a", Exception.new == Exception.new
x = Exception.new("a"); y = Exception.new("a"); y.set_backtrace(["l"]); p x == y, x != y, x.equal?(y)
p [RuntimeError.new("x")] == [RuntimeError.new("x")], [KeyError.new("a")].include?(KeyError.new("a"))
class Conv; def exception = RuntimeError.new("c"); end; p RuntimeError.new("c") == Conv.new
#==#
module TopG; def tg_hi = "hi #{self.class}"; end
include TopG
p tg_hi, 5.tg_hi, Object.include?(TopG), Object.ancestors.take(3), String.ancestors.include?(TopG), Integer.include?(TopG)
module TopP; end; String.prepend(TopP); p String.ancestors.take(3), String.include?(TopP)
module A1; def self.extended(o) = puts("A1 #{o.class}"); def w = :a1; end
module B1; def self.extended(o) = puts("B1"); def w = :b1; end
o = Object.new; p o.extend(A1, B1).equal?(o), o.w, o.singleton_class.ancestors.take(3).drop(1)
s = +"str"; s.extend(B1); p s.w
#==#
h = {a: 1}
p((h.each { |k, v| h[:b] = 2 } rescue $!), h)
h.each { |k, v| h[:a] = 5 }; p h
h.each { |k, v| h.delete(:a) }; p h
h = {a: 1, b: 2}
p((h.map { h.store(:c, 3) } rescue $!), (h.select { h[:zz] = 1 } rescue $!), (h.each_key { h.rehash } rescue $!), (h.any? { h.compare_by_identity } rescue $!))
h.each { break }; h[:after] = 1; p h
p((h.each { raise "x" } rescue $!)); h[:after2] = 2; p h.size
p h.sort { |a, b| h[:s] = 1; a <=> b }.size, h.key?(:s)
g = {x: 1}; g.each { g.each { } ; g[:x] = 2 }; p g
f = {}.freeze; p((f.each { f[:a] = 1 } rescue $!))
p((h.each { h.merge!(q: 1) } rescue $!))
h={a: 1}; p((h.each { h.replace({b: 1}) } rescue $!), (h.each { h.replace(h) }), (h.each { h.update(a: 3) }), h, (h.transform_values { h[:n] = 1 }), h)
#==#
h={a: 1}; h.replace({}.compare_by_identity); p h.compare_by_identity?; g={}.compare_by_identity; g.replace({b: 1}); p g.compare_by_identity?; d=Hash.new(5); d.replace(Hash.new { 7 }); p d[:x], d.default; e=Hash.new{1}; e.replace(Hash.new(3)); p e.default_proc, e[:q]; p (({}.replace(1)) rescue $!); o=Object.new; def o.to_hash = {z: 1}; p({}.replace(o))
x = {a: 1}; p x.replace({b: 2}), x, x.replace(x), (({}.freeze.replace({})) rescue $!)
#==#
class A; def hi = "A"; alias_method :hey, :hi; alias hey2 hey; def plain = 1; end
class B < A; alias_method :b_hi, :hi; end
p A.instance_method(:hey).original_name, A.new.method(:hey2).original_name, A.new.method(:hey2).name, B.new.method(:b_hi).original_name, A.new.method(:plain).original_name
#==#
c = Class.new { attr_accessor :v; def hi = :hi }
o = c.new
o.v = 3
h = {c => 1}
sub = Class.new(c)
Named = c
SubNamed = sub
p c.name, c.to_s, o.class, o.v, o.hi, o.is_a?(Named), h[Named], h.keys.first, sub.superclass, sub.name, c.new.inspect =~ /\A#<Named/
#==#
m = Module.new { def greet = "hi" }
Greeter = m
class UsesGreeter; include Greeter; end
p m.name, Greeter, UsesGreeter.new.greet, UsesGreeter.ancestors.first(2), m.instance_method(:greet).owner
#==#
s = Struct.new(:a)
before = s.new(1)
Pair = s
p s.name, before, s.new(2).inspect, Pair.new(3).to_a
#==#
c = Class.new
c.class_eval { attr_accessor :w }
Holder = c
p Holder.instance_method(:w).owner, Holder.instance_method(:w=).owner, Holder.new.method(:w).owner
#==#
class Foo; end
a = Foo
Alias2 = a
p Foo.equal?(Alias2), Foo.object_id == Alias2.object_id, Foo.object_id == String.object_id, Foo.equal?(String)
#==#
case "hello"
when /^h(.)/ then p $1, $~[0]
end
case "abc" when /(?<m>b)/ then p $~[:m] end
p(/a/ === :a, /a/ === nil, $~, /a/ === 1)
r = case "k9" when /\d/ then $& end
p r
#==#
o = Object.new
[["bad"], ["@"], ["@@a"], ["@1"], [3]].each do |(n)|
  [:instance_variable_get, :instance_variable_defined?, :remove_instance_variable].each do |m|
    begin
      o.send(m, n)
      p [m, :ok]
    rescue NameError, TypeError => e
      p [m, e.class, e.message]
    end
  end
end
begin; o.remove_instance_variable(:@nope); rescue NameError => e; p e.message, e.name; end
o.instance_variable_set(:@a, nil)
p o.remove_instance_variable("@a"), o.instance_variables
o.instance_variable_set(:@b, 1)
o.freeze
begin; o.remove_instance_variable(:@b); rescue => e; p e.class; end
#==#
class Priv; private def sec = 1; protected def pro = 2; end
k = Priv.new
o = Object.new
p [k.respond_to?(:sec), k.respond_to?(:sec, true), k.respond_to?(:pro), k.respond_to?(:pro, true)]
p [o.respond_to?(:puts), o.respond_to?(:puts, true), o.respond_to?(:initialize), o.respond_to?(:initialize, true)]
p [o.respond_to?(:freeze), o.respond_to?(:to_s), o.respond_to?(:instance_variable_get), o.respond_to?(:extend), o.respond_to?(:format, true)]
p [3.respond_to?(:puts), 3.respond_to?(:puts, true), Comparable.respond_to?(:new), Priv.respond_to?(:module_function), Priv.respond_to?(:attr_accessor)]
#==#
p %w[-9 -99 a-9 -a 1.9.9 9.9 - -- a.9 z.z -z Az-9 $9 1-9 a--9 zz99 a9z <<koala>> 1999zzz].map(&:succ)
#==#
x = Object.new
class << x; def hi = 1; attr_accessor :q; attr_reader :r; end
class SingletonHolder; class << self; attr_accessor :cfg; def z = 1; end; def self.y = 2; end
p x.singleton_class.instance_methods(false).sort, SingletonHolder.singleton_class.instance_methods(false).sort
#==#
# ── Integer pow/digits/bit ops (1) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { 2.pow(10, 1000) }
t { 2.pow(-1, 5) }
t { 3.pow(4, -7) }
t { (-3).pow(3, 5) }
t { 2.pow(10, 0) }
t { 2.pow(0.5, 5) }
t { 12345.digits }
t { 12345.digits(100) }
t { -5.digits }
t { 5.digits(1) }
t { 5.digits(-2) }
t { 5.digits("a") }
t { (2**70).digits(1000) }
t { 5[0] }
t { 5[0,2] }
t { 0b1010[1..2] }
t { 0b1010[1..] }
t { (-1)[100] }
t { (2**70)[70] }
t { 5.bit_length }
t { (-256).bit_length }
t { (2**64).bit_length }
t { ~5 }
t { 5 & 3.0 }
t { 5 << -1 }
t { 5 >> 100 }
t { -5 >> 100 }
t { 1 << 70 }
t { 5 ^ (2**70) }
t { (-2**70) | 1 }
t { 10.fdiv(4) }
t { 10.divmod(-3) }
t { -7.divmod(2.0) }
t { 7.remainder(-3) }
t { -7.remainder(3) }
t { 7.5.remainder(2) }
t { 10.ceildiv(3) }
t { 255.to_s(2) }
t { 255.to_s(37) }
t { 255.to_s(1) }
t { Integer.sqrt(99) }
t { Integer.sqrt(-1) }
t { Integer.sqrt(2**80) }
t { 10.gcd(4) }
t { 10.lcm(4) }
#==#
# ── Integer pow/digits/bit ops (2) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { 10.gcdlcm(4) }
t { 10.gcd(2.0) }
t { 3.zero? }
t { 1.0.to_i }
t { 10.clamp(1, 5) }
t { 10.clamp(..5) }
t { 10.clamp(1) }
t { 10.clamp(5, 1) }
t { 5.between?(1, 10) }
t { 5.allbits?(5) }
t { 6.anybits?(1) }
t { 6.nobits?(1) }
t { 1234.round(-2) }
t { 1250.round(-2) }
t { 1250.round(-2, half: :even) }
t { 1250.round(-2, half: :down) }
t { 1250.round(-2, half: :bad) }
t { 1234.floor(-2) }
t { 1234.ceil(-2) }
t { -1234.truncate(-2) }
t { 5.pred }
t { 3.times.to_a }
t { 1.step(10, 3).to_a }
t { 10.step(1, -4).to_a }
t { 1.step(by: 2, to: 7).to_a }
t { 1.step(3, 0) }
t { 1.0.step(2.0, 0.5).to_a }
t { 5.upto(3).to_a }
t { Integer("0x1f", 16) }
t { Integer("1_000") }
t { Integer("1__0") }
t { Integer(" 12 ") }
t { Integer("12abc") }
t { Integer("12abc", exception: false) }
t { Integer(nil) }
t { Integer(nil, exception: false) }
t { Integer("z", 36) }
t { Integer(12.9) }
t { Integer(Float::NAN) }
t { 10.coerce(2.5) }
t { 10.coerce("3") }
t { 10.coerce(nil) }
t { 1 <=> "a" }
t { 1 + nil }
t { 1 + "a" }
#==#
# ── Integer pow/digits/bit ops (3) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { 1 < "a" }
t { 1 == 1.0 }
t { 1.eql?(1.0) }
t { 1.equal?(1) }
t { 2**-2 }
t { 0**-1 }
t { 10**20 }
t { 10**-20 }
t { 7.pow(2**70, 13) }
t { 0.pow(0) }
t { 4.size }
t { (2**70).size }
t { 1.next_float rescue "nf" }
t { 65.chr }
t { 256.chr }
t { 256.chr("UTF-8") }
t { -1.chr }
t { 0x1F600.chr(Encoding::UTF_8) }
t { 97.ord }
t { 3.7 % 1 }
t { -3.7 % 1 }
t { 5 % 0 }
t { 5.0 % 0 }
t { 5 / 0 }
t { 5 / 0.0 }
t { 5.divmod(0) }
t { 5.0.divmod(0) }
t { 5.modulo(-3) }
t { 5.pow(3) }
t { 1.integer? }
t { 1.finite? }
t { 1.infinite? }
t { 3.numerator }
t { 3.denominator }
t { 3.rationalize }
t { 3.to_c }
t { 3.arg }
t { -3.arg }
t { 3.polar }
t { 3.abs2 }
t { -3.magnitude }
t { 3.ord }
t { 10.bit_length }
#==#
# ── Integer pow/digits/bit ops (4) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { 3.dup }
t { 3.frozen? }
t { 3.instance_variable_set(:@a, 1) }
t { 3.singleton_class }
t { 3.clone(freeze: false) }
#==#
# ── Float rounding and parsing (1) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { 2.5.round }
t { 3.5.round }
t { -2.5.round }
t { 2.5.round(half: :even) }
t { 2.5.round(half: :down) }
t { 2.5.round(half: :up) }
t { 2.5.round(half: nil) }
t { 2.5.round(half: "even") }
t { 2.675.round(2) }
t { 1.005.round(2) }
t { 0.5.round(0) }
t { 1234.567.round(-2) }
t { 1234.567.round(-5) }
t { 1234.567.round(400) }
t { 1e300.round(2) }
t { 1.23456789e-7.round(10) }
t { 12.34.floor(1) }
t { -12.34.floor(1) }
t { 12.34.ceil(1) }
t { -12.34.ceil(1) }
t { 12.34.floor(-1) }
t { 12.34.ceil(-1) }
t { 12.34.truncate(1) }
t { 0.1 + 0.2 }
t { 1e16 }
t { 1e15 }
t { 123456789012345.0 }
t { 1234567890123456.0 }
t { 12345678901234567.0 }
t { 1e-4 }
t { 1e-5 }
t { 0.0001234 }
t { 1.0e-10 }
t { -0.0 }
t { 100.0.to_s }
t { 1e100 }
t { 1.7976931348623157e308 }
t { 5e-324 }
t { Float::MAX }
t { Float::MIN }
t { Float::EPSILON }
t { Float::DIG }
t { Float::INFINITY.to_s }
t { Float::NAN.to_s }
t { Float::NAN == Float::NAN }
#==#
# ── Float rounding and parsing (2) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { Float::NAN.equal?(Float::NAN) }
t { [Float::NAN].include?(Float::NAN) }
t { Float::INFINITY.to_i }
t { Float::NAN.to_i }
t { Float::NAN.round }
t { Float::INFINITY.round }
t { Float::INFINITY.round(2) }
t { Float::INFINITY.floor }
t { 1.5.to_r }
t { 0.1.to_r }
t { 0.1.rationalize }
t { 0.333.rationalize(0.01) }
t { 3.14.rationalize(Rational(1,100)) }
t { 1.5.numerator }
t { 1.5.denominator }
t { 3.7.divmod(1.2) }
t { -3.7.divmod(1.2) }
t { 3.7.modulo(-1.2) }
t { 3.7.remainder(-1.2) }
t { 1.0.eql?(1.0) }
t { 1.0.hash == 1.0.hash }
t { 0.0 == -0.0 }
t { 0.0.eql?(-0.0) }
t { 0.0.equal?(-0.0) }
t { 1.0.next_float }
t { 1.0.prev_float }
t { 0.0.next_float }
t { Float::INFINITY.next_float }
t { 3.7.to_i }
t { -3.7.to_i }
t { 3.7.truncate }
t { 1e20.to_i }
t { 1e25.to_i }
t { 3.0.to_s }
t { 3.0.inspect }
t { 3.14.floor }
t { 3.99.ceil }
t { 1.0.nan? }
t { 1.0.finite? }
t { (0.0/0.0).nan? }
t { (1/0.0).infinite? }
t { (-1/0.0).infinite? }
t { 1.0.positive? }
t { -0.0.negative? }
t { 1.5.abs }
#==#
# ── Float rounding and parsing (3) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { -1.5.abs }
t { 3.7.clamp(1, 3) }
t { 2.0**1000 }
t { 2.0**2000 }
t { 0.0**0 }
t { 10.0.divmod(3) }
t { 1.1.step(2.0, 0.3).to_a }
t { 1.0.step(2.0, 0.1).to_a.size }
t { (1.0..2.0).step(0.5).to_a }
t { (1.0..2.0).each {} }
t { 1.0.coerce(2) }
t { Float("1.5") }
t { Float("1.5abc") }
t { Float("1e5") }
t { Float("1_0.5") }
t { Float(".5") }
t { Float("5.") }
t { Float("0x1p3") }
t { Float("") }
t { Float(nil) }
t { Float("  1.5  ") }
t { Float("1.5", exception: false) }
t { Float("abc", exception: false) }
t { "1.5abc".to_f }
t { "1e".to_f }
t { ".5".to_f }
t { "-.5e1".to_f }
t { "1_000.5".to_f }
t { "0x1A".to_f }
t { "Infinity".to_f }
t { "NaN".to_f }
t { 1e2.to_i }
t { 12.0.floor(-1) }
t { 15.0.round(-1) }
t { 25.0.round(-1, half: :even) }
t { 0.5.floor }
t { -0.5.ceil }
t { -0.5.round }
t { -0.4.round }
t { 5.0e-324.to_s }
t { 4.35.to_s }
t { 9007199254740993.0 }
t { 0.1.floor(20) }
#==#
# ── Float rounding and parsing (4) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { 123.456.round(2).to_s }
#==#
# ── format/sprintf (1) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { format("%05.1f", 3.14159) }
t { format("%+d % d", 5, 5) }
t { format("%x %X %#x %#o %b %#b %B", 255, 255, 255, 8, 5, 5, 5) }
t { format("%x", -255) }
t { format("%b", -5) }
t { format("%o", -8) }
t { format("%#x", -255) }
t { format("% x", -255) }
t { format("%+x", -255) }
t { format("%08b", -5) }
t { format("%.3s", "abcdef") }
t { format("%-8s|", "ab") }
t { format("%8s|", "ab") }
t { format("%c", 65) }
t { format("%c", "hello") }
t { format("%c", 0x1F600) }
t { format("%%") }
t { format("%e", 12345.678) }
t { format("%E", 0.00012) }
t { format("%g", 1234567.0) }
t { format("%g", 0.00001234) }
t { format("%g", 100000.0) }
t { format("%g", 1e6) }
t { format("%G", 1e-10) }
t { format("%a", 1.0) }
t { format("%10.4f|", Math::PI) }
t { format("%-10.4f|", Math::PI) }
t { format("%.0f", 0.5) }
t { format("%.0f", 1.5) }
t { format("%.0f", 2.5) }
t { format("%.2f", 2.675) }
t { format("%d", 3.99) }
t { format("%d", "12") }
t { format("%d", "0x1f") }
t { format("%d", "abc") }
t { format("%d", nil) }
t { format("%d", 2**70) }
t { format("%x", 2**70) }
t { format("%f", 2**70) }
t { format("%s %s", 1) }
t { format("%s", 1, 2) }
t { format("%<a>d %<b>s", a: 1, b: "x") }
t { format("%{a}-%{b}", a: 1, b: "x") }
t { format("%<a>d", {}) }
t { format("%<a>d %d", {a: 1}) }
#==#
# ── format/sprintf (2) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { format("%1$s %2$s %1$s", "a", "b") }
t { format("%2$s", "a") }
t { format("%*d", 5, 42) }
t { format("%-*d|", 5, 42) }
t { format("%.*f", 2, 3.14159) }
t { format("%s", nil) }
t { format("%p", nil) }
t { format("%p %p", "a", :b) }
t { format("%10p|", "a") }
t { format("%f", Float::INFINITY) }
t { format("%f", -Float::INFINITY) }
t { format("%f", Float::NAN) }
t { format("%5.1f|", Float::NAN) }
t { format("%d", Float::NAN) }
t { format("%d", Float::INFINITY) }
t { format("%e", 0) }
t { format("%s", [1, "a"]) }
t { format("%s", {a: 1}) }
t { format("%-+5d|", 3) }
t { format("%+05d", 3) }
t { format("%05s", "ab") }
t { format("%.10d", 5) }
t { format("%+.3d", 5) }
t { format("%#.3g", 1.0) }
t { format("%#g", 1.0) }
t { format("%z", 1) }
t { format("%", 1) }
t { format("%5") }
t { format("%f", "1.5") }
t { format("%f", "abc") }
t { format("%f", nil) }
t { format("%f", Rational(1, 3)) }
t { format("%.20f", Rational(1, 3)) }
t { format("%d", Rational(7, 2)) }
t { format("%s", Rational(7, 2)) }
t { format("%i", 5) }
t { format("%u", -5) }
t { "%s and %s" % %w[a b] }
t { "%s" % nil }
t { "%s" % [[1, 2]] }
t { "%d%%" % 50 }
t { "%-5s|%5s|" % ["a", "b"] }
t { "%.2e" % 123456 }
t { "%s" % :sym }
t { "%c%c" % [72, "i"] }
#==#
# ── format/sprintf (3) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { "%08.3f" % -3.14159 }
t { "% 08.3f" % 3.14159 }
t { "%+08.3f" % 3.14159 }
t { "%x" % 3.7 }
t { "%s %<a>s" % [{a: 1}] }
t { 12345.6789.to_s }
t { 1234567.89.round(1).to_s }
t { 5.to_s.rjust(3, "0") }
t { 5.to_s.center(8, "*") }
t { "abc".ljust(2) }
t { "abc".center(10, "12") }
t { "abc".rjust(10, "") }
#==#
# ── Struct and Data (1) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
S = Struct.new(:a, :b)
D = Data.define(:a, :b)
t { S.new(1, 2) }
t { S.new(1) }
t { S.new(1, 2, 3) }
t { S.new(1, 2).to_a }
t { S.new(1, 2).to_h }
t { S.new(1, 2).to_h { |k, v| [k.to_s, v * 2] } }
t { S.new(1, 2).members }
t { S.members }
t { S.new(1, 2) == S.new(1, 2) }
t { S.new(1, 2).eql?(S.new(1, 2)) }
t { S.new(1, 2).eql?(S.new(1.0, 2)) }
t { S.new(1, 2) == S.new(1.0, 2) }
t { S.new(1, 2).hash == S.new(1, 2).hash }
t { S.new(1, 2)[0] }
t { S.new(1, 2)[:b] }
t { S.new(1, 2)["b"] }
t { S.new(1, 2)[2] }
t { S.new(1, 2)[-3] }
t { S.new(1, 2)[:c] }
t { S.new(1, 2)["c"] }
t { x = S.new(1, 2); x[:a] = 9; x }
t { x = S.new(1, 2); x[5] = 9; x }
t { x = S.new(1, 2).freeze; x.a = 3 }
t { x = S.new(1, 2).freeze; x[:a] = 3 }
t { S.new(1, 2).each.to_a }
t { S.new(1, 2).each_pair.to_a }
t { S.new(1, 2).values_at(0, 1) }
t { S.new(1, 2).values_at(0..1) }
t { S.new(1, 2).values_at(3) }
t { S.new(1, 2).dig(:a) }
t { S.new([1, [2]], 2).dig(:a, 1, 0) }
t { S.new(1, 2).dig(:c) }
t { S.new(1, 2).select(&:odd?) }
t { S.new(1, 2).filter_map { |x| x * 2 if x > 1 } }
t { S.new(1, 2).size }
t { S.new(1, 2).inspect }
t { S.new(1, 2).to_s }
t { S.new(S.new(1, 2), 3).inspect }
t { a = S.new(1); a.b = a; a.inspect }
t { Struct.new("Foo", :x).new(1) }
t { Struct.new(:a, :a) }
t { Struct.new("foo") }
t { Struct.new(1) }
t { Struct.new(:a, keyword_init: true).new(a: 1) }
t { Struct.new(:a, keyword_init: true).new(1) }
#==#
# ── Struct and Data (2) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
S = Struct.new(:a, :b)
D = Data.define(:a, :b)
t { Struct.new(:a, keyword_init: true).new(b: 1) }
t { Struct.new(:a, keyword_init: true).keyword_init? }
t { Struct.new(:a, :b).new(a: 1, b: 2) }
t { Struct.new(:a, :b).new({a: 1, b: 2}) }
t { Struct.new(:a, :b, keyword_init: false).new(a: 1, b: 2) }
t { Struct.new(:a, :b).keyword_init? }
t { Point = Struct.new(:x, :y) { def dist = Math.sqrt(x*x + y*y) }; Point.new(3, 4).dist }
t { D.new(1, 2) }
t { D.new(a: 1, b: 2) }
t { D.new(1) }
t { D.new(1, 2, 3) }
t { D.new(a: 1) }
t { D.new(a: 1, b: 2, c: 3) }
t { D[1, 2] }
t { D.new(1, 2).with(b: 5) }
t { D.new(1, 2).with(c: 5) }
t { D.new(1, 2).with(1) }
t { D.new(1, 2).with }
t { D.new(1, 2).to_h }
t { D.new(1, 2).inspect }
t { D.new(1, 2).to_s }
t { D.new(1, 2).frozen? }
t { D.new(1, 2) == D.new(1, 2) }
t { D.new(1, 2).eql?(D.new(1.0, 2)) }
t { D.new(1, 2) == D.new(1.0, 2) }
t { D.members }
t { D.new(1, 2).members }
t { D.new(1, 2).a }
t { D.new(1, 2).a = 1 }
t { D.new(1, 2).instance_variable_set(:@a, 1) }
t { D.new(1, 2).respond_to?(:to_a) }
t { D.new(1, 2).deconstruct }
t { D.new(1, 2).deconstruct_keys([:a]) }
t { Data.define.new }
t { Data.define.new.inspect }
t { Data.define(:a, :a) }
t { Data.define(:a=) }
t { Data.new }
t { E = Data.define(:v) { def double = v * 2 }; E.new(4).double }
t { F = Data.define(:v) { def initialize(v: 0) = super(v: v.to_i) }; [F.new, F.new("5"), F.new(v: 7)] }
t { D.new(1, 2).hash == D.new(1, 2).hash }
t { D.ancestors.take(2) }
t { D.superclass }
t { D.instance_methods(false).sort }
t { Class.new(D).new(1, 2) }
#==#
# ── Struct and Data (3) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
S = Struct.new(:a, :b)
D = Data.define(:a, :b)
t { D.new([1], 2).a << 3 }
t { x = D.new("s", 2); x.a << "t"; x }
t { D.method_defined?(:with) }
t { D.new(1, 2).dup }
t { D.new(1, 2).clone.frozen? }
t { D.new(1, 2).then { _1.a } }
t { D.new(b: 1, a: 2) }
t { D.new("a" => 1, "b" => 2) }
t { D.new(1, 2).to_a }
t { D.new(1, 2).each }
t { G = Data.define(:x); G.new(x: G.new(x: 1)) }
t { h = {D.new(1, 2) => 1}; h[D.new(1, 2)] }
#==#
# ── case/in pattern matching (1) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { 5 in Integer }
t { 5 in String }
t { {a: 1} in {a: Integer} }
t { h = {a: 1}; h => {a:}; a }
t { 5 => String }
t { [1, 2] => [a, b]; a + b }
t { {a: 1} => {b:} }
t { r = (1 in Integer); r }
t { in_check = {status: "ok", items: [1, 2]}; in_check in {status: "ok", items: [_, _]} }
t { NoMatchingPatternError.ancestors.take(3) }
t { begin; {a: 1} => {b:}; rescue NoMatchingPatternKeyError => e; [e.key, e.matchee]; end }
t { begin; 5 => String; rescue NoMatchingPatternError => e; e.message; end }
t { begin; [1, 2] => [a]; rescue NoMatchingPatternError => e; e.message; end }
t { begin; {a: 1} => {a: String}; rescue NoMatchingPatternError => e; e.message; end }
t { begin; case 5; in String then 1; end; rescue NoMatchingPatternError => e; e.message; end }
t { begin; case [1]; in [] then 1; end; rescue NoMatchingPatternError => e; e.message; end }
t { begin; 5 => ^(2+2); rescue NoMatchingPatternError => e; e.message; end }
t { begin; 5 => 1 | 2; rescue NoMatchingPatternError => e; e.message; end }
t { begin; nil => {a:}; rescue NoMatchingPatternError => e; e.message; end }
t { begin; {a: 1} => {a: 1, **nil}; {a: 1, b: 2} => {a: 1, **nil}; rescue NoMatchingPatternError => e; e.message; end }
t { begin; 5 => Integer => n if false; rescue SyntaxError, NoMatchingPatternError => e; 1; end }
#==#
# ── keyword args, procs and block params (1) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
def m1(a, b = 2, *r, k: 1, **o, &blk) = [a, b, r, k, o]
def m2(a:, b: a * 2) = [a, b]
def m3(*a, **k) = [a, k]
def m4(h) = h
def m6(a, b = a, c = b) = [a, b, c]
def m7(a, (b, c), d) = [a, b, c, d]
def m8(*, **, &) = m3(*, **, &)
def m9(...) = m3(...)
def m10(a, ...) = m3(a, ...)
def m11(a, b = {}, **k) = [a, b, k]
def m12(a = 1, b) = [a, b]
def m13(a, b = 2, c) = [a, b, c]
l = ->(a, b = 1, *c, d:, e: 2, **f) {}
t { m1(1) }
t { m1(1, 2, 3, k: 4, z: 5) }
t { m1(1, {k: 2}) }
t { m1(1, **{k: 2}) }
t { m1({k: 2}) }
t { m1(k: 2) }
t { m1() }
t { m2(a: 1) }
t { m2 }
t { m2(a: 1, c: 2) }
t { m2(a: 1, c: 2, d: 3) }
t { m2(1) }
t { m2({a: 1}) }
t { m2("a" => 1) }
t { m3(1, a: 2) }
t { m3({a: 2}) }
t { m3(**{}) }
t { m3("a" => 1, b: 2) }
t { m3(*[1, {a: 1}]) }
t { m3(*[1], **{a: 1}) }
t { m4(a: 1) }
t { m4(**{a: 1}) }
t { m4(**{}) }
t { method(:m1).parameters }
t { method(:m2).parameters }
t { method(:m3).parameters }
t { method(:m1).arity }
t { method(:m2).arity }
t { method(:m3).arity }
t { m6(1) }
t { m6(1, 2) }
t { m7(1, [2, 3], 4) }
t { m7(1, 2, 4) }
t { m8(1, 2, a: 3) }
t { m9(1, a: 2) }
t { m10(1, 2, b: 3) }
t { m1(1, 2, 3, **{"s" => 1}) }
t { m11(1, {x: 1}) }
t { m11(1, x: 1) }
t { m12(5) }
t { m12(5, 6) }
t { m13(1, 3) }
t { m13(1, 5, 3) }
t { m13(1) }
t { m13(1,2,3,4) }
#==#
# ── keyword args, procs and block params (2) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
def m1(a, b = 2, *r, k: 1, **o, &blk) = [a, b, r, k, o]
def m2(a:, b: a * 2) = [a, b]
def m3(*a, **k) = [a, k]
def m4(h) = h
def m6(a, b = a, c = b) = [a, b, c]
def m7(a, (b, c), d) = [a, b, c, d]
def m8(*, **, &) = m3(*, **, &)
def m9(...) = m3(...)
def m10(a, ...) = m3(a, ...)
def m11(a, b = {}, **k) = [a, b, k]
def m12(a = 1, b) = [a, b]
def m13(a, b = 2, c) = [a, b, c]
l = ->(a, b = 1, *c, d:, e: 2, **f) {}
t { proc { |a, b| }.arity }
t { proc { |a, b = 1| }.arity }
t { proc { |*a| }.arity }
t { proc { |a, | }.arity }
t { proc { |a, k:| }.arity }
t { proc { |a, k: 1| }.arity }
t { lambda { |a, k:| }.arity }
t { proc { |a, | a }.call([1, 2]) }
t { proc { |a| a }.call(1, 2) }
t { proc { |a, b| [a, b] }.call([1, 2]) }
t { proc { |a, b| [a, b] }.call(1) }
t { proc { |a, (b, c)| [a, b, c] }.call(1, [2, 3]) }
t { proc { |*a, b| [a, b] }.call(1, 2, 3) }
t { proc { |a, k: 1| [a, k] }.call([1, 2]) }
t { proc { |a, k: 1| [a, k] }.call(1, k: 3) }
t { lambda { |a, b| }.call(1) }
t { lambda { |a, b| }.call([1, 2]) }
t { ->(){}.call(1) }
t { ->(k:){}.call }
t { ->(k:){}.call(k: 1, j: 2) }
t { def kk(a, k: 1) = [a, k]; kk(k: 5) }
t { kk({k: 5}) }
t { kk({k: 5}, k: 6) }
t { def bb(&b) = b; bb.nil? }
t { bb {}.lambda? }
t { bb(&nil) }
t { def yy = yield(1, 2); yy { |a| a } }
t { yy { |a, b, c| [a, b, c] } }
t { yy { |*a| a } }
t { yh { |h| h } }
t { yh { |**h| h } }
t { def yk = yield(a: 1); yk { |h| h } }
t { yk { |a:| a } }
t { yk { |**h| h } }
t { yk { |a, **h| [a, h] } }
t { def ar = yield([1, 2]); ar { |a, b| [a, b] } }
t { ar { |a| a } }
t { ar { |a, *b| [a, b] } }
t { ar { |*a| a } }
t { ar { |a, k: 1| [a, k] } }
t { def opt(a, b = (return :early; 1)) = [a, b]; opt(1) }
t { def dd(a, b = a.succ) = b; dd(1) }
#==#
# ── keyword args, procs and block params (3) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
def m1(a, b = 2, *r, k: 1, **o, &blk) = [a, b, r, k, o]
def m2(a:, b: a * 2) = [a, b]
def m3(*a, **k) = [a, k]
def m4(h) = h
def m6(a, b = a, c = b) = [a, b, c]
def m7(a, (b, c), d) = [a, b, c, d]
def m8(*, **, &) = m3(*, **, &)
def m9(...) = m3(...)
def m10(a, ...) = m3(a, ...)
def m11(a, b = {}, **k) = [a, b, k]
def m12(a = 1, b) = [a, b]
def m13(a, b = 2, c) = [a, b, c]
l = ->(a, b = 1, *c, d:, e: 2, **f) {}
t { send(:m2, a: 1) }
t { public_send(:m2, a: 1) }
t { method(:m2).to_proc.call(a: 5) }
t { m2(**{a: 1, "b": 2}) }
t { def kw_s(**o) = o; kw_s("a b": 1, "c": 2) }
t { {"a b": 1}.keys }
t { def opts(a, o = {}) = [a, o]; opts(1, x: 2) }
t { opts(1, "x" => 2) }
t { opts(1, **{}) }
t { h = {k: 1}; m1(0, **h, k: 2) }
t { h = {k: 1}; m1(0, k: 2, **h) }
t { x = 1; y = 2; {x:, y:} }
t { def sh(x:, y:) = x + y; x = 1; y = 2; sh(x:, y:) }
#==#
# ── Hash defaults, identity and enumeration (1) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { h = Hash.new { |hh, k| hh[k] = k * 2 }; [h[2], h, h.fetch(3, :d), h.key?(3), h.default, h.default_proc.class] }
t { h = Hash.new(5); [h[:a], h.size, h.default, h.fetch(:a, 1), h.dig(:a), h.to_a] }
t { h = Hash.new(5); h.default = 7; h[:z] }
t { h = Hash.new { 1 }; h.default = 2; [h.default_proc, h[:q]] }
t { h = Hash.new(1); h.default_proc = proc { 9 }; [h.default, h[:x]] }
t { h = {}; h.default_proc = 5 }
t { h = {}; h.default_proc = ->(a) { 1 } }
t { h = {}; h.default_proc = ->(a, b) { 1 }; h[:x] }
t { h = Hash.new { |hh, k| raise "boom #{k}" }; h[:x] }
t { Hash.new(1) { 2 } }
t { Hash.new(capacity: 10) }
t { Hash.new(1, capacity: 10)[:x] }
t { h = Hash.new(0); "hello".each_char { |c| h[c] += 1 }; h }
t { h = Hash.new { |hh, k| hh[k] = [] }; h[:a] << 1; h[:b] << 2; h }
t { h = Hash.new { |hh, k| [] }; h[:a] << 1; h }
t { h = Hash.new(0); h.merge({a: 1})[:zz] }
t { h = Hash.new(0); h.select { true }.default }
t { h = Hash.new(0); h.dup.default }
t { h = Hash.new(0); h.to_h.default }
t { h = Hash.new(0); h.reject { false }.default }
t { h = Hash.new(0); h.sort_by { 1 }.class }
t { h = Hash.new(3); h.transform_values { 1 }.default }
t { h = Hash.new(3); h.invert.default }
t { h = Hash.new(3); Hash[h].default }
t { h = Hash.new(3); h.compact.default }
t { h = Hash.new(3); h.slice(:a).default }
t { h = Hash.new(3); h.except(:a).default }
t { h = Hash.new(3); h.filter_map { 1 } }
t { h = {a: 1}.compare_by_identity; h["x"] = 1; h["x"] = 2; h.size }
t { h = {}.compare_by_identity; k = "x"; h[k] = 1; h[k] = 2; [h.size, h[k], h["x"]] }
t { h = {}.compare_by_identity; [h.compare_by_identity?, {}.compare_by_identity?] }
t { h = {}.compare_by_identity; h[:a] = 1; h[:a] }
t { h = {}.compare_by_identity; h[1] = 1; h[1] }
t { h = {}.compare_by_identity; h[1.5] = 1; h[1.5] }
t { h = {}.compare_by_identity; h["a"] = 1; h.inspect }
t { h = {}.compare_by_identity; h["a".dup] = 1; h.key?("a") }
t { h = {}.compare_by_identity; h[2**70] = 1; h[2**70] }
t { h = {}.compare_by_identity; h.dup.compare_by_identity? }
t { h = {a: 1}.compare_by_identity; h.select { true }.compare_by_identity? }
t { h = {a: 1}.compare_by_identity; h.merge({b: 1}).compare_by_identity? }
t { h = {a: 1}.compare_by_identity; h.to_a }
t { h = {a: 1}; h.freeze.compare_by_identity }
t { {a: 1} == {a: 1.0} }
t { {a: 1}.eql?({a: 1.0}) }
t { {a: 1, b: 2} == {b: 2, a: 1} }
#==#
# ── Hash defaults, identity and enumeration (2) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { {a: 1} <= {a: 1, b: 2} }
t { {a: 1} < {a: 1} }
t { {a: 1, b: 2} >= {b: 2} }
t { {a: 1} > {a: 2} }
t { {a: 1}.hash == {a: 1}.hash }
t { {1 => :a, 1.0 => :b}.size }
t { {"a" => 1}.key?("a".dup) }
t { h = {b: 1, a: 2}; h.sort.to_h }
t { h = {b: 1, a: 2}; h.min_by { |k, v| v } }
t { h = {a: 1}; h.each { |k, v| h[:b] = 2 } }
t { h = {a: 1}; h.each { |k, v| h.delete(:a) }; h }
t { h = {a: 1, b: 2}; h.each { |k, v| h[:a] = 5 }; h }
t { h = {a: 1}; h.map { |k, v| [k, v] } }
t { h = {a: 1}; h.each_with_index.to_a }
t { h = {a: 1}; h.each_with_object([]) { |(k, v), a| a << k } }
t { h = {a: 1, b: 2}; h.find { |k, v| v == 2 } }
t { h = {a: 1, b: 2}; h.partition { |k, v| v > 1 } }
t { h = {a: 1, b: 2}; h.group_by { |k, v| v.odd? } }
t { h = {a: 1, b: 2}; h.sum { |k, v| v } }
t { h = {a: 1, b: 2}; h.reduce(0) { |s, (k, v)| s + v } }
t { h = {a: 1, b: 2}; h.zip([1, 2]) }
t { h = {a: 1, b: 2}; h.flat_map { |k, v| [k] * v } }
t { h = {a: 1, b: 2}; h.count { |k, v| v > 0 } }
t { h = {a: 1, b: 2}; h.any? { |k, v| v > 1 } }
t { h = {a: 1, b: 2}; h.all?(Array) }
t { h = {a: 1, b: 2}; h.each_slice(1).to_a }
t { h = {a: 1, b: 2}; h.min_by(2) { |k, v| -v } }
t { h = {a: 1, b: 2}; h.sort_by { |k, v| -v } }
t { h = {a: 1, b: 2}; h.to_a.transpose }
t { h = {a: 1, b: 2}; h.filter_map { |k, v| k if v > 1 } }
t { h = {a: 1, b: 2}; h.each_cons(2).to_a }
t { h = {a: 1, b: 2}; h.delete_if { |k, v| v > 1 } }
t { h = {a: 1, b: 2}; h.keep_if { |k, v| v > 1 } }
t { h = {a: 1, b: 2}; h.select! { true } }
t { h = {a: 1, b: 2}; h.reject! { false } }
t { h = {a: 1, b: 2}; h.compact! }
t { h = {a: 1, b: 2}; h.delete(:z) { |k| "no #{k}" } }
t { h = {a: 1, b: 2}; h.shift }
t { Hash.new(5).shift }
t { {}.shift }
t { h = {a: 1, b: 2}; h.to_a.flatten }
t { h = {a: 1, b: 2}; h.assoc(:a) }
t { h = {a: 1, b: 2}; h.rassoc(2) }
t { h = {a: 1, b: 2}; h.key(2) }
t { h = {a: 1, b: 2}; h.invert }
#==#
# ── Hash defaults, identity and enumeration (3) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { h = {a: 1, b: 2}; h.update({a: 5}) { |k, o, n| o + n } }
t { h = {a: 1, b: 2}; h.merge({a: 5}, {c: 1}) { |k, o, n| o * n } }
t { h = {a: 1, b: 2}; h.merge }
t { h = {a: {b: 1}}; h.dig(:a, :b) }
t { h = {a: 1, b: 2}; h.fetch(:z) }
t { h = {"a" => 1}; h.fetch("z") }
t { h = {a: 1}; h.fetch(:z) { |k| k } }
t { h = {a: 1}; h.fetch_values(:a, :z) }
t { h = {a: 1}; h.values_at(:a, :z) }
t { h = {a: 1}; h.to_h { |k, v| [v, k] } }
t { h = {a: 1}; h.to_h { 1 } }
t { h = {a: 1}; h.sum }
t { h = {a: nil}; h.compact }
t { h = {a: 1}; h.any? }
t { {}.any? }
t { {a: 1}.sum([]) }
t { Hash[[[1, 2], [3, 4]]] }
t { Hash[1, 2, 3] }
t { Hash[1, 2, 3, 4] }
t { Hash[[1, 2]] }
t { Hash([[1, 2]]) }
t { Hash(nil) }
t { Hash([]) }
t { Hash(1) }
t { {a: 1}.each_pair.next }
t { {a: 1}.filter_map { |k, v| v } }
t { {a: 1, b: 2}.min }
t { {a: 1, b: 2}.max_by { |k, v| v } }
t { {a: 1}.inspect }
t { {1 => 2, "a" => :b, nil => nil, [1] => {x: 1}}.inspect }
t { {"a b": 1, "c": 2, :"d-e" => 3, :+ => 4, :a? => 5, :b! => 6, :c= => 7, :[] => 8, :A => 9, :"9a" => 10}.inspect }
t { {a: 1}.to_s }
t { h = {}; h[:self] = h; h.inspect }
t { {a: 1}.default_proc }
t { {a: 1}.frozen? }
t { {a: 1}.freeze.merge(b: 1).frozen? }
t { {a: 1}.freeze.store(:b, 1) }
t { {a: 1}.freeze.delete(:a) }
t { {a: 1}.freeze.clear }
t { {a: 1}.freeze.default = 1 }
t { {a: 1}.deconstruct_keys(nil) rescue $!.class }
t { {b: 1, a: 2}.sort_by { |k, v| k }.first }
t { {a: 1}.group_by { |k, v| v }.class }
t { {a: 1, b: 2}.each_entry.to_a rescue $!.class }
t { {a: 1}.lazy.map { |k, v| v }.to_a }
#==#
# ── Hash defaults, identity and enumeration (4) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { {a: 2}.transform_keys({a: :b}) }
t { {a: 2, c: 1}.transform_keys({a: :b}) { |k| k.to_s } }
t { {a: 2}.transform_keys!(&:to_s) }
t { {a: 2, b: 3}.transform_keys { :x } }
t { {a: 1}.filter_map.class }
t { {a: 1, b: 2}.sum { |k, v| v.to_f } }
t { {a: 1}.map.with_index { |(k, v), i| [k, v, i] } }
t { {a: 1}.each_with_index.map { |(k, v), i| [k, v, i] } }
t { {a: 1}.each.with_index(1).to_a }
t { {a: 1, b: 2}.take_while { |k, v| v < 2 } }
t { {a: 1, b: 2}.drop(1) }
t { {a: 1, b: 2}.first }
t { {a: 1, b: 2}.first(1) }
t { {a: 1, b: 2}.entries }
t { {a: 1, b: 2}.cycle.first(3) }
t { {a: 1, b: 2}.each_entry.to_a }
t { {a: 1, b: 2}.tally }
t { {a: 1, b: 2}.minmax }
t { {a: 1, b: 2}.uniq { |k, v| 1 } }
t { {a: 1, b: 2}.chunk_while { true }.to_a }
t { {a: 1, b: 2}.slice_when { true }.to_a }
t { {a: 1, b: 2}.zip({c: 1}) }
t { {a: 1, b: 2} .each_slice(2).map(&:to_h) }
#==#
# ── freeze and FrozenError (1) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { "a".freeze << "b" }
t { :sym.to_s << "x" }
t { [1].freeze << 2 }
t { [1].freeze.push(2) }
t { [1].freeze.pop }
t { [1].freeze.clear }
t { [3, 1].freeze.sort! }
t { [3, 1].freeze.map! { 1 } }
t { [1].freeze.concat([2]) }
t { [1].freeze.unshift(0) }
t { [1].freeze.delete(1) }
t { [1].freeze.delete_at(0) }
t { [1].freeze.insert(0, 1) }
t { [1].freeze.fill(0) }
t { [1].freeze.replace([2]) }
t { [1].freeze[0] = 2 }
t { [1, 2].freeze.reverse! }
t { [1, 2].freeze.shuffle! }
t { [1, 2].freeze.uniq! }
t { [1, 2].freeze.compact! }
t { [1, 2].freeze.flatten! }
t { [1, 2].freeze.select! { true } }
t { [1, 2].freeze.reject! { false } }
t { [1, 2].freeze.keep_if { true } }
t { [1, 2].freeze.rotate! }
t { [1, 2].freeze.slice!(0) }
t { [1, 2].freeze.shift }
t { [1, 2].freeze.dup.frozen? }
t { [1, 2].freeze.clone.frozen? }
t { [1, 2].freeze.clone(freeze: false).frozen? }
t { "abc".freeze.upcase! }
t { "abc".freeze.sub!("a", "b") }
t { "abc".freeze.gsub!("a", "b") }
t { "abc".freeze.concat("d") }
t { "abc".freeze.replace("d") }
t { "abc".freeze.clear }
t { "abc".freeze.insert(0, "x") }
t { "abc".freeze.prepend("x") }
t { "abc".freeze[0] = "x" }
t { "abc".freeze.strip! }
t { "abc".freeze.chomp! }
t { "abc".freeze.squeeze! }
t { "abc".freeze.force_encoding("BINARY") }
t { "abc".freeze.setbyte(0, 1) }
t { "abc".freeze.succ! }
#==#
# ── freeze and FrozenError (2) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { "abc".freeze.reverse! }
t { "abc".freeze.tr!("a", "b") }
t { "abc".freeze.delete!("a") }
t { "abc".freeze.slice!(0) }
t { "abc".freeze.capitalize! }
t { "abc".freeze.swapcase! }
t { "abc".freeze.downcase! }
t { "abc".freeze.lstrip! }
t { "abc".freeze.chop! }
t { "abc".freeze.encode!("UTF-8") }
t { "abc".freeze.unicode_normalize! }
t { "".freeze.dup << "a" }
t { "lit".frozen? }
t { "a#{1}b".frozen? }
t { :a.to_s.frozen? }
t { 1.to_s.frozen? }
t { nil.to_s.frozen? }
t { true.to_s.frozen? }
t { [].to_s.frozen? }
t { "a".dup.frozen? }
t { (+"a").frozen? }
t { (-"a").frozen? }
t { String.new.frozen? }
t { :a.frozen? }
t { 1.frozen? }
t { nil.frozen? }
t { 1.5.frozen? }
t { (1..2).frozen? }
t { Range.new(1, 2).frozen? }
t { (1..).frozen? }
t { [1].frozen? }
t { Object.new.frozen? }
t { Comparable.frozen? }
t { {a: 1}.freeze[:b] = 1 }
t { {a: 1}.freeze.delete(:a) }
t { {a: 1}.freeze.merge!(b: 1) }
t { {a: 1}.freeze.update(b: 1) }
t { {a: 1}.freeze.transform_values!(&:to_s) }
t { {a: 1}.freeze.select! { true } }
t { {a: 1}.freeze.shift }
t { {a: 1}.freeze.compare_by_identity }
t { {a: 1}.freeze.rehash }
t { {a: 1}.freeze.replace({}) }
t { {a: 1}.freeze.default_proc = nil }
t { {a: 1}.freeze.to_a << 1 }
#==#
# ── freeze and FrozenError (3) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { :a.instance_variable_set(:@a, 1) }
t { 1.instance_variable_set(:@a, 1) }
t { nil.instance_variable_set(:@a, 1) }
t { "x".freeze.instance_variable_set(:@a, 1) }
t { ENV.frozen? }
t { $stdout.frozen? }
t { ARGV.frozen? }
t { __FILE__.frozen? }
t { __method__.inspect }
t { "a".freeze.hash == "a".hash }
t { e = [1, 2].freeze.each; e.next }
t { A_CONST = [1, 2]; A_CONST << 3; A_CONST }
t { begin; "a".freeze << "b"; rescue FrozenError => e; [e.receiver, e.class.ancestors.take(3)]; end }
t { begin; [1].freeze << 1; rescue => e; e.message; end }
t { begin; Object.new.freeze.instance_variable_set(:@a, 1); rescue => e; e.message =~ /can't modify frozen Object: #<Object:0x[0-9a-f]+>/; end }
t { begin; {}.freeze[:a] = 1; rescue => e; e.message; end }
t { begin; :a.instance_variable_set(:@a, 1); rescue => e; e.message; end }
t { begin; 1.instance_variable_set(:@a, 1); rescue => e; e.message; end }
t { begin; Struct.new(:a).new(1).freeze.a = 1; rescue => e; e.message =~ /can't modify frozen #<Class:0x[0-9a-f]+>: #<struct a=1>/; end }
t { begin; (1..2).instance_variable_set(:@a, 1); rescue => e; e.message; end }
t { begin; FZ.new.freeze.a = 1; rescue => e; e.message =~ /can't modify frozen FZ: #<FZ:0x[0-9a-f]+>/; end }
t { begin; nil.instance_variable_set(:@a, 1); rescue => e; e.message; end }
t { begin; "a".freeze.upcase!; rescue => e; e.message; end }
t { begin; "".freeze << ""; rescue => e; e.message; end }
t { "abc".freeze.upcase! if false }
t { "".freeze.clear }
t { [].freeze.clear }
t { [].freeze.concat }
t { [].freeze.push }
t { [].freeze.sort! }
t { [].freeze.uniq! }
t { {}.freeze.clear }
t { {}.freeze.merge! }
t { Object.new.freeze.then { _1.frozen? } }
t { x = "a".freeze; y = x.dup; y << "b"; [x, y] }
t { x = [1].freeze; y = x.map { _1 }; y << 1; y }
t { x = [[1]].freeze; x[0] << 2; x }
t { Ractor.respond_to?(:make_shareable) }
t { 5.freeze.equal?(5) }
t { :"a b".frozen? }
t { "a".to_sym.to_proc.frozen? }
t { proc {}.frozen? }
t { method(:puts).frozen? }
t { Object.new.method(:to_s).unbind.frozen? }
t { Time.at(0).frozen? }
#==#
# ── freeze and FrozenError (4) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { Rational(1, 2).frozen? }
t { Complex(1, 2).frozen? }
t { 2**70.frozen? }
t { (2**70).frozen? }
t { /a/.frozen? }
t { Regexp.new("a").frozen? }
t { Float::NAN.frozen? }
t { [].each.frozen? }
t { Object.frozen? }
t { main = self; main.frozen? }
#==#
# ── Comparable and lazy enumerators (1) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
class Ver; include Comparable; attr_reader :n; def initialize(n) = @n = n; def <=>(o) = o.is_a?(Ver) ? n <=> o.n : nil; def inspect = "V#{n}"; def succ = Ver.new(n + 1); end
t { Ver.new(1) < Ver.new(2) }
t { Ver.new(1) == Ver.new(1) }
t { Ver.new(1) < 5 }
t { Ver.new(1) <= nil }
t { Ver.new(1) == 5 }
t { Ver.new(1).between?(Ver.new(0), Ver.new(2)) }
t { Ver.new(5).clamp(Ver.new(1), Ver.new(3)) }
t { Ver.new(5).clamp(Ver.new(1)..Ver.new(3)) }
t { Ver.new(5).clamp(Ver.new(1)...Ver.new(3)) }
t { Ver.new(5).clamp(..Ver.new(3)) }
t { Ver.new(5).clamp(Ver.new(7)..) }
t { [Ver.new(3), Ver.new(1)].sort }
t { [Ver.new(3), Ver.new(1)].min }
t { [Ver.new(3), Ver.new(1)].minmax }
t { [Ver.new(3), 1].sort }
t { [Ver.new(3), 1].max }
t { (Ver.new(1)..Ver.new(3)).to_a }
t { (Ver.new(1)..Ver.new(3)).include?(Ver.new(2)) }
t { (Ver.new(1)...Ver.new(3)).to_a }
t { (Ver.new(1)..Ver.new(3)).each_slice(2).to_a }
t { (Ver.new(1)..Ver.new(3)).size }
t { (Ver.new(1)..Ver.new(3)).count }
t { (Ver.new(1)..Ver.new(3)).min }
t { (Ver.new(1)..Ver.new(3)).max }
t { (Ver.new(1)..Ver.new(3)).step(2).to_a }
t { (Ver.new(1)..Ver.new(3)) === Ver.new(2) }
t { Ver.new(1).eql?(Ver.new(1)) }
t { class Bad; include Comparable; def <=>(o) = raise("boom"); end; Bad.new == Bad.new }
t { class Bad3; include Comparable; def <=>(o) = 1.5; end; Bad3.new > Bad3.new }
t { class Bad4; include Comparable; def <=>(o) = nil; end; Bad4.new < 3 }
t { 3.clamp(1.0, 2.5) }
t { "b".clamp("a", "c") }
t { "z".clamp("a", "c") }
t { 1.clamp(nil, 0) }
t { 1.clamp(2, nil) }
t { 1.clamp(nil..nil) }
t { 5.clamp(1...3) }
t { (1..Float::INFINITY).lazy.map { _1 * 2 }.select { _1 % 3 == 0 }.first(3) }
t { (1..).lazy.map { _1 * 2 }.take(3).to_a }
t { (1..).lazy.select(&:even?).map { _1 * _1 }.reject { _1 % 3 == 0 }.first(4) }
t { (1..).lazy.take_while { _1 < 5 }.to_a }
t { (1..).lazy.drop_while { _1 < 5 }.first(2) }
t { (1..).lazy.drop(3).first(2) }
t { (1..20).lazy.filter_map { _1 * 2 if _1.odd? }.first(3) }
t { (1..).lazy.flat_map { [_1, _1] }.first(5) }
#==#
# ── Comparable and lazy enumerators (2) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
class Ver; include Comparable; attr_reader :n; def initialize(n) = @n = n; def <=>(o) = o.is_a?(Ver) ? n <=> o.n : nil; def inspect = "V#{n}"; def succ = Ver.new(n + 1); end
t { (1..).lazy.each_with_index.first(2) }
t { (1..).lazy.with_index.map { |x, i| x * i }.first(3) }
t { (1..).lazy.uniq { _1 % 3 }.first(3) }
t { (1..).lazy.take(5).force }
t { (1..).lazy.take(5).sum }
t { (1..).lazy.take(5).include?(3) }
t { (1..).lazy.take(0).to_a }
t { (1..).lazy.take(3).map { _1 }.size }
t { (1..3).lazy.size }
t { (1..).lazy.size }
t { (1..).lazy.map { _1 }.size }
t { (1..).lazy.select { _1 }.size }
t { (1..3).lazy.map { _1 * 2 } }
t { (1..3).lazy.select(&:odd?).map { _1 } }
t { (1..3).lazy.eager.class }
t { (1..3).lazy.lazy.class }
t { [4, 5].lazy.map { _1 + 1 }.to_a }
t { [4, 5].lazy.compact.to_a }
t { [4, nil].lazy.compact.to_a }
t { [[1, 2], [3]].lazy.flat_map { _1 }.to_a }
t { [1, 2].lazy.flat_map { _1 }.to_a }
t { [1, 2, 3].lazy.grep(2..3).to_a }
t { [1, 2, 3].lazy.grep(2..3) { _1 * 2 }.to_a }
t { [1, 2, 3].lazy.grep_v(2).to_a }
t { [1, 2, 3].lazy.slice_when { _2 > _1 }.to_a }
t { [1, 2, 3].lazy.chunk_while { _2 == _1 + 1 }.to_a }
t { [1, 2, 3].lazy.zip([4, 5]).to_a }
t { [1, 2, 3].lazy.tally }
t { [1, 2, 3].lazy.min }
t { [1, 2, 3].lazy.sort_by { -_1 } }
t { [1, 2, 3].lazy.reduce(:+) }
t { [1, 2, 3].lazy.each_slice(2).to_a }
t { [1, 2, 3].lazy.each_slice(2).class }
t { [1, 2, 3].lazy.each_cons(2).to_a }
t { [1, 2, 3].lazy.partition(&:odd?) }
t { [1, 2, 3].lazy.group_by(&:odd?) }
t { [1, 2, 3].lazy.map.class }
t { [1, 2, 3].lazy.each_entry.class rescue :err }
t { [3, 1].lazy.sort }
t { [3, 1].lazy.first }
t { [3, 1].lazy.first(1) }
t { [3, 1].lazy.find { _1 == 1 } }
t { l = (1..3).lazy.map { |x| print "m#{x} "; x }; l.first(2) }
t { l = (1..3).lazy.select { |x| print "s#{x} "; x.odd? }.map { |x| print "m#{x} "; x }; l.to_a }
t { (1..3).lazy.take(2).map { |x| print "t#{x} "; x }.to_a }
#==#
# ── Comparable and lazy enumerators (3) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
class Ver; include Comparable; attr_reader :n; def initialize(n) = @n = n; def <=>(o) = o.is_a?(Ver) ? n <=> o.n : nil; def inspect = "V#{n}"; def succ = Ver.new(n + 1); end
t { (1..3).each_entry.lazy.map { _1 }.first(1) }
t { Enumerator.new { |y| y << 1 << 2; y.yield 3, 4; y.yield }.to_a }
t { Enumerator.new { |y| y << 1; y << 2 }.lazy.map { _1 * 2 }.to_a }
t { Enumerator.new { |y| loop { y << 1 } }.lazy.take(3).to_a }
t { Enumerator.new { |y| y << 1 }.size }
t { Enumerator.produce(1) { _1 * 2 }.take(5) }
t { Enumerator.produce(1) { raise StopIteration if _1 > 3; _1 + 1 }.to_a }
t { Enumerator.produce { 1 }.first(2) }
t { Enumerator.produce([1, 1]) { |a, b| [b, a + b] }.lazy.map(&:first).first(6) }
t { Enumerator::Lazy.ancestors.take(3) }
t { e = [1, 2, 3].each; [e.next, e.peek, e.next, e.next, (e.next rescue $!.class), (e.peek rescue $!.message)] }
t { e = [1, 2].each; e.next; e.rewind; e.next }
t { e = [1, 2].each_with_index; e.next }
t { e = [1, 2].each_slice(1); e.next }
t { e = [1, 2].map; e.next }
t { e = [1, 2].each; e.size }
t { [1, 2].each_slice(2).size }
t { [1, 2, 3].each_cons(2).size }
t { (1..10).each_slice(3).size }
t { loop { break 5 } }
t { e = [1].each; loop { e.next }; :done }
t { r = loop { raise StopIteration, "x" }; r }
t { e = [1].each; e.next; begin; e.next; rescue StopIteration => x; x.result; end }
t { [1, 2, 3].each_entry.to_a }
t { [1, 2, 3].sum { _1 * 0.1 } }
t { [0.1, 0.2, 0.3].sum }
t { [0.1, 0.2, 0.3].inject(:+) }
t { [0.1] * 10 == [0.1] * 10 and ([0.1] * 10).sum }
t { [1, 2.5, Rational(1, 2)].sum }
t { [3.0, 5].sum(0.0) }
t { ["a", "b"].sum("") }
t { ["a", "b"].sum }
t { [[1], [2]].sum([]) }
t { [1e100, 1.0, -1e100].sum }
t { [Float::INFINITY, 1.0].sum }
t { [Float::INFINITY, -Float::INFINITY].sum }
#==#
# ── refinements ──
module StrExt
  refine String do
    def shout = upcase + "!"
    def length = 99
  end
  refine Integer do
    def double = self * 2
  end
  refine Array do
    def second = self[1]
  end
end
begin; "a".shout; rescue NoMethodError => e; puts e.message; end
using StrExt
puts "a".shout
puts "abc".length
puts 2.double
puts "abc".send(:length)
puts ["a"].map(&:shout).inspect
puts "x".method(:shout).call
puts StrExt.refinements.size
puts StrExt.refinements[0].class
puts StrExt.refinements[0].target
puts [4, 5].second
puts [1, 2].map(&:double).inspect
puts 3.then { _1.double }
class Foo
  def bar = "bar"
  def baz = "baz"
end
module FooExt
  refine Foo do
    def bar = "refined " + super
    def extra = baz + "!"
  end
end
using FooExt
puts Foo.new.bar
puts Foo.new.extra
puts Foo.new.baz
module Sup
  refine String do
    def upcase = "UP:" + super
  end
end
using Sup
puts "x".upcase
class Holder
  using Module.new { refine(Symbol) { def loud = to_s.upcase } }
  def go = :abc.loud
end
puts Holder.new.go
begin
  Module.new { refine(3) {} }
rescue => e
  puts e.class, e.message
end
begin
  Module.new { refine(String) }
rescue ArgumentError => e
  puts e.message
end
begin
  using Class
rescue TypeError => e
  puts e.message
end
#==#
# ── squiggly heredocs and << disambiguation ──
a = <<~EOS
  one
    two
  three
EOS
p a
b = <<~'EOS'
  raw #{x}
  \n tab\t
EOS
p b
c = <<~EOS
  a #{1 + 1}
    b
  \tc
EOS
p c
e = <<~EOS

  blank above

  and between
EOS
p e
f = [<<~A, <<~B]
  first
A
  second
B
p f
g = <<~EOS.lines.map(&:strip)
  x
  y
EOS
p g
i = <<~EOS
  line one \
  continued
  two
EOS
p i
k = <<~EOS
  mixed
	tab
EOS
p k
j = <<~EOS
	tab-indented
	  more
EOS
p j
l = <<~EOS
  #{"interp"}
    indented #{1}
EOS
p l
def m(s, t) = [s, t]
p m(<<~X, <<~Y)
  xx
X
  yy
Y
o = <<~EOS
    deep
  shallow
      deeper
EOS
p o
s = {k: <<~V, j: 1}
  val
V
p s
t = <<~EOS.upcase
  shout
EOS
p t
v = <<~EOS
  #{1}
   #{2}
EOS
p v
w = <<~EOS
EOS
p w
y = <<~EOS
      \#{not}
EOS
p y
z = <<~E1 + <<~E2
  one
E1
  two
E2
p z
d = <<-EOS
    keep
    indent
    EOS
p d
p 5<<-1, 5<<~1.succ - 1 rescue p $!.class
x = 4
p x<<2, [1]<<2
#==#
# ── Enumerable and Range methods (1) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { [1, 2, 3, 4].chunk_while { _2 == _1 + 1 }.to_a }
t { [1, 2, 4, 9, 10, 11].slice_when { _2 > _1 + 1 }.to_a }
t { [1, 2, 3, 4, 5].chunk { _1.odd? }.to_a }
t { [1, 2, 3, 4, 5].chunk { _1 > 3 ? :_separator : true }.to_a }
t { [1, 2, 3, 4, 5].chunk { _1.even? ? nil : :odd }.to_a }
t { [1, 2, 3, 4, 5].chunk { _1 == 3 ? :_alone : :x }.to_a }
t { (1..10).slice_before { _1 % 3 == 0 }.to_a }
t { (1..10).slice_after { _1 % 3 == 0 }.to_a }
t { %w[a b c].each_with_index.to_a }
t { %w[a b c].each_with_index.map { |x, i| x * i } }
t { [3, 1, 2].min(2) }
t { [3, 1, 2].max(2) }
t { [3, 1, 2].min_by(2) { -_1 } }
t { [3, 1, 2].minmax }
t { %w[aa b ccc].minmax_by(&:size) }
t { [].min }
t { [].min(2) }
t { [].sum }
t { [].max_by { _1 } }
t { [1, 2, 3].inject(:+) }
t { [1, 2, 3].inject(10, :+) }
t { [1, 2, 3].inject(10) { |a, b| a * b } }
t { [].inject(:+) }
t { [5].inject(:+) }
t { [1, 2, 3].inject { |a, b| a - b } }
t { [1, 2, 3].reduce(1, :*) }
t { [[1, 2], [3, 4]].to_h { |a, b| [b, a] } }
t { [[1, 2], [3]].to_h }
t { [1, 2, 3, 4].partition(&:even?) }
t { %w[a bb c dd].group_by(&:size) }
t { %w[a bb c dd].tally_by(&:size) }
t { %w[a b a].tally }
t { [1, 2, 3].each_cons(2).to_a }
t { [1, 2, 3].each_slice(2).to_a }
t { [1, 2, 3].each_cons(0) }
t { [1, 2, 3].each_slice(0) }
t { [1, 2, 3].zip([4, 5, 6], [7, 8, 9]) }
t { [1, 2, 3].cycle.first(7) }
t { [1, 2, 3].cycle(2).to_a }
t { [1, 2, 3].find_index(2) }
t { [1, 2, 3].find_index { _1 > 1 } }
t { [1, 2, 3].take_while { _1 < 3 } }
t { [1, 2, 3].drop_while { _1 < 2 } }
t { [1, 2, 3].flat_map { [_1, _1 * 10] } }
t { [[1, [2]], [3]].flatten(1) }
#==#
# ── Enumerable and Range methods (2) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { [[1, [2]], [3]].flatten }
t { [1, 2, 3, 4].sum { _1.to_f } }
t { [0.1] * 3 == [0.1, 0.1, 0.1] }
t { ([0.1] * 3).sum }
t { [0.1, 0.2, 0.3].sum }
t { [1, 2].sum(0.0) }
t { %w[a b].sum("") }
t { [[1], [2]].sum([]) }
t { [1, 2, 3].each_entry.to_a }
t { [1, 2, 3].filter_map { _1 * 2 if _1.odd? } }
t { [1, 2, 3, 4].each_with_object([]) { |x, a| a << x * 2 } }
t { [4, 5].each.with_index(1).to_a }
t { [4, 5].each_with_index.to_a }
t { [4, 5].map.with_index { |x, i| x * i } }
t { [4, 5].select.with_index { |x, i| i == 0 } }
t { [1, 2, 3].lazy.map { _1 * 2 }.first(2) }
t { [1, 2, 3, 4].one? { _1 > 3 } }
t { [1, 2, 3, 4].none?(5..) }
t { [nil, false].any? }
t { [nil, 1].all? }
t { [].all? }
t { [].none? }
t { [1, 1].one?(1) }
t { %w[a b].include?("a") }
t { [1, 2, 3].count(&:odd?) }
t { [1, 1, 2].count(1) }
t { [1, 2, 3].first(2) }
t { [1, 2, 3].first(-1) }
t { [1, 2, 3].last(5) }
t { [3, 1, 2].sort { |a, b| b <=> a } }
t { [3, 1, 2].sort_by { -_1 } }
t { [3, 1, 2].max { |a, b| a <=> b } }
t { %w[b a].sort! }
t { [1, 2, 3].reverse_each.to_a }
t { [1, 2, 3].step rescue $!.class }
t { (1..10).step(3).to_a }
t { (1..10) % 3 }
t { ((1..10) % 3).to_a }
t { 1.step(10, 4).to_a }
t { (1.0..2.0).step(0.5).to_a }
t { (1..2).step(0.5).to_a }
t { ("a".."e").step(2).to_a }
t { (1..).step(5).first(3) }
t { (1..10).each_slice(4).map(&:sum) }
t { (1...10).size }
#==#
# ── Enumerable and Range methods (3) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { (1..10).count(&:even?) }
t { (1..0).to_a }
t { (1..0).sum }
t { (1..Float::INFINITY).lazy.map { _1 * 2 }.first(2) }
t { (1..3).minmax }
t { (3..1).min }
t { ("a".."c").max }
t { (1..3).reduce(:*) }
t { (1..4).each_cons(2).to_a }
t { Range.new(1, 3, true).to_a }
t { (1..3).eql?(1..3) }
t { (1..3).hash == (1..3).hash }
t { (1..3) == (1..3.0) }
t { (1..3).eql?(1..3.0) }
t { (1..3).include?(2.5) }
t { (1..3).cover?(1..2) }
t { (1.5..3).to_a }
t { (..3).include?(2) }
t { (..3).to_a }
t { (1..).first(2) }
t { (1..).size }
t { (..1).size }
t { (1..3).sum { _1 * 2 } }
t { ("a"..."c").to_a }
t { ("az".."bc").to_a }
t { ("08".."11").to_a }
t { (:a..:c).to_a }
t { (1..3).inspect }
t { (1...3).to_s }
t { (nil..nil).inspect }
t { (1..nil).inspect }
t { (nil..1).inspect }
t { Range.new(1, "a") }
t { (1..3).frozen? }
t { (1..3).step(0) }
t { (1..3).step(-1).to_a }
t { 3.downto(1).to_a }
t { 1.upto(3).size }
t { 10.downto(7).select(&:even?) }
t { 5.times.map { _1 * 2 } }
t { 3.times.sum }
#==#
# ── Array methods (1) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { [1, 2, 3].product([4, 5]) }
t { [1, 2].product }
t { [1, 2].product([3], [4, 5]).size }
t { [1, 2, 3].combination(2).to_a }
t { [1, 2, 3].combination(0).to_a }
t { [1, 2, 3].combination(4).to_a }
t { [1, 2, 3].permutation(2).to_a.size }
t { [1, 2, 3].permutation.first(2) }
t { [1, 2].repeated_combination(2).to_a }
t { [1, 2].repeated_permutation(2).to_a }
t { [1, 2, 3, 4].bsearch { _1 >= 3 } }
t { [1, 2, 3, 4].bsearch_index { _1 >= 3 } }
t { [1, 2, 3].rotate }
t { [1, 2, 3].rotate(-1) }
t { [1, 2, 3].rotate(10) }
t { [[1, 2], [3, 4]].transpose }
t { [[1, 2], [3]].transpose }
t { [1, 2, 3].fill(0) }
t { [1, 2, 3].fill(0, 1) }
t { [1, 2, 3].fill(0, 1, 1) }
t { [1, 2, 3].fill { _1 * 2 } }
t { [1, 2, 3].fill(9, 5, 2) }
t { [1, 2, 3].fill(0, -2) }
t { a = [1, 2, 3, 4]; [a.slice!(1, 2), a] }
t { a = [1, 2, 3, 4]; [a.slice!(1..), a] }
t { a = [1, 2, 3]; [a.slice!(5), a] }
t { a = [1, 2, 3]; a.insert(1, :a, :b) }
t { a = [1, 2, 3]; a.insert(-2, :x) }
t { a = [1, 2, 3]; a.insert(5, :x) }
t { a = [1, 2, 3]; a.insert(-5, :x) }
t { [[1, :a], [2, :b]].assoc(2) }
t { [[1, :a], [2, :b]].rassoc(:b) }
t { [1, [2, [3, [4]]]].flatten(2) }
t { a = [1, 2]; a << a; a.flatten }
t { [1, 2, 3].values_at(0, 2, 5, -1) }
t { [1, 2, 3].values_at(1..5) }
t { [1, 2, 3].dig(0) }
t { [[1, [2]]].dig(0, 1, 0) }
t { [1, 2, 3].dig(0, 1) }
t { [1, 2, 3, 4, 5][1..-2] }
t { [1, 2, 3, 4, 5][-3..] }
t { [1, 2, 3, 4, 5][5..] }
t { [1, 2, 3, 4, 5][6..] }
t { [1, 2, 3, 4, 5][1, 0] }
t { [1, 2, 3][-4] }
#==#
# ── Array methods (2) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { a = [1, 2, 3]; a[5] = 9; a }
t { a = [1, 2, 3]; a[1..1] = [7, 8]; a }
t { a = [1, 2, 3]; a[0, 2] = []; a }
t { a = [1, 2, 3]; a[-5] = 1 }
t { a = [1, 2, 3]; a[1...1] = 9; a }
t { [1, 2, 3] <=> [1, 2, 4] }
t { [1, 2] <=> [1, 2, 3] }
t { [1, 2] <=> 5 }
t { [1, 2] & [2, 3] }
t { [1, 2] | [2, 3] }
t { [1, 2, 2, 3] - [2] }
t { [1, 2] + [3] }
t { [1, 2] * 2 }
t { [1, 2] * "," }
t { [1, 2] * -1 }
t { [3, 5, 2].sort.reverse }
t { [1, 2, 3].sum / [1, 2, 3].size.to_f }
t { ["a", "b"].join }
t { [1, [2, [3]]].join(",") }
t { [1, nil, "a"].join("-") }
t { [1, 2, 3].to_s }
t { [nil, true].inspect }
t { [1, 2, 3].pack("C*") }
t { [65, 66].pack("U*") }
t { [1, 2, 3].take(2) }
t { [1, 2, 3].drop(5) }
t { [1, 2, 3].take(-1) }
t { [1, 2, 2, 3, 3, 3].uniq }
t { [1, 2, 3, 4].uniq { _1 % 2 } }
t { [1, 2, 3].delete(2) }
t { [1, 2, 3].delete(5) { :nf } }
t { [1, 2, 3].delete_if { _1 > 1 } }
t { [3, 1, 2].sort!.first }
t { [1, 2, 3].map!(&:to_s) }
t { [1, nil].compact }
t { [1, 2, 3].reject!(&:even?) }
t { [1, 3].reject!(&:even?) }
t { [1, 2].select! { true } }
t { [1, 2, 3].keep_if(&:odd?) }
t { [1, 2, 3].min_by { -_1 } }
t { [1, 2, 3].each_slice(2).map(&:sum) }
t { Array.new(3) { _1 * 2 } }
t { Array.new(2, "x") }
#==#
# ── Array methods (3) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { Array.new(-1) }
t { Array.new([1, 2]) }
t { Array(nil) }
t { Array([1]) }
t { Array(1..3) }
t { Array("a\nb") }
t { Array({a: 1}) }
t { Array.new(3).size }
t { [1, 2, 3].first(2).frozen? }
t { [0] * 3 }
t { [[0] * 2] * 2 }
t { a = [[0] * 2] * 2; a[0][0] = 1; a }
t { [1, 2, 3].each_with_index.to_a.flatten }
t { [1, 2, 3].zip }
t { [1, 2].zip([3]) }
t { [[1, 2], [3, 4]].sum([]) }
t { [[1, 2], [3, 4]].each_with_index.map { |(a, b), i| a + b + i } }
t { [1, 2, 3].intersect?([3]) }
t { [1, 2, 3].intersection([2, 3], [3]) }
t { [1, 2].union([3], [4]) }
t { [1, 2, 3].difference([1], [2]) }
t { [3, 1].minmax }
t { %w[a b c].each_cons(2).map(&:join) }
t { [1, 2, 3].sum { |x| x * 0.5 } }
t { [1, 2, 3, 4, 5].each_slice(2).to_h { |a, b| [a, b] } }
t { [[1, 2], [3, 4]].to_h }
t { [1, 2, 3].to_h { [_1, _1 * 2] } }
t { [1, 2, 3].each_entry.map { _1 } }
t { [1, 2, 3, 4].find_all(&:even?) }
t { %w[apple banana cherry].map(&:upcase).select { _1.include?("A") } }
t { [1, 2, 3].reverse.map(&:to_s).join }
t { [[1, 2], [3, 4]].map { |a, b| a * b } }
t { [[1, [2, 3]]].map { |a, (b, c)| a + b + c } }
t { [1, 2, 3].then { |a, *r| [a, r] } }
t { a, (b, *c), d = 1, [2, 3, 4], 5; [a, b, c, d] }
t { a, b = [1, 2], 3; [a, b] }
t { *a, b = 1, 2, 3; [a, b] }
t { a, = [5, 6]; a }
t { a = *nil; a }
t { a = *1; a }
t { a = *[1, 2]; a }
t { [*1..3, *"a".."c"] }
t { [*nil] }
t { [*{a: 1}] }
#==#
# ── String methods (1) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { "hello world".scan(/o/) }
t { "hello world".scan(/(l)(.)/) }
t { "a1b22c333".scan(/\d+/) { |m| print m } }
t { "hello".gsub(/l/, "l" => "L") }
t { "hello".gsub(/[el]/) { |m| m.upcase } }
t { "hello".gsub("l") { $&.upcase } }
t { "hello".gsub(/(?<x>l)/, '[\k<x>]') }
t { "hello".gsub(/(l)/, '<\1>') }
t { "hello".gsub(/l/, '\0\0') }
t { "hello".gsub(/x/, "y") }
t { "hello".sub(/(?<first>h)/) { $~[:first].upcase } }
t { "hello".sub("l", '\\\\') }
t { "a.b".gsub(".", "-") }
t { "hello"=~/ll/ }
t { "hello".match(/l+/)[0] }
t { "hello".match(/l+/, 4) }
t { "hello".match?(/ell/) }
t { "hello".match(/(?<a>e)(?<b>l)/).named_captures }
t { "hello".match(/(?<a>e)(?<b>l)/).deconstruct_keys([:a]) }
t { "foo bar".split }
t { "foo  bar".split(" ") }
t { "foo  bar".split(/ /) }
t { "a,b,,".split(",") }
t { "a,b,,".split(",", -1) }
t { "a,b,c".split(",", 2) }
t { "abc".split("") }
t { "a b".split(/(\s)/) }
t { " a b ".split }
t { "abc".partition("b") }
t { "abc".rpartition("c") }
t { "abc".partition(/x/) }
t { "hello"[1..3] }
t { "hello"[-3, 2] }
t { "hello"[/l+/] }
t { "hello"[/(h)(e)/, 2] }
t { "hello"["ell"] }
t { "hello"[10] }
t { "hello".slice(1..) }
t { "héllo".byteslice(1, 2) }
t { "hello".chars.each_slice(2).map(&:join) }
t { "hello world".center(21, "*") }
t { "ab".ljust(5, "12") }
t { "ab".rjust(5, "12") }
t { "  hi  ".strip }
t { "\t\n hi \0".strip }
#==#
# ── String methods (2) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { "xxhixx".delete_prefix("xx").delete_suffix("xx") }
t { "hello".tr("el", "ip") }
t { "hello".tr("a-y", "b-z") }
t { "hello".tr("^l", "*") }
t { "hello".tr_s("l", "r") }
t { "hello".delete("l") }
t { "hello".squeeze }
t { "aaabbb".squeeze("a") }
t { "hello".count("lo") }
t { "hello".index("l") }
t { "hello".index("l", 3) }
t { "hello".rindex("l") }
t { "hello".index(/l+/) }
t { "hello".start_with?(/he/) }
t { "hello".end_with?("lo", "x") }
t { "Hello".swapcase }
t { "hello world".capitalize }
t { "HELLO".downcase }
t { "hello".succ }
t { "az".succ }
t { "zz".succ }
t { "a9".succ }
t { "Zz".succ }
t { "-9".succ }
t { "1.9".succ }
t { "".succ }
t { "hello".ord }
t { "".ord }
t { "hello".sum }
t { "hello".hash == "hello".hash }
t { "abc".unpack("C*") }
t { "abc".unpack1("a2") }
t { "\x01\x02".unpack("S") }
t { "abc".each_char.to_a }
t { "a\nb\n".lines }
t { "a\nb".each_line.to_a }
t { "a\r\nb".lines(chomp: true) }
t { "a\nb\n".each_line(chomp: true).to_a }
t { "hello\n".chomp }
t { "hello".chomp("llo") }
t { "hello".chop }
t { "hello\r\n".chop }
t { "abc" <=> "abd" }
t { "a" * 3 }
#==#
# ── String methods (3) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { "a" + "b" }
t { "a" "b" }
t { "abc".eql?("abc") }
t { "abc".equal?("abc") }
t { "abc".casecmp("ABD") }
t { "abc".casecmp?("ABC") }
t { "abc".between?("abb", "abd") }
t { "10" + 5 }
t { "10".to_i + 5 }
t { "0x1f".hex }
t { "777".oct }
t { "0b11".to_i(0) }
t { "12abc".to_i }
t { "abc".to_i }
t { "1e3".to_f }
t { "1_000".to_i }
t { " 12 ".to_i }
t { "3.7".to_r }
t { "1/3".to_r }
t { "1+2i".to_c }
t { "abc".to_sym }
t { "hello world".to_sym }
t { "abc".freeze.frozen? }
t { "abc".dup << "d" }
t { "ab".concat("c", "d") }
t { "ab".prepend("x", "y") }
t { "abc".replace("x") }
t { "abc".insert(1, "X") }
t { "abc".insert(-1, "X") }
t { "hello world".each_char.select { "aeiou".include?(_1) }.size }
t { "abc".reverse }
t { "abc".include?("b") }
t { "abc".empty? }
t { "".empty? }
t { " ".empty? }
t { "abc".length }
t { "ab̀".length }
t { "ab̀".unicode_normalize.length }
t { "abc".upto("abe").to_a }
t { "a".upto("e", true).to_a }
t { "9".upto("11").to_a }
t { "abc".encoding.to_s }
t { "abc".force_encoding("ASCII-8BIT").encoding.to_s }
t { "abc".valid_encoding? }
t { "abc".ascii_only? }
#==#
# ── String methods (4) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { "é".ascii_only? }
t { "abc".b.encoding.to_s }
t { "%s %p" % ["a", "a"] }
t { "%05.1f%%" % 3.14159 }
t { "%-5s|" % "ab" }
t { "%+d" % 5 }
t { "%x" % 255 }
t { "%o" % 8 }
t { "%e" % 12345.6789 }
t { "%b" % 10 }
t { "%08.3f" % 3.14159 }
t { "%s" % nil }
t { "%d" % 3.99 }
t { "%c" % 65 }
t { "%5.2s|" % "abcdef" }
t { "%<a>d-%<b>s" % {a: 1, b: "x"} }
t { "%{a}-%{b}" % {a: 1, b: "x"} }
t { "abc".to_s.equal?("abc") }
t { "a-b_c d".split(/[-_ ]/) }
t { "CamelCaseString".gsub(/([A-Z])/) { "_" + $1.downcase }.sub(/^_/, "") }
t { "snake_case_word".split("_").map.with_index { |w, i| i.zero? ? w : w.capitalize }.join }
t { "The quick brown fox".split.map(&:length) }
t { "hello world".split.map(&:capitalize).join(" ") }
t { "abc".each_char.with_index.map { |c, i| c * (i + 1) }.join("-") }
t { "ruby" <=> "rubx" }
t { "text: %s" % "x" }
t { "tab\there".expand_tabs rescue $!.class }
t { "line1\nline2".lines.map(&:chomp) }
t { "abc".unpack("a1 a1 a1") }
t { "hello %s, you are %d" % ["Bob", 30] }
t { "ab".ljust(1) }
t { "abc".slice(0) }
t { "abc".slice(0, 0) }
t { "abc".slice(3) }
t { "abc".slice(3, 1) }
t { "abc".slice(4, 1) }
t { "abc"[1..-1] }
t { "abc"[3..] }
t { "abc"[4..] }
t { "hello world".delete("lo") }
t { "hello".each_grapheme_cluster.to_a.size }
t { "hello" =~ /(?<v>[aeiou])/; $~[:v] }
t { "ab12".match(/(\d)(\d)/).captures.map(&:to_i) }
t { "2024-01-15".match(/(\d+)-(\d+)-(\d+)/).to_a }
t { "k=v; k2=v2".scan(/(\w+)=(\w+)/).to_h }
#==#
# ── String methods (5) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { "aAbB".swapcase }
t { "i".upcase }
t { "ǅ".downcase }
#==#
# ── raise forms and exception classes (1) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
class MyErr < StandardError; def initialize(msg = "custom default") = super; end
class Err2 < StandardError; def message = "overridden"; end
class Err3 < StandardError; def initialize(a, b) = (super("#{a}-#{b}")); end
t { raise MyErr }
t { raise MyErr, "given" }
t { raise MyErr.new("obj") }
t { raise Err2 }
t { raise Err3.new(1, 2) }
t { raise Err3, "x" }
t { raise "plain" }
t { raise }
t { raise Class }
t { raise 5 }
t { raise nil }
t { raise StandardError.new("a"), "b" }
t { raise TypeError, "a", [] }
t { begin; raise "a"; rescue => e; e.message; end }
t { begin; raise MyErr; rescue => e; e.inspect; end }
t { begin; raise MyErr, "a\nb"; rescue => e; e.inspect; end }
t { StandardError.new.message }
t { StandardError.new(nil).message }
t { StandardError.new(5).message }
t { StandardError.new("a").inspect }
t { RuntimeError.new("").inspect }
t { StandardError.new("a") == StandardError.new("a") }
t { StandardError.new("a").detailed_message }
t { StandardError.new("a").detailed_message(highlight: false) }
t { MyErr.new.detailed_message }
t { begin; begin; raise "inner"; rescue => e; raise TypeError, "outer"; end; rescue => e2; [e2.message, e2.cause.message]; end }
t { begin; begin; raise "a"; ensure; puts "ens"; end; rescue; :rescued; end }
t { begin; raise "x"; rescue ArgumentError, RuntimeError => e; e.class; end }
t { begin; Integer("z"); rescue ArgumentError => e; e.message; end }
t { begin; nil.foo; rescue NoMethodError => e; [e.name, e.receiver, e.message]; end }
t { begin; foo_undefined; rescue NameError => e; [e.name, e.class, e.message]; end }
t { begin; 1 / 0; rescue ZeroDivisionError => e; e.message; end }
t { begin; [].fetch(1); rescue IndexError => e; e.message; end }
t { begin; {a: 1}.fetch(:b); rescue KeyError => e; [e.message, e.key, e.receiver]; end }
t { begin; Float("x"); rescue => e; e.message; end }
t { begin; "a" + 1; rescue => e; [e.class, e.message]; end }
t { begin; 1 + "a"; rescue => e; [e.class, e.message]; end }
t { begin; [1].first("a"); rescue => e; [e.class, e.message]; end }
t { begin; :a.unknown; rescue => e; e.message; end }
t { begin; Object.new.instance_eval { foo }; rescue NameError => e; e.message =~ /undefined local variable or method 'foo' for an instance of Object/; end }
t { begin; raise Exception, "x"; rescue => e; :std; rescue Exception => e; :exc; end }
t { begin; loop { raise StopIteration, "done" }; end }
t { catch(:x) { throw :x, 5 } }
#==#
# ── raise forms and exception classes (2) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
class MyErr < StandardError; def initialize(msg = "custom default") = super; end
class Err2 < StandardError; def message = "overridden"; end
class Err3 < StandardError; def initialize(a, b) = (super("#{a}-#{b}")); end
t { catch { |tag| throw tag, 7 } }
t { begin; throw :nope; rescue UncaughtThrowError => e; e.message; end }
t { x = begin; Integer("5"); rescue; 0; else; 100; ensure; 200; end; x }
t { r = [1, 2, 3].each { |x| break x * 10 if x == 2 }; r }
t { n = 0; begin; n += 1; raise "r" if n < 3; n; rescue; retry; end }
t { (raise "a" rescue "rescued") }
t { v = Integer("q") rescue -1; v }
t { exit_code = begin; exit 3; rescue SystemExit => e; e.status; end; exit_code }
t { begin; exit; rescue SystemExit => e; [e.status, e.success?, e.message]; end }
t { begin; abort("bye"); rescue SystemExit => e; [e.status, e.message]; end }
t { begin; Process.exit(false); rescue SystemExit => e; e.status; end }
t { e = RuntimeError.new("a"); e.exception.equal?(e) }
t { e = RuntimeError.new("a"); e.exception("b").message }
t { RuntimeError.exception("z").message }
t { Class.new(StandardError).new.message =~ /#<Class:0x/ }
t { Class.new(StandardError) { def message = "m" }.new.message }
t { StandardError.ancestors.take(3) }
t { [ArgumentError, TypeError, ZeroDivisionError, FloatDomainError, KeyError, StopIteration, FrozenError].map(&:superclass) }
t { [NoMethodError, NameError, LoadError, NotImplementedError, Interrupt, SystemExit].map(&:superclass) }
t { Errno::ENOENT.new.message }
t { Errno::ENOENT.new("path").message }
t { Errno::ENOENT::Errno }
t { Errno::EACCES.new.errno }
t { Integer("12", 1) rescue [$!.class, $!.message] }
t { [1, 2].first(-1) rescue [$!.class, $!.message] }
t { "abc".center rescue [$!.class, $!.message] }
t { raise ArgumentError rescue $!.message }
t { raise ArgumentError.new rescue $!.message }
t { ->(a) {}.call rescue $!.message }
t { proc { |a| }.call(1, 2); :ok }
t { raise "a" rescue $!.class }
t { begin; raise "a"; rescue; $!.message; end }
t { begin; raise "a"; rescue; end; $! }
#==#
# ── raise forms and exception classes (3) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
class MyErr < StandardError; def initialize(msg = "custom default") = super; end
class Err2 < StandardError; def message = "overridden"; end
class Err3 < StandardError; def initialize(a, b) = (super("#{a}-#{b}")); end
t { Comparable.instance_method(:clamp).owner }
t { begin; Integer.new; rescue NoMethodError => e; e.message; end }
t { begin; Rational(1, 0); rescue ZeroDivisionError => e; e.message; end }
t { begin; Math.sqrt(-1); rescue Math::DomainError => e; e.message; end }
t { begin; "abc".to_sym.call; rescue NoMethodError => e; e.message; end }
t { begin; [3, "a"].sort; rescue ArgumentError => e; e.message; end }
t { begin; [3, nil].max; rescue ArgumentError, NoMethodError => e; e.message; end }
t { begin; Struct.new(:a).new(1, 2); rescue ArgumentError => e; e.message; end }
t { begin; Hash.new(1) { }; rescue ArgumentError => e; e.message; end }
t { begin; "x".freeze << "y"; rescue FrozenError => e; [e.message, e.receiver]; end }
t { begin; def (Object.new.freeze).x; end; rescue FrozenError => e; e.class; end }
t { begin; Object.new.send(:initialize, 1); rescue ArgumentError => e; e.message; end }
t { begin; Module.new.new; rescue NoMethodError => e; e.message =~ /undefined method 'new' for module/; end }
#==#
# ── object model and reflection (1) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
module Greet; def hi = "hi from #{self.class}"; end
class Kid < Base; include Greet; def who = "kid>" + super; end
t { Kid.new.who }
t { Kid.new.hi }
t { Kid.ancestors.take(4) }
t { Kid.instance_method(:who).owner }
t { Kid.instance_method(:hi).owner }
t { Kid.new.method(:who).super_method.owner }
t { Kid.superclass }
t { Kid.include?(Greet) }
t { Kid < Base }
t { Base <= Base }
t { Kid <=> Base }
t { Base <=> Kid }
t { Kid.instance_methods(false) }
t { Kid.public_method_defined?(:who) }
t { Kid.new.respond_to?(:hi) }
t { Kid.new.is_a?(Greet) }
t { Greet === Kid.new }
t { Kid.new.singleton_methods }
t { Kid.name }
t { Kid.to_s }
t { Kid.class }
t { Kid.singleton_class.inspect }
t { Greet.instance_methods }
t { Greet.class }
t { Kid.method_defined?(:extra) }
t { Kid.new.public_send(:who) }
t { Kid.new.then { _1.class } }
t { Kid.allocate.class }
t { Kid.new.instance_variables }
t { o = Kid.new; o.instance_variable_set(:@z, 1); o.instance_variables }
t { o = Kid.new; o.instance_variable_set(:@z, 1); o.instance_variable_get(:@z) }
t { Kid.new.frozen? }
t { Kid.new.dup.class }
t { Kid.class_variable_set(:@@c, 1); Kid.class_variable_get(:@@c) }
t { Kid.class_variables }
t { Kid.const_set(:K, 5); Kid::K }
t { Kid.constants }
t { Kid.const_defined?(:K) }
t { Object.const_defined?(:Kid) }
t { c = Class.new(Base) { def who = "anon>" + super }; c.new.who }
t { c = Class.new { attr_accessor :a, :b }; o = c.new; o.a = 1; o.b = 2; [o.a, o.b] }
t { c = Class.new { define_method(:m) { |x = 2| x * 2 } }; [c.new.m, c.new.m(5)] }
t { c = Class.new { def method_missing(n, *a) = n.to_s.start_with?("x_") ? [n, a] : super; def respond_to_missing?(n, p = false) = n.to_s.start_with?("x_") || super }; o = c.new; [o.x_foo(1), o.respond_to?(:x_a), o.respond_to?(:y)] }
t { o = Object.new; class << o; def sing = 1; end; o.singleton_methods }
#==#
# ── object model and reflection (2) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
module Greet; def hi = "hi from #{self.class}"; end
class Kid < Base; include Greet; def who = "kid>" + super; end
t { o = Object.new; o.define_singleton_method(:q) { 7 }; o.q }
t { o = Object.new; o.extend(Greet); o.hi }
t { o = Object.new; o.extend(Greet); o.singleton_class.include?(Greet) }
t { o = Object.new; o.singleton_class.ancestors.first(2).last }
t { Object.new.singleton_class.instance_methods(false) }
t { m = Module.new { def mm = 1 }; c = Class.new { include m }; c.new.mm }
t { Module.new.name }
t { Comparable.instance_methods.sort }
t { Kernel.respond_to?(:puts, true) }
t { 5.instance_of?(Integer) }
t { 5.kind_of?(Comparable) }
t { Integer.ancestors.include?(Comparable) }
t { Integer.ancestors.first(3) }
t { String.ancestors.first(3) }
t { Array.ancestors.first(3) }
t { Hash.ancestors.first(3) }
t { NilClass.ancestors }
t { Class.ancestors.first(3) }
t { Module.instance_method(:name).class }
t { BasicObject.superclass }
t { Object.superclass }
t { Class.superclass }
t { Module.superclass }
t { Integer.superclass }
t { Float.superclass }
t { Exception.superclass }
t { StandardError.superclass }
t { Kid.instance_methods(false).sort }
t { Kid.private_instance_methods(false) }
t { Kid.new.sec }
t { Kid.new.pro }
t { Kid.new.send(:sec) }
t { Kid.new.respond_to?(:sec) }
t { Kid.new.respond_to?(:sec, true) }
t { Kid.private_method_defined?(:sec) }
t { Kid.new.methods.include?(:pub) }
t { Kid.new.private_methods.include?(:sec) }
t { Kid.new.public_methods(false).sort }
t { Kid.new.protected_methods }
t { Kid.instance_method(:pub).bind(Kid.new).call }
t { Kid.instance_method(:pub).bind_call(Kid.new) }
t { Base.instance_method(:who).bind(Kid.new).call }
t { Kid.instance_method(:who).arity }
t { Kid.new.method(:who).unbind.class }
#==#
# ── object model and reflection (3) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
module Greet; def hi = "hi from #{self.class}"; end
class Kid < Base; include Greet; def who = "kid>" + super; end
t { Kid.new.method(:who).owner }
t { Kid.new.method(:who).receiver.class }
t { Kid.new.method(:who).name }
t { Kid.new.method(:nope) }
t { Kid.instance_method(:nope) }
t { Kid.new.method(:pub).to_proc.call }
t { Kid.new.method(:pub).to_proc.lambda? }
t { %w[a b].map(&Kid.new.method(:then)) rescue $!.class }
t { [1, 2].map(&10.method(:+)) }
t { 10.method(:+).call(5) }
t { 10.method(:+).owner }
t { 10.method(:+).arity }
t { [].method(:push).arity }
t { "".method(:sub).arity }
t { [].method(:map).arity }
t { 1.method(:between?).arity }
t { method(:puts).owner }
t { method(:puts).arity }
t { method(:p).receiver.inspect }
t { define_method(:dm) { 1 } rescue $!.class }
t { self.class.send(:define_method, :dm2) { 2 }; dm2 }
t { self.to_s }
t { self.inspect }
t { self.class }
t { binding.local_variable_defined?(:zzz) }
t { binding.local_variables.class }
t { defined?(foo) }
t { defined?(puts) }
t { defined?(String) }
t { defined?(@x) }
t { defined?(x = 1) }
t { defined?(3 + 3) }
t { defined?(yield) }
t { defined?(super) }
t { defined?(nil) }
t { defined?(self) }
t { defined?(@@a) }
t { defined?($stdout) }
t { defined?(Nope::X) }
#==#
# ── object model and reflection (4) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
module Greet; def hi = "hi from #{self.class}"; end
class Kid < Base; include Greet; def who = "kid>" + super; end
t { defined?([].size) }
t { defined?(Kernel.puts) }
t { instance_variable_get(:@nothing) }
t { Object.new.instance_exec(5) { |x| x * 2 } }
t { Object.new.instance_eval { self.class } }
t { eval("1 + 2") }
t { x = 10; eval("x * 2") }
t { x = 10; binding.eval("x + 1") }
t { b = binding; y = 3; b.local_variable_get(:y) }
t { b = binding; b.local_variable_set(:nw, 8); b.local_variable_get(:nw) }
t { Class.new(Struct.new(:a)).new(1).a }
#==#
# ── String encodings and case mapping (1) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { "héllo".bytes.size }
t { "héllo".encoding }
t { "héllo".force_encoding("ASCII-8BIT").length }
t { "héllo".b.inspect }
t { "héllo".encode("US-ASCII") }
t { "héllo".encode("US-ASCII", undef: :replace) }
t { "a\xFFb".length }
t { "é".unpack("C*") }
t { "é".unpack("U*") }
t { [233].pack("U").encoding }
t { [233].pack("C").encoding }
t { [233].pack("U").bytes }
t { [0x1F600].pack("U") }
t { "😀".bytes }
t { "😀".length }
t { "😀".bytesize }
t { "😀".codepoints }
t { "😀".ord }
t { "😀".inspect }
t { "\e\a\b\f\v".inspect }
t { "\u0001".inspect }
t { "\u007f".inspect }
t { " ".inspect }
t { "​".inspect }
t { "#{1}\#{x}".inspect }
t { '#{x} #$x #@x'.inspect }
t { "#".inspect + '#{'.inspect + '#$'.inspect }
t { :"a b".inspect }
t { :"é".inspect }
t { :"9".inspect }
t { :"a=".inspect }
t { :"a?b".inspect }
t { :"[]=".inspect }
t { :"!".inspect }
t { :"!=".inspect }
t { :"=".inspect }
t { :"@a".inspect }
t { :"@@a".inspect }
t { :"$a".inspect }
t { :"@1".inspect }
t { :"A".inspect }
t { :"".inspect }
t { :"a-b".inspect }
t { "ab".encoding.name }
t { "ab".encode("UTF-16LE").encode("UTF-8") }
#==#
# ── String encodings and case mapping (2) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { "\xE9".force_encoding("ISO-8859-1").encode("UTF-8") }
t { Encoding.default_external }
t { Encoding::ASCII_8BIT.inspect }
t { Encoding::US_ASCII.inspect }
t { "é" + "é".b }
t { "é" + "a".b }
t { ("a".b + "é").encoding }
t { ("é" + "a".b).encoding }
t { "é".b + "é" }
t { "é" == "é".b }
t { "a" == "a".b }
t { "é".eql?("é".b) }
t { "é".hash == "é".b.hash }
t { "a".hash == "a".b.hash }
t { "é" <=> "é".b }
t { "a".force_encoding("US-ASCII") == "a" }
t { "a".force_encoding("US-ASCII").encoding }
t { "abc".force_encoding("US-ASCII") + "é" }
t { ("abc".force_encoding("US-ASCII") + "é").encoding }
t { "é".force_encoding("US-ASCII").valid_encoding? }
t { "é".force_encoding("US-ASCII").inspect }
t { "é".b.force_encoding("UTF-8") == "é" }
t { "abc".unpack("a2") }
t { "abc".unpack1("@1a") }
t { "abc".sum }
t { "abc".unpack("C*").pack("C*").encoding }
t { "é".bytes.pack("C*").force_encoding("UTF-8") }
t { "é".byteslice(0, 2) }
t { "aé".byteslice(1..) }
t { "aéb".byteindex("b") }
t { "aéb".byteindex("b", 1) }
t { "aéb".byterindex("b") }
t { "aéb".bytesplice(1, 2, "x") }
t { "aéb".index("b") }
t { "aéb".rindex("é") }
t { "aéb".each_grapheme_cluster.to_a }
t { "é".grapheme_clusters.length }
t { "é".length }
t { "é".unicode_normalize(:nfc).length }
t { "é".unicode_normalize(:nfd).length }
t { "ｱ".unicode_normalize(:nfkc) }
t { "ß".upcase }
t { "İ".downcase.bytes }
t { "ß".casecmp("SS") }
#==#
# ── String encodings and case mapping (3) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { "é".casecmp?("É") }
t { "é".upcase(:ascii) }
t { "ÀÉ".swapcase }
t { "àé".capitalize }
t { "ﬁ".upcase }
t { "Σ".downcase }
t { "é".succ }
t { "z".succ }
t { "".succ }
t { "é".center(5, "è") }
t { "é".ljust(3, "ab") }
t { "日本語".center(9, "*") }
t { "日本語".reverse }
t { "日本語"[1] }
t { "日本語"[1..] }
t { "日本語".slice(0, 2) }
t { "日本語".start_with?("日") }
t { "日本語".tr("日", "月") }
t { "日本語".delete("本") }
t { "日本語".squeeze }
t { "日本語".count("日本") }
t { "日本語".sub(/本/) { $&.ord.to_s } }
t { "日本語" =~ /本/ }
t { $~.pre_match + "|" + $~.post_match }
t { "日本語".scan(/./) }
t { "日本語".unpack("U*") }
t { "日本語".each_char.to_a }
t { "日本語".partition("本") }
t { "日本語".ljust(5, "。") }
t { "日本語".unpack("a3") }
t { "日本語".chars.map(&:ord) }
t { "日本語".to_sym.inspect }
t { "日本語".hash == "日本語".dup.hash }
t { "日本語" <=> "日本" }
t { "日本語".between?("日", "本") }
t { "%s" % "日本語" }
t { "%5s|" % "日本" }
t { "%-5s|" % "日本" }
t { "%.1s" % "日本" }
t { "%c" % "日本" }
t { "%c" % 26085 }
t { "日本語".inspect.encoding }
t { "日本語".to_s.encoding }
t { "".encoding }
t { String.new("").encoding }
#==#
# ── String encodings and case mapping (4) ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { [1].pack("C").encoding }
t { ["a"].pack("a").encoding }
t { ["a"].pack("A").encoding }
t { ["é"].pack("a*").encoding }
t { ["é"].pack("U*") rescue $!.class }
t { "".b.encoding }
t { "é".b.encoding }
t { 65.chr.encoding }
t { 200.chr.encoding }
t { 300.chr(Encoding::UTF_8).encoding }
t { __ENCODING__ }
t { "abc".unpack("U*").pack("U*").encoding }
t { "a".succ.encoding }
t { "%d" % 1 }
t { ("%d" % 1).encoding }
t { "a#{1}".encoding }
t { "a".b.inspect }
t { "é".b.inspect }
t { "é".b.to_s.encoding }
t { "é".b.hash == "é".hash }
t { "é".b[0] }
t { "é".b.chars }
t { "é".b.upcase.bytes }
t { "é".b =~ /\xC3/n }
t { "\xC3\xA9".force_encoding("ISO-8859-1").encode("UTF-8") }
#==#
# ── String#dump / #undump ──
def t
  r = yield
  p r
rescue Exception => e
  puts "#{e.class}: #{e.message}"
end
t { "a".dump }
t { "é\n\t\"\\\#@x\#$y\#{z}#a\x01\x7f".dump }
t { "😀a\u0300".dump }
t { "é".b.dump }
t { ["é".dump.encoding, "é".b.dump.encoding] }
t { "\"\\u00E9\\n\"".undump }
t { "\"\\xC3\\xA9\"".undump }
t { "\"\\u{1F600 41}\"".undump }
t { "\"a\\qb\\#\"".undump }
t { "abc".undump }
t { "\"é\"".undump }
t { "\"ab".undump }
t { "\"\\xff\\u0041\"".undump }
t { "\"\\u{110000}\"".undump }
t { "\"\\uD800\"".undump }
t { "\"\\x4\"".undump }
t { u = "\"\\xC3\\xA9\".force_encoding(\"ASCII-8BIT\")".undump; [u, u.encoding] }
t { "\"\\u00e9\".force_encoding(\"ASCII-8BIT\")".undump }
t { "\"a\".force_encoding(\"NOPE\")".undump }
t { "é".b.dump.undump.encoding }
t { s = "multi\nline \u2603 \e[0m \#{x}"; s.dump.undump == s }
#==#
# ── Encoding objects: one per encoding, every MRI constant and alias ──
p Encoding::UTF_8.equal?("a".encoding), Encoding.find("utf-8").equal?(Encoding::UTF_8), "a".b.encoding.equal?(Encoding::BINARY)
p Encoding::CP65001, Encoding::ANSI_X3_4_1968, Encoding::ASCII, Encoding::SJIS, Encoding::CP932, Encoding::PCK, Encoding::CsWindows31J
p Encoding::Shift_JIS, Encoding::SHIFT_JIS, Encoding::EUCJP, Encoding::EucJP, Encoding::ISO8859_1, Encoding::CP1252
p Encoding::UTF_8.names, Encoding::BINARY.names, Encoding::US_ASCII.names, Encoding::EUC_JP.names
p Encoding::BINARY.to_s, Encoding::BINARY.inspect, Encoding::ASCII_8BIT.name, Encoding::US_ASCII.name
p Encoding::UTF_16.dummy?, Encoding::UTF_8.dummy?, Encoding::UTF_16LE.ascii_compatible?, Encoding::BINARY.ascii_compatible?
begin; Encoding::Utf_8; rescue NameError => e; p e.class; end
#==#
# ── Encoding#inspect: (dummy), and (autoload) until something loads it ──
p Encoding::UTF_16, Encoding::UTF_7, Encoding::ISO_2022_JP
e = Encoding::EUC_JP; p e; e.name; p e; e.names; p e
g = Encoding::GBK; g.ascii_compatible?; p g
w = Encoding::Windows_1252; Encoding.find("cp1252"); p w
k = Encoding::Big5; p Encoding.compatible?(k, 1), k
x = Encoding::GB18030; "a".force_encoding(x); p x
p Encoding.list.count(&:dummy?), Encoding.list.count { _1.inspect.include?("autoload") } > 0
#==#
# ── Encoding.find ──
p Encoding.find("binary"), Encoding.find("ASCII"), Encoding.find("eucjp"), Encoding.find("cp65001"), Encoding.find("Ascii-8bit")
p Encoding.find("locale"), Encoding.find("external"), Encoding.find("filesystem"), Encoding.find("internal")
p Encoding.find(Encoding::UTF_8)
begin; Encoding.find("nope"); rescue => e; p e; end
begin; Encoding.find(:utf_8); rescue => e; p e; end
begin; Encoding.find(1); rescue => e; p e; end
#==#
# ── Encoding.list / name_list / aliases / defaults ──
p Encoding.list.size == Encoding.list.uniq.size, Encoding.list.first(3), Encoding.list.all?(Encoding)
p Encoding.name_list.size >= Encoding.list.size, Encoding.name_list.last(4), Encoding.name_list.include?("BINARY")
p Encoding.aliases["BINARY"], Encoding.aliases["SJIS"], Encoding.aliases["locale"], Encoding.aliases["CP65001"]
p Encoding.aliases.values.all? { Encoding.name_list.include?(_1) }
p Encoding.default_internal, Encoding.default_external
#==#
# ── Encoding.compatible? (enc_compatible_latter) ──
p Encoding.compatible?("a", "b".b), Encoding.compatible?("é", "é".b), Encoding.compatible?("é", "x".b), Encoding.compatible?("", "é".b), Encoding.compatible?("é".b, "")
p Encoding.compatible?(1, 2), Encoding.compatible?("a", :b), Encoding.compatible?(Encoding::UTF_8, Encoding::US_ASCII), Encoding.compatible?(Encoding::UTF_16LE, "a"), Encoding.compatible?(:a, "é".b)
p Encoding.compatible?(/a/, "é"), Encoding.compatible?(/é/, "a".b), Encoding.compatible?("é".b, /a/), Encoding.compatible?(/é/, "é".b), Encoding.compatible?(/a/, :a)
p Encoding.compatible?(:"é", "a".b), Encoding.compatible?("a".b, :"é"), Encoding.compatible?(Encoding::UTF_8, "a".b), Encoding.compatible?("a".b, Encoding::UTF_8)
p Encoding.compatible?(Encoding::UTF_8, Encoding::BINARY), Encoding.compatible?(Encoding::US_ASCII, Encoding::BINARY), Encoding.compatible?(Encoding::EUC_JP, Encoding::UTF_16LE)
#==#
# ── Symbol#encoding, Regexp#encoding / #fixed_encoding? ──
p :a.encoding, :"é".encoding
p /a/.encoding, /é/.encoding, /a/u.encoding, /a/n.encoding, /é/.encoding, /\xc3\xa9/.encoding, /\p{Alpha}/.encoding
p /\x41/.encoding, /\xff/n.encoding, /\x41/n.encoding, /(a)\1/.encoding, /#{"é"}/.encoding, /\\x80/.encoding
p Regexp.new("é").encoding, Regexp.new("é".b).encoding, Regexp.new("a".b).encoding, Regexp.new("\\u00e9").encoding
p Regexp.new(/é/).encoding, Regexp.new(/a/u).encoding, Regexp.new(/\xff/n).encoding, Regexp.new(/a/i).casefold?, Regexp.union("é").encoding, Regexp.union.encoding
p /\xff/n.fixed_encoding?, /a/n.fixed_encoding?, /é/.fixed_encoding?, /\p{Alpha}/.fixed_encoding?, Regexp.new("é".b).fixed_encoding?, /a/.fixed_encoding?, /a/u.fixed_encoding?
#==#
# ── force_encoding resolves names through the encoding table ──
p "x".force_encoding("ascii").encoding, "x".force_encoding("Binary").encoding, "x".force_encoding("utf-8").encoding
begin; "x".force_encoding("nope"); rescue => e; p e; end
#==#
# ── Enumerator#size of endless / sized / derived enumerators (enumerator.c size fns) ──
p [1, 2].cycle.size, [].cycle.size, loop.size, (1..).each.size, (1..).each_slice(2).size, (1..).map.size, (1..).find.size, (1..).to_enum.size
p Enumerator.produce(1) { _1 }.size, Enumerator.new(3) {}.size, Enumerator.new(Float::INFINITY) {}.size, Enumerator.new(-> { 7 }) {}.size, Enumerator.new(2.5) {}.size, Enumerator.new(nil) {}.size
e = Enumerator.new(5) { |y| y << 1 }
p e.size, e.to_a, e.each_slice(2).size, e.each_cons(2).size, e.each_cons(9).size, e.map.size, e.with_index.size, e.find.size, e.take_while.size, e.each_with_object([]).size
p [1, 2].cycle.select.size, [1, 2].cycle.find.size, [1, 2].cycle.each_slice(3).size, Enumerator.new(-> { 9 }) {}.each_slice(2).size
begin; Enumerator.new("x") {}; rescue TypeError => x; p x.message; end
a = [1, 2, 3, 4, 5]
p a.find.size, a.each.find.size, a.take_while.size, a.drop_while.size, a.find_index.size, a.chunk_while { }.size, a.slice_when { }.size, a.chunk { }.size, a.slice_before(1).size
p a.lazy.each_slice(2).size, (1..).lazy.each_cons(2).size, [1].lazy.each_cons(3).size, [1, 2].cycle.lazy.size
p loop.first(2), loop.take(1), loop.next
#==#
# ── Enumerator#inspect of generator-backed enumerators ──
p [1, 2].cycle, (1..).each, (1..).each_slice(2), (1..).map, [1].cycle.each_slice(2), (1..).each.with_index(1), (1..).to_enum, loop
p Enumerator.new {}.inspect.sub(/0x\h+/, "X"), Enumerator.produce(1) { _1 }.inspect.sub(/0x\h+/, "X"), [1, 2].chunk_while { }.inspect.sub(/0x\h+/, "X"), [1].slice_when { }.inspect.sub(/0x\h+/, "X")
#==#
# ── a Float range: Enumerable answers its Enumerator, iterating raises (range_each) ──
r = 1.0..2.0
p r.each_slice(2), r.map, r.each, r.find, r.each_with_object([]), r.lazy, r.lazy.map { _1 }, r.min, r.max, r.minmax
[-> { r.each_slice(2).to_a }, -> { r.first(1) }, -> { r.zip }, -> { r.tally }, -> { r.sort }, -> { r.entries }, -> { r.to_set }, -> { r.uniq }, -> { r.take(1) }, -> { r.to_h },
 -> { r.any? }, -> { r.min { 0 } }, -> { r.max { 0 } }, -> { r.minmax { 0 } }, -> { r.each_slice(1).size }, -> { r.each.next }, -> { r.lazy.first(2) }, -> { r.cycle.first(1) }, -> { r.each {} }].each { |f| p(begin; f.(); rescue => x; x; end) }
#==#
# ── Set mutators, classify/divide, flatten, Set.new(enum) { }, frozen Set ──
s = Set[1, 2, 3, 4]
p s.select! { true }, s.filter! { _1 < 4 }, s, s.reject! { false }, s.reject! { _1 == 3 }, s, s.keep_if { true }, s.delete_if { false }
s = Set[1, 2, 3]
p s.map! { _1 * 2 }, s.collect! { _1 }, s, s.subtract([2, 9]), s.subtract(Set[4]), s.reset
p Set[1, 2, 3].classify(&:odd?), Set[1, 2, 3, 4].divide(&:odd?), Set[1, 2, 4, 5, 9].divide { |a, b| (a - b).abs == 1 }
calls = []; p Set[1, 2, 3, 4].divide { |a, b| calls << [a, b]; a + b != 5 && (a - b).abs != 2 }, calls
p Set[1, Set[2, Set[3]]].flatten, Set[1, [2]].flatten, Set[1, Set[2]].flatten!, Set[1].flatten!
p Set[1, 2].select!.class, Set[1].map!.class, Set.new([1, 2]) { _1 * 3 }, Set.new(nil), Set.new(1..3), Set.new({a: 1})
begin; Set.new(5); rescue ArgumentError => x; p x.message; end
f = Set[1].freeze
[-> { f << 2 }, -> { f.delete(1) }, -> { f.select! { true } }, -> { f.map! { _1 } }, -> { f.merge([3]) }, -> { f.clear }, -> { f.subtract([1]) }, -> { f.add?(9) }].each { |l| p(begin; l.(); rescue => x; x; end) }
#==#
# ── respond_to? on core values answers from MRI's surface plus reopened classes ──
p 5.respond_to?(:map), 5.respond_to?(:zzz), "a".respond_to?(:each), :a.respond_to?(:each), 1.5.respond_to?(:each), [].respond_to?(:each), "a".respond_to?(:upcase), (1..2).respond_to?(:upcase), /a/.respond_to?(:each)
class String; def shout = upcase + "!"; end
module RtExt; def ext_m = 1; end
class Integer; include RtExt; end
class Object; def rt_everywhere = 1; end
class Array; alias_method :rt_size, :size; end
p "a".respond_to?(:shout), 5.respond_to?(:ext_m), [].respond_to?(:rt_everywhere), [].respond_to?(:rt_size), {}.respond_to?(:shout), Set[1].respond_to?(:upcase), 5.respond_to?(:puts), 5.respond_to?(:puts, true)
#==#
# ── $@ is $!.backtrace ──
p $@
begin; raise "a"; rescue => e; p $@.class, $@ == e.backtrace; end
p $@, (raise "q" rescue $@.class)
#==#
# ── multiple-assignment targets are locals while the values are evaluated ──
a, b = b, a; p a, b
c, *d = d; p c, d
def masgn_m; x, y = y, 1; [x, y]; end; p masgn_m
[1].each { e1, f1 = f1, 2; p [e1, f1] }
g, (h, i) = i, [1, h]; p g, h, i
#==#
# ── String#[] / slice / slice! with a Regexp and a group (rb_str_subpat): $~, names, negative groups ──
s = "Hello, World"
p s[/W(or)/], $~, $1, s[/zz/], $~
p s[/(?<first>\w+), (?<second>\w+)/, "second"], s[/(?<a>W)/, :a], s[/(H)(e)/, -1], s[/(H)(e)/, -2], s[/(H)(e)/, -3], s[/(H)(e)/, 3], s[/(H)(e)/, 2.9], s[/(H)?x|W/, 1]
begin; s[/(?<a>W)/, "b"]; rescue IndexError => e; p e.message; end
p s.slice(/l(l)/, 1), s.slice(/(?<q>o)/, "q"), :sym[/(y)/, 1], :sym[/(?<z>m)/, "z"]
t = +"abcb"; p t.slice!(/(b)c/, 1), t, t.slice!(/q/), t, t.slice!(/(?<x>b)$/, :x), t
#==#
# ── $~ from start_with?(re) / byteindex(re); each_line's separator; gsub(pattern) Enumerator ──
"abc".start_with?(/ab/); p $~
"xab".start_with?(/ab/); p $~
"abcb".byteindex(/b/); p $~.begin(0)
"abab".byterindex(/b/); p $~.begin(0)
[-> { "a".lines(1) }, -> { "a".each_line(:x) { } }, -> { "a".lines(/x/) }].each { |l| p(begin; l.(); rescue TypeError => e; e; end) }
p "a\nb".each_line, "ab".each_line("b"), "a\nb".each_line.size, "a\nb".lines(nil), "a\nb".lines(chomp: true)
p "hello".gsub(/l/), "hello".gsub("l"), "hello".gsub(/l/).to_a, "hello".gsub(/l/).with_index.map { |m, i| "#{m}#{i}" }, "hello".gsub("l").count, "hello".gsub(/x*/).to_a
g = +"aa"; p g.gsub!(/a/), g, ((+"a").freeze.gsub!(/a/) rescue $!)
#==#
# ── block-less Hash mutators answer Enumerators and leave the Hash alone; given a block back, they write ──
%i[delete_if keep_if select! reject! filter! transform_values transform_keys transform_values! transform_keys!].each do |m|
  h = {a: 1, b: 2}
  e = h.send(m)
  puts "#{m}: #{e.inspect} #{e.size.inspect} #{h}"
end
h = {a: 1, b: 2}; p h.delete_if.each { |k, v| v > 1 }, h
h = {a: 1, b: 2}; p h.select!.each { |k, v| v > 1 }, h
h = {a: 1, b: 2}; p h.transform_values.each { _1 * 10 }, h, h.transform_keys!.each(&:to_s), h
h = {a: 1, b: 2}; p h.reject!.each { false }, h, h.transform_values.with_index { |v, i| v * i }, h.transform_keys.with_index { |k, i| "#{k}#{i}" }
h = {a: 1, b: 2}; p h.delete_if.with_index { |(k, v), i| i == 0 }, h, h.keep_if.with_index(1) { |(k, v), i| i > 5 }, h
#==#
# ── block-less Enumerators record their receiver: inspect, each's answer, size ──
s = "ab"
p s.each_char, s.each_byte, s.each_grapheme_cluster, s.each_codepoint, s.upto("ad"), s.each_char.each { }, s.each_char.with_index.to_a, s.upto("ad").size, s.upto("ad").each { }
a = [1, 2, 3]
p a.combination(2), a.combination(2).to_a, a.combination(2).size, a.combination(2).each { }, a.combination(2).next, a.permutation, a.permutation(2).count, a.repeated_combination(1), a.repeated_permutation(1).to_a
p a.cycle(2), a.cycle(2).size, a.cycle(2).each { }, a.cycle(2).to_a, a.cycle(2).with_index.to_a.last
p 3.times, 3.times.each { }, 1.upto(3), 1.upto(3).each { }, 3.downto(1), 3.downto(1).to_a
p (1..3).each, (1..3).each.next, (1..3).each.size, (1..3).each.each { }, ("a".."c").each, ("a".."c").each.size, ("a".."e").step(2), ("a".."e").step(2).size, ("a".."e").step(2).to_a
p [1, 2].each.with_index(1), [1, 2].map.with_index, [1, 2].each_with_index.with_index, [1, 2].each.each_with_index, [1, 2].each.with_object(1)
o = Object.new; def o.each; yield 1; end; p o.to_enum.inspect.sub(/0x\h+/, "X"), [1, 2].to_enum(:map), [1, 2, 3].to_enum(:each_slice, 2), {a: 1}.to_enum
#==#
# ── File.fnmatch: dir.c's fnmatch over every flag (leading dot, PATHNAME, **/, classes, EXTGLOB, CASEFOLD quirk) ──
pats = ["*", "*.txt", ".*", "?", "[a-c]*", "[!a]*", "[^a]*", "a\\*b", "**/*.rb", "**/c.rb", "a/*/c.rb", "*/c.rb", "{a,b}*", "a[-]b", "[]]", "[a-]", "A*", "*/", "a/**/b", "**", "c?t", "*.{rb,py}", "\\[x]", "[\\]]"]
strs = ["a.txt", ".hidden", "a/b/c.rb", "abc", "b", "a*b", "a-b", "]", "-", "ABC", "a/b", "c.rb", "a/.x/c.rb", "cat", "c/t", "x.py", "[x]", "a", "dir/", "a/x/y/b", "a/b/"]
flags = [0, File::FNM_PATHNAME, File::FNM_DOTMATCH, File::FNM_CASEFOLD, File::FNM_EXTGLOB, File::FNM_NOESCAPE, File::FNM_PATHNAME | File::FNM_DOTMATCH, File::FNM_EXTGLOB | File::FNM_PATHNAME]
pats.each { |pa| puts strs.map { |s| flags.map { |f| File.fnmatch(pa, s, f) ? 1 : 0 }.join }.join(" ") }
p File.fnmatch?("*", "x"), File.fnmatch("cat", "CAT", File::FNM_CASEFOLD), IO::SEEK_SET, IO::SEEK_CUR, IO::SEEK_END, File::SEEK_END, File::FNM_SYSCASE
#==#
# ── Random#bytes / random_number, rand(Rational), Random::DEFAULT is gone ──
p Random.new(3).bytes(5).bytes, Random.new(3).bytes(8).bytes, Random.new(3).bytes(0), Random.new(4).bytes(3).encoding, (Random.new(1).bytes(-1) rescue $!)
p Random.new(1).rand(1r), Random.new(1).rand(7.5r), Random.new(2).random_number(10), Random.new(2).random_number, Random.new(2).random_number(1.5), Random.new(2).random_number(0), Random.new(2).random_number(-3), Random.new(2).random_number(nil)
p Random.random_number(3).class, Random.bytes(3).size, (Random::DEFAULT rescue $!), (Random.nope rescue $!)
#==#
# ── Struct / Data inspect spacing (rb_struct_inspect / rb_data_inspect) ──
EmptyD = Data.define; EmptyS = Struct.new; OneS = Struct.new(:a)
p EmptyD.new, EmptyS.new, Data.define.new, EmptyD.new.to_s, Struct.new.new, Struct.new(:a).new(1), OneS.new(2), Data.define(:z).new(z: 1), EmptyS.new.to_s
#==#
# ── Enumerator::Chain: Enumerator#+ and Enumerable#chain keep their parts, sum sizes, walk lazily ──
e = [1, 2].each + [3]
p e, e.class, e.class.superclass, e.is_a?(Enumerator), e.size, e.to_a, e.map { _1 * 2 }, e.each { }, e.each { break 42 }
p [1, 2].chain([3], 4..5), [1, 2].chain([3], 4..5).to_a, (1..3).chain([4]).size, {a: 1}.chain([2]).to_a, [].chain.size
p [1].chain(1..).size, [1].chain(1..).first(3), [1].chain(1..).find { _1 > 5 }, [1].chain(1..).lazy.map { _1 * 2 }.first(3)
p Enumerator.new { }.chain([1]).size, Enumerator::Chain.new([1], 2..3).to_a, e + [9], (e + [9]).to_a, e.rewind
p e.with_index, e.with_index.to_a, e.each_slice(2), e.each_slice(2).to_a, e.each_with_index.to_a, [1].each_with_index.chain([[9, 9]]).map { |a, b| [a, b] }
p (e.next rescue $!.class), e.respond_to?(:next), e.respond_to?(:peek), e.respond_to?(:size), ([1].chain(3).to_a rescue $!.class)
class ChainEach; include Enumerable; def each; yield 5; end; end
p ChainEach.new.chain([1]).to_a, (1..3).step(1) + [1]
#==#
# ── e.with_index(n).each { } is e.with_index(n) { }: the underlying iteration's answer ──
p [1, 2].each.with_index(1).each { }, [1, 2].each.with_index.each { }, [1, 2].map.with_index(1).each { _1 }, [1, 2].each.with_index(1).with_index.each { }
p (1..2).each.with_index.each { }, {a: 1}.each.with_index.each { }, [1, 2].select.with_index.each { true }, [1, 2].each_with_index.with_index(2).each { }
p [10, 20].each.with_index(1), [10, 20].each.with_index(1).select { |x| x == 10 }, [10, 20].each.with_index(1).map { |x| x }, [1, 2].each.with_index(1.5).to_a, [1].each.with_index(nil).to_a
p [1, 2].each.with_index(1).each { |x, i| p [x, i] }, [1, 2].each.with_index(1).with_object([]).each { |(x, i), m| m << x + i }
p [1, 2].map.with_index(1).each { |x, i| x * i }, [1, 2].select.with_index(1).each { |x, i| i > 1 }, [3, 1].sort_by.with_index.each { |x, i| -i }
#==#
# ── method_added / singleton_method_added fire where each method is defined ──
class HookA
  def self.method_added(m) = puts("A+ #{m} #{self}")
  def self.singleton_method_added(m) = puts("A.+ #{m}")
  puts "start"
  def x; end
  attr_accessor :y
  define_method(:z) { }
  alias_method :w, :x
  alias v x
  def self.k; end
  class << self
    def j; end
  end
  private def q; end
  puts "end"
end
class HookB < HookA; def b; end; end
HookA.class_eval { def late; end }
HookA.define_method(:dm) { }
HookA.define_singleton_method(:dsm) { }
HookA.singleton_class.define_method(:scd) { }
module HookM; def self.method_added(m) = puts("M+ #{m}"); attr_writer :aw; end
o = Object.new
def o.singleton_method_added(m) = puts("o+ #{m}")
def o.foo; end
o.instance_eval { def ie; end }
o.define_singleton_method(:ds) { }
class HookP; def self.method_added(m) = puts("P #{m} #{self}"); end
class HookK < HookP
  def early; end
  def self.method_added(m)
    puts "K #{m}"
    super
  end
  def later; end
end
class HookBase
  def before; end
  def self.method_added(m) = puts("Base #{m}")
  def after; end
end
class HookBase; def self.singleton_method_added(m) = puts("Base. #{m}"); def self.cm; end; end
p(class HookC; def self.method_added(m); end; def last; end; end)
#==#
# ── File < IO: the superclass, the ancestry through File::Constants, is_a?/=== ──
p File.superclass, File.ancestors, IO.ancestors, File < IO, IO.include?(File::Constants), File.include?(Enumerable)
p File::Constants, File::Constants.class, File::Constants::FNM_CASEFOLD, File::Constants::NULL, File.instance_method(:read).owner
File.open(File::NULL) { |f| p f.is_a?(IO), IO === f, f.kind_of?(File::Constants), f.is_a?(Enumerable) }
#==#
# ── to_enum over Ruby code runs the method only when iterated, one element at a time; y.yield answers the consumer ──
o = Object.new; def o.each; puts "run"; yield 1; yield 2, 3; :ret; end
e = o.to_enum; puts "made"; p e.size, e.to_a, e.each { }, e.next, e.next, (e.next rescue [$!.class, $!.result]), e.map { |a, b| b }
o2 = Object.new; def o2.each; i = 0; loop { yield i += 1 }; end
p o2.to_enum.lazy.map { _1 * 2 }.first(3), o2.to_enum.first(2), o2.to_enum.take_while { _1 < 3 }, o2.enum_for.next
def ygen; return to_enum(:ygen) unless block_given?; r = yield 1; [:ret, r]; end
p ygen.each { 9 }, ygen.to_a, ygen.map { 2 }, o.to_enum { 42 }.size
p Enumerator.new { |y| p y.yield(1); p y.yield(3, 4) }.each { 7 }, Enumerator.new { |y| p y.yield(1) }.to_a
e = Enumerator.new { |y| p y.yield(1); :fin }; e.next; (e.next rescue p $!.result)
#==#
# ── "\xNN" / "\NNN" escape runs are bytes: a UTF-8 run is its character, the rest stay invalid bytes ──
p "\xe3\x81\x82", "\xC3\xA9t\xC3\xA9", "\343\201\202", "a\x41\x42b", "\xE3\x81\x82".length, "x\xe3\x81\x82#{1}\xc3\xa9", "\x7f"
p "\xff", "\xff".encoding, "\xff".valid_encoding?, "\xff".bytes, "a\xffé".length, "a\xffé".bytes, "x#{1}\xff".bytes, "\xe3\x81" + "\x82"
#==#
# ── a UTF-8 String holding invalid bytes: byte methods read bytes, character methods count each invalid byte as one ──
m = "a\xffé b"
p m, m.length, m.chars, m.reverse, m[1], m[1, 2], m.index("é"), m.include?("é"), m.center(9, "*"), m.chop, m.succ, m.ord, m.sum, m.b, m.scrub, m.scrub("?")
p m.dump, (m.dump.undump rescue $!), "a\xff".dump.undump, "a\xff".dump.undump.valid_encoding?, m.inspect, m.byteslice(1, 2), m.byteslice(0, 1).valid_encoding?, m.grapheme_clusters, m.partition("é")
p (m.upcase rescue $!), (m.split rescue $!), (m.strip rescue $!), (m =~ /b/ rescue $!), (m.count("a") rescue $!), (m.to_sym rescue $!), (m.tr("a", "b") rescue $!)
p m.sub("a", "x"), m.gsub("é", "E"), m.include?("\xff"), m.index("\xff"), (m.sub("\xff", "X") rescue $!), m.start_with?("a\xff"), "\xE3\x81\x82\xE3".start_with?("\xE3")
r = []; m.each_char { |c| r << [c, c.valid_encoding?] }; p r, m.each_char.to_a.size, m * 2, m.insert(1, "Z"), m
s = +"é"; s << "\xff"; t = +"ab"; t.setbyte(0, 0xff); u = +"ab"; u.setbyte(0, 0x41)
p s, s.length, t, t.valid_encoding?, u, u.valid_encoding?, "é" + "\xff", ("é" + "\xff").encoding, "#{"\xff"}é".valid_encoding?
p [11, 169].pack("C*").force_encoding("UTF-8"), "\xff".b.force_encoding("UTF-8").valid_encoding?, "\xff".force_encoding("BINARY").encoding
p ("\xff".encode("UTF-16") rescue $!), "\xff".encode("UTF-8"), ("\xff".encode("ISO-8859-1") rescue $!), "\xff".encode("UTF-8", invalid: :replace), "a\xff".scrub { |b| "<#{b.bytes}>" }
p "\xff" == "\xff".b, "\xff" == "\xff", 255.chr == "ÿ", 255.chr.hash == "ÿ".hash, {255.chr => 1}["ÿ"], {"\xff" => 1}.key?("\xff".b), [255.chr, "ÿ", "\xff"].uniq.size
#==#
# ── ISO-8859-1 is a byte label; force_encoding keeps the bytes, encode maps them to their codepoints ──
p "\xE9".force_encoding("ISO-8859-1").encode("UTF-8"), "\xC3\xA9".force_encoding("ISO-8859-1").encode("UTF-8"), "\xff".force_encoding("ISO-8859-1").encode("UTF-8")
b = "é".encode("ISO-8859-1"); p b, b.bytes, b.encoding, b.length, b.encode("UTF-8"), ("€".encode("ISO-8859-1") rescue $!), "abc".encode("ISO-8859-1").encoding
p ("é".b.encode("ISO-8859-1") rescue $!), ("\xE9".force_encoding("ISO-8859-1").encode("BINARY") rescue $!), ("\xE9".force_encoding("ISO-8859-1").encode("US-ASCII") rescue $!)
#==#
# ── a Regexp's \xHH escapes are bytes: a UTF-8 run matches its character ──
p(/\xC3\xA9/ =~ "é", /[\xC3\xA9x]/ =~ "é", /a\x41\xe3\x81\x82/ =~ "aAあ", /\xC3\xA9{2}/ =~ "éé", $~[0], /\xC3\xA9/.source, Regexp.new('\xC3\xA9') =~ "é", /\\xC3/ =~ "\\xC3")
#==#
# ── Digest / Base64 read a String's bytes, not its storage's UTF-8 ──
require "digest"; require "base64"
p Digest::MD5.hexdigest("\xff"), Digest::SHA256.hexdigest(255.chr), Digest::SHA1.hexdigest("é".b), Base64.strict_encode64("\xff\xfe"), Base64.strict_encode64("é".b), Digest::MD5.hexdigest("é")
#==#
# ── $~ belongs to the method frame: a callee's match stays in the callee, a block shares its home frame's ──
def mf; "x" =~ /x/; $~[0]; end
"abc" =~ /b/; p mf, $~[0], $&, $`, $', $1
def mg; p $~; "q" =~ /(q)/; p $1; end; mg; p $1, $~ && $~[0]
"zz" =~ /(z)(y)?/; p $+, $2, defined?($1), defined?($2), defined?($&)
"nomatch" =~ /x/; p $~, $&, defined?($&)
[1].each { "w" =~ /w/ }; p $&
def mh; [1].each { "k" =~ /k/ }; $&; end; p mh, $&
"q" =~ /q/; def my; "other" =~ /o/; yield; end; my { p $& }; p $&
#==#
# ── a block-less gsub Enumerator sets $~ for each element its block is handed ──
p "a1b2".gsub(/\d/).map { $~.pre_match }, "a1b2".gsub(/\d/).map { $&.to_i * 2 }, "a1b22".gsub(/\d+/).map { [$&, $~.begin(0), $`] }
p "ab".gsub(/(.)/).each_with_index.map { |m, i| [m, i, $1] }, "a1b2".gsub(/\d/).select { $~.post_match.empty? }, "a1b2".gsub("1").map { $~[0] }
r = []; "ab".gsub(/./).each { r << $~[0] }; p r, "x1y2".gsub(/\d/).size, "x1y2".gsub(/\d/).to_a
def gk; "a1".gsub(/\d/).each { return $~[0] }; end; p gk
#==#
# ── define_method and def replace each other by definition order; an UnboundMethod keeps the definition it was made from ──
class DmX; def a = 1; define_method(:a) { 2 }; end; p DmX.new.a
class DmY; def a = 1; end; DmY.send(:define_method, :a) { 3 }; p DmY.new.a
class DmZ; define_method(:a) { 2 }; def a = 1; end; p DmZ.new.a
class DmW; define_method(:a) { 2 }; end; class DmW; def a = 5; end; p DmW.new.a
class DmV; def a = 1; end; DmV.class_eval { define_method(:a) { 7 } }; p DmV.new.a; DmV.class_eval { def a = 8 }; p DmV.new.a
class DmU; def a = 1; define_method(:a) { 2 }; def a = 3; end; p DmU.new.a, DmU.instance_method(:a).owner
class DmM; def c = 1; end; um = DmM.instance_method(:c); class DmM; define_method(:c) { 2 }; end; p um.bind_call(DmM.new), um.bind(DmM.new).call, DmM.new.c
class Memo
  def self.method_added(name)
    return if @adding
    @adding = true
    orig = instance_method(name)
    define_method(name) { |*a| "memo(#{orig.bind(self).call(*a)})" }
    @adding = false
  end
  def calc(x) = x * 2
end
p Memo.new.calc(4)
#==#
# ── Enumerator#feed answers the pending yield (generators) or the element's block result (map) ──
e = Enumerator.new { |y| r = y.yield(1); p [:fed, r]; r2 = y.yield(2); p [:fed2, r2]; :done }
p e.next; e.feed(:x); p e.next; p((e.next rescue $!.result))
o = [1, 2, 3].map; p o.next; o.feed(:a); p o.next; o.feed(:b); p o.next; o.feed(:c); p((o.next rescue $!.result))
e2 = [1].each; e2.next; e2.feed(1); p((e2.feed(2) rescue $!))
#==#
# ── Enumerator::Lazy#chain / #+ stay lazy; Lazy#each { } walks an endless pipeline one element at a time ──
p [1].lazy + [2], ([1].lazy + [2]).map { _1 * 3 }.to_a, [1].lazy.chain([2], 3..4).to_a, [1].lazy.chain([2]), (1..).lazy.chain([0]).first(2)
a = (1..).lazy.map { _1 * 2 }.each { |x| break x if x > 4 }; b = (1..).lazy.select(&:even?).each { |x| break x * 10 if x > 5 }; p a, b
#==#
# ── to_enum with arguments and a size block: lazy, and the size block gets the arguments ──
def gsz(n); return to_enum(:gsz, n) { |k| k * 10 } unless block_given?; puts "run"; n.times { yield _1 }; end
e = gsz(3); puts "made"; p e.size, e.to_a, e.first(2)
#==#
# ── File::Constants open/lock flags, File.open with Integer flags, File#flock ──
p File::RDONLY, File::WRONLY, File::RDWR, File::LOCK_SH, File::LOCK_EX, File::LOCK_NB, File::LOCK_UN, File::Constants::CREAT == File::CREAT, IO::TRUNC == File::TRUNC, File::CREAT.class
path = "/tmp/rubylang_parity_flags_#{Process.pid}.txt"
File.open(path, File::WRONLY | File::CREAT | File::TRUNC, 0o644) { |f| f.write("hi") }; p File.read(path)
File.open(path, File::WRONLY | File::APPEND) { |f| f.write("!") }; p File.read(path), File.open(path) { |f| f.flock(File::LOCK_EX) }
p (File.open(path, File::WRONLY | File::CREAT | File::EXCL) rescue $!.class)
File.delete(path)
#==#
# ── a top-level def fires Object.method_added; each reopening's hook takes over at its own position ──
class Object; def self.method_added(m) = puts("obj+ #{m}"); end
def toplvl; end
def outer_m; def inner_m; end; end; outer_m
class Object; def self.method_added(m) = puts("again #{m}"); end
def later_m; end
class Object; class << self; remove_method :method_added; end; end
#==#
# ── File.read keeps invalid bytes, File.binread answers ASCII-8BIT (length/offset), File.write/binwrite write bytes ──
path = "/tmp/rubylang_parity_bin_#{Process.pid}.txt"
p File.write(path, "a\xffé"), File.binread(path), File.binread(path).encoding, File.binread(path, 2), File.binread(path, 2, 1), File.read(path), File.read(path).valid_encoding?
p File.binwrite(path, 255.chr + "x"), File.binread(path).bytes, File.read(path).bytes
File.delete(path)
#==#
# ── Regexp options: FIXEDENCODING / NOENCODING bits, Regexp.new with Integer / String / truthy options, the n flag in inspect ──
p Regexp::FIXEDENCODING, Regexp::NOENCODING, /a/n.options, /a/u.options, /a/nix.options, /a/nix, /a/n, /a/n.to_s, /a/n == /a/, /a/u == /a/
p Regexp.new("a", 7), Regexp.new("a", 16).options, Regexp.new("a", 32), Regexp.new("a", "mi"), Regexp.new("a", :x), Regexp.new("a", nil), (Regexp.new("a", "q") rescue $!), Regexp.new("a", Regexp::FIXEDENCODING).fixed_encoding?
#==#
# ── case mapping per character: titlecase digraphs and ligatures, :turkic, no final-sigma context ──
p "ǆemal".capitalize, "ǳ".capitalize, "ǈ".upcase, "ǈ".downcase, "ǈ".swapcase, "ǅ".swapcase, "ﬃ".capitalize, "ﬅa".capitalize, "եւ".capitalize
p "İI".downcase(:turkic), "iı".upcase(:turkic), "ii".capitalize(:turkic), "İ".downcase, "ΣΑΣ".downcase, "ΣΑΣ".capitalize, "ΣΑΣ".swapcase, "ß".upcase
#==#
# ── a :"…" symbol literal spelling bytes that are not UTF-8 is a SyntaxError ──
p :"a\xffb"
#==#
# ── a "…": label spelling bytes that are not UTF-8 is a SyntaxError ──
p({"\xff": 1})
#==#
# ── a broken UTF-8 String's character view stays exact next to genuine U+10FF80..U+10FFFF characters ──
s = "\u{10FFA0}x\xff"
p s, s.length, s.bytes, s.chars, s.reverse.bytes, s[0].bytes, s.dump, s.center(7, "*").bytes, (s + "\u{10FFFF}").length
t = "a\xfe" + "\u{10FF80}"; p t.length, t.chars.map(&:bytes), t.index("\u{10FF80}"), t.include?("\u{10FF80}")
r = []; s.each_char { |c| r << c.bytes }; p r, s.sub("x", "\u{10FFFE}").bytes, s.gsub("x") { "\u{10FFAA}" }.bytes
p "﷐", "￾", "\u{1FFFF}", "\u{10FFFE}", "͸", "\u{E000}", "­"
#==#
# ── a fixed-encoding Regexp refuses a String of another encoding holding non-ASCII ──
def rt; r = yield; p r; rescue => e; p e; end
rt { /é/ =~ "é".b }; rt { /é/ =~ "a".b }; rt { /a/ =~ "é".b }; rt { "é".b =~ /é/ }; rt { "é".b.scan(/é/) }; rt { "é".b.gsub(/é/, "x") }
rt { "é".b.split(/é/) }; rt { "é".b[/é/] }; rt { /\xff/n =~ "é" }; rt { /\xff/n =~ "a" }; rt { /é/ =~ "é".force_encoding("ISO-8859-1") }
rt { /é/ === "é".b }; rt { case "é".b; when /é/ then 1; end }; rt { /é/.match?("é".b) }
#==#
# ── Lazy#each { } answers the source's each without stages, nil with one, the prior Lazy after each_slice ──
p((1..3).lazy.each { }, [1, 2].lazy.each { }, [1, 2].lazy.map { _1 }.each { }, (1..3).lazy.each_slice(2).each { }, {a: 1}.lazy.each { })
p(Enumerator.new { |y| y << 1; :gen }.lazy.each { }, [1, 2].each_slice(1).lazy.each { }, [1, 2].lazy.each, [1, 2].lazy.with_index.each { })
#==#
# ── Complex and Rational are classes: Complex.polar/rect, Complex::I, Numeric ancestry; rationalize; digits with a big radix ──
p Complex, Rational, Complex.ancestors.take(3), 1i.is_a?(Numeric), Rational(1, 2).is_a?(Numeric), Complex === 1i, Complex.superclass
p Complex.polar(2, 0), Complex.polar(2), Complex.polar(1, Math::PI), Complex.polar(2r, 0), Complex.polar(1.5, 1), (Complex.polar("a") rescue $!), Complex.rect(1, 2.5), Complex.rect(3), Complex::I, Complex.polar(3, Math::PI / 2), Complex.polar(2, 1)
p Rational(1, 3).rationalize, Rational(333, 1000).rationalize(Rational(1, 100)), Rational(-333, 1000).rationalize(0.01), 3.rationalize(1), (2**70).rationalize(5), Rational(5, 7).rationalize(Rational(1, 1000))
p 10.digits(2**70), (2**70).digits(2**64), (2**70).digits(1000), 0.digits(2**70), ((-(2**70)).digits rescue $!), (10.digits(-(2**70)) rescue $!)
#==#
# ── pack/unpack: qpencode M, strict m0, x/X bounds and stars, unpack offset:, pack buffer: ──
p ["héllo=\n"].pack("M"), ["x\ty \n"].pack("M"), [""].pack("M"), ["ab"].pack("M2"), ["abcdef"].pack("M3"), ["a" * 80].pack("M")
p ["aGVsbG8=", "aGVsbG8", "aGVs\nbG8=", "aGVsbA==", "aGVsbB==", "", "====", "YQ", "YWI="].map { |s| s.unpack1("m0") rescue :err }
p ("ab".unpack("x5a") rescue $!), "ab".unpack("x*a"), [1].pack("Cx*").bytes, [1, 2].pack("CCX*").bytes, ("abc".unpack("aX*a") rescue $!), "abc".unpack("a2X*a"), ([1].pack("CX2") rescue $!)
p "abcdef".unpack("@1a", offset: 2), "abc".unpack("a*", offset: 3), ("abc".unpack("a", offset: 4) rescue $!), ("abc".unpack("a", offset: -1) rescue $!), "abc".unpack1("a2", offset: 1)
b = "xy".b; r = [65, 66].pack("C@4C", buffer: b); p r, r.equal?(b), r.encoding, [1].pack("C", buffer: +"é"), ([1].pack("C", buffer: 3) rescue $!), ([1].pack("C", buffer: "f".freeze) rescue $!)
#==#
# ── Struct/Data classes answer [] with any arity; index brackets take keyword arguments ──
P2 = Struct.new(:x, :y); D2 = Data.define(:x); K2 = Struct.new(:x, keyword_init: true)
p P2[1, 2], P2.[](3, 4), D2[1], D2[x: 2], K2[x: 1]
class Ix; def [](*a, **k) = [a, k]; end; ix = Ix.new; z = 5; p ix[1, b: 2], ix[**{z: 3}], ix["s": 4], ix[1], ix[z:]
#==#
# ── a keyword argument in an index assignment is a SyntaxError ──
h = {}; h[a: 1] = 2
#==#
# ── ObjectSpace._id2ref inverts object_id; respond_to? sees an active refinement ──
x = "s"; p ObjectSpace._id2ref(x.object_id).equal?(x), ObjectSpace._id2ref(1.object_id), ObjectSpace._id2ref(nil.object_id), ObjectSpace._id2ref(true.object_id), ObjectSpace._id2ref(123456789), ObjectSpace._id2ref(String.object_id), (ObjectSpace._id2ref(10**9 * 8) rescue $!)
module RfR; refine String do; def shout = upcase + "!"; end; end; p "b".respond_to?(:shout); using RfR; p "a".shout, "b".respond_to?(:shout), 1.respond_to?(:shout)
#==#
# ── a broken UTF-8 String's character methods run over its bytes: MRI's walk-forward and step-back character rules ──
def t; r = yield; p r; rescue => e; p e; end
m = "a\xffé b\xe3\x81"
t { [m.succ, "\xff\xff".succ, "zz\xff".succ, "a\xffz".succ, "\xe3\x81\x82\xff".succ, "ÿ\xff".succ, "9\xff".succ] }
t { [m.ord, ("\xff".ord rescue $!), m.chr, "\xffa".chr, m.chop, "a\xe3\x81".chop, "\xe3\x81\x82\xe3".chop, "a\xff\r\n".chop] }
t { [m[2], m[-1], m[1, 3], m[1..3], m[10], m["é"], m["\xff"], m[1...-1], m[7], m[7, 1], m[8, 1]] }
t { s = m.dup; [s.slice!(1), s, s.slice!(1, 2), s, s.slice!("b"), s, s.slice!(9), s.slice!(1, 0), s.slice!(-1, 5), s] }
t { s = m.dup; s[1] = "X"; s[2, 1] = "\xfe"; s[-1..] = "!"; s["X"] = "Y"; s }
t { s = "a\xff"; [(s[5] = "x" rescue $!), (s["zz"] = "x" rescue $!), (s[1, -1] = "x" rescue $!), (s.insert(5, "x") rescue $!)] }
t { [m.index("b"), m.index("b", 4), m.rindex("b"), m.index(""), m.rindex(""), m.index("a", -1), m.byteindex("b"), m.byterindex("é"), m.index("\x81"), "a\xffa\xff".rindex("a", 1)] }
t { ["a\xffa".byteindex("a", 1), ("a\xe3\x81\x82".byteindex("a", 2) rescue $!), "a\xffa".byterindex("a"), ("a\xff" =~ /a/ rescue $!)] }
t { [m.start_with?("a"), m.end_with?("\x81"), m.end_with?("\xe3\x81"), m.end_with?(" b\xe3\x81"), "\xe3\x81\x82".end_with?("\x82"), "\xe3\x81\x82".start_with?("\xe3\x81"), "x\xff".start_with?("x")] }
t { [m.partition("b"), m.rpartition("é"), m.partition("zz"), m.delete_prefix("a\xff"), m.delete_suffix("\x81"), m.delete_suffix("b\xe3\x81")] }
t { ["a\xff\n".chomp, "a\xff\r\n".chomp, "a\xffxy".chomp("xy"), "a\xff".chomp("\xff"), "a\xff\n\n".chomp(""), "\xe3\x81".chomp("\x81"), "x\xff".chomp(nil)] }
t { ["a\xff\nb\n\xfe".lines, "a\xff\nb\n".lines(chomp: true), "a\xffxb\xffx".each_line("x").to_a, "a\xff\n\nb".lines(""), "a\xff".lines(nil), "a\xff\nb".lines("\xff")] }
t { [m.sub("b", "B"), m.gsub("b") { |x| x.upcase }, m.gsub("é", "é" => "E"), m.sub("a", "\\0\\0"), m.gsub("", "-"), m.sub("b", "\xfe"), m.gsub("b").to_a] }
t { "a\xffb".sub("b", "[\\0|\\`|\\'|\\\\|\\1]") }
t { "a\xffb".sub("b", "\\k<x>") }
t { "\xff".sub("\xff", "x") }
t { [m.center(12, "\xfe"), m.ljust(10, "é"), m.rjust(9), m.center(3), "\xff".center(5, "ab"), "\xff".ljust(4, "\xe3\x81"), ("\xff".center(5, "") rescue $!)] }
t { x = m.dup; [x + "x", x + "\xfe", "é" + x, x * 2, (x << "\x82"), x.concat("1", "\xfe"), x.prepend("\xfe"), x.insert(-1, "Z"), x.insert(2, "\xe3"), x.replace("\xab\xcd")] }
t { [m <=> "a", m <=> "a\xff", "a\xff" <=> "a\xff".b, "\xff" <=> "é", m.casecmp("A\xffé B\xe3\x81"), "a\xff".casecmp("é"), m == m.dup, m.eql?(m.b)] }
t { [m.lstrip, ("  \xff ".lstrip rescue $!), (" \xff ".rstrip rescue $!), "a\xff".upto("a\xff\x01").to_a.size, m.grapheme_clusters, "é\xff́\r\n\xe3\x81\x82́".grapheme_clusters] }
t { [m.reverse, m.dup.reverse!, m.chars, m.each_char.to_a, m.length, m.crypt("ab"), m % [], "%s\xff" % "é"] }
t { [("\xff" + 255.chr rescue $!), ("\xff" << 255.chr rescue $!), ("\xff".index(255.chr) rescue $!), "\xff" == 255.chr] }
#==#
# ── String#crypt reads the bytes of its receiver and its salt ──
p "é".b.crypt("ab"), "\xff".crypt("ab"), ("ab".crypt("\xff") rescue $!), "é".crypt("ab") == "é".b.crypt("ab")
#==#
# ── a sub/gsub block or Hash answering invalid UTF-8 joins the result as bytes ──
p "ab".gsub("b") { "\xff" }, "ab".sub(/b/) { "\xfe\xff" }, "ab".gsub(/b/, "b" => "\xff"), "ab".sub(/(b)/, "\xff\\1"), $~[0], "ab".gsub(/(?<x>b)/, "\\k<x>\xff")
#==#
# ── format / String#% keep the bytes of an invalid UTF-8 format or %s / %c operand, counting its characters ──
p "%s" % "\xff", "x%sy" % ["\xffé"], "%-4s|" % "\xff", "%.1s|" % "\xff\xfe", format("\xff%s", "é"), format("%c", "\xffa"), "%5s|" % "\xe3\x81", "%{a}" % {a: "\xff"}
#==#
# ── String#replace takes the other String's encoding along with its bytes ──
x = "ab".b; x.replace("é"); y = +"é"; y.replace(255.chr)
p x, x.encoding, y, y.encoding, y.bytes
#==#
# ── byteindex / byterindex refuse an offset inside a character ──
def t; p yield; rescue => e; p e; end
t { "aあ".byteindex("a", 2) }; t { "aあ".byterindex("a", 2) }; t { "aあ".byteindex(/a/, 3) }
p "aあa".byteindex("a", 4), "aあa".byterindex("a", 4), "aあa".byteindex("a", 1), "aあa".byterindex("a", 0)
#==#
# ── an ASCII-only binary String that takes on UTF-8 text keeps that text's characters ──
x = "abc".b; x << "日"; y = "abc".b; y.concat("é", "日")
p x, x.encoding, y, y.encoding, "日".b.length, "日".b.chars, "日".b.inspect
#==#
# ── bytesplice refuses a span whose ends fall inside a character ──
def t; p yield; rescue => e; p e; end
t { "a\xff".bytesplice(0, 1, "\xe3") }; t { "\xe3\x81\x82".bytesplice(1, 1, "x") }; t { "aあ".bytesplice(0..1, "x") }
t { "aあb".bytesplice(1, 3, "xyz", 1, 1) }; t { "aあb".bytesplice(1..3, "éx", 0..1) }; t { "ab".bytesplice(0, 1, "é", 1, 1) }
t { "ab".bytesplice(0, 1) }; t { "ab".bytesplice(:a, "x") }; t { "ab".bytesplice(5, 1, "x") }; t { "ab".bytesplice(0, -1, "x") }
t { s = "a\xff"; s.clear; [s, s.encoding, s.valid_encoding?] }
#==#
# ── a /…/n Regexp meeting a non-ASCII UTF-8 String warns, once per change of the encoding it was prepared for ──
def Warning.warn(m, category: nil) = print("W:", m[/warning: .*/m])
r = /a/n
p r =~ "é", r =~ "é", r =~ "a".b, r =~ "é", r =~ "abc", "éa".scan(/a/n), "éa"[/a/n], "éa".gsub(/a/n, "b")
p(/b/n.match?("é".force_encoding("ISO-8859-1")), /b/n =~ "é".b, /b/n =~ "abc")
case "é" when /x/n then 1 end
$VERBOSE = nil
p(/c/n =~ "é")
#==#
# ── inspect escapes exactly what MRI's own Unicode 17 tables call unprintable ──
p "౜೜᫝⃁꟱\u{10940}\u{11B60}\u{16EA0}\u{18D1E}\u{1CCFC}", "౛ౝ᫞⃂\u{10EC6}", "͸\u{E0080}\u{10FFFF}﷐ ­​\u{E0001}\u{F0000}"
#==#
# ── an exception's backtrace is the whole stack at the raise, built-ins yielding to blocks included ──
def bt1 = raise("z")
def wrap = yield
r = []
r << (begin; bt1; rescue => e; e.backtrace; end)
r << (begin; [1].each { 2.times { raise "q" } }; rescue => e; e.backtrace; end)
r << (begin; wrap { bt1 }; rescue => e; e.backtrace_locations.map { |l| [l.lineno, l.label, l.base_label] }; end)
r << (begin; wrap { [3].map { bt1 } }; rescue => e; e.full_message(highlight: false); end)
r << (begin; begin; bt1; rescue => e; raise; end; rescue => e2; e2.backtrace.size; end)
r.each { |x| p x }
#==#
# ── super from an override reaches Exception's own message/to_s/inspect/detailed_message/full_message ──
class E1 < StandardError; def message = "M(#{super})"; end
class E2 < StandardError; def to_s = "S(#{super})"; end
class E3 < StandardError; def detailed_message(highlight: false, **) = "D(#{super})"; end
class E4 < StandardError; def inspect = "I(#{super})"; end
class E5 < StandardError; def full_message(**) = "F(#{super})"; end
p E1.new("x").message, E2.new("x").message, E2.new("x").inspect, E3.new("x").detailed_message, E4.new("x").inspect, E4.new.inspect
p E5.new("x").full_message(highlight: false), (begin; raise E3, "q"; rescue => e; e.full_message(highlight: false); end)
p RuntimeError.new.inspect, RuntimeError.new(nil).inspect, StandardError.new("").inspect, RuntimeError.new("b").full_message(highlight: false)
k = Class.new(StandardError); p k.new("m").detailed_message, k.new("m").detailed_message(highlight: true), k.new("a\nb").detailed_message(highlight: true)
class E8 < StandardError; def initialize; end; end
class Foo; def initialize; @message = "x"; end; end
p E8.new.to_s, E8.new.message, E8.new, "#{RuntimeError.new}", Foo.new.to_s.sub(/0x\h+/, "X")
#==#
# ── Comparable reads a non-Integer <=> answer through rb_cmpint; Range#include? walks a non-linear range ──
def t; p yield; rescue => e; p e; end
class Half; include Comparable; attr_reader :v; def initialize(v) = @v = v; def <=>(o) = (v - o.v) * 0.5; end
class Wordy; include Comparable; def <=>(o) = "x"; end
class Huge; include Comparable; def initialize(n) = @n = n; def <=>(o) = @n; end
t { [Half.new(2) > Half.new(1), Half.new(1) == Half.new(1), Half.new(2) == Half.new(1), Half.new(2).between?(Half.new(1), Half.new(3)), Half.new(5).clamp(Half.new(1), Half.new(3)).v] }
t { Wordy.new < Wordy.new }; t { Wordy.new == Wordy.new }; t { Wordy.new.between?(Wordy.new, Wordy.new) }
t { [Huge.new(-2**70) < Huge.new(0), Huge.new(2**70) > Huge.new(0), Huge.new(2**70) == Huge.new(0), Huge.new(-0.1) <= Huge.new(1)] }
class Step; include Comparable; attr_reader :v; def initialize(v) = @v = v; def <=>(o) = v <=> o.v; def succ = Step.new(v + 1); def ==(o) = o.is_a?(Step) && v == o.v; end
t { (Half.new(1)..Half.new(3)).include?(Half.new(2)) }; t { (Half.new(1)..Half.new(3)).to_a }
t { [(Half.new(1)..Half.new(3)) === Half.new(2), (Half.new(1)..Half.new(3)).cover?(Half.new(2)), (Step.new(1)..Step.new(3)).include?(Step.new(2)), (Step.new(1)...Step.new(3)).member?(Step.new(3))] }
t { [(Time.at(0)..Time.at(10)).include?(Time.at(5)), (1..2**70).include?(2**69), (1.5..2.5).include?(2), (Rational(1, 2)..2).include?(1)] }
#==#
# ── Float steps follow ruby_float_step: its count rule and its fused i*unit+beg ──
p 1.0.step(2.0, 0.1).to_a, 0.1.step(1, 0.3).to_a, 2.0.step(1.0, -0.3).to_a, 1.0.step(2.0, 0.1).size
p (1.0..2.0).step(0.1).to_a, (1.0...2.0).step(0.1).to_a, (0.1..0.5).step(0.1).to_a, (0.0...1.0).step(0.2).to_a
r = []; 0.0.step(1.0, 0.25) { |x| r << x }
p r, 1.0.step(3.0, 0.7).to_a, (1.0..3.0).step(0.7).to_a, 10.0.step(9.0, -0.1).to_a.last(3), (0.0..1.0).step(1.0 / 3).to_a
#==#
# ── a String Hash key is the frozen copy the Hash stored ──
s = +"k"; h = {s => 1}; s << "x"
p h.keys, h.keys.first.frozen?, h.first[0].frozen?, h.map { |k, v| k.frozen? }, s.frozen?, h.each_key.map(&:frozen?)
a = [+"x"]; g = {a => 1}
p g.keys.first.first.frozen?, Hash[[[+"z", 1]]].keys[0].frozen?, {1 => 2}.keys
#==#
# ── Method/UnboundMethod: anonymous parameter names, attr_writer, define_method(method), inspect, ==, hash, source_location ──
class K
  def m3(*); end
  def m4(**); end
  def m5(...); end
  def m7(&); end
  def m8(*, **, &); end
  def m2(a, b = 1, *r, c, d:, e: 2, **k, &blk); end
  def m1(a); end
  attr_accessor :x
  define_method(:dm3, instance_method(:m1))
  alias_method :m1a, :m1
end
k = K.new
%i[m3 m4 m5 m7 m8 x x= dm3].each { |n| p [n, k.method(n).arity, k.method(n).parameters] }
p proc { |*| }.parameters, lambda { |**| }.parameters, proc { |&| }.parameters, ->(&) {}.parameters, ->(*, **) {}.parameters
p proc { |a, **k| }.call(1, b: 2), proc { |a, k: 1| }.call(1), proc { |(a, b)| }.call([1, 2]), lambda { |x, y: 2| }.call(1)
p k.method(:m2), k.method(:x), k.method(:m1a), k.method(:m5), k.method(:m8), K.instance_method(:m7), 1.method(:+), [].method(:push)
module M; def mm(a, *); end; end
class C; include M; def self.cm(x = 1) = x; end
class D < C; end
p C.new.method(:mm), M.instance_method(:mm), C.method(:cm), D.method(:cm), C.method(:new), 1.method(:between?)
p k.method(:m1) == k.method(:m1), k.method(:m1).eql?(k.method(:m1)), k.method(:m1).hash == k.method(:m1).hash, k.method(:m1) == K.new.method(:m1), k.method(:m1) == k.method(:m1a)
p C.instance_method(:mm) == D.instance_method(:mm), k.method(:m2).source_location, k.method(:x).source_location, 1.method(:+).source_location
k2 = 5; t = 9; proc { |a, k2: 1| }.call(1); [1].each { |i; t| t = i }; proc { |a, **k2| }.call(1, z: 2)
p k2, t, proc { |i; t| t }.call(1, 2), proc { |i; t| }.parameters, ->(x; y) { y }.call(1)
#==#
# ── a %% directive takes no flag, width or precision; a %<name> or %N$ selector is not one ──
def t; p yield; rescue => e; p e; end
t { "%5%" % [] }; t { "%-%" % [] }; t { "%.1%" % [] }; t { "%*%" % [3] }; t { "% %" % [] }
t { ["%<a>%" % {a: 1}, "%1$%" % [1], "%%|%5d" % [3]] }
#==#
# ── pack/unpack: native-size !/_ modifiers, # comments, Bignum C and w, float conversion, NULL pointers ──
def t; p yield; rescue => e; p e; end
t { [[1].pack("s_").size, [1].pack("l!").size, [1].pack("i").size, [1].pack("L_").size, [1, 2].pack("L!>2").bytes, [1].pack("j!").size] }
t { "\x00\x00\x00\x00\x00\x00\x00\x01".unpack("l!>") + [-1].pack("l!").unpack("L!") }
t { [1].pack("C!") }; t { [1].pack("x!") }; t { [1].pack("a_") }
t { [[1, 2].pack("C#x\nC"), [3].pack("C # comment"), "\x01\x02".unpack("C#c\nC")] }
t { [[2**70 + 65].pack("C"), [2**64 + 1].pack("c"), [0, 127, 128, 16383, 2**70].pack("w*").bytes, [2**70].pack("w").unpack("w")] }
t { [-1].pack("w") }; t { [nil].pack("f") }; t { ["1.5"].pack("d") }; t { [:s].pack("e") }
t { [[nil].pack("p"), [nil].pack("P").bytes, [nil, nil].pack("p2").size, [Rational(3, 2)].pack("e").bytes] }
#==#
# ── Hash#flatten(level): the pairs end to end, flattened level - 1 more; 0 is to_a, negative is full ──
def t; p yield; rescue => e; p e; end
h = {a: [1, [2]], b: 3}
p h.flatten, h.flatten(0), h.flatten(1), h.flatten(2), h.flatten(-1), h.flatten(1.9), {}.flatten, {[1] => 2}.flatten
t { h.flatten("x") }; t { h.flatten(1, 2) }
#==#
# ── Range#exclude_end? for every endpoint kind ──
p (1...3).exclude_end?, (1..3).exclude_end?, ("a"..."c").exclude_end?, (1.0..2).exclude_end?, (1...).exclude_end?, (..5).exclude_end?, (nil..nil).exclude_end?
#==#
# ── Kernel#display writes self to $stdout (or the port) and answers nil ──
1.display; [1, "a"].display; nil.display; :s.display; puts
require "stringio"; io = StringIO.new; p 3.5.display(io), io.string
#==#
# ── Array#rfind: last match, ifnone, length re-read after each yield; index/rindex/rfind Enumerators re-run with the block ──
def t; p yield; rescue => e; p e; end
p [1, 2, 3].rfind { _1 < 3 }, [1, 2, 3].rfind { _1 > 5 }, [1, 2, 3].rfind(proc { :none }) { _1 > 5 }
p [1, 2, 3].rfind, [1, 2, 3].rfind.size, [1, 2, 3].rfind.each { _1 < 3 }
a = [1, 2, 3, 4]; seen = []; p a.rfind { |x| seen << x; a.pop(2) if x == 4; false }, seen
t { [1].rfind(1, 2) { } }
p [1, 2, 3].index.each { _1 > 1 }, [1, 2, 3].rindex.each { _1 < 3 }, [1, 2].index.size, [1, 2].rindex.size
#==#
# ── nil.to_r / to_c / rationalize; the real-number Complex view (real? imag rect conj i) on Integer, Float, Bignum, Rational ──
def t; p yield; rescue => e; p e; end
p nil.to_r, nil.to_c, nil.rationalize, nil.rationalize(0.1)
t { nil.to_r(1) }; t { nil.rationalize(1, 2) }
p 5.real?, 5.imag, 5.imaginary, 5.real, 5.conj, 5.conjugate, 5.rect, 5.rectangular, 5.i, 2.5.i, 2.5.rect, 2.5.real?
p Rational(1, 2).imag, Rational(1, 2).i, Rational(1, 2).rect, Rational(1, 2).real?, (2**70).imag, (2**70).rect, (2**70).i
#==#
# ── String#to_s/to_str and Array#to_a/to_ary/deconstruct answer the receiver itself; a subclass gets a plain copy ──
s = +"ab"; b = "é".b
p s.to_s.equal?(s), s.to_str.equal?(s), b.to_s.equal?(b), b.to_s.encoding, "x\xff".to_s.valid_encoding?
class MyS < String; end; m = MyS.new("x")
p m.to_s.class, m.to_s.equal?(m), m.to_str.class, m.to_s
a = [1]; p a.to_a.equal?(a), a.to_ary.equal?(a), a.entries.equal?(a), a.deconstruct.equal?(a)
class MyA < Array; end; ma = MyA.new([1, 2])
p ma, ma.to_a.class, ma.to_ary.class, ma.to_a.equal?(ma), ma.entries.class
#==#
# ── $~ after a String-pattern sub/gsub on a broken-UTF-8 receiver is MRI's MatchData over its bytes; MatchData#string is frozen ──
s = "a\xffb\xfeb"
s.sub("b", "c"); m = $~
p m, m.begin(0), m.end(0), m.offset(0), m.byteoffset(0), m.pre_match, m.post_match, m.string, m.string.frozen?, m.to_a, $`, $', $&
s.gsub("b", "c"); p $~, $~.begin(0), $`, $'
s.gsub("b") { p [$~, $`, $']; "z" }
p s.sub("b") { $~ }, s.sub("b", Hash.new { |_, k| "#{k}#{$`.bytesize}" })
t = s.dup; p t.sub!("zz", "c"), $~, t.gsub!("b", "B"), $~, $~.pre_match
p s.gsub("b").map { $`.bytesize }, $~
"ab".sub("b", "c"); p $~.string.frozen?; "ab" =~ /b/; p $~.string.frozen?, $~.pre_match.frozen?
#==#
# ── String#append_as_bytes: Strings and Integer low bytes appended raw, the receiver's encoding kept, types checked before frozen ──
def t; p yield; rescue => e; p e; end
x = +""; t { x.append_as_bytes("é", 255, 0x101, -1, 2**70 + 65, -(2**70), "\xff") }; p x.encoding, x.bytes, x.valid_encoding?
y = "é".b; t { y.append_as_bytes("é") }; p y.encoding
z = +"ab"; t { z.append_as_bytes }; t { z.append_as_bytes(1.5) }; t { z.append_as_bytes(:s) }; p z
t { "lit".freeze.append_as_bytes(1.5) }; t { "lit".freeze.append_as_bytes("x") }; t { "lit".freeze.append_as_bytes }
w = "a\xE3\x81".dup; t { w.append_as_bytes(0x82) }; p w.valid_encoding?, w.length
v = "é".force_encoding("US-ASCII"); t { v.append_as_bytes(65) }; p v.encoding
class S < String; end; p S.new("a").append_as_bytes(98).class, String.instance_method(:append_as_bytes).arity
#==#
# ── strip/lstrip/rstrip(!) take character selectors; broken receivers decode from the front and refuse from the back ──
def t; p yield; rescue => e; p e; end
t { "xxabxx".strip("x") }; t { "01234abc56789".strip("0-9", "^4-6") }; t { "01234abc56789".lstrip("0-9", "^4-6") }; t { "01234abc56789".rstrip("0-9", "^4-6") }
t { "  ab ".lstrip(" a") }; t { "aé".lstrip("a-z") }; t { "\0 ab\0 ".strip("") }; t { "ab".strip("z-a") }; t { "ab".strip("\xff") }; t { "".strip(1) }; t { "ab".lstrip(nil) }
t { "--a--".dup.strip!("-") }; t { "a".dup.strip!("-") }; t { "--a".dup.rstrip!("-") }; t { "ab".freeze.strip!("x") }; t { "ab".freeze.strip!(1) }
t { "é".b.strip("\xC3".b) }; t { "é".b.strip("\xC3") }; t { "ééa".strip("é") }; t { "€a€".strip("^a") }
t { "  \xff ".strip }; t { "a\xff ".strip }; t { "  \xff ".strip(" ") }; t { "a\xff".strip("b") }; t { "a\xff".strip(1) }; t { "  \xff ".dup.strip! }
t { "  \xff ".dup.lstrip!(" ") }; t { "  a\xff ".dup.lstrip!(" ") }; t { "a\xff".lstrip("\xff") }; t { "\xff".rstrip("x") }; t { " \xff".lstrip }; t { " \xff".rstrip }
u = "  a\xff ".force_encoding("US-ASCII"); t { u.lstrip }; t { u.lstrip("a ") }; t { u.strip }; t { u.rstrip("x") }
#==#
# ── count/delete/squeeze read MRI's tr tables: intersected selectors, ^ negation, ranges above 255, escapes, invalid ranges, argument checks ──
def t; p yield; rescue => e; p e; end
t { "hello world".count("lo", "o") }; t { "héllo".count("^é") }; t { "abc".count("a-c", "^b") }
t { "aé€😀".count("Ā-\u{10FFFF}") }; t { "aé€😀".count("^Ā-\u{10FFFF}") }; t { "aé€😀".count("^€", "^😀") }; t { "aé€😀".count("€😀", "^😀") }; t { "aé€😀".delete("^€😀", "€") }
t { "a-b".count("a\\-") }; t { "a-b".count("-") }; t { "a\\b".count("\\") }; t { "abc".delete("a-") }; t { "abc".delete("-c") }; t { "ab^".delete("^") }; t { "ab^".delete("^^") }
t { "ab".count("z-a") }; t { "ab".count("é-a") }; t { "αβγ".delete("γ-α") }; t { "ab".count(1) }; t { "ab".count("\xff") }; t { "a\xffb".count("b") }; t { "a\xffb".count(1) }; t { "ab\xff".count("a") }
t { "hello".dup.delete!("z") }; t { "hello".freeze.delete!(1) }; t { "hello".freeze.delete!("z") }; t { "".freeze.delete!("a") }; t { "a".delete }
t { "aaabbbccc".squeeze("a-b") }; t { "aaabbbccc".squeeze("^a") }; t { "ééé".squeeze }; t { "aa\xff\xff".squeeze }; t { "\xff\xffaa".squeeze("a") }; t { "aaa".dup.squeeze!("b") }
t { "aa".freeze.squeeze!(1) }; t { "".freeze.squeeze! }; t { "ab".b.squeeze("é") }; t { "\xff\xff".b.squeeze }; t { "éé".b.squeeze("\xA9".b) }; t { "zz€€".squeeze("^z") }
s = "a\xff".force_encoding("US-ASCII"); t { s.count("a") }; t { s.squeeze }; t { s.delete("q") }
#==#
# ── a Regexp literal's interpolation sees the method's locals from inside a block (slot analysis reads /…#{x}…/) ──
y = 5; b = [1].map { /a#{y}/ }; p b; c = nil; [1].each { c = /z#{y}/ }; p c
def m1; v = 3; [1].map { /#{v}-#{v += 1}/ } + [v]; end; p m1
def m2; [1].each { /#{w = 9}/ }; defined?(w); end; p m2
#==#
# ── one Regexp per static literal site, one per /…#{…}/o site after its first run (interpolation not re-run); others are new each time ──
x = 0; a = 3.times.map { /a#{x += 1}/o }; p a, x, a.map(&:object_id).uniq.size
p 3.times.map { /b/.object_id }.uniq.size, 2.times.map { /a#{1}/.object_id }.uniq.size, 2.times.map { [/f/, /f/].map(&:object_id).uniq.size }
def m = /q/; p m.equal?(m), /q/.equal?(/q/), m.frozen?
def n(v) = /#{v}/o; p n(1), n(2), 2.times.map { eval("/e/").object_id }.uniq.size
def Warning.warn(m, category: nil) = print("W:", m[/warning: .*/m])
3.times { "é" =~ /a/n }
#==#
# ── Proc#source_location / define_method bodies: the line the block literal opens on; Proc#inspect is rb_block_to_s ──
class C
  define_method(:a) { 1 }
  define_method(:b,
    proc { |x| x })
  pr = lambda do |y|
    y
  end
  define_method(:c, pr)
  define_method(:d, instance_method(:a))
end
p C.instance_method(:a).source_location, C.instance_method(:b).source_location, C.instance_method(:c).source_location, C.instance_method(:d).source_location
p C.new.method(:a), C.instance_method(:c)
q = proc do
end
p q.source_location, ->(z) { z }.source_location, :upcase.to_proc.source_location, proc { }.curry.source_location, (q >> q).source_location
o = Object.new; o.define_singleton_method(:z) { }; p o.method(:z).source_location
h = ->(s) { s.inspect.sub(/0x\h+/, "X") }
p h[q], h[lambda { }], h[:upcase.to_proc], h[:"a b".to_proc], h[proc { }.curry], h[lambda { }.curry], h[q >> q], q.to_s == q.inspect
#==#
# ── pack("p"/"P") of a String: an address unpack("p"/"P") hands back through the associates pack leaves (dup keeps them) ──
def t; p yield; rescue => e; p e; end
s = "abc"; pk = [s, nil].pack("pp"); p pk.size, pk.encoding, pk.unpack("pp"), pk.unpack1("p").equal?(s)
t { pk.unpack("p*") }; t { ("\0" * 8).unpack("p") }; t { ("\1" * 8).unpack("p") }; t { "abc".unpack("p") }
q = ["hello"].pack("P"); t { q.unpack("P") }; t { q.unpack("P3") }; t { q.unpack("P9") }; t { q.unpack("P*") }; t { q.unpack("P0") }; t { (q + "abc").unpack("x8P") }
t { q.unpack("P")[0].encoding }; t { q.unpack("P9")[0].encoding }; t { q.unpack("P2")[0].unpack("P") }
t { ["hi"].pack("P3") }; t { [""].pack("P*") }; t { [nil].pack("P") }; t { [1].pack("p") }; t { ["a"].pack("p2") }
t { [s].pack("p").dup.unpack("p") }; t { ([s].pack("p") + "").unpack("p") }; t { pk.byteslice(8, 8).unpack("p") }
t { [s, s].pack("pp").unpack("pp").map(&:object_id).uniq.size }; t { ["ab", "cd"].pack("p*").unpack("p*") }
#==#
# ── a built-in object's instance variables: listed by instance_variables, copied by dup/clone ──
s = +"x"; s.instance_variable_set(:@a, 1); p s.instance_variables, s.dup.instance_variable_get(:@a), s.clone.instance_variable_get(:@a), (s + "").instance_variables, s.instance_variable_defined?(:@a)
a = [1]; a.instance_variable_set(:@b, 2); p a.instance_variables, a.dup.instance_variables, a.clone.instance_variable_get(:@b), a.map { _1 }.instance_variables
h = {}; h.instance_variable_set(:@c, 3); p h.dup.instance_variables, h.instance_variables
d = s.dup; d.instance_variable_set(:@a, 9); p s.instance_variable_get(:@a)
#==#
# ── chilled string literals (Ruby 3.4+): not frozen, +@ copies, first change warns under Warning[:deprecated] (once), clone keeps the chill ──
def Warning.warn(m, category: :none) = print("[#{category.inspect}] ", m)
def t(label) = (print(label, ": "); yield; puts)
s = "lit"; p s.frozen?, (+s).equal?(s), (-s).frozen?; s << "x"; p s
t(:off) { a = "a"; a << "b" }
Warning[:deprecated] = true
t(:append) { a = "x"; a << "y"; a << "z" }
t(:upcase_bang_nochange) { a = "X"; a.upcase! }
t(:sub_bang_nomatch) { a = "t"; a.sub!("z", "") }
t(:freeze) { a = "u"; a.freeze }
t(:ivar_set) { a = "v"; a.instance_variable_set(:@a, 1) }
t(:singleton_def) { a = "x"; def a.foo; end }
t(:singleton_class) { a = "y"; a.singleton_class }
t(:extend) { a = "z"; a.extend(Comparable) }
t(:dup) { a = "a"; a.dup << "b" }
t(:clone) { a = "b"; a.clone << "c" }
t(:clone_unfreeze) { a = "b"; a.clone(freeze: false) << "c" }
t(:interp) { a = "h#{1}"; a << "x" }
t(:heredoc) { a = <<~E; a << "x" }
  hd
E
t(:percent_w) { %w[a b].each { _1 << "!" } }
t(:adjacent) { a = "a" "b"; a << "x" }
t(:bytes_literal) { a = "\xff"; a << "x" }
t(:uplus) { a = "a"; b = +a; b << "x" }
t(:string_new) { a = String.new("abc"); a << "x" }
t(:to_s) { a = "a"; a.to_s << "x" }
t(:sym_to_s) { a = :abc.to_s; a << "x"; :"a b".to_s << "y"; String(:s) << "w" }
t(:sym_name) { p :a.name.frozen?, :a.name.equal?(:a.name), :a.to_s.equal?(:a.to_s) }
#==#
# ── Kernel#String is rb_String: a String itself, then to_str, then the object's to_s; a non-String answer is a TypeError ──
def t; p yield; rescue => e; p e; end
class Q; def to_s = "q"; end; class R; def to_str = "r"; end; class B; def to_s = 5; end; class BS; def to_str = 6; end
s = +"x"; t { String(s).equal?(s) }; t { String(Q.new) }; t { String(R.new) }; t { String(1) }; t { String(nil) }; t { String(B.new) }; t { String(BS.new) }; t { String(:sym) }; t { String([1, "a"]) }
t { String(1.5) }; t { String("é".b).encoding }
#==#
# ── a core method that raises is a backtrace frame of its own at its caller's line (Integer#/, Array#fetch, Kernel#Integer, String#+ …) ──
def t; yield; rescue Exception => e; p [e.class, e.backtrace]; end
def m(x) = x / 0
t { m(1) }; t { [].fetch(1) }; t { Integer("zz") }; t { {}.fetch(:a) }; t { "a" + 1 }; t { 1 + "a" }; t { nil + 1 }; t { raise "x" }
t { Integer.sqrt(-1) }; t { Float("x") }; t { [].first(-1) }; t { [].fetch(1) { raise "in" } }; t { 1.fdiv }; t { 5.clamp(3, 1) }; t { "abc".center }
t { exit 3 }; t { throw :x }; t { :s.unknown }; t { 1 < "a" }; t { "a" * -1 }; t { 2 ** "x" }; t { 10.0 / "a" }; t { [1].pack("U*q") }
t { [].send(:fetch, 9) }; t { [].__send__(:fetch, 9) }; t { [].public_send(:fetch, 9) }; t { 1.send(:+, "a") }; t { Integer.send(:sqrt, -1) }
t { loop { [].fetch(1) } }; t { 3.times { raise "q" } }; t { [3] - 4 }
begin; [1].fetch(7); rescue => e; p e.backtrace_locations.map(&:label); end
#==#
# ── Array & | - and intersection/union/difference convert each operand with to_ary; anything else is a TypeError ──
def t; p yield; rescue => e; p e; end
t { [3] - 4 }; t { [3] & 4 }; t { [3] | 4 }; t { [3] + 4 }; t { [3].difference(4) }; t { [3].union(4) }; t { [3].intersection([3], 4) }; t { [3] - nil }
o = Object.new; def o.to_ary = [3]; t { [3, 4] & o }; t { [3, 4].difference(o) }; t { [3, 4].union(o) }
b = Object.new; def b.to_ary = 5; t { [3] & b }
#==#
# ── Date: date_core.c calendar — Julian before the 1582 reform, negative month/day fields, invalid civil dates raise Date::Error ──
require 'date'
def t; p yield; rescue => e; p e; end
t { Date.new(2024, 2, -1) }; t { Date.new(2024, -1, -1) }; t { Date.new(2023, 2, 29) }; t { Date.new(2024, 13, 1) }
t { Date.new }; t { Date.new(-1, 1, 1) }; t { Date.new(1582, 10, 4) + 1 }; t { Date.new(1582, 10, 10) }
t { [Date.valid_date?(2023, 2, 29), Date.valid_date?(2024, 2, -1), Date.valid_civil?(2024, 2, 29)] }
t { [Date.leap?(2000), Date.gregorian_leap?(1900), Date.julian_leap?(1900)] }
t { [Date.ordinal(2024, 60), Date.ordinal(2023, -1), Date.commercial(2024, 1, 1), Date.commercial(2020, 53, 7)] }
t { Date.commercial(2023, 53, 1) }
t { [Date.valid_ordinal?(2023, 366), Date.valid_commercial?(2020, 53, 1)] }
d = Date.new(2024, 3, 15)
t { [d.mjd, d.ajd, d.amjd, d.ld, d.cweek, d.cwyear, d.cwday, d.yday, d.day_fraction, d.start, d.julian?, d.gregorian?] }
t { [Date.new(1500, 3, 1).julian?, Date.new(1500, 3, 1).leap?, Date.new(1500, 3, 1).yday, Date.new(1500, 3, 1).wday] }
t { [Date::ITALY, Date::ENGLAND, Date::ABBR_DAYNAMES, Date::MONTHNAMES.first(3), Date::ABBR_MONTHNAMES[12], Date::DAYNAMES.frozen?] }
begin; Date.new(2023, 2, 30); rescue ArgumentError => e; p e.class, e.class.superclass, e.message; end
#==#
# ── Date: iteration (step/upto/downto, Date ranges), value-keyed Hash/uniq, month arithmetic, string forms ──
require 'date'
def t; p yield; rescue => e; p e; end
d = Date.new(2024, 3, 15)
t { d.step(d + 6, 2).map(&:to_s) }; t { d.step(d - 3, -1).map(&:day) }; t { d.upto(d + 2).map(&:day) }; t { d.downto(d - 2).map(&:day) }
acc = []; p d.upto(d + 1) { |x| acc << x.mday }.equal?(d), acc
t { (Date.new(2024, 1, 1)..Date.new(2024, 1, 5)).count }; t { (Date.new(2024, 1, 1)...Date.new(2024, 1, 5)).map(&:wday) }
t { [d === Date.new(2024, 3, 15), d.eql?(Date.new(2024, 3, 15)), d.hash == Date.new(2024, 3, 15).hash, d.to_date.equal?(d)] }
h = { d => 1 }; p h[Date.new(2024, 3, 15)], h.keys.first.class, [d, Date.new(2024, 3, 15), d + 1].uniq.size
t { [Date.new(2024, 1, 31) >> 1, Date.new(2024, 3, 31) << 1, Date.new(2024, 2, 29).next_year, d.next_month(11), d.prev_year(4)] }
t { [d.iso8601, d.xmlschema, d.rfc3339, d.rfc2822, d.httpdate, d.asctime, d.ctime, d.jisx0301, Date.new(1900, 1, 1).jisx0301] }
t { d.strftime("%F %D %u %V %G %U %W %C %y %-d %e %^a %^B %s %Q %j %Z %z %%Q") }
t { [d.to_datetime, d.to_datetime.class, d - Date.new(2024, 1, 1), (d - Date.new(2024, 1, 1)).class] }
t { [d <=> 2460385, d <=> 2460384, d <=> "x"] }
#==#
# ── Date.strptime / Date._strptime / Date.iso8601: MRI's date__strptime directives and fragment completion ──
require 'date'
def t; p yield; rescue => e; p e; end
t { Date.strptime("03/15/2024", "%m/%d/%Y") }; t { Date.strptime("x", "%Y") }; t { Date.strptime("2024-03-15x", "%Y-%m-%d") }
t { Date.strptime("2024", "%Y") }; t { Date.strptime("2024 60", "%Y %j") }; t { Date.strptime("Mar 5 2024", "%b %d %Y") }
t { Date.strptime("march 5 2024", "%B %e %Y") }; t { Date.strptime("Fri 15 March 24", "%a %d %B %y") }; t { Date.strptime("15.03.69", "%d.%m.%y") }
t { Date.strptime("2024-03-15") }; t { Date.strptime("2024-W11-5", "%G-W%V-%u") }; t { Date.strptime("  2024-3-5", "%Y-%m-%d") }
t { Date.strptime("03/15/24", "%D") }; t { Date.strptime("2024-02-30", "%Y-%m-%d") }; t { Date.strptime("20240315", "%Y%m%d") }
t { Date.strptime("1/2/2024 10:11 PM", "%m/%d/%Y %I:%M %p") }; t { Date.strptime("%2024", "%%%Y") }; t { Date.strptime("2001 04 6", "%Y %U %w") }
t { Date.strptime("2001 05 6", "%Y %W %u") }; t { Date.strptime("sat3feb01", "%a%d%b%y") }; t { Date.strptime("1710460800", "%s") }
t { Date._strptime("2001-02-03T04:05:06.5+09:00", "%Y-%m-%dT%H:%M:%S.%N%z") }; t { Date._strptime("x", "%Y") }
t { Date._strptime("10 pm extra", "%I %p") }; t { Date._strptime("1710460800123", "%Q") }
t { [Date.iso8601("20240315"), Date.iso8601("2024-075"), Date.iso8601("2024-W11-5"), Date.iso8601("2024075"), Date.iso8601("2024W115")] }
t { Date.iso8601("x") }; t { Date.iso8601("2024-02-30") }
t { Date._iso8601("2024-03-15T10:20:30.25Z") }; t { Date._iso8601("--0315") }; t { Date._iso8601("10:20") }; t { Date._iso8601("1020+0900") }
#==#
# ── Marshal.dump: marshal.c's 4.8 byte stream — w_long packing, flonum vs heap Float links, symbol/object link tables, encoding ivars ──
S = Struct.new(:a, :b)
class Pt; def initialize(x, y); @x = x; @y = y; end; end
s = "str"
[nil, true, false, 0, 1, -1, 122, 123, -123, -124, 255, 256, -256, 2**30 - 1, 2**30, -(2**30), -(2**30) - 1, 2**62, 2**64, -(2**70),
 1.5, -0.0, 0.0, 1e100, 1.0 / 3, 1e-5, 12345678.9, Float::INFINITY, -Float::INFINITY, Float::NAN, 100.0, 1e16, 5e-324,
 "abc", "é", "abc".b, "é".b, "bad\xff", :sym, :"é", [:sym, :sym], [s, s], [1.5, 1.5], [1e100, 1e100], [-0.0, -0.0],
 [1, [2, "x"]], {a: 1, "b" => [2]}, Hash.new(5).merge(k: 1), {1 => 2}.compare_by_identity, 1..2, (1...3), ("a".."c"), (1.0..2.5), (1..), (..5),
 S.new(1, "x"), Pt.new(1, :p), [Pt.new(1, 2)].then { |a| a + a }, /ab+c/i, /é/m, Rational(1, 3), Complex(1, 2), String, Kernel, Comparable,
 Object.new, "a" * 300, Array.new(130, 7), RuntimeError.new("boom")].each { |v| p Marshal.dump(v) }
def t; p yield; rescue => e; p e; end
t { Marshal.dump("x", 1) }; t { Marshal.dump([[1]], 1) }; t { Marshal.dump(proc {}) }; t { Marshal.dump(Hash.new {}) }
t { Marshal.dump(STDOUT) }; begin; Marshal.dump(Class.new.new); rescue TypeError => e; p e.message[/\A[^#]*/]; end
p Marshal::MAJOR_VERSION, Marshal::MINOR_VERSION
#==#
# ── Marshal.load: round trips keep shape, shared references and cycles; user hooks, freeze:, proc, IO sources, format errors ──
require 'stringio'
def t; p yield; rescue => e; p e; end
rt = ->(v) { Marshal.load(Marshal.dump(v)) }
[nil, 3, -2**40, 2**100, 1.5, -0.0, "é", "bin\xff".b, :s, [1, [2]], {a: {b: [:c]}}, Hash.new(:d).merge!(1 => 2), 1..2, ("a"..."c"), (1..),
 Rational(-2, 6), Complex(1.5, 2), /x+/mi, String, Comparable, Set[3, 1]].each { |v| x = rt.(v); p [x, x.class, (x.encoding if x.is_a?(String))] }
p rt.(Hash.new(:d)).default, rt.("bad\xff").valid_encoding?, rt.("x".b).encoding, rt.(Float::NAN).nan?
a = [1]; a << a; b = rt.(a); p [b[0], b[1].equal?(b)]
h = {k: "v"}; h[:self] = h; g = rt.(h); p g[:self].equal?(g)
x = "shared"; y = rt.({a: x, b: x}); p y[:a].equal?(y[:b])
class Node; attr_accessor :val, :nxt; def initialize(v, n = nil) = (@val, @nxt = v, n); end
c = rt.(Node.new(1, Node.new(2, Node.new(3)))); p [c.class, c.val, c.nxt.val, c.nxt.nxt.val, c.nxt.nxt.nxt]
K = Struct.new(:k, :v, keyword_init: true); p rt.(K.new(k: 1, v: [2]))
D = Data.define(:w, :h); p rt.(D.new(w: 1, h: 2)), rt.(D.new(w: 1, h: 2)).frozen?
class U; def initialize(v) = @v = v; def marshal_dump = [@v, 1]; def marshal_load(a) = @v = a; attr_reader :v; end
class V; def initialize(v) = @v = v; def _dump(lv) = "#{@v}"; def self._load(s) = new(s.to_i * 2); attr_reader :v; end
p Marshal.dump(U.new(5)), rt.(U.new(5)).v, rt.(V.new(7)).v
e = rt.(ArgumentError.new("bad")); p [e.class, e.message, e.backtrace]
p Marshal.load(Marshal.dump("abc"), freeze: true).frozen?
p Marshal.load(Marshal.dump([[1], "a"]), freeze: true).then { |z| [z.frozen?, z[0].frozen?, z[1].frozen?] }
seen = []; p Marshal.load(Marshal.dump([1, [:s, "t"], {a: 2}]), proc { |o| seen << o; o }); p seen
p Marshal.load(Marshal.dump([1, "a"]), ->(o) { o.is_a?(Integer) ? o * 10 : o })
io = StringIO.new; p Marshal.dump({x: 1}, io).equal?(io); io.rewind; p Marshal.load(io)
t { Marshal.load("\x04\x08[\x07i\x06") }; t { Marshal.load("\x04\x08@\x06") }; t { Marshal.load("\x04\x08X") }; t { Marshal.load("") }
t { Marshal.load("\x04\x09i\x06") }; t { Marshal.load("\x04\x08o:\x08Nope\x00") }; t { Marshal.load("\x04\x08S:\x06K\x06:\x06ki\x06") }
#==#
# ── syntax the reference stdlib uses: percent literals, interpolated code, heredoc delimiters, line continuation ──
def t; p yield; rescue Exception => e; puts "#{e.class}: #{e.message}"; end
t { %w/a b/ + %w"c d" + %i!x y! + [%|q"r|, %!z!] }
t { %W[a#{1 + 1} b\ c #{[1, 2].join " "}] }
t { "#{"}"}#{'{'} #{ {a: 1}.map { |k,v| "#{k}}" }.join } #{%w[a }].size} #{?"} #{[1].first; 2}" }
t { "a#{"b".sub(/["}]/, '')}c#{ # comment }
 1}" }
t { :"s#{"}"}t" }; t { /a#{"}"}b/ }
puts <<~";;;", "after"
  hi #{"there"}
;;;
puts <<'.,.,'
raw #{x}
.,.,
puts <<eos
lower
eos
sh = [1]; e = 2; p sh <<e
y = [3, 4]
  .map { _1 * 2 }
  # comment
  &.sum
z = true
  && false
  || :last
p y, z
t { true and
   false }
t { v = if true
  then 1
  else 2 end; v }
t { case 5
  when 1..3
  then :a
  when 4..6,
       9
  then :b end }
t { cond = true; cond ? 1
  : 2 }
t { r = 1..; r2 = (1..
 ); [r, r2] }
def ==(o)
  true
end
p({a:
  1, b: 2})
#==#
# ── argument lists without parentheses, bracketed do blocks, parameters, assignment targets ──
def t; p yield; rescue Exception => e; puts "#{e.class}: #{e.message}"; end
def r1(*l) = (return *l if l.size > 1; 0)
def r2; return 1, *[2, 3], 4; end
def r4; block_given? or return :no, *[1]; yield(1, k: 2); end
def r5; return *[7]; end
def r7; yield 1, k: 2; end
t { [r1(1, 2), r1, r2, r4, r4 { |x, k:| [x, k] }, r5, r7 { |x, k:| [x, k] }] }
t { [1, 2].each { |x| break *[x, 9] } }
def ix(*a, **k) = [a, k]
def anon(*, **, &)
  ix *, **
end
t { anon(1, c: 2) }
class P1; def m(a:, b:) = [a, b]; end
class P2 < P1; def m(a:, b:)
  super a:, b:
end; end
t { P2.new.m(a: 1, b: 2) }
def dd(a) = a
t { dd (([1, 2]).map do |x| x + 1 end) }
t { dd([1, 2].map do |x| x + 1 end) }
l = -> a, b = 2, *c, k: 3, **o do [a, b, c, k, o] end
t { l.(1, 5, 6, k: 7, z: 8) }
t { [1, a: 2] + ["x" => 1, y: 2] }
t { () }
class Foo; attr_accessor :v; end
f = Foo.new; n = nil
t { f&.v = 3; n&.v = (raise "no"); f&.v += 2; f&.v ||= 9; [f.v, n&.v] }
t { a, b = (raise "x" rescue [1, 2]); [a, b] }
t { a, b = raise("x") rescue [3, 4]; [a, b] }
t { h = {}; a, b = h[:k] ||= [5, 6]; [a, b, h] }
t { [[[1, 9], 2]].each { |(k, *), b| p [k, b] } }
def df(state = _ = nil) = state
t { df }
for a, (b, c) in [[1, [2, 3]]] do t { [a, b, c] } end
for @iv in [1, 2] do end
t { @iv }
module Q; end
def Q::hi(x) = x * 2
def self::zed; :zed; end
class << (o = Object.new)
  def hey = :hey
end
t { [Q::hi(3), zed, o.hey] }
$orig = 1; alias $nick $orig; $nick = 5
t { [$orig, $nick, "#$nick"] }
alias $my_err $!
t { begin; raise "x"; rescue; $my_err.message; end }
END { puts "END block" }
at_exit { puts "at_exit" }
BEGIN { puts "BEGIN block" }
#==#
# ── patterns: qualified constants, unbracketed array/hash forms, keyword keys ──
def t; p yield; rescue Exception => e; puts "#{e.class}: #{e.message}"; end
module A; B = Struct.new(:x, :y); D = 5; end
t { case A::B.new(1, 2); in A::B[x, y]; [x, y]; end }
t { case A::B.new(1, 2); in A::B(x:, y: 2 => k); [x, k]; end }
t { case A::B.new(1, 2); in A::B; 1; end }
t { case {return: 1, "s": 2, if: 3}; in {return: Integer => q, s:, if: z}; [q, s, z]; end }
t { case [1, 2, 3]; in Integer => a, *rest; [a, rest]; end }
t { case [1, 2, 3]; in [a,]; a; end }
t { case {n: 1, m: 2}; in n:, m: Integer => mm; [n, mm]; end }
t { case {n: 1, m: 2}
  in n:, m:
   [n, m] end }
t { case {n: 1}; in {n:} if n > 5; :big; in {n: (0|1) => zz}; zz; end }
t { {n: 1, m: 2} => {n:, **rest}; [n, rest] }
t { h = {n: 1, m: 2}; h => n:, m:; [n, m] }
t { ({a: [1, {b: 2}]} in {a: [_, {b:}]}) && b }
t { 5 => String }
#==#
# ── begin/else: the else body is outside the rescues; rescue lists and targets are any expression ──
def t; p yield; rescue Exception => e; puts "#{e.class}: #{e.message}"; end
def els(x)
  begin
    raise ArgumentError, "in" if x == 1
    :body
  rescue ArgumentError
    :rescued
  else
    raise ArgumentError, "from else" if x == 2
    :else
  ensure
    print "E "
  end
end
t { els(0) }; t { els(1) }; t { els(2) }
def els2(x); raise "q" if x; rescue; :r; else; :e; ensure; print "e2 "; end
t { [els2(false), els2(true)] }
kl = [KeyError, IndexError]; one = TypeError
t { begin; {}.fetch(1); rescue one, *kl => e; e.class; end }
t { begin; raise TypeError; rescue one => $gg; $gg.class; end }
h = {}
t { begin; raise "e"; rescue => h[:err]; end; h[:err].message }
t { begin; eval("begin; 1; else; 2; end"); rescue SyntaxError; :se; end }
#==#
# ── undef / undef_method / remove_method hide or drop definitions until the class defines them again ──
def t; p yield; rescue Exception => e; puts "#{e.class}: #{e.message}"; end
class Base; def a = 1; def b = 2; def c = 3; end
class Der < Base; undef_method :a; undef b; def c = 9; remove_method :c; end
t { Der.new.a }; t { Der.new.b }; t { Der.new.c }; t { Der.new.respond_to?(:a) }; t { Der.instance_methods(false) }
t { Der.method_defined?(:a) }; t { Der.instance_method(:a) }; t { Der.new.method(:b) }; t { Base.new.a }
class Der; def a = 7; end
t { Der.new.a }
def topm = 1
t { topm }; undef topm; t { topm }
t { class Der; undef zork; end }; t { class Der; remove_method :b; end }
class NoI; undef inspect, :to_s; def method_missing(n, *a) = [n, a]; end
t { NoI.new.to_s(1) }
class NN; class << self; undef_method :new; def mk = allocate; end; end
t { NN.new }; t { NN.mk.class }; t { NN.respond_to?(:new) }
#==#
# ── super from an override of an Object, Kernel, Module or Class built-in reaches that built-in ──
def t; p yield; rescue Exception => e; puts "#{e.class}: #{e.message}"; end
class A
  def initialize = @a = 1
  def inspect = "x" + super.sub(/0x\h+/, "")
  def to_s = "y" + super[0, 4]
  def respond_to?(n, all = false) = n == :zz || super
  def ==(o) = super || 5
  def hash = super.class
  def instance_variables = super + [1]
  def send(*a) = super
  def class = super
  def freeze = (super; frozen?)
  def method_missing(n, *) = n == :q ? 1 : super
  def foo = super
end
a = A.new
p a; puts a
t { [a.respond_to?(:zz), a.respond_to?(:nn), a.respond_to?(:dup), a == a, (a == 3), a.hash, a.instance_variables, a.send(:q), a.class] }
t { a.foo }; t { a.freeze }
class S1; def self.name = "x" + super; def self.to_s = "<" + super + ">"; def self.respond_to?(m, p = false) = m == :zip || super; def self.instance_methods(*) = super(false) + [:zz]; def foo = 1; end
t { [S1.name, S1.to_s, S1.respond_to?(:zip), S1.respond_to?(:qq), S1.instance_methods] }
module Loud; def to_s = super.upcase; def ==(o) = o == 1 || super; end
class T1; include Loud; end
t { [T1.new.to_s[0, 5], T1.new == 1, T1.new == 2] }
#==#
# ── a method exists from its def line on: aliases, redefinition, visibility and hooks see the body so far ──
def t; p yield; rescue Exception => e; puts "#{e.class}: #{e.message}"; end
class A1; def inspect = "u#{super.class}"; end
class A2; alias ins inspect; def inspect = "<#{ins[0, 5]}>"; end
class B2; def initialize = @b = A2.new; end
t { A2.new }; t { [A2.new, {a: A1.new}] }; puts B2.new.inspect.sub(/0x\h+/, "")
class M1; def a = 1; alias b a; def a = 2; def b2 = a; alias c a; def a = super rescue 9; end
t { [M1.new.b, M1.new.b2, M1.new.c] }
class M2; def a = 1; alias b a; def b = 2; end
t { [M2.new.b, M2.new.a, M2.instance_method(:b).original_name] }
t { helper }
def helper = :h1
t { helper }
def helper = :h2
t { helper }
class M4; def setup; def inner = :in; self; end; end
t { M4.new.setup.inner }; t { M4.new.inner }; t { inner }
if false then def nope = 1 end
t { nope }
module Fn; module_function; def f(x) = x + 1; def g = f(1); end
t { [Fn.g, Fn.f(3)] }
class M6; private; def pv = 1; public; def pb = pv; def pv = 2; end
t { M6.new.pb }; t { M6.new.pv }
class M7; attr_accessor :q; def q = "o#{@q}"; end
o = M7.new; o.q = 3; t { o.q }
class M8; def q = 1; attr_reader :q; end
t { M8.new.q }
class M9; [1, 2].each { |i| define_method("d#{i}") { i } }; def d1 = :over; end
t { [M9.new.d1, M9.new.d2] }
class Object; def oo = :obj; end
t { [1.oo, nil.oo, oo] }
t { eval("def ev = 5; ev") }; t { ev }
class String; def shout = upcase + "!"; alias old_up upcase; def upcase = "U" + old_up; end
t { "ab".upcase }; t { "ab".shout }
class Hash; alias of fetch; def fetch(*a) = (a.empty? ? 0 : of(*a)); end
t { {a: 1}.fetch(:a) }
begin; class Bad; def z1 = 1; raise "stop"; def z2 = 2; end; rescue => e; end
t { Bad.new.z1 }; t { Bad.new.z2 }
class Par; def self.inherited(k) = (super; (@k ||= []) << [k.name, k.instance_methods(false)]); def self.k = @k; end
class Chi < Par; def c = 1; end
t { Par.k }
S2 = Struct.new(:a) do def tot = a + 1; def to_s = "S#{super[0,3]}"; end
t { [S2.new(1).tot, S2.new(1).to_s] }
class M3; p instance_methods(false); def y = 2; p instance_methods(false); p method_defined?(:z); def z = 3; end
#==#
# ── a nested value with its own inspect renders with it inside ivars, structs, sets, ranges and enumerators ──
class A; def initialize(n = 1) = @n = n; def inspect = "A(#{@n})"; end
class W; def initialize(x) = @x = x; end
def s(x) = puts(x.inspect.gsub(/0x\h+/, "0x"))
s W.new(A.new); s W.new([A.new, {k: A.new(2)}]); s W.new(W.new(A.new)); s [W.new(A.new)]; s({a: W.new(A.new)})
P = Struct.new(:a, :b); s P.new(A.new, [A.new(3)]); D = Data.define(:q); s D.new(A.new); s D.new([W.new(A.new)])
require 'set'; s Set[A.new]; s (Set[[A.new]]); 
w = W.new(nil); w.instance_variable_set(:@x, [w, A.new]); s w
class R; include Comparable; attr_reader :n; def initialize(n) = @n = n; def <=>(o) = n <=> o.n; def inspect = "R#{n}"; end
s R.new(1)..R.new(2)
require 'ostruct'; s OpenStruct.new(a: A.new)
class S2 < Struct.new(:z); def inspect = "S2!"; end; s [S2.new(1)]; s W.new(S2.new(2)); s P.new(S2.new(1), 2)
class Bad; def inspect = raise("boom"); end
begin; s W.new(Bad.new); rescue => e; p e.message; end
class Sub < Array; end; s Sub.new([A.new]); s W.new(Sub[A.new])
class H; private def instance_variables_to_inspect = [:@a]; def initialize = (@a, @b = A.new, A.new); end; s H.new
s [A.new].each; s [A.new].lazy; 
class Cn; def self.inspect = "CN!"; end; s Cn; s [Cn]; s W.new(Cn); s P.new(Cn, 1)
puts "#{[W.new(A.new)]}".gsub(/0x\h+/, "0x"); puts P.new(A.new).to_s
begin; {A.new => 1}.fetch(W.new(A.new)); rescue KeyError => e; puts e.message.gsub(/0x\h+/, "0x"); end
#==#
# ── subclasses of Array, Hash, String and Set: [], new, super in initialize, class kept or dropped ──
def t; p yield; rescue Exception => e; puts "#{e.class}: #{e.message}"; end
class A; def inspect = "A!"; end
class Ls < Array; def second = self[1]; end
class Hs < Hash; end
class St < String; def yell = upcase + "!"; end
t { x = Ls[1, A.new]; [x, x.class, x.second, x.size, x == [1]] }
t { x = Hs[a: 1]; [x, x.class] }; t { Hs[[[1, 2]]] }
t { St.new("ab").yell }; t { St.new("ab").inspect }; t { "#{St.new("q")}" }; t { St.new("ab") + "c" }
t { Ls.new([3, 4]).map { _1 + 1 }.class }; t { Ls.new(2) { |i| i } }
t { Ls.new([1]) + [2] }; t { [1] + Ls.new([2]) }
t { Hs.new(5)[:x] }; t { h = Hs.new; h[:a] = 2; h.merge({b: 1}).class }; t { Hs.new { |h, k| k }[:z] }
t { Ls.new([1, 2]).to_a.class }; t { Ls.new([1, 2]).dup.class }; t { Hs[a: 1].to_h.class }
t { a, b = Ls[1, 2]; [a, b] }; t { [*Ls[1, 2]] }; t { Ls[1, 2].is_a?(Array) }; t { Array === Ls[1] }
t { case Ls[1, 2]; in [x, y]; [x, y]; end }
t { Ls[3, 1].sort }; t { Ls[1, [2]].flatten.class }; t { Ls[1] <=> [2] }; t { [Ls[1]].flatten }
t { St.new("a") == "a" }; t { {St.new("a") => 1}["a"] }; t { "xay".sub(St.new("a"), "b") }; t { St.new("abc")[0, 2].class }
t { St.new("x").frozen? }; t { St.new("a b").split }; t { "z" + St.new("a") }; t { St.new("ab").upcase.class }
class Str2 < St; def initialize(x) = (super(x * 2); @e = 1); attr_reader :e; end
t { [Str2.new("a"), Str2.new("a").e] }
class Stk < Array; def initialize = (super(); @n = 0); def push(x) = (@n += 1; super); attr_reader :n; end
t { s = Stk.new; s.push(1); s.push(2); [s, s.n, s.pop] }
class DH < Hash; def [](k) = super(k.to_s); def []=(k, v); super(k.to_s, v); end; end
t { h = DH.new; h[:a] = 1; [h, h[:a], h["a"], h.fetch("a")] }
require 'set'
class Ss < Set; def tot = sum; end; class Si < Set; def initialize(*a) = (super(a); @k = 1); attr_reader :k; end
t { [Ss.new([1, 2]).tot, Ss[1, 2].class, Ss.new([1]), Si.new(1, 2).k, Si.new(1, 2).size] }
class Al < Array; def initialize(*a) = super(a); def <<(x) = super(x * 2); def inspect = "Al#{super}"; def to_s = "al"; end
t { a = Al.new(1, 2); a << 3; [a, "#{a}", a.length] }
class Dh < Hash; def initialize = super { |h, k| h[k] = k.to_s * 2 }; end
t { d = Dh.new; d[:q]; d }
class Da < Hash; def initialize(x) = super(x); end; t { Da.new(7)[:zz] }
t { Ls.new([3, 4]).select { true }.class }; t { Ls.new([1]).frozen? }; t { Ls.new([1, 2]).each_slice(1).to_a }
#==#
require 'tmpdir'
Dir.mktmpdir { |d| f = d + "/a"; File.write(f, "l1\nl2\n\nl4"); File.open(f) { |io| p io.gets, io.lineno, io.gets(nil, 4), io.pos, io.eof?, io.read, io.eof?, io.read(1), io.gets }; p File.stat(f).size, File.stat(f).file?, File.stat(d).directory?, File.read(f, 3, 2) }
#==#
require 'tmpdir'
Dir.mktmpdir { |d| f = d + "/a"; File.open(f, "w+") { |io| io << "a" << 1; io.puts [1, [2]]; io.printf("%03d", 5); io.rewind; p io.read }; File.symlink(f, d + "/l"); p File.symlink?(d + "/l"), File.lstat(d + "/l").ftype, File.readlink(d + "/l") == f; begin; File.open(f) { |io| io.write "x" }; rescue IOError => e; p e.message; end; File.open(f) { |io| p io.each_line.with_index.map { |l, i| [i, l, io.lineno] } } }
#==#
require 'tmpdir'
Dir.mktmpdir { |d| File.write(d + "/a.txt", ""); Dir.mkdir(d + "/s"); p Dir.glob("*.txt", base: d), Dir.children(d).sort; x = Dir.new(d); p x.each.to_a.sort, x.children.sort; begin; Dir.rmdir(d); rescue SystemCallError => e; p e.class, e.message.sub(d, "D"); end; begin; Dir.mkdir(d); rescue SystemCallError => e; p e.message.sub(d, "D"); end }
#==#
r, w = IO.pipe; begin; r.read_nonblock(5); rescue IO::WaitReadable => e; p e.class, e.message; end; p r.read_nonblock(5, exception: false), IO.select([r], nil, nil, 0); w << "hi"; w.close; p IO.select([r], nil, nil, 1)[0] == [r], r.readpartial(10), r.read, r.closed?, w.closed?
#==#
pid = fork { exit 3 }; Process.wait(pid); p $?.exitstatus, $?.pid == pid; pid = spawn("exit 4"); p Process.wait2(pid)[1].exitstatus; p IO.popen("cat", "r+") { |io| io << "x"; io.close_write; io.read }, `printf a; exit 2`, $?.success?; p Process.detach(spawn("exit 6")).value.exitstatus
#==#
got = []; old = trap("USR1") { |n| got << n }; Process.kill(:USR1, Process.pid); sleep 0.05; p old, got == [Signal.list["USR1"]], trap("USR1", "DEFAULT").class; begin; trap("KILL") {}; rescue SystemCallError => e; p e.message; end; p Signal.signame(15); begin; Process.kill(:TERM, Process.pid); sleep 1; rescue SignalException => e; p e.class, e.message; end
#==#
require 'timeout'
begin; Timeout.timeout(0.05) { sleep 5 }; rescue Timeout::Error => e; p e.class, e.message; end; p Timeout.timeout(1) { 7 }; begin; Timeout.timeout(0.05, ArgumentError, "late") { loop { sleep 0.01 } }; rescue ArgumentError => e; p e.message; end; e = []; begin; Timeout.timeout(0.05) { begin; sleep; ensure; e << 1; end }; rescue Timeout::Error; p e; end
#==#
t = Thread.new { begin; sleep; ensure; $ens = 1; end }; Thread.pass until t.status == "sleep"; t.kill; t.join; p $ens, t.status, t.alive?; t = Thread.new { begin; sleep; rescue => e; e.message; end }; Thread.pass until t.status == "sleep"; t.raise("inj"); p t.value; t = Thread.new { Thread.stop; :woke }; Thread.pass until t.stop?; t.run; p t.value, Thread.new(1, 2) { |a, b| a + b }.value, Thread.list.size
#==#
q = Queue.new; p q.pop(timeout: 0.01); begin; q.pop(true); rescue ThreadError => e; p e.message; end; q << 1; q.close; p q.pop, q.pop, q.closed?; begin; q << 2; rescue ClosedQueueError => e; p e.message; end; s = SizedQueue.new(1); t = Thread.new { 3.times { |i| s << i } }; p 3.times.map { s.pop }, s.max; m = Mutex.new; m.lock; begin; m.lock; rescue ThreadError => e; p e.message; end; begin; Mutex.new.unlock; rescue ThreadError => e; p e.message; end
#==#
require 'monitor'
class Buf; include MonitorMixin; def initialize; super(); @c = new_cond; @i = []; end; def put(x) = synchronize { @i << x; @c.signal }; def take = synchronize { @c.wait_while { @i.empty? }; @i.shift }; end; b = Buf.new; t = Thread.new { 2.times.map { b.take } }; b.put 1; b.put 2; p t.value
#==#
require 'open3'
p Open3.capture3("cat; echo e >&2; exit 3", stdin_data: "hi").then { |o, e, s| [o, e, s.exitstatus] }; p Open3.capture2e("echo a; echo b >&2")[0]; p Open3.pipeline_r("printf 'b\na\n'", "sort") { |o, _| o.read }; begin; Open3.capture2("nonexistent_zz"); rescue Errno::ENOENT => e; p e.message; end
#==#
g = Enumerator.new { |y| puts "a"; y << 1; puts "b"; y << 2; :r }; g.map { |x| puts "m#{x}" }; g.with_index.map { |x, i| puts "m#{x}#{i}" }; p g.with_index(1) { |x, i| puts "w#{i}" }; g.select { |x| puts "s#{x}" }; module Process; def self.zz = euid; end; p Process.zz == Process.euid, "#{$$}" == Process.pid.to_s
#==#
class I; include Enumerable; def each; i=0; begin; loop { yield i; i+=1 }; ensure; puts "ens"; end; puts "after"; end; end
i = I.new
p i.first(3), i.first, i.take(2), i.each_with_index.first(1), i.find{_1>4}, i.take_while{_1<3}, i.include?(5), i.each_slice(2).first(2), i.any?{_1>3}, i.find_index(3), i.each_entry.first(2), i.all?{_1<3}, i.none?{_1>3}, i.each_cons(2).first(1), i.first(0), i.each_with_index{|x,j| break x if j>3}, i.one?{_1>1}
p i.lazy.map{_1*2}.first(2), i.lazy.select(&:even?).first(2)
class J; include Enumerable; def initialize(*a) = @a=a; def each(&b); return to_enum(:each) unless b; @a.each { |x| puts "y#{x}"; b.call(x) }; self; end; end
j = J.new(3,1,2)
p j.map { |x| puts "m#{x}"; x*2 }, j.select(&:odd?), j.reject(&:odd?), j.inject { |a,b| a+b }, j.inject(10) { |a,b| a+b }, j.reduce(:+), j.sum, j.group_by(&:odd?), j.partition { _1>1 }, j.count { _1 > 1 }, j.sort, j.min, j.to_a, j.each_with_index.to_a, j.each_with_index.map { |x,i| x*i }, j.map.with_index(1) { |x,i| [x,i] }, j.each_with_object([]) { |x,m| m << x }, j.zip([4, 5, 6]), j.each_slice(2).to_a, j.each_slice(2) { p _1 }.class, j.min_by { -_1 }, j.to_set, j.include?(9), j.tally, j.reverse_each.to_a, j.each_entry.to_a, j.entries, j.first(2), j.lazy.map { _1 + 1 }.to_a
puts [j.each_with_index, j.map, j.each_slice(2)].inspect.gsub(/0x\h+/, "X")
p j.select.with_index { |x,i| i > 0 }
def f(j) = j.each { |x| return x }
p f(j), j.map { |x| break x * 100 }, j.find { |x| break :b }
def g(j) = j.map { |x| [1,2].each { |y| return [x,y] } }
p g(j)
class K; include Enumerable; def each; yield 1,2; yield 3; yield; yield [4,5]; end; end
k = K.new
p k.to_a, k.map { |a| a }, k.map { |a,b| [a,b] }, k.map { |*a| a }, k.select { |a| a }, k.first(4), k.each_with_index.to_a, k.find { |a,b| b }, k.each_slice(2).to_a, k.count { |a, b| b }, k.group_by { |a| a }, k.partition { |a, b| b }, k.each_with_object([]) { |x, m| m << x }, k.inject { |a, b| [a, b] }, k.each_entry.to_a, k.include?([1,2])
def y1; loop { yield 1 }; :after; end
p y1 { break 5 }
def y2; [1,2].each { |x| yield x }; puts "no"; end
p y2 { |x| break x }
def y3; while true; begin; yield 3; rescue; end; end; end
p y3 { |x| break x }
def y4(&b); [7].each { |q| b.call(q) }; puts "no"; end
p y4 { |x| break x + 1 }
def y5(&b); [7].each { |q| [q].each(&b) }; puts "no"; end
p y5 { |x| break x + 1 }
class S1; def m; [1].each { yield 4 }; puts "no"; end; end; class S2 < S1; def m; r = super { |x| break x * 2 }; puts "r#{r}"; r; end; end
p S2.new.m
e = Enumerator.new { |y| loop { y << 1 }; puts "no" }
p e.first(2), e.take(1), e.lazy.map { _1 + 1 }.first(1)
p [1,2,3].each_with_index.map { |x, i| break i if x == 2; x }
p({a: 1}.each { |k, v| break v })
#==#
def m1(*) = 1
a = "s"
p defined?(a.upcase), defined?(a.zork), defined?(a.upcase.zork), defined?(a.zork.upcase), defined?(zork.foo), defined?(Zork.foo), defined?(String.new), defined?(String.zork), defined?(m1(1)), defined?(m2(1)), defined?(m1(zz)), defined?(1 + 2), defined?(1 && 2), defined?(!a), defined?(-a), defined?(a[0]), defined?(nil.foo), defined?(self.m1), defined?(self.m9), defined?(a.puts), defined?(a.length + 1), defined?(a + zz), defined?(@z.foo), defined?(a == 1), defined?(a != 1), defined?(a =~ /x/), defined?([1, zz]), defined?([1]), defined?(a&.upcase), defined?(m1 { 1 }), defined?(a.each_char { }), defined?(puts "x"), defined?(raise("x").foo), defined?(a || b), defined?({a: 1}), defined?("#{a}"), defined?(a..b)
class P; def pub = defined?(other(1)); def go(o) = [defined?(o.prot), defined?(o.priv), defined?(self.priv), defined?(priv)]; protected def prot = 1; private def priv = 2; end
p P.new.go(P.new), defined?(P.new.prot), defined?(P.new.priv), P.new.pub
class Q; def respond_to_missing?(n, p) = n == :dyn; end; p defined?(Q.new.dyn), defined?(Q.new.dyn2)
#==#
require "stringio"
def t(n) = puts("#{n} #{yield.inspect}") rescue puts("#{n} #{$!.class}: #{$!.message}")
t(1) { s = +"abc"; io = StringIO.new(s); io.write("XY"); [s, io.string.equal?(s), io.pos] }
t(2) { io = StringIO.new("frozen".freeze); io.write("x") }
t(3) { io = StringIO.new("a\nb\n\nc\nd"); [io.gets, io.lineno, io.gets(chomp: true), io.gets(""), io.read, io.gets, io.eof?] }
t(4) { io = StringIO.new("héllo wörld"); [io.getc, io.getc, io.getbyte, io.read(2), io.read(2).encoding, io.gets("w"), io.gets(nil, 2), io.readchar] }
t(5) { StringIO.new("").readline }
t(6) { io = StringIO.new("hello"); io.seek(-2, IO::SEEK_END); a = io.read; io.rewind; io.seek(1); io.seek(1, IO::SEEK_CUR); [a, io.read, io.read(3), io.read] }
t(7) { io = StringIO.new; io.puts 1, [2, [3]], nil; io.print "a", 1; io << 2 << :x; io.printf("%03d", 7); io.putc 65; io.putc "BC"; io.string }
t(8) { io = StringIO.new("ab"); io.getc; io.ungetc("Z"); io.ungetc("QQ"); [io.read, io.string] }
t(9) { io = StringIO.new("abc", "r"); io.write("x") }
t(10) { io = StringIO.new(+"abc", "w"); io.write("x"); [io.string, (io.read rescue $!.message)] }
t(11) { io = StringIO.new(+"abc", "a+"); io.write("x"); [io.string, io.read, io.pos] }
t(12) { io = StringIO.new("x"); io.close; [io.closed?, (io.read rescue [$!.class, $!.message]), (io.write("a") rescue $!.message)] }
t(13) { StringIO.new("b\na\nc\n").map(&:chomp).sort }
t(14) { StringIO.new("b\na\nc\n").each_line.with_index.map { |l, i| [i, l.chomp] } }
t(15) { StringIO.new("a,b,c").each_line(",", chomp: true).to_a }
t(16) { StringIO.new("abc").each_char.to_a + StringIO.new("ab").each_byte.to_a }
t(17) { io = StringIO.new("abcdef"); io.pos = 2; io.truncate(4); [io.read, io.size, io.length, io.tty?, io.sync, io.fsync, io.fileno] }
t(18) { StringIO.open("q") { |i| i.read } }
t(19) { io = StringIO.new("abc"); b = +""; io.read(2, b); [b, io.pread(2, 1), io.readpartial(10), (io.readpartial(1) rescue $!.class)] }
t(20) { io = StringIO.new; io.pos = 3; io.write "a"; io.string }
t(21) { class MyIO < StringIO; def initialize(x) = super(x.upcase); def shout = read + "!"; end; m = MyIO.new("hey"); [m.shout, m.class, m.is_a?(IO), m.is_a?(StringIO)] }
t(22) { io = StringIO.new("a\r\nb\r\n"); io.each_line(chomp: true).to_a }
t(23) { old = $stdout; $stdout = StringIO.new; puts "cap"; print 1; r = $stdout.string; $stdout = old; r }
t(24) { io = StringIO.new("a b"); io.ungetbyte(65); [io.string, io.external_encoding, io.internal_encoding] }
t(25) { StringIO.new(5) }
t(26) { io = StringIO.new("l1\nl2\n"); io.readlines + [io.lineno] }
t(27) { StringIO.new("xyz").read(-1) }
t(28) { StringIO.ancestors.include?(Enumerable) }
t(29) { io = StringIO.new("x"); io.close_write; [io.closed?, io.closed_write?, io.read] }
t(30) { $stdin = StringIO.new("in1\nin2\n"); r = [gets, $stdin.read]; $stdin = STDIN; r }
#==#
def d(n) = n == 0 ? 0 : 1 + d(n - 1)
def e(n) = [n].each { |x| [x].map { |y| begin; e(y + 1); ensure; 1; end } }
def try; yield; rescue SystemStackError => x; x.class; end
p Fiber.new { d(700) }.resume, Fiber.new { try { d(100000) } }.resume, Thread.new { try { d(100000) } }.value
p Fiber.new { try { e(0) } }.resume, Thread.new { try { e(0) } }.value, try { e(0) }
p Array.new(3000) { |i| Fiber.new { Fiber.yield i; 1 } }.sum { |f| f.resume }
#==#
def t(n) = puts("#{n} #{yield.inspect}") rescue puts("#{n} #{$!.class}: #{$!.message}")
class E1 < RuntimeError; def initialize(*a) = (super(); @args=a); attr_reader :args; end
def ex(*exc) = yield(*exc)
t(1) { ex(1, 2) { |*e| e } }
t(2) { begin; raise(*[E1, "zz"]); rescue E1 => z; z.args; end }
t(3) { a=[E1,"zz"]; begin; raise(*a); rescue E1 => z; z.args; end }
t(4) { pr = proc { |*e| raise(*e) }; begin; pr.call(E1, "zz"); rescue E1 => z; z.args; end }
class C
  def parse(&b)
    return to_enum(__method__) unless block_given?
    begin
      go(&b)
    ensure
      @x = 1
    end
  end
  def go(&b) = [1,2].each { |r| emit(r, &b) }
  def emit(r) = yield(r)
  def en = @en ||= parse
  def each; return to_enum(__method__) unless block_given?; begin; while true; yield(en.next); end; rescue StopIteration; end; end
  include Enumerable
end
t(5) { C.new.parse.next }
t(6) { e = C.new.parse; [e.next, e.next, (e.next rescue $!.class)] }
t(7) { C.new.to_a }
t(8) { C.new.map { _1 * 2 } }
#==#
class V1; private def a = 1; private; def b = 2; def go = [a, b]; end
class V1; public :a; public :b; end
p V1.new.a, V1.new.b
class V2; def x = 1; private :x; end
class V2; public :x; end
p V2.new.x
class V3; class In; private def z(q) = q; end; public def w = 1; end
class V3; class In; public :z; end; end
p V3::In.new.z(3)
#==#
class PE < RuntimeError
  R = "pe"
  def initialize(*args, additional: nil) = (@additional=additional; @arg0, = args; @args = args; @x = nil)
  attr_reader :args
  def set(o, eq) ; if eq; @args[0] = o; else; @args.unshift(o); end;  self; end
  def message = R + ": " + args.join(" ")
  alias to_s message
end
class PF < PE; end
def a(arg)
  begin
    begin; raise PF, "opt"; rescue ArgumentError; end
  rescue PE
    raise $!.set(arg, true)
  else
    1
  end
end
def b(arg) = catch(:t) { while true; begin; raise PF, "opt"; rescue PE; raise $!.set(arg, true); else; 1; end; end }
def c(arg); exc = PF; begin; raise exc, "opt"; rescue PE; throw :zz if false; raise $!.set(arg, true); end; end
%i[a b c].each { |m| begin; send(m, "--opt"); rescue => e; p e.message; end; send(m, "--opt") rescue p $!.message }
def d(x) = raise(x.set("-q", false), cause: nil)
d(PF.new(1)) rescue p $!.message
def e(&b) = b.call(PF, "z")
begin; e(&method(:raise)); rescue PE; p $!.set("-n", false).message; end
#==#
class OP
  def go
    begin
      raise IO2, "x"
    rescue PE
      p :got
    end
  end
  def m2
    while true
      begin; raise IO2, "x"; rescue PE; p :got2; break; else; p 1; end
    end
  end
  class PE < RuntimeError; end
  class IO2 < PE; end
end
OP.new.go; OP.new.m2
#==#
def t(l = nil); r = yield; puts "#{l} #{r.inspect}"; rescue Exception => e; puts "#{l} #{e.class}: #{e.message[0, 160]}"; end
require 'optparse'
def mk(o) = OptionParser.new { |op| op.banner = "Usage: x [options]"; op.separator ""; op.separator "Specific:"; op.on("-v", "--[no-]verbose", "Run verbosely") { |v| o[:v] = v }; op.on("-n", "--num N", Integer, "A number") { |v| o[:n] = v }; op.on("-l", "--list A,B", Array, "List") { |v| o[:l] = v }; op.on("--type TYPE", [:text, :binary], "Type (text, binary)") { |v| o[:t] = v }; op.on("-o", "--opt [X]", "Optional") { |v| o[:o] = v }; op.on("-r", "--require LIB", String, "Req", "more text") { |v| (o[:r] ||= []) << v } }
t(1) { o = {}; r = mk(o).parse(%w[-v -n 3 a --list x,y --type text b -o -rfoo --require=bar]); [o, r] }; t(2) { puts mk({}).help }; t(3) { mk({}).parse(%w[--bogus]) }; t(4) { mk({}).parse(%w[-n x]) }; t(5) { mk({}).parse(%w[-n]) }
t(6) { mk({}).parse(%w[--type zip]) }; t(7) { o = {}; mk(o).parse(%w[--no-verbose --ty bin]); o }; t(8) { h = {}; OptionParser.new { |op| op.on("-a"); op.on("-b", "--bee VAL"); op.on("--cee-dee=X", Float) }.parse!(%w[-a -b 1 --cee-dee 2.5 rest], into: h); h }
t(9) { a = %w[x -v y -- -n]; o = {}; mk(o).parse!(a); a }; t(10) { a = %w[x -v y]; mk({}).order!(a); a }; t(11) { op = OptionParser.new; op.version = "1.2"; op.program_name = "pp"; op.ver }; t(12) { o = {}; mk(o).parse(%w[-vn5]); o }
t(13) { mk({}).to_a.size }; t(14) { OptionParser.new("Usage: z") { |op| op.on_tail("-h", "--help", "Help") { puts op; }; op.on("--x=MANDATORY", /\A\d+\z/, "re") }.parse(%w[-h]) }; t(15) { OptionParser.new { |op| op.on("--x X", /\A\d+\z/) }.parse(%w[--x a]) }; t(16) { mk({}).parse(%w[--verb --v]) }; t(17) { ARGV.replace(%w[-q 1]); ARGV.getopts("q:", "long") }
#==#
def t(l = nil); r = yield; puts "#{l} #{r.inspect}"; rescue Exception => e; puts "#{l} #{e.class}: #{e.message[0, 160]}"; end
require 'csv'
t(1) { CSV.parse("a,b\n1,\"x, y\"\n") }; t(2) { CSV.parse("a,b\n1,2\n3,4\n", headers: true).map(&:to_h) }; t(3) { CSV.parse("a,b\n1,2.5\n", headers: true, converters: :numeric).first["b"] }; t(4) { CSV.parse("A b,C\n1,2\n", headers: true, header_converters: :symbol).first.to_h }
t(5) { tb = CSV.parse("a,b\n1,2\n3,4\n", headers: true); [tb.class, tb["a"], tb[0].class, tb.headers, tb.to_s, tb.size] }; t(6) { CSV.generate { |c| c << [1, nil, "x,y", "q\"r", "", " s"]; c << %w[a b] } }; t(7) { [1, "a b", nil].to_csv }; t(8) { "1;2".parse_csv(col_sep: ";") }
t(9) { CSV.parse("a,\"b\n") }; t(10) { CSV.parse_line("x,y,z") }; t(11) { CSV.generate(headers: %w[x y], write_headers: true) { |c| c << {"x" => 1, "y" => 2} } }; t(12) { r = CSV::Row.new(%w[a b], [1, 2]); [r["a"], r.fields, r.headers, r.to_s, r.to_h, r.inspect] }
t(13) { CSV.parse("a\tb", col_sep: "\t") }; t(14) { CSV.parse("a,b\n\n1,2\n") }; t(15) { CSV.parse("a,b\n\n1,2\n", skip_blanks: true) }; t(16) { CSV.new("a,b\n1,2").each.to_a }; t(17) { CSV.new("a,b\nc,d").shift }; t(18) { CSV.parse("a,b\n1,2", headers: true).by_col[1] }; t(19) { CSV.parse("a\"b,c") }; t(20) { CSV.generate_line(["a", 1], force_quotes: true) }
t(21) { CSV.parse("d\n2020-01-02", headers: true, converters: :date).first["d"].class }; t(22) { t = CSV.parse("a,b\n1,2", headers: true); t.each { |r| r["c"] = 9 }; t.to_csv }; t(23) { CSV.parse("a,b\r\n1,2\r\n") }
#==#
class PE < RuntimeError
  R = "pe"
  def initialize(*args) = (@args = args; @x = nil)
  attr_reader :args
  def set(o, eq) ; eq ? @args[0] = o : @args.unshift(o); self; end
  def to_s = R + ": " + args.join(" ")
  alias message to_s
  def inspect = "#<#{self.class}: #{args.join(' ')}>"
end
begin; begin; raise PE, "a"; rescue PE; raise $!.set("-b", true); end; rescue => e; p e.message, e, e.args; end
begin; begin; raise PE, "a"; rescue PE; raise $!.set("-b", false); end; rescue => e; p e.message, e.to_s; end
e = PE.new("z"); e.set("q", true); p e.message
begin; raise e; rescue => f; f.set("w", false); p f.message; end
module MF
  def self.pmf(name); module_function name; private_class_method name; end
  def fl(x) = [x].flatten
  pmf :fl
  def go(x) = fl(x)
  module_function :go
  def q1; q2; end
  def q2 = 2
  module_function :q1, :q2
end
p MF.go(1), (MF.fl(1) rescue $!.message), MF.q1
class Dir; def self.yy = pwd == Dir.pwd; end
p Dir.yy
class File; def self.ee(p) = exist?(p); end; p File.ee("/")
class Time; def self.nn = at(0).utc; end; p Time.nn
class String; def self.mk = new("a"); def zz = upcase + size.to_s; end; p String.mk, "ab".zz
class Integer; def self.sq(x) = sqrt(x); end; p Integer.sq(16)
module Math; def self.h2(a) = hypot(a, a).round(2); end; p Math.h2(3)
module Process; def self.me = pid == $$; end; p Process.me
#==#
def m1(*a) = yield(*a); class A; def initialize(*a) = @a = a; attr_reader :a; end; class B < A; def initialize(*a) = super(*a); end; p m1(1, 2) { |*e| e }, m1(*[[1, 2]]) { |a, b| [a, b] }, B.new(1, 2).a, B.new([1]).a
#==#
class E1 < StandardError; end; module Any; def self.===(e) = e.message == "hit"; end; begin; raise E1, "hit"; rescue Any; p :any; end; begin; begin; raise E1, "no"; rescue Any; p 1; end; rescue E1; p :outer; end; begin; begin; raise E1, "x"; rescue "str"; end; rescue TypeError => e; p e.message; end; module N; class IOError < StandardError; end; def self.go; raise IOError, "n"; rescue IOError => e; p e.class; end; end; N.go; begin; N.go; raise ::IOError, "t"; rescue N::IOError; p 1; rescue ::IOError => e; p e.class; end
#==#
require 'digest'
p Digest::MD5.hexdigest("a"), Digest::SHA1.hexdigest("a"), Digest::SHA256.hexdigest("a"), Digest::SHA384.hexdigest("a"), Digest::SHA512.base64digest("a"), Digest::SHA2.new(512).update("a").hexdigest[0, 12]; d = Digest::SHA256.new; d << "a" << "b"; p d.hexdigest == Digest::SHA256.hexdigest("ab"), d.digest.bytesize, d.reset.hexdigest[0, 8]
#==#
require 'logger'
require 'stringio'
io = StringIO.new; l = Logger.new(io, progname: "app"); l.info("a"); l.debug { "blk" }; l.level = :warn; l.info("no"); l.error(RuntimeError.new("boom")); l.formatter = proc { |s, _, pn, m| "#{s}|#{pn}|#{m}\n" }; l.warn("w"); puts io.string.gsub(/\[\d{4}-[^\]]*\]/, "[T]"), l.info?, l.level
#==#
require 'prime'
require 'matrix'
require 'tsort'
require 'shellwords'
require 'abbrev'
p Prime.first(5), 12.prime_division, 7.prime?, Prime.each(20).to_a; m = Matrix[[1, 2], [3, 4]]; p m.determinant, m * m, m.transpose, Vector[3, 4].norm, m.inverse; class H2 < Hash; include TSort; alias tsort_each_node each_key; def tsort_each_child(n, &b) = fetch(n).each(&b); end; h = H2.new; h.merge!({1 => [2, 3], 2 => [3], 3 => []}); p h.tsort; h[3] = [1]; begin; h.tsort; rescue TSort::Cyclic => e; p e.class; end; p Shellwords.split("a 'b c' d\\ e"), "it's".shellescape, %w[a b\ c].shelljoin, %w[car cat].abbrev
#==#
require 'fileutils'
require 'tmpdir'
require 'pstore'
require 'tempfile'
require 'find'
Dir.mktmpdir { |d| Dir.chdir(d) { FileUtils.mkdir_p("a/b"); FileUtils.touch("a/b/f"); FileUtils.cp("a/b/f", "g"); FileUtils.mv("g", "h"); FileUtils.cp_r("a", "c"); p Find.find(".").sort; FileUtils.rm_rf("a"); p Dir.children(".").sort, FileUtils.compare_file("h", "c/b/f"); s = PStore.new("st"); s.transaction { s[:k] = [1, {a: 2}] }; p s.transaction(true) { s[:k] }; s.transaction { s[:k] = 0; s.abort }; p s.transaction(true) { s.fetch(:k) } } }; t = Tempfile.new(["x", ".txt"]); t.write("hi"); t.close; p File.read(t.path), File.extname(t.path); t.unlink; p t.path
#==#
require 'singleton'
require 'forwardable'
require 'observer'
require 'weakref'
class S; include Singleton; attr_accessor :v; end; S.instance.v = 1; p S.instance.v; begin; S.new; rescue NoMethodError => e; p e.message; end; class Q; extend Forwardable; def_delegators :@a, :push, :size, :first; def_delegator :@a, :shift, :deq; def initialize = @a = []; end; q = Q.new; q.push 1; q.push 2; p q.deq, q.size, q.first; class T; include Observable; def tick(x) = (changed; notify_observers(x)); end; class W; def update(x) = p([:got, x]); end; t = T.new; t.add_observer(W.new); t.tick(3); p t.count_observers, WeakRef.new("abc").upcase
#==#
%w[json zlib timeout socket].each { |l| require l }
[Math::DomainError, Timeout::Error, JSON::ParserError, JSON::NestingError, JSON::GeneratorError, Zlib::DataError, Zlib::GzipFile::Error, Regexp::TimeoutError, IO::TimeoutError, Encoding::CompatibilityError, SocketError, KeyError].each { |c| p [c, c.superclass, c.ancestors.include?(StandardError)] }
begin; JSON.parse("{"); rescue JSON::ParserError => e; p e.class; end
module Outer; def self.go; Math.sqrt(-1); rescue Math::DomainError => e; p e.message; end; end; Outer.go
begin; raise "x"; rescue FooBarError; p 1; end rescue p $!.class, $!.message
p defined?(FooBarError), defined?(RuntimeError), defined?(Math::DomainError), defined?(Math::NopeError)
class MyE < JSON::JSONError; end; begin; raise MyE, "m"; rescue JSON::JSONError => e; p e.message; end
FooBarError rescue p $!.message
#==#
class A; N = %i[a b].freeze; attr_accessor(*N); attr_reader(*N.map { |n| "#{n}x" }); private; attr_reader(*%i[p q]); attr_reader :r; public; attr_writer(*[:z]); private attr_accessor(*[:s]); private attr_reader(:u); $r = attr_accessor :k, "l"; def go = [p, q, r, s, u]; class << self; attr_accessor(*N); end; end
x = A.new; x.a = 1; p x.a, x.b, x.ax, x.go, $r, (x.z = 2); A.a = 5; p A.a; %i[p q r s u].each { |m| begin; x.public_send(m); rescue NoMethodError => e; puts e.message.sub(/of A.*/, "of A"); end }; p A.instance_methods(false).sort
#==#
require 'json'
def t(s, **o) = puts("#{s.inspect[0, 60]} #{o.keys} => #{JSON.parse(s, **o).inspect}") rescue puts("#{s.inspect[0, 60]} #{o.keys} !! #{$!.class}: #{$!.message} #{[$!.line, $!.column] if $!.respond_to?(:line)}")
['', ' ', '{', '[', '[1', '[1,', '[1 2]', '[,]', '[1,]', '{"a"', '{"a":', '{"a":1', '{"a":1,', '{"a":1,}', '{"a" 1}', '{a:1}', '{1:1}', '{"a":}', '"abc', '"a\\', '"\\x"', '"\\u12"', '"\\u12', '"\\ud83d\\ude00"', '"\\ud83d"', '"\\ud83dx"', '"\\ude00"', "\"a\nb\"", "\"a\tb\"", '01', '-', '-a', '1.', '1.e3', '.5', '1e', '1e+', '-0', '-0.0', '1E3', '1.5e-3', '+1', 'nul', 'nullx', 'truee', 'tru', 'fals', 'NaN', 'Infinity', '-Infinity', '[NaN]', '[-Infinity]', 'nope', 'abcdefghijklmnopqrstuvwxyzabcdefghijklmnop', '[1] x', '[1]]', '1 2', '{} {}', "[1,\n 2,\n x]", "// c\n[1]", "/* a */ [1, /* b */ 2] // z", '/* a', '/', '[1]/', "[1, // x\n2]", "\xEF\xBB\xBF[1]", '{"a":1 "b":2}', '{"a":1,"b"}', "'a'", '[1}', '{"a":1]', "é", "[é]", '1.0E+2', '123456789012345678901234567890', '1.23456789012345678901234567890', '1e400', '-1e400', '[[[[1]]]]', '"\\/\\b\\f\\r"', "\0", "[1,\0]", '"a" "b"', '[tru]', '["a]'].each { t(_1) }
t('[NaN,-Infinity,Infinity]', allow_nan: true); t('[1,]', allow_trailing_comma: true); t('{"a":1,}', allow_trailing_comma: true); t('[[[1]]]', max_nesting: 2); t('[' * 101 + ']' * 101); t('[' * 101 + ']' * 101, max_nesting: false); t('{"a":{"b":[1.5]}}', symbolize_names: true); t('{"a":["x"]}', freeze: true); t("\"a\nb\"", allow_control_characters: true); t('"\\x"', allow_invalid_escape: true); t('{"a":1,"a":2}', allow_duplicate_key: false); t('{"a":1,"a":2}', allow_duplicate_key: true); t('[1,{"a":"b"}]', on_load: ->(x) { x.is_a?(Integer) ? x + 1 : x }); t('[1,[2]]', array_class: Class.new(Array)); t('{"a":1}', bogus: 1)
a = JSON.parse('{"a":["x"]}', freeze: true); p a.frozen?, a["a"].frozen?, a["a"][0].frozen?, JSON.parse('{"a":1}').keys[0].frozen?
[nil, 1, :a, [], "\xff", "[\"\xff\"]", "[1]".encode("UTF-16LE"), "[\"\xe9\"]".dup.force_encoding("ISO-8859-1"), "[\"a\"]".b].each { |x| begin; r = JSON.parse(x); p r, (r[0].encoding if r.is_a?(Array) && r[0].is_a?(String)); rescue Exception => e; puts "#{e.class}: #{e.message}"; end }
#==#
require 'json'
require 'stringio'
def t(l = nil); r = yield; puts "#{l} #{r.inspect}"; rescue Exception => e; puts "#{l} #{e.class}: #{e.message}"; end
t(1) { [1e20, 1e16, 1e15, 123456789.123, 1e-4, 1e-5, 1e-7, 1.5e300, -0.0, 0.1, 100.0, 1e17, 1.0e21, 5e-324].to_json }
t(2) { JSON.generate([Float::INFINITY]) }; t(3) { JSON.generate([-Float::INFINITY, Float::NAN], allow_nan: true) }
t(4) { JSON.generate("é\u{1f600}\u2028", ascii_only: true) }; t(5) { JSON.generate("/\u2029", script_safe: true) }; t(6) { JSON.generate("\xff") }; t(7) { JSON.generate("a".encode("UTF-16LE")) }; t(8) { JSON.generate("\xe9".dup.force_encoding("ISO-8859-1")) }
t(9) { a = []; a << a; JSON.generate(a) }; t(10) { x = 1; 101.times { x = [x] }; JSON.generate(x) }; t(11) { x = 1; 101.times { x = [x] }; JSON.generate(x, max_nesting: 0).size }; t(12) { JSON.generate([[1]], max_nesting: 1) }
t(13) { JSON.generate([1, {"a" => [], b: {}}], indent: "\t", array_nl: "\n") }; t(14) { JSON.generate({a: 1, b: [1, 2]}, space_before: " ", space: "  ") }; t(15) { JSON.generate({a: 1}, indent: "  ") }
t(16) { JSON.generate(Object, strict: true) }; t(17) { JSON.generate(:a, strict: true) }; t(18) { JSON.generate({1 => Time}, strict: true) }
class Money; def initialize(n) = @n = n; def to_h = {n: @n}; def to_s = "$#{@n}"; end
class Pt; def initialize(a) = @a = a; def to_json(*a) = {pt: @a}.to_json(*a); end
class St; def to_json(state = nil) = "[#{state.class},#{state&.depth.inspect},#{state&.indent.inspect}]"; end
class Bad; def to_json(*) = 5; end
t(19) { JSON.generate([Money.new(3), {Money.new(4) => 1}]) }; t(20) { JSON.pretty_generate([[Pt.new([1, Pt.new(2)])]]) }; t(21) { JSON.generate([St.new]) + St.new.to_json + JSON.pretty_generate({a: [St.new]}) + JSON.dump(St.new) }; t(22) { JSON.generate(Bad.new) }
t(23) { io = StringIO.new; r = JSON.dump({a: 1}, io); [r.equal?(io), io.string] }; t(24) { JSON.dump([[1]], 1) }; t(25) { JSON.dump(Float::NAN) }; t(26) { JSON.dump(nil) }; t(27) { JSON.dump({a: 1}, indent: "  ") }
t(28) { class H3 < Hash; end; class A3 < Array; end; class S3 < String; end; JSON.generate([H3[a: 1], A3[1], S3.new("x")]) }
t(29) { JSON::Coder.new { |o| o.to_h }.dump([Money.new(1), :b]) }; t(30) { JSON::Coder.new.dump(Object.new) }; t(31) { JSON::Coder.new(symbolize_names: true).load('{"a":1}') }
t(32) { JSON.load('{"a":[1,2]}', ->(x) { p x }) }; t(33) { [JSON.load(""), JSON.load(StringIO.new("[1]")), JSON.load("[NaN]")] }; t(34) { [JSON["[1]"], JSON[[1]], JSON('{"a":2}'), JSON([3])] }
t(35) { class Cr; attr_reader :v; def initialize(v) = @v = v; def self.json_create(h) = new(h["v"]); def to_json(*a) = {JSON.create_id => self.class.name, "v" => @v}.to_json(*a); end; s = JSON.generate(Cr.new(3)); [s, JSON.parse(s), JSON.parse(s, create_additions: true).v, JSON.unsafe_load(s).v] }
t(36) { JSON.pretty_generate({a: 1, b: [1, {c: 2}]}, indent: "    ") }; t(37) { {a: 1}.to_json(indent: "  ", object_nl: "\n") }; t(38) { s = JSON::State.new(indent: "  ", array_nl: "\n"); [s.generate([1]), s.indent, s.max_nesting, s.allow_nan?, s.to_h] }
t(39) { [1.to_json, nil.to_json, "a".to_json, :a.to_json, (1..2).to_json, Object.to_json, 1r.to_json, 2i.to_json, (2**70).to_json, 1.5.to_json, true.to_json, {nil => 1}.to_json] }
t(40) { begin; JSON.generate({a: [Float::NAN]}); rescue JSON::GeneratorError => e; [e.message, e.invalid_object.to_s, e.detailed_message]; end }
t(41) { JSON.pretty_generate({"a" => {}, "b" => [], "c" => [[]], "d" => nil}) }; t(42) { JSON.parse!('[NaN]') }; t(43) { require "tmpdir"; Dir.mktmpdir { |d| File.write(d + "/j.json", %q({"z":1})); JSON.load_file(d + "/j.json", symbolize_names: true) } }
t(44) { JSON::NestingError.superclass }; t(45) { JSON::VERSION.class }; t(46) { JSON.generate(JSON::Fragment.new('{"x":1}')) }; t(47) { class Hx; def to_hash = {q: 1}; end; JSON.generate([1], Hx.new) }; t(48) { JSON.generate([1], nil) }; t(49) { JSON.generate({a: nil, "b" => true}.freeze) }; t(50) { "\x7f\x1f\e".to_json }
t(51) { class Integer; def to_json(*) = "I"; end; [JSON.generate([1]), 1.to_json] }; t(52) { class Sx < Struct.new(:a); def to_json(*a) = to_h.to_json(*a); end; JSON.generate([Sx.new(1)]) }; t(53) { o = Object.new; def o.to_json(*) = '"sing"'; JSON.generate([o]) }; t(54) { [Pt.new(1)].to_json }; t(55) { JSON.generate(1 => {2 => 3}) }; t(56) { require 'set'; JSON.generate(Set[1, 2]) }; t(57) { require 'date'; JSON.generate([Date.new(2020, 1, 2)]) }
#==#
require 'json'
puts [1e6,1e7,1e8,1e9,1e10,1.5e7,1.5e8,1.5e9,12345678.0,123456780.0,1234567800.0,12345678000000000.0,1.2e15,1.2e16,1.234567e14,9007199254740993.0,1e14,1e-1,1e-6,1e-7,1e-8,1e-9,1.5e-7,1.5e-8,1.23456e-5,1.23456e-9,0.001234,123.456,1.7976931348623157e308,2.5e-10,1.0e-3,3.14159265358979,1234567.891,-1.5e20,12e22,0.0].map(&:to_json)
class T1; def t(s, **o) = p(JSON.parse(s, o)) rescue puts($!.message); end; x = T1.new
x.t('[' * 101 + ']' * 101, symbolize_names: true); x.t('[' * 101 + ']' * 101, max_nesting: 100); x.t('"\ud83d\u0041"'); x.t('"\u00zz"'); x.t('"\ud83d\ud83d"'); x.t('{"a":[1,{"b":1,"b":2}]}', allow_duplicate_key: false); x.t('[1.5]', decimal_class: Float); x.t('"\q\u12"'); x.t("[1.5,\n\"\xff\"]"); x.t('{"a" :1 , "b": 2 }'); x.t('[1 /* c */ , 2]'); x.t('/ x'); x.t('// abc'); x.t("  "); x.t("\f1"); x.t('[-]'); x.t('[1.5.5]'); x.t('[1a]'); x.t('[--1]')
p JSON::Parser.new('{"a":1}', symbolize_names: true).parse, JSON::Parser, JSON::State, JSON.state, JSON.generator, JSON.create_id
#==#
require "prime"
p Prime.each(10).to_a, Prime.lazy.first(2), Prime.first(3), Prime.lazy.select { |x| x % 4 == 1 }.first(3), Prime.each.first(2); class Up; class << self; include Enumerable; def each; i = 0; loop { yield i += 1 }; end; end; end; p Up.lazy.map { |x| x * 2 }.first(3), Up.first(2), Up.find { |x| x > 4 }
#==#
require "date"; require "time"
D1=Date.new(2024,2,29); DT=DateTime.new(2024,2,29,12,30,15.5,"+09:00")
def t(n); r = begin; yield; rescue Exception => e; "#{e.class}: #{e.message}"; end; puts "#{n}: #{r.inspect}"; end
t(1){ D1===DateTime.new(2024,2,29,12) }; t(2){ D1==DateTime.new(2024,2,29) }; t(3){ D1<DT }; t(4){ DT-D1 }; t(5){ D1-DT }; t(6){ [DT,D1].min }
t(7){ [DT,DT.to_s,DT.offset,DT.zone,DT.hour,DT.sec_fraction,DT.ajd,DT.amjd,DT.jd,DT.mjd,DT.day_fraction] }
t(8){ [DT.iso8601(3),DT.rfc3339,DT.xmlschema(2),DT.httpdate,DT.rfc2822,DT.jisx0301(1),DT.ctime,DT.strftime,DT.strftime("%Z %z %s %L %Q %F")] }
t(9){ [DT.new_offset,DT.new_offset("-05:00"),DT.new_offset(Rational(1,24))] }
t(10){ [DT+1,DT+0.5,DT+Rational(1,86400),DT>>1,DT<<1,DT.next_year,DT.prev_day(3),DT.next_month(12)] }
t(11){ [DT.to_time,DT.to_date,DT.to_datetime.equal?(DT),DT.cweek,DT.cwyear,DT.yday,DT.saturday?,DT.leap?,DT.julian?] }
t(12){ DT.deconstruct_keys([:year,:hour,:zone,:foo]) }; t(13){ D1.deconstruct_keys(nil) }; t(14){ DT.deconstruct_keys(nil) }
t(15){ DateTime.parse("2020-01-02T03:04:05.123+09:00") }; t(16){ DateTime.parse("10:20") .hour}; t(17){ DateTime.parse("xyzzy") }; t(18){ DateTime.new(2020,1,1,25) }; t(19){ DateTime.new(2020,1,1,24) }; t(20){ DateTime.new(2020,1,1,-1,-1,-1) }
t(21){ DateTime.strptime("2001-02-03T04:05:06+07:00","%Y-%m-%dT%H:%M:%S%z") }; t(22){ DateTime.strptime("-1","%s") }; t(23){ DateTime.strptime("2001-02-03 x","%Y-%m-%d") }; t(24){ Date.strptime("2001-02-03 x","%Y-%m-%d") }
t(25){ DateTime.iso8601("20200102T030405Z") }; t(26){ DateTime.httpdate("Sat, 3 Feb 2001 00:00:00 GMT") }; t(27){ DateTime.httpdate("Sat, 03 Feb 2001 00:00:00 GMT") }; t(28){ DateTime.rfc2822("Sat, 3 Feb 2001 00:00:00 +0700") }; t(29){ DateTime.jisx0301("H13.02.03T04:05:06+07:00") }; t(30){ DateTime.rfc3339("2001-02-03T04:05:06.5-07:00") }
t(31){ Time.at(0,in:"+02:00").to_datetime }; t(32){ Time.utc(2020,1,2).to_date }; t(33){ x=Time.utc(2020); x.to_time.equal?(x) }
t(34){ DateTime.new(2001,2,3).step(DateTime.new(2001,2,4),Rational(1,2)).to_a }; t(35){ DT.upto(DT+2).map(&:mday) }; t(36){ DT.foo }; t(37){ DT<=>nil }; t(38){ DT==DT.new_offset(0) }; t(39){ DT.eql?(DT.dup) }; t(40){ {DT=>1}[DT.dup] }
t(41){ DT+"a" }; t(42){ DateTime.new(2020,1,1,0,0,Rational(1,3)) }; t(43){ DateTime.ordinal(2020,60,1) }; t(44){ DateTime.commercial(2020,5,1,2,3) }; t(45){ DateTime.jd(2459000,6) }; t(46){ DateTime.new(2020,1,1,0,0,0,"xx") }
t(47){ Marshal.load(Marshal.dump(DT)) }; t(48){ Date._parse("x"*200) }; t(49){ Date.parse(nil) }; t(50){ Date._iso8601(nil) }; t(51){ Date._parse("a"*200,limit:nil) }; t(52){ Date.parse("2020-02-30") }; t(53){ Date._rfc3339("2001-02-03T04:05:06+07:00") }; t(54){ Date._xmlschema("--02-03") }; t(55){ Date._xmlschema("10:20:30.5Z") }; t(56){ Date._httpdate("Saturday, 03-Feb-01 00:00:00 GMT") }; t(57){ Date._httpdate("Sat Feb  3 00:00:00 2001") }; t(58){ Date._jisx0301("H13.02.03") }
#==#
require 'date'; require 'time'; ENV["TZ"] = "UTC"
ds = ["2020-01-02","2020/1/2","1/2/2020","2020.1.2","3 Mar 2021","Mar 3 2021","March 3, 2021","3rd March 2021","Sat Aug 28 02:55:00 2000","Sat, 28 Aug 2000 02:55:50 +0000","20200102","20200102T030405","20200102T030405Z","20200102030405","2020-W05-3","2020W053","2020-060","2020060","H31.04.30","R2.1.2","10:20","10:20:30.25","10pm","10:20 am","3am Mar 3","Jan","Jan 5","5 Jan","'99 Jan 5","Jan 5 '99","99-01-02","1-2-3","12-25","--12-25","-w-3","Monday","mon","tue 10:00","2020-01-02 03:04:05 EST","2020-01-02 03:04:05 PDT","2020-01-02 03:04:05 Eastern Standard Time","2020-01-02 03:04:05 eastern daylight time","2020-01-02 03:04:05 +9","2020-01-02 03:04:05 GMT+3","2020-01-02 03:04:05 UTC-03:30","2020-01-02 03:04:05 +05.5","2020-01-02 03:04:05 xyz","3-Feb-2001","3-feb-01","feb-3-2001","Feb-3","2001-2-3T4:5:6","12h30m","12h","12h30m15s","3rd","31","2020-13-45","","garbage","Thu Jan  1 00:00:00 UTC 1970","1999-05-06T07:08:09.123456789+05:45","[-5:EST]","20000101120000[-5:EST]","20000101[+3]","2000-12-31T23:59:60Z","1 12:00","12:00 1","a1b2","2/3","2/3/4","12/31/99","2011-01-01 1:2:3 p.m.","Fri Dec 25 2020 9PM","noon","2020-01","2020-1","+2020-01-02","2020年1月2日","10.5.2020","May","may 2020","2020 may","sept 5 2020","05 2020"]
def t(n); r = begin; yield; rescue Exception => e; "#{e.class}: #{e.message}"; end; puts "#{n}: #{r.inspect}"; end
now = Time.new(2024,5,6,7,8,9)
ds.each{|s| t("_parse #{s}"){Date._parse(s)}; t("_parse nocomp #{s}"){Date._parse(s,false)}; t("Time #{s}"){ Time.parse(s,now) }; t("iso #{s}"){ Date._iso8601(s)}; t("T.iso #{s}"){ Time.iso8601(s) } }
ds.grep(/\d{4}.*\d.*\d/).each{|s| t("Date #{s}"){Date.parse(s)}; t("DateTime #{s}"){DateTime.parse(s)} }
t(1){Time.httpdate("Sun, 06 Nov 1994 08:49:37 GMT")}; t(2){Time.rfc2822("Wed, 05 Oct 2011 22:26:12 -0400")}; t(3){Time.strptime("2000-10-31 10:11","%Y-%m-%d %H:%M")}; t(4){Time.strptime("12/25","%m/%d",now)}; t(5){Time.strptime("1600000000","%s")}; t(6){Time.strptime("x","%Y")}; t(7){Time.zone_offset("EST")}
#==#
require "date"
def t(n) = puts("#{n}: #{yield.inspect}")
{re: /a/, rat: 1r, cx: 1i, big: 2**80, rng: (1..2), frng: (1.0..2), srng: ("a".."b"), ar: [1, [2]], h: {a: {b: 1}}, set: Set[1], st: Struct.new(:a).new(1), m: 5.method(:+), um: String.instance_method(:upcase), e: [1].each, lz: [1].lazy, fib: Fiber.new {}, o: Object.new, dt: DateTime.new(2020), d: Date.new(2020), tm: Time.at(0)}.each do |n, v|
  h = {v => 1}
  t(n) { [h.keys[0].equal?(v), h.to_a[0][0].equal?(v), h.key(1).equal?(v), h[v], h.key?(v), h.invert[1].equal?(v), Set[v].first.equal?(v), [v, v].uniq[0].equal?(v), [v].group_by(&:itself).keys[0].equal?(v), [v].tally.keys[0].equal?(v), h.keys[0].class == v.class] }
end
t(1) { {5.method(:+) => 1}[5.method(:+)] }; t(2) { {DateTime.new(2020) => 1}[DateTime.new(2020)] }
t(3) { a = [1]; h = {a => 1}; a << 2; [h[a], h.keys, h.rehash.equal?(h), h[a], h[[1, 2]], h.keys] }
t(4) { a = [1]; h = {a => :x}; h.keys.first << 9; [a, h] }
t(5) { a = [1]; b = [2]; h = {a => :a, b => :b}; b.replace([1]); h.rehash }
t(6) { a = "k".dup; h = {[a] => 1}; h.keys[0][0].equal?(a) }
t(7) { s = Set[[1]]; x = s.first; x << 2; [s, s.include?([1, 2]), s.reset.include?([1, 2])] }
#==#
def t(n); r = begin; yield; rescue Exception => e; "#{e.class}: #{e.message}"; end; puts "#{n}: #{r.inspect}"; end
t(1){ [(1..3)===3.5,(0..3)==="x",(0..3)===nil,(0..3)===:a,(1...3)===2.9,(1..3)===2.9999,(1..3)===1r,(1..3)===[1],(1.0..3)==="a",(1..)===nil,(1..3)===0.5, (1..3)===(2**70), (1..)===(2**70)] }
t(2){ case 3.5 when 1..3 then :in else :out end }; t(3){ case nil when 0..3 then :in else :out end }; t(4){ 3.5 in 1..3 }; t(5){ "x" in 0..3 }
t(6){ 1.is_a?(3) }; t(7){ 1.instance_of?("x") }; t(8){ [3,1,2].send(:*,2) }; t(9){ [1].send(:+,[2]) }; t(10){ [1].public_send(:-,[1]) }; t(11){ [[1],[2]].inject(:+) }; t(12){ [[1,2],[2]].inject(:&) }; t(13){ [1].method(:*).call(2) }; t(14){ [[1,2],[2]].reduce(:|) }; t(15){ "a".send(:*,3) }; t(16){ "a".send(:+,"b") }; t(17){ "a".send(:%,3)}; t(18){ {a: 1}.send(:==,{a: 1}) }; t(19){ [1]. <=>([2]) }; t(20){ [1].send(:<=>,[2]) }; t(21){ [1].send(:<<,2) }; t(22){ [1,2].map(&2.method(:+)) }; t(23){ [[1,2],[3]].sum([]) }
t(24){ "%d".send(:%,[1]) }; t(25){ :a.send(:<=>,:b) }; t(26){ 3.send(:+,4) }; t(27){ 2.0.send(:**,3) }; t(28){ nil.send(:&,1) }; t(29){ true.send(:^,true) }; t(30){ [1,2].send(:[],0) }; t(31){ Time.at(0).send(:+,1).to_i }; t(32){ require 'set'; Set[1].send(:|,[2]) }; t(33){ Set[1,2].send(:<=,Set[1,2,3]) }; t(34){ {a: 1}.send(:<=,{a: 1,b: 2}) }; t(35){ [1].respond_to?(:*) }
t(36){ S=Struct.new(:a,:b); [S.new(1,2)<=>S.new(1,2), S.new(1,2)<=>S.new(1,3)] }
t(37){ [1,2,3].compact(2) }; t(38){ [1].at("l") }; t(39){ [1].concat(2) }; t(40){ [1].delete_at("l") }; t(41){ [1].flatten("l") }; t(42){ [1].fill(0,"b") }; t(43){ [1,2].inject(2) }; t(44){ [1].dig }; t(45){ {a: 1}.dig }; t(46){ [1].first("x") }; t(47){ [1].first(-1) }; t(48){ [1].take(-1) }; t(49){ [1].rotate("x") }; t(50){ [1].sample("x") }; t(51){ [1]*"," }; t(52){ [1]*-1 }; t(53){ [1].combination("x").to_a }; t(54){ [1].each_slice(0) }; t(55){ [1].each_cons(0) }; t(56){ [3,1].max("x") }; t(57){ [1].zip(2) }; t(58){ [1].product(2) }; t(59){ [1].transpose }; t(60){ [1]-2 }; t(61){ [1]&2 }; t(62){ [1]|nil }; t(63){ [1]+nil }; t(64){ [1].insert("x",1) }; t(65){ [1].values_at("x") }; t(66){ [1].first(1.9) }; t(67){ [5].pack(3) }; t(68){ [1].join(3) }; t(69){ "a"*-1 }; t(70){ "a".center("x") }; t(71){ "a".center(5,"") }; t(72){ "a"+1 }; t(73){ "a".ljust(5,3) }; t(74){ "a".start_with?(3) }; t(75){ "a".tr(1,2) }; t(76){ "a".index(3) }; t(77){ "a".split(3) }; t(78){ "a".insert("x","b") }; t(80){ "a".to_i(99) }; t(81){ "a".count }; t(82){ "a".sub("a") }; t(83){ "a".gsub }; t(84){ {a: 1}.fetch }; t(85){ {a: 1}.merge(3) }; t(86){ {a: 1}.to_h(1) }; t(87){ 5.clamp(3) }; t(88){ 5.clamp(3,1) }; t(89){ 5.digits(1) }; t(90){ -5.digits }; t(91){ 5.pow(2,0) }; t(92){ 5.round("x") }; t(93){ 1.upto("x").to_a }; t(94){ 1.step(5,0){} }; t(95){ 5.fdiv("x") }; t(96){ 5.gcd(1.5) }; t(97){ Integer("12x") }; t(98){ Integer(nil) }; t(99){ Float("x") }; t(100){ 5.bit_length(1) }
class K; def ==(o)=true; end
t(101){ K.new===3 }; t(102){ case 3 when K.new then 1 end }; class K2; def ===(o)=o==7; end; t(103){ case 7 when K2.new then 1 end }; t(104){ o=Object.new; def o.coerce(x)=[x,10]; [5+o,5*o,5.0/o, 5<o] }
#==#
def t(n); r = begin; yield; rescue Exception => e; "#{e.class}: #{e.message}"; end; puts "#{n}: #{r.inspect}"; end
class M; include Comparable; attr_reader :v; def initialize(v)=@v=v; def coerce(o)=[M.new(o),self]; def +(o)=M.new(@v+o.v); def *(o)=M.new(@v*(M===o ? o.v : o)); def <=>(o)= @v<=>(M===o ? o.v : o); def inspect = "M(#{@v})"; end
m=M.new(3)
t(1){ [1+m, 2.5*m, 1<m, 5>m, 5<=>m, 5==m, 3==m, m==3, [1,m].sum, [1,m].inject(:+), [5,m,1].max, [5,m,1].sort, 5.between?(m,9), 5.clamp(m,9), 1r*m, (2**70)*m] }

class B; def coerce(o)=:bad; end; class B2; def coerce(o)=raise("boom"); end
t(3){ 1+B.new }; t(4){ 1+B2.new }; t(5){ 1<=>B.new }; t(6){ 1<B2.new }; t(7){ 1==B.new }; t(8){ 1+Object.new }; t(9){ 1.divmod(m) }; t(11){ 1.coerce(2.5) }; t(12){ 1.5.coerce("2") }; t(13){ 1.coerce("x") }
class N; def to_int = 2; def to_str = "b"; def to_ary = [7,8]; def to_hash = {z: 1}; end; n=N.new
t(20){ [[1,2,3].first(n), [1,2,3].at(n), [1,2,3][n], [1,2,3].rotate(n), [1,2,3].take(n), [1,2,3].each_slice(n).to_a, [1]+n, [1]-n, [1].concat(n), [1,2].zip(n), [3]*n ] }
t(21){ ["abc".index(n), "a"+n, "abc".include?(n), "abc".delete(n), "abc".tr(n,"x"), "abc".center(5,n), "abc"*2, "abc".start_with?(n), ["a","c"].join(n), "aXbX".split(n), "abc".sub(n,"Q"), "abc".ljust(5,n)] }
t(22){ [{a: 1}.merge(n), 5.round(n), 1.5.round(n), "abc"[n], "abc".insert(n,"_"), Array.new(n,0), "5".to_i(n)] }
t(23){ [1,2,3].first(2**70) }; t(24){ [1].first(nil) }; t(25){ [1].cycle(nil).first(2) }; t(26){ [1,[2]].flatten(nil) }; t(27){ [1].join(nil) }; t(28){ "a b".split(nil) }; t(29){ [3,1].max(nil) }; t(30){ 1.5.round(nil) }; t(31){ 15.round(nil) }; t(32){ 1.5.floor(nil) }; t(33){ "a".ljust(nil) }; t(34){ [1].each_slice(nil){} }; t(35){ (1..3).first(nil) }; t(36){ (1..3).each_cons("a"){} }
t(37){ Set[1]|(2..3) }; t(38){ Set[1,2]&{a: 1} }; t(39){ Set[1,2]-[1].each }; t(40){ Set[1].merge([2],[3]) }; t(41){ Set[1].merge(3) }; t(42){ Set[1].subset?([1]) }; t(43){ Set[1,2].disjoint?([3]) }; t(44){ Set[1].intersect?(4) }; t(45){ Set[1].superset?(Set[]) }; t(46){ case 1; when Set[1,2] then :y else :n end }; t(47){ Set[1].subtract(5) }; t(48){ Set[3,1]<=>Set[1,3] }
t(50){ [1,[2,[nil,3]]]*"," }; t(51){ ["a","b"]*"-" }; t(52){ [1,2].inject("+") }; t(53){ [1,2].inject(10,"*") }; t(54){ (1..4).inject(3) }; t(55){ {a: 1}.inject(3) }; t(56){ [].inject(3) }
t(57){ [Integer<1] }; t(58){ Integer<=>1 }; t(59){ [:a,:b].max }; t(60){ :a<:b }; t(61){ :a<"b" }; t(62){ :b.between?(:a,:c) }; t(63){ :b.clamp(:c,:d) }
t(64){ (1..10)===5.5 }; t(65){ (1...10)===9.99 }; t(66){ (1..10).include?(5.5) }; t(67){ (1..10).member?(nil) }; t(68){ (1..).cover?(2.5) }; t(69){ (..5).include?(4.5) }; t(70){ (..5)==="a" }; t(71){ (1..3).cover?(1.0..2.5) }; t(72){ (1.0..2.0).include?(1r) }; t(73){ (1..3)===2**70 }; t(74){ (1.5..)===nil }; t(75){ (1..3).include?(Time.now) }
t(76){ case "5"; when 1..9 then 1 when "0".."9" then 2 end }; t(77){ case 2.5; in 1..3 then 1 end }; t(78){ case({a: nil}); in {a: 0..3} then 1 else 2 end }; t(79){ (1..3).count(2.5) }
t(80){ Struct.new(:a).new(1)<=>3 }; S=Struct.new(:a); 
t(81){ [S.new(1),S.new(1)].sort }; t(82){ [S.new(1),S.new(2)].sort }; t(83){ [1..2,1..2].max }; t(84){ [S.new(2),S.new(1)].sort_by(&:a) }
t(85){ 3.fdiv(nil) }; t(86){ 3.fdiv(2r) }; t(87){ 1r.fdiv("a") }; t(88){ 1r/0.0 }; t(89){ 1i+"a" }; t(90){ 1i < 2 }; t(91){ 1i.floor }; t(92){ 1i%2 }; t(93){ 1i.respond_to?(:floor) }; t(94){ 1i/2 }; t(95){ 2/1i }; t(96){ 1i-2r}; t(97){ 1i*nil }; t(98){ 1i**2 }
t(99){ 1.downto("x"){} }; t(100){ 1.upto(3.5).to_a }; t(101){ 1.upto(nil).size }; t(102){ 1.5.upto(3) }; t(103){ /a/=~nil }; t(104){ /a/=~:cab }; t(105){ /a/=~5 }; t(106){ 1.is_a?(nil) }; t(107){ 1.kind_of?(Comparable) }; t(108){ Object.new.is_a?("Object") }; t(109){ 1.instance_of?(Integer) }
#==#
def t(n); r = begin; yield; rescue Exception => e; "#{e.class}: #{e.message}"; end; puts "#{n}: #{r.inspect}"; end
# conversions in more methods
t(1){ "abc".byteslice("x") }; t(2){ "abc".slice!("x") }; t(3){ "abc"[nil] }; t(4){ "abc"[1,nil] }; t(5){ "abc"["a","b"] }; t(6){ "abc"[:b] }; t(7){ [1,2]["a"] }; t(8){ [1,2][nil] }; t(9){ [1,2][0,"x"] }; t(10){ [1,2].values_at(nil) }; t(11){ [1,2].slice(1.9) }; t(13){ [1,2].dig("a") }; t(14){ [1,2].fetch("a") }; t(15){ [1,2].fetch(9) }; t(16){ [1,2].fetch(-9,0) }; t(17){ [1,2].delete_if }; t(18){ [1,2].sample(-1) }; t(19){ [1,2].first(1,2) }
t(20){ {a: 1}.dig(:a,:b) }; t(21){ {a: 1}.merge(nil) }; t(22){ {a: 1}.key?(1,2) }; t(23){ {a: 1}.transform_keys(1) }; t(24){ {a: 1}.any?(3) }; t(25){ {a: 1}.sum }; t(26){ {a: 1}.min_by(2){1} }; t(27){ {a: 1}.slice }; t(28){ {a: 1}.to_a(1) }; t(29){ {a: 1}.default(1,2) }; t(30){ Hash.new(1){} }; t(31){ Hash[1] }; t(32){ Hash[1,2,3] }; t(33){ Hash[[[1,2],3]] }; t(34){ {a: 1}.replace(1) }; t(35){ {a: 1}.filter_map }
t(40){ "abc".each_char(1) }; t(41){ "a".ord(1) }; t(42){ "abc".chars(1) }; t(43){ "".ord }; t(44){ "a".upcase(:foo) }; t(46){ "a".force_encoding("nope") }; t(48){ "abc".tr("a-","b") }; t(49){ "abc".tr("c-a","b") }; t(50){ "a".squeeze("b-a") }; t(51){ "a" "b".concat(1,"c") }; t(52){ "a".concat(-1) }; t(53){ "a".concat(nil) }; t(54){ "a"<<nil }; t(55){ "a".prepend(1) }; t(56){ "a".to_sym.to_proc.call }; t(57){ "%d" % "x" }; t(58){ "%d" % nil }; t(59){ "%f" % "x" }; t(60){ "%d %d" % [1] }; t(61){ "%z" % 1 }; t(62){ "%s" % [] }; t(63){ "%<a>d" % {b: 1} }; t(65){ "%c" % "" }; t(66){ "%c" % -1 }; t(67){ "%x" % 1.5 }; t(68){ "%d" % 1e30 }; t(69){ "%d" % Float::NAN }; t(70){ "%5.2s|" % "abc" }; t(71){ "%+x" % -255 }; t(72){ "%#b" % 5 }; t(73){ "%08.3e" % 12345.678 }; t(74){ "%-+5d|" % 3 }; t(75){ "%*d" % [5,1] }; t(76){ "%1$s %1$s" % "a" }; t(77){ "%1$s %s" % "a" }; t(78){ "%a" % 1.0 }; t(79){ "%.0f" % 0.5 }; t(80){ "%.10g" % 1234567.891 }; t(81){ "%s" % nil }; t(82){ "%p" % [nil] }; t(83){ "%%" % [] }; t(84){ "%" % [] }; t(85){ "%.3d" % 5 }; t(86){ "% d" % 5 }; t(87){ "%o" % -8 }; t(88){ "%.2f" % 1r }; t(89){ "%d" % 3.99 }; t(90){ "%d" % "0x1f" }; t(91){ "%b" % -5 }; t(92){ "%010.4f" % -3.14159 }
t(93){ Integer("0b12") }; t(94){ Integer("z",36) }; t(95){ Integer("1_000") }; t(96){ Integer("1__0") }; t(97){ Integer("") }; t(98){ Integer([1]) }; t(99){ Integer("9",8) }; t(100){ Integer("x",exception: false) }; t(101){ Float("1e") }; t(102){ Float("") }; t(103){ Float("0x1p3") }; t(104){ Float("1_0.5") }; t(105){ Rational("1/0") }; t(106){ Rational("x") }; t(107){ Complex("1+") }; t(108){ Array(nil) }; t(109){ Array(a: 1) }; t(110){ String(nil) }; t(111){ Hash(nil) }; t(112){ Hash([1]) }; t(113){ Integer(1.9) }; t(114){ Integer(Float::INFINITY) }; t(115){ Integer("10",1) }; t(116){ Integer(nil, exception: false) }
t(120){ [3,"a"].sort }; t(121){ [3,nil].max }; t(122){ [nil,3].min }; t(123){ [1,"a"].minmax }; t(124){ [[1,"a"],[1,2]].sort }; t(125){ [1,2].sort{nil} }; t(127){ [1,2].sort_by{|x| x==1 ? "a" : 1} }; t(128){ [1,2].max_by{|x| x==1 ? nil : 1} }; t(129){ [1,2].sum("a") }; t(130){ ["a"].sum }; t(131){ [1,2].zip([3],4) }; t(132){ [1].pack("Z") }; t(133){ ["a"].pack("N") }; t(134){ [1,2].each_with_object }; t(135){ [1,2].each_entry.to_a }; t(136){ [1,2].bsearch{"a"} }; t(137){ [1,2].bsearch{nil} }; t(138){ [1,2].partition }; t(139){ [[1,2],[3]].transpose }; t(140){ [1,2].transpose }; t(141){ [1,2].to_h }; t(142){ [[1]].to_h }; t(143){ [1,2].to_h{1} }; t(144){ [1,2].group_by }; t(145){ [1,2].chunk_while }; t(146){ [1,2].slice_when }; t(147){ [1,2].each_slice }; t(148){ [1,2].tally(1) }; t(149){ [1,2].tally({1=>"a"}) }; t(150){ [1,2].tally({1=>3}) }; t(151){ [1,2].tally({}.freeze) }; t(152){ [1,2].freeze << 3 }; t(153){ [1,2].freeze.sort! }; t(154){ "a".freeze << "b" }; t(155){ {a: 1}.freeze[:b]=1 }; t(156){ :a.to_proc.call }; t(157){ [1,2].freeze.map!{} }; t(158){ [].freeze.clear }; t(159){ [1].freeze.pop }; t(160){ "a".freeze.upcase! }; t(161){ "A".freeze.upcase! }
#==#

def t(n); r = begin; yield; rescue Exception => e; "#{e.class}: #{e.message}"; end; puts "#{n}: #{r.inspect}"; end
V=[1,2**70,1.5,1r,1i,"ab",:a,[1,2],{a: 1},nil,true,(1..3),Set[1],/a/,Time.at(0).utc]
%w[+ - * / % ** & | ^ << >> <=> == === < <= > >= =~ [] ! ~ +@ -@ eql? equal? !=].each{|op| V.each_with_index{|v,i| next unless v.respond_to?(op) ; next if v==(1..3) && op=="%" || Regexp===v && op=="~" || op=="equal?" || op=="[]" && v==1; [1,"b",[3],nil,v].each_with_index{|a,j| next if %w[* ** <<].include?(op) && j==4 && i==1; un=%w[! ~ +@ -@].include?(op); next if un && j>0; t("#{i}.#{op}(#{j})"){ x=(un ? v.dup.send(op) : v.dup.send(op,a)); Object===x && x.inspect =~ /#<(Object|Class|#<Class)/ ? x.class : x } } } }

#==#
def t(n); r = begin; yield; rescue Exception => e; "#{e.class}: #{e.message}"; end; puts "#{n}: #{(r.is_a?(String) ? [r, r.encoding.to_s, r.bytes] : r).inspect rescue $!.class}"; end
t(1){ "é€".encode("UTF-16LE") }; t(2){ "é😀".encode("UTF-16BE") }; t(3){ "é".encode("UTF-16") }; t(4){ "é".encode("UTF-32LE") }; t(5){ "é".encode("UTF-32") }; t(6){ "é€".encode("Windows-1252") }; t(7){ "é€".encode("ISO-8859-15") }; t(8){ "й".encode("KOI8-R") }; t(9){ "é".encode("Shift_JIS") }; t(10){ "日本".encode("Shift_JIS") }; t(11){ "日本".encode("EUC-JP") }; t(12){ "é".encode("ISO-8859-2") }; t(13){ "日".encode("Windows-1252") }; t(14){ "日".encode("Windows-1252", undef: :replace) }; t(15){ "a日b".encode("Windows-1252", undef: :replace, replace: "*") }
t(16){ "a日b".encode("US-ASCII", fallback: {"日"=>"X"}) }; t(17){ "a日b".encode("US-ASCII", fallback: ->(c){ "<#{c.ord}>" }) }; t(18){ "a<&\"é>".encode("US-ASCII", xml: :text) }; t(19){ "a<&\"é>".encode("UTF-8", xml: :attr) }; t(20){ "a\r\nb\rc\n".encode(universal_newline: true) }; t(21){ "a\nb".encode(crlf_newline: true) }; t(22){ "a\nb".encode(cr_newline: true) }
t(23){ "\xE9\x80".dup.force_encoding("Windows-1252").encode("UTF-8") }; t(24){ "\x81".dup.force_encoding("Windows-1252").encode("UTF-8") }; t(25){ "\x81".dup.force_encoding("Windows-1252").encode("UTF-8", undef: :replace) }; t(26){ "h\0i\0".dup.force_encoding("UTF-16LE").encode("UTF-8") }; t(27){ "\xFF\xFEh\0".dup.force_encoding("UTF-16").encode("UTF-8") }; t(28){ "h\0i".dup.force_encoding("UTF-16LE").encode("UTF-8") }; t(29){ "\x00\xD8a\0".dup.force_encoding("UTF-16LE").encode("UTF-8") }
t(30){ "é".encode("UTF-16LE").size }; t(31){ "é".encode("UTF-16LE").valid_encoding? }; t(32){ "éa".encode("UTF-16LE").chars.size }; t(33){ "éa".encode("UTF-16LE").codepoints }; t(34){ "éa".encode("UTF-16LE").ord }; t(35){ "éa".encode("UTF-16LE")[0] }; t(36){ "éa".encode("UTF-16LE").reverse }; t(37){ "a".encode("UTF-16LE")+"b" }; t(38){ "a".encode("UTF-16LE")=="a" }; t(39){ "éa".encode("UTF-16LE").inspect }; t(40){ "é".encode("Windows-1252").inspect }; t(41){ "éa".encode("Windows-1252").upcase }; t(42){ "é".encode("Windows-1252").encode("UTF-16LE").encode("UTF-8") }
t(43){ "é".encode("nope") }; t(44){ "é".encode("UTF-8","nope") }; t(45){ "\xE9".encode("UTF-8","ISO-8859-1") }; t(46){ "\xE9".encode("UTF-8","Windows-1252") }; t(47){ "\xE9a".encode("UTF-16LE","Windows-1252") }; t(48){ "é".encode("UTF-8","UTF-8") }; t(49){ "\xE9".encode("UTF-8","UTF-8",invalid: :replace) }; t(50){ "\xE9".encode("UTF-16LE", invalid: :replace) }; t(51){ "\xE9".encode("UTF-16LE") }; t(52){ "a".encode("UTF-7") }; t(53){ "é".encode(Encoding::UTF_16LE) }; t(54){ "é".unicode_normalize(:nfd).encode("UTF-16BE") }; t(55){ x=+"é"; x.encode!("UTF-16LE"); x }; t(56){ "é".encode("UTF-8", undef: :bad) }; t(57){ "é".encode("US-ASCII", invalid: :replace) }; t(58){ "é".b.encode("UTF-16LE") }; t(59){ "é".b.encode("Windows-1252", undef: :replace) }; t(60){ "a\u0301".encode("Windows-1252") }
t(61){ begin; "a日b".encode("ISO-8859-1"); rescue => e; [e.error_char, e.source_encoding_name, e.destination_encoding_name, e.source_encoding, e.destination_encoding]; end }; t(62){ begin; "ab\xFFc".encode("UTF-16LE"); rescue => e; [e.error_bytes, e.readagain_bytes, e.source_encoding_name, e.incomplete_input?]; end }
 t(65){ "é".encode("UTF-16LE").to_s.bytesize }; t(66){ "x=1".encode("UTF-16LE").split("=".encode("UTF-16LE")) }; t(67){ "é".encode("IBM437") }; t(68){ "é".encode("macRoman") }; t(69){ "é".encode("ASCII-8BIT") }; t(70){ "abc".encode("UTF-16LE").each_char.map(&:bytes) }; t(71){ "é".encode("EUC-KR") }; t(73){ "한".encode("EUC-KR") }; t(74){ "中".encode("GBK") }; t(75){ "中".encode("Big5") }
#==#
def t(b,enc,to="UTF-8",**o); s=b.dup.force_encoding(enc); r=begin; s.encode(to,**o); rescue => e; [e.class.to_s.split("::").last,e.message, (e.error_bytes rescue nil),(e.readagain_bytes rescue nil),(e.incomplete_input? rescue nil)]; end; puts "#{b.inspect} #{enc} #{o}: #{r.inspect}"; end
{"UTF-16BE"=>["\xD8\x00\x00a","\xDC\x00\x00a","\xD8","\xD8\x00","\xD8\x00\xDC","\x00"],"UTF-16LE"=>["\x00\xD8a\x00","\x00\xDCa\x00","\x00\xD8","\x00\xD8\x00","a"],"UTF-32LE"=>["\x00\xD8\x00\x00a\0\0\0","\x00\x00\x11\x00a\0\0\0","a\0\0\1b\0\0\0","a\0"],"UTF-32BE"=>["\x00\x00\xD8\x00\0\0\0a","\x00\x11\x00\x00\0\0\0a","\1\0\0a\0\0\0b","\0\0"],"UTF-16"=>["\xFF\xFEa\0","\0a","\xFE\xFF\0a","\xFF","\xFE\xFF\xD8\0\0a"],"UTF-32"=>["\xFF\xFE\0\0a\0\0\0","\0\0\xFE\xFF\0\0\0a","a\0\0\0"],"Shift_JIS"=>["\x93 a","\x93","\xFDa","\x85\x40","\xA0","\x81\xAD"],"EUC-JP"=>["\x8F\xA1a","\xB0a","\x8E\xE0","\xA9\xA1","\x8F\xA1\xA1","\xFF"],"GBK"=>["\x80","\xFF","\x81\x20","\xA1\x40"],"EUC-KR"=>["\xC9\xA1","\x80"],"Big5"=>["\xA1 "],"UTF-8"=>["\xE3\x81a","\xE3a","\xFFa","\xED\xA0\x80","\xF0\x9F","\xC0\x80"],"Windows-1252"=>["\x81a"],"US-ASCII"=>["a\x80b"]}.each{|e,l| l.each{|b| t(b.b,e, e=="UTF-8" ? "UTF-16LE" : "UTF-8"); t(b.b,e,e=="UTF-8" ? "UTF-16LE" : "UTF-8",invalid: :replace,undef: :replace) }}
%i[universal crlf cr lf].each{|n| p [n,"a\r\nb\rc\nd".encode(newline: n)]}
p "a\r\nb\rc\n".encode(lf_newline: true) rescue p $!
p "a\n".encode("UTF-16LE",crlf_newline: true).bytes
["nl","x"].each{|x| p((("a".encode(newline: x.to_sym)) rescue $!)); p((("a".encode(xml: x.to_sym)) rescue $!)) }
p(("a".encode("UTF-8",invalid: :foo) rescue $!), ("é".encode("US-ASCII",undef: nil) rescue $!))
p(("é".encode("US-ASCII",fallback: {}) rescue $!), ("é".encode("US-ASCII",fallback: ->(c){nil}) rescue $!),("é".encode("US-ASCII",fallback: ->(c){5}) rescue $!),("é".encode("US-ASCII",fallback: ->(c){"ü"}) rescue $!),("é".encode("US-ASCII",fallback: "".method(:+)) rescue $!))
p(("é".encode("US-ASCII",undef: :replace, replace: "ü") rescue $!),("é".encode("US-ASCII",undef: :replace, replace: "") rescue $!),("é".encode("US-ASCII",undef: :replace, replace: 5) rescue $!))
p "é".encode("ISO-8859-1").encode("KOI8-R") rescue p $!
p "\x81".dup.force_encoding("Windows-1252").encode("KOI8-R") rescue p $!
p "é".encode("UTF-16LE").encode("US-ASCII") rescue p $!
p "é".encode("US-ASCII", xml: :attr), "é\"<".encode("UTF-16LE", xml: :attr).bytes
p "é".encode("US-ASCII", "UTF-8", undef: :replace), "\xE9x".encode("UTF-8", "ISO-8859-1").encoding
p "\xE9".b.encode("UTF-8", "ISO-8859-1"), "é\xFF".encode("UTF-8", "UTF-8") , "é\xFF".encode("UTF-8", invalid: :replace), "é\xFF".encode(invalid: :replace, replace: "*")
p "é".encode("utf-16le", nil) rescue p $!
p "é".encode(nil) rescue p $!
p "é".encode(5) rescue p $!
p "é".force_encoding("UTF-16LE").to_i rescue p $!
p "é".frozen?, "é".freeze.encode!("UTF-16LE") rescue p $!
p "x".encode("ISO-8859-1").encoding, "x".encode("UTF-16").encoding, "x".b.encode("Shift_JIS").encoding
p ("é".encode("US-ASCII") rescue [$!.error_char, $!.source_encoding, $!.destination_encoding, $!.source_encoding_name])
p ("é".encode("ISO-8859-1").encode("KOI8-R") rescue [$!.error_char, $!.source_encoding, $!.destination_encoding, $!.source_encoding_name])
#==#
require "tmpdir"
D = Dir.mktmpdir
def t(n); r = begin; yield; rescue Exception => e; "#{e.class}: #{e.message}"; end; puts "#{n}: #{r.inspect}"; end
u="é1".encode("UTF-16LE"); j="日本a".encode("Shift_JIS"); w="ÉcoleŒ".encode("Windows-1252"); k="Привет".encode("KOI8-R"); a="ab".encode("UTF-16LE")
t(1){ u+u }; t(2){ u+"" }; t(3){ ""+u }; t(4){ "x"+u }; t(5){ "#{u}#{u}".encoding }; t(6){ "x#{u}" }; t(7){ u*2 }; t(8){ u==u.dup }; t(9){ u.hash==u.dup.hash }; t(10){ {u=>1}[u.dup] }; t(11){ a=="ab" }; t(12){ "a\0b\0"==a }; t(13){ a=="a\0b\0" }; t(14){ a.eql?("a\0b\0") }; t(15){ {a=>1}["a\0b\0"] }; t(16){ a<=>"ab" }; t(17){ [u,a].join }; t(18){ [u,"é"].join }; t(19){ ["a","b"].join("-".encode("UTF-16LE")) }
t(20){ x=u.dup; x<<"é".encode("UTF-16LE"); x }; t(21){ x=u.dup; x<<"b"; x }; t(22){ x=u.dup; x<<233; x }; t(23){ x=u.dup; x.concat(u,u); x.size }; t(24){ x=a.dup; x[0]="é".encode("UTF-16LE"); x }; t(25){ a.sub("a".encode("UTF-16LE"),"c".encode("UTF-16LE")) }; t(26){ a.index("b".encode("UTF-16LE")) }; t(27){ a.include?("b".encode("UTF-16LE")) }; t(28){ a.start_with?("a".encode("UTF-16LE")) }; t(29){ a.each_char.to_a }; t(30){ r=[]; a.each_char{|c| r<<c}; r }; t(31){ a.upcase! && a }; t(32){ a.insert(1,"z".encode("UTF-16LE")) }; t(33){ a.slice!(0) }; t(34){ a }
t(40){ j.size }; t(41){ j.chars }; t(42){ j.reverse }; t(43){ j[0] }; t(44){ j[-1] }; t(45){ j+"x" }; t(46){ j+"é" }; t(47){ j.index("a") }; t(48){ j=~/a/ }; t(49){ j.sub("a","b") }; t(50){ j.sub(/a/,"b") }; t(51){ j.upcase }; t(52){ j.encode("UTF-8") }; t(53){ j.encode("EUC-JP") }; t(54){ j.gsub(/./){|m| m.upcase} }; t(55){ j.split("") }; t(56){ j.scan(/./) }; t(57){ j.ljust(6,"*") }; t(58){ j.tr("a","b") }; t(59){ j.count("a") }; t(60){ j.succ }; t(61){ j.inspect }; t(62){ j.casecmp("x") }; t(63){ j.delete("a") }
t(70){ w.size }; t(71){ w.downcase }; t(72){ w.swapcase }; t(73){ w.capitalize }; t(74){ k.downcase }; t(75){ w.encode("UTF-8") }; t(76){ k.encode("UTF-8") }; t(77){ k[0].encode("UTF-8") }; t(78){ w=~/c/ }; t(79){ w+"é" }; t(80){ w.casecmp?("école".encode("Windows-1252")) }; t(81){ w.index("o") }; t(82){ w.tr("c","k") }; t(83){ w.unicode_normalize }; t(84){ w.force_encoding("UTF-8").valid_encoding? }
t(90){ Marshal.load(Marshal.dump(j)) }; t(91){ Marshal.load(Marshal.dump(j)).encoding }; t(92){ Marshal.dump(u) }; t(93){ "x".dup.force_encoding("EUC-JP").encoding }; t(96){ 0x3042.chr("UTF-16LE") }; t(97){ 233.chr("ISO-8859-1") }; t(98){ 233.chr("Windows-1252") }; t(99){ 0x93fa.chr("Shift_JIS") }; t(101){ "é".encode("UTF-16").size }; t(102){ u.unpack("C*") }; t(103){ [u].pack("a*") }; t(104){ u.to_s.equal?(u) }; t(105){ u.freeze.encode("UTF-8") }; t(106){ Encoding.compatible?(u,"a") }; t(107){ j.to_i }; t(108){ "12".encode("Shift_JIS").to_i }; t(109){ u.center(6," ".encode("UTF-16LE")) }; t(110){ u.each_line.to_a }; t(111){ "a\nb".encode("UTF-16LE").lines }; t(112){ "a\nb\n".encode("UTF-16LE").chomp }; t(113){ " a ".encode("UTF-16LE").strip }; t(114){ "a,b".encode("UTF-16LE").partition(",".encode("UTF-16LE")) }; t(115){ "ab".encode("UTF-16LE").delete("a".encode("UTF-16LE")) }; t(116){ "ab".encode("UTF-16LE").tr("a".encode("UTF-16LE"),"c".encode("UTF-16LE")) }; t(117){ "ab".encode("UTF-16LE").count("a".encode("UTF-16LE")) }; t(118){ "ab".encode("UTF-16LE").squeeze }
require "json"; t(120){ JSON.generate(j) }; t(121){ JSON.generate(u) }
require "stringio"; t(122){ s=StringIO.new(j); s.read.encoding }
File.write(File.join(D,"t.bin"), "é\n".encode("ISO-8859-1")); t(130){ File.read(File.join(D,"t.bin"), encoding: "ISO-8859-1:UTF-8") }; t(131){ File.read(File.join(D,"t.bin"), encoding: "Windows-1252") }; t(132){ File.open(File.join(D,"t.bin"),"r:Windows-1252:UTF-8"){|f| f.gets} }; t(133){ File.open(File.join(D,"t.bin"),"w:UTF-16LE"){|f| f.write "é"}; File.binread(File.join(D,"t.bin")) }; t(134){ File.read(File.join(D,"t.bin"),mode:"rb",encoding:"UTF-16LE:UTF-8") }; t(135){ File.open(File.join(D,"t.bin"),"w:Shift_JIS"){|f| f.puts "日本"}; File.binread(File.join(D,"t.bin")) }; t(136){ File.foreach(File.join(D,"t.bin"),encoding:"Shift_JIS:UTF-8").to_a }; t(137){ File.write(File.join(D,"t.bin"),"é",encoding:"Windows-1252"); File.binread(File.join(D,"t.bin")) }; t(138){ File.open(File.join(D,"t.bin"),"r:Windows-1252"){|f| [f.external_encoding,f.internal_encoding,f.read] } }

Dir.children(D).each { |f| File.delete(File.join(D, f)) }; Dir.rmdir(D)
#==#
require "tmpdir"
D = Dir.mktmpdir
def t(n); r = begin; yield; rescue Exception => e; "#{e.class}: #{e.message}"; end; puts "#{n}: #{r.inspect}"; end
u="a\r\nbé\nc".encode("UTF-16LE"); File.binwrite(File.join(D,"t2.bin"),u)
t(1){ File.foreach(File.join(D,"t2.bin"),encoding:"UTF-16LE:UTF-8",mode:"rb").to_a }; t(2){ File.readlines(File.join(D,"t2.bin"),encoding:"UTF-16LE:UTF-8",mode:"rb",chomp:true) }; t(3){ File.open(File.join(D,"t2.bin"),"rb:UTF-16LE"){|f| [f.gets,f.getc,f.getc,f.readchar] } }; t(4){ File.read(File.join(D,"t2.bin"),encoding:"UTF-16LE") }; t(5){ File.open(File.join(D,"t2.bin"),"rb:UTF-16LE:UTF-8"){|f| f.each_char.to_a} }
File.binwrite(File.join(D,"t2.bin"),"日本\n語".encode("EUC-JP")); t(6){ File.open(File.join(D,"t2.bin"),"r:EUC-JP"){|f| [f.getc,f.gets,f.read]} }; t(7){ File.open(File.join(D,"t2.bin"),"r:EUC-JP:UTF-8"){|f| f.each_line.to_a} }
t(8){ File.open(File.join(D,"t2.bin"),"w:US-ASCII"){|f| f.write "é"} }; t(9){ File.open(File.join(D,"t2.bin"),"w:UTF-8"){|f| f.write "\xff".b} }; t(10){ File.open(File.join(D,"t2.bin"),"wb"){|f| f.write "é\xff", "x".encode("UTF-16LE")}; File.binread(File.join(D,"t2.bin")) }; t(11){ File.open(File.join(D,"t2.bin"),"w:ISO-8859-1"){|f| f.puts "é",["ü",1]; f.print "a","é"; f<<"ö"<<1; f.printf("%s","ä")}; File.binread(File.join(D,"t2.bin")) }; t(12){ File.open(File.join(D,"t2.bin"),"w",external_encoding:"UTF-16BE"){|f| f.puts "é"}; File.binread(File.join(D,"t2.bin")) }
t(13){ [1,[2,"é"],nil,:a].join("-") }; t(14){ ["a".b,"é"].join }; t(15){ ["\xff".b,"é"].join }; t(16){ ["\xff","é"].join(",").valid_encoding? }; t(19){ ["a".b].join.encoding }; t(20){ ["a".b,"b"].join.encoding }; t(22){ ["a"].join("é".b).encoding }; t(23){ "#{"a".b}".encoding }; t(24){ "#{"a".b}#{"b"}".encoding }; t(25){ "x#{"\xff".b}".encoding }; t(26){ "é#{"\xff".b}" }; t(27){ [Object.new.class, 1.5].join }; t(28){ ["a".encode("Shift_JIS"),"b"].join.encoding }
t(30){ 0x3042.chr("UTF-16LE").bytes }; t(31){ 300.chr("Windows-1252") }; t(32){ 0x93.chr("Shift_JIS") }; t(33){ 0x9320.chr("Shift_JIS") }; t(34){ 0xD800.chr("UTF-16LE") }; t(35){ -1.chr("UTF-8") }; t(36){ 0x110000.chr("UTF-8") }; t(37){ 65.chr("EUC-JP").encoding }; t(38){ 233.chr(Encoding::UTF_8) }; t(39){ 0x123456789.chr("UTF-8") }; t(40){ 256.chr("US-ASCII") }; t(41){ 300.chr(Encoding::ASCII_8BIT) }
t(50){ "a;é\n".encode("ISO-8859-1").encode("UTF-8").split(";") }; t(51){ "é".encode("UTF-8", "Windows-1252") }; t(52){ "caf\xe9".dup.force_encoding("ISO-8859-1").encode("UTF-8").upcase }; t(53){ s=+"caf\xe9"; s.encode!("UTF-8","ISO-8859-1"); s }; t(54){ "é".encode("ASCII", "UTF-8", invalid: :replace, undef: :replace, replace: "") }; t(55){ "a\u00a0b".encode("US-ASCII", fallback: {"\u00a0"=>" "}) }; t(56){ "é<".encode(xml: :text) }; t(57){ "é".encode("UTF-16LE").encode("UTF-16BE").bytes }; t(58){ "\xEF\xBB\xBFa".encode("UTF-16LE").bytes }
t(60){ :"é".to_proc; "é".to_sym.encoding }; t(61){ x="é".encode("UTF-16LE"); [x.slice(0,1),x.byteslice(0,2),x.getbyte(0)] }; t(62){ "é".encode("UTF-16LE").unicode_normalize(:nfd).size }; t(63){ "ab".encode("UTF-16LE")[1..] }; t(64){ "ab cd".encode("UTF-16LE").split }; t(65){ "é".encode("UTF-16LE").scrub }; t(66){ "a\x00\xD8".b.force_encoding("UTF-16LE").scrub }; t(67){ "a".encode("UTF-16LE")*3 }; t(68){ "abc".encode("UTF-32BE").size }

Dir.children(D).each { |f| File.delete(File.join(D, f)) }; Dir.rmdir(D)
#==#
p("é#{"\xff".b}") rescue p $!
x="\xff".b
p("é#{x}") rescue p $!
p("é#{x.dup}x") rescue p $!
p "ab#{1}".encoding, "#{x}".encoding, "#{"a".b}b".encoding,"b#{"a".b}".encoding, "#{1.to_s}a".encoding, "#{"a".b}#{1}".encoding, "#{1}#{"a".b}".encoding
y="a".b
p "#{y}".encoding, [y].join.encoding, [y,y].join("").encoding, "#{y}#{y}".encoding
#==#
def r; r; end
begin; begin; raise "in"; rescue; raise TypeError, "out"; end; rescue => e; puts e.full_message(highlight: false), e.full_message(highlight: true), e.full_message(highlight: false, order: :bottom); end
x = RuntimeError.new("never raised"); begin; raise "y", cause: x; rescue => e; puts e.full_message(highlight: false); end
begin; r; rescue SystemStackError => e; m = e.full_message(highlight: false).lines; p e.message, m.size, m[9][/levels/]; end
#==#
def f
  eval("\n[__FILE__, __LINE__, __method__, caller(0)]")
end
p f
p binding.eval("caller(0)", "b.rb", 7), instance_eval("caller(0)"), Object.class_eval("caller(0)", "c.rb"), Object.instance_eval("caller(0)", "d.rb", 3)
eval("def q; raise 'z'; end; PR = proc { raise 'y' }", nil, "e.rb", 40)
begin; q; rescue => e; p e.backtrace; end
begin; PR.call; rescue => e; p e.backtrace; end
p method(:q).source_location, PR.source_location
eval("class EvK; def k = __FILE__; end", nil, "k.rb"); p EvK.new.k
p eval("__dir__", nil, "/a/b.rb"), eval("__dir__")
#==#
def kw(a:); end
class Ar; def initialize(a); end; def self.s(x); end; def m(x) = x; define_method(:dm) { |x| x }; end
begin; kw; rescue ArgumentError => e; p e.backtrace; end
begin; Ar.new; rescue ArgumentError => e; p e.backtrace; end
begin; Ar.s; rescue ArgumentError => e; p e.backtrace; end
begin; Ar.new(1).m; rescue ArgumentError => e; p e.backtrace; end
begin; Ar.new(1).dm; rescue ArgumentError => e; p e.backtrace; end
begin; ->(z) { z }.call; rescue ArgumentError => e; p e.backtrace; end
begin; zork; rescue NameError => e; p e.backtrace; end
begin
  case 5
  in String then 1
  end
rescue NoMatchingPatternError => e; p e.backtrace; end
#==#
def t; r = yield; p [r.class, r.message, r.signo, r.signm]; rescue Exception => e; p [e.class, e.message]; end
t { SignalException.new("INT") }
t { SignalException.new("SIGTERM") }
t { SignalException.new(:HUP) }
t { SignalException.new(15) }
t { SignalException.new(15, "foo") }
t { SignalException.new("INT", "x") }
t { SignalException.new("BOGUS") }
t { SignalException.new(0) }
t { SignalException.new }
t { SignalException.new(nil) }
t { Interrupt.new }
t { Interrupt.new("q") }
t { Interrupt.new("q", 2) }
class MyI < Interrupt; end
t { MyI.new }
class MyS < SignalException; def initialize; super("QUIT"); end; end
t { MyS.new }
t { SignalException.exception("INT") }
begin; raise Interrupt; rescue Interrupt => e; p e.signo, e.message; end
begin; raise SignalException, "TERM"; rescue SignalException => e; p e.signo, e.message; end
begin; raise SignalException; rescue ArgumentError => e; p e.message; end
#==#
class H
  def s1; if block_given?; begin; return yield(self); ensure; 1; end; end; self; end
  def s2; if block_given?; begin; return yield(self); ensure; fin; end; end; self; end
  def s3; begin; return 7; ensure; fin; end; self; end
  def s4; begin; return 7; rescue; fin; end; self; end
  def s5; begin; return 7; ensure; [1].each { |x| x }; end; self; end
  def s6; begin; return 7; ensure; puts "e"; end; self; end
  def s7; begin; return 7; ensure; begin; 1; rescue; end; end; self; end
  def s8; begin; return 7; ensure; fin2(3); end; self; end
  def fin = @a = false
  def fin2(x); return x; end
end
h = H.new
p h.s1 { 7 }, h.s2 { 7 }, h.s3, h.s4, h.s5, h.s6, h.s7, h.s8
def w; [1].each { begin; break; ensure; "#{1}".then { 2 }; end }; 9; end
p w
p [1,2].map { |x| begin; next x * 2; ensure; x.then { 5 }; end }
def t; yield; ensure; z(1); end
def z(q) = q
p(t { 4 })
p catch(:a) { begin; throw :a, 3; ensure; z(1); end }
def x1; begin; raise "a"; ensure; (raise "b" rescue 1); end; end
begin; x1; rescue => e; p e.message, e.cause, e.backtrace.size; end
def x2; begin; return 1; ensure; return 2; end; end; p x2
def x3; begin; raise "q"; ensure; return 2; end; end; p x3
def x4; [1,2].each { |x| begin; return x; ensure; [3].each { |y| y }; z(1); end }; end; p x4
def x5; while true; begin; break; ensure; z(1); end; end; :ok; end; p x5
def x6; i = 0; while i < 3; i += 1; begin; next; ensure; z(1); end; end; i; end; p x6
def x7; begin; raise "q"; ensure; begin; z(1); raise "in"; rescue => e; e.message; end; end; end; begin; x7; rescue => e; p e.message; end
def x8; begin; 5; ensure; z(6); end; end; p x8
begin; begin; raise "one"; ensure; raise "two"; end; rescue => e; p e.message, e.cause&.message; end
x = begin; Integer("z"); rescue; z(0); 8; ensure; z(9); end; p x
#==#
if false; begin; h = 1; rescue; end; end; p h
def f; if false; begin; h = 1; rescue; end; end; h; end; p f
begin; raise; h2=1; rescue; end; p h2
if false; begin; rescue => e; end; end; p e
p [1,2].map { |v| begin; raise if v==1; q = v; rescue; end; q }
def g; begin; a = 1; raise; b = 2; rescue => e; end; [a,b,e.class]; end; p g
def m = 9
def k; begin; x = m; m = 3; raise; rescue; end; [x, m]; end; p k
def n; begin; raise; c = 2; rescue; c; ensure; d = [c]; p d; end; end; p n
class LC; begin; raise; zz = 1; rescue; end; W = zz || "w"; p W; end
p((begin; raise; s = 1; rescue; s; end))
def a; if false; r = 2; end; [1].each { r = 5 }; r; end; p a
def b; r = 2 if false; [1].each { [2].each { r = 6 } }; r; end; p b
if false; t = 1; end
[1].each { t = 7 }; p t
def c; case 1; when 2; u = 1; end; 3.times { |i| u = i }; u; end; p c
def d; begin; raise; v = 1; rescue; end; l = -> { v = 8 }; l.(); v; end; p d
def e; while false; w = 1; end; [1].each { w = 9 }; w; end; p e
def f2; if true; y = 4; end; [1].each { y += 1 }; y; end; p f2
#==#
x = "q"
p(/\b#{x}\b/, /\b#{x}\b/.source, "a q" =~ /\b#{x}\b/, /\\#{x}/ =~ "\\q", /\n#{x}\t\s\d\x41\u0041\0/.source, /#{x}\.\*/ =~ "q.*", /[\[\]]#{x}/ =~ "]q")
r = [/a\/b/, %r{a\/b}, Regexp.new("a/b"), %r!a\!b!, /a\
b/, /\é/, %r<a\<b\>>]
r.each { |x| p x, x.source, x.to_s }
p(/\#{x}\/#{"/"}\//, /#{/a\/b/}\#/, Regexp.union("a/b", /c\/d/))
#==#
def t; p yield; rescue NoMethodError => e; puts e.message.gsub(/0x\h+/, "XX"); end
M1 = Module.new do
  module_function
  def []=(k, v); (@h ||= {})[k] = v; end
  def [](k) = @h[k]
  def foo = 3
end
t { M1.foo }
t { M1[1] = 2; M1[1] }
M2 = Module.new { def a = 1; module_function; def b = 2; module_function :a }
t { [M2.a, M2.b, M2.private_instance_methods(false).sort] }
C1 = Class.new { def pub = priv; private; def priv = 7; public; def q = 1; protected; def w = 2; private attr_reader(:z); define_method(:dm) { 1 } }
t { C1.new.pub }
t { C1.new.priv }
t { C1.new.w }
t { [C1.public_instance_methods(false).sort, C1.private_instance_methods(false).sort, C1.protected_instance_methods(false)] }
class C2; end
C2.class_eval { private; def s = 1 }
t { C2.new.s }
C2.class_eval { def s2 = 1 }
t { C2.new.s2 }
S1 = Struct.new(:a) { private; def hid = 1 }
t { S1.new(1).hid }
class C4; private; [1].each { def n = 1; }; attr_accessor :at; end
t { C4.new.n }
t { C4.new.at }
class C5; private; define_method(:dd) { 1 }; end
t { C5.new.dd }
module M9; def self.x = 1; def zed = 2; end; M9.send(:module_function, :zed); p M9.zed
#==#
t = {}; 256.times { |i| t[-i.chr] = -("%%%02X" % i) }
s = "é~".dup.force_encoding(Encoding::ASCII_8BIT)
p s.gsub(/[^*\-.0-9A-Z_a-z]/n, t), t[s[0]], s.gsub(/[^a]/n) { |m| t[m] || m.encoding.to_s }
m = Module.new
module Sch; class << self; Foo = 1; def f = Foo; end; Bar = 2; end
p Sch.constants, Sch.f, (Sch::Foo rescue $!.class), Sch.singleton_class.constants(false), Sch.singleton_class::Foo
x = "a\xff".dup; p x.scrub!, x, x.scrub!("?")
class Ins; def inspect = "INS"; end
begin; case Ins.new; in 5 then 1; end; rescue NoMatchingPatternError => e; p e.message; end
begin; {a: Ins.new} => {a: 5}; rescue NoMatchingPatternError => e; p e.message; end
begin; {a: Ins.new} => {b: 5}; rescue NoMatchingPatternError => e; p e.message; end
p "a%".gsub("%", "%" => "\xC3".b), "a%".gsub("%", "%" => "\xC3".b).encoding
x = +"%%"; x.gsub!("%", "%" => "\xC3".b); p x, x.encoding
p "é%".b.gsub("%") { |m| m.encoding.to_s }, "é".b.sub("x", "y").encoding
def t; yield; rescue NoMatchingPatternError => e; p e.message; end
t { case "x"; in 1 then 1; in 2 then 2; end }
t { case "x"; in 1 then 1; end }
t { case [1, "a"]; in 1 then 1; in 2 then 2; end }
t { case nil; in 1 then 1; in 2 then 2; end }
#==#
require "uri"
def t; p yield; rescue Exception => e; puts "#{e.class}: #{e.message}"; end
%w[http://a/b?c#d https://u:p@h:8443/x ftp://f/a;type=i mailto:a@b.c?subject=x ldap://l/dc=x?a?sub urn:x:y file:///etc/p //h/p ../x ws://h/c wss://h http://[::1]:80/x HTTP://Ex.COM/%7Efoo].each { |s| t { u = URI.parse(s); [u.class, u.scheme, u.userinfo, u.host, u.hostname, u.port, u.path, u.opaque, u.query, u.fragment, u.to_s, u.normalize.to_s] } }
t { URI.parse("http://a b/") }
t { URI.parse("http://a/b c") }
t { URI("http://foo/%zz") }
t { URI("http://a:xx/") }
t { URI.join("http://a/b/c/d;p?q", "../g").to_s }
t { ["g:h", "g", "./g", "g/", "/g", "//g", "?y", "g?y", "#s", ";x", "", ".", "..", "../../../g", "g;x=1/../y"].map { |r| URI.join("http://a/b/c/d;p?q", r).to_s } }
t { URI.encode_www_form([["a", "1 2"], ["b", nil], ["c", ["x", "y"]], [:d, "é~*-._"]]) }
t { URI.encode_www_form("a" => 1, "b" => [2, 3]) }
t { URI.decode_www_form("a=1&b=%C3%A9+x&c&d=") }
t { URI.encode_www_form_component("a b&é/~*") }
t { URI.encode_uri_component("a b&é/~*") }
t { URI.decode_uri_component("a%20b+c") }
t { URI.decode_www_form_component("%zz") }
t { URI.extract("see http://a.b/c and mailto:x@y.z ok", ["http"]) }
t { URI.split("http://u@h:1/p?q#f") }
t { URI::HTTP.build(host: "h", path: "/p", query: "q=1").to_s }
t { URI::HTTP.build(host: "h", path: "p") }
t { URI("http://h/p").request_uri + URI("http://h?x").request_uri + URI("http://h").path.inspect }
t { u = URI("http://h/p"); u.host = "é"; u }
t { u = URI("http://h/p"); u.path = "/q"; u.query = "a=b"; u.scheme = "https"; u.port = 1; u.to_s }
t { URI("http://a/") == URI("http://a/") && URI("http://a/").eql?(URI("http://a/")) && { URI("http://a/") => 1 }[URI("http://a/")] }
t { URI("http://a/b/c").route_to("http://a/b/d/e").to_s }
t { URI("http://a/b") + "c" }
t { URI("http://a/b").inspect }
t { URI.scheme_list.keys.sort }
t { URI("http://a/b").select(:host, :port) }
t { URI::DEFAULT_PARSER.class }
t { URI::RFC2396_PARSER.escape("a b[é]") }
t { URI::RFC2396_PARSER.unescape("a%20b") }
t { URI::MailTo.build(["a@b.c", ["subject=hi"]]).to_s }
t { case URI("http://h:8/p"); in {host:, port:} then [host, port]; end } 
t { "http://x/y z" =~ URI::DEFAULT_PARSER.make_regexp }
t { URI("http://u:p@h/").user + URI("http://u:p@h/").password }
t { URI.parse(nil) }
t { URI(3) }
t { URI("http://h/a").absolute? && URI("a").relative? && URI("http://h/a").hierarchical? }
t { URI("http://h/a").dup.tap { |x| x.path = "/z" }.to_s }
t { URI("x:y").opaque }
t { URI.for("http", nil, "h", nil, nil, "/p", nil, nil, nil).to_s }
