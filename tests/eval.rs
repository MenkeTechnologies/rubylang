//! End-to-end evaluation tests: parse → compile → run on fusevm, asserting the
//! `inspect` form of the last expression. These exercise the whole pipeline (no
//! mocking), so a regression in the lexer, parser, compiler, host, or fusevm
//! lowering surfaces here.

use rubylang::eval_to_string as ev;

/// Assert that `src` evaluates to `expected` (its inspect form).
fn eq(src: &str, expected: &str) {
    match ev(src) {
        Ok(got) => assert_eq!(got, expected, "for source: {src}"),
        Err(e) => panic!("eval error for `{src}`: {e}"),
    }
}

/// Assert that `src` raises `class` with exactly `message`.
///
/// This replaces `assert!(ev(src).is_err())`, which cannot fail for the reason
/// its test is named for: it passes when the snippet fails for ANY reason, so a
/// typo in the snippet, a parse error, or the feature raising the WRONG class
/// all satisfy it — and so would deleting the feature, since a missing method
/// also raises. Both halves have to be pinned, because either alone passes on
/// the other being wrong: the class alone accepts an invented sentence, the
/// message alone accepts the wrong class carrying the right words.
fn raises(src: &str, class: &str, message: &str) {
    let probe = format!(
        "begin; {src}; rescue Exception => e; [e.class.to_s, e.message]; \
         else; :evaluated_without_raising; end"
    );
    eq(&probe, &format!("[{class:?}, {message:?}]"));
}

/// Assert that `src` is REJECTED BEFORE IT RUNS, with exactly `message`.
/// For the errors `raises` cannot see: a `begin`/`rescue` around a snippet that
/// fails to parse never runs, so a parse-time rejection has to be read off the
/// evaluator's own error rather than out of a rescue.
fn rejects(src: &str, message: &str) {
    match ev(src) {
        Ok(got) => panic!("expected `{src}` to be rejected, got {got}"),
        Err(e) => assert_eq!(e, message, "for source: {src}"),
    }
}

#[test]
fn arithmetic_and_precedence() {
    eq("1 + 2 * 3", "7");
    eq("(1 + 2) * 3", "9");
    eq("2 ** 10", "1024"); // Integer ** Integer stays Integer, not 1024.0
    eq("10 / 3", "3");
    eq("10.0 / 4", "2.5");
    eq("17 % 5", "2");
    eq("(-7).abs", "7");
    eq("-7 / 2", "-4"); // floored integer division
    eq("-7 % 3", "2"); // modulo takes the divisor's sign
}

#[test]
fn integer_pow_is_integer_but_float_pow_is_float() {
    eq("3 ** 3", "27");
    eq("2 ** 0.5", "1.4142135623730951");
}

#[test]
fn ruby_truthiness_zero_is_true() {
    // Only nil and false are falsy — 0 and "" are truthy (unlike C/shell).
    eq("0 ? :t : :f", ":t");
    eq("\"\" ? :t : :f", ":t");
    eq("nil ? :t : :f", ":f");
    eq("false ? :t : :f", ":f");
}

#[test]
fn string_interpolation_and_methods() {
    eq("\"#{2+3} cats\"", "\"5 cats\"");
    eq("\"Hello\".upcase", "\"HELLO\"");
    eq("\"a,b,c\".split(\",\").length", "3");
    eq("\"racecar\".reverse", "\"racecar\"");
    eq("\"x\" * 3", "\"xxx\"");
}

#[test]
fn arrays_and_blocks() {
    eq("[1,2,3,4].select { |n| n.even? }", "[2, 4]");
    eq("[1,2,3].map { |n| n * n }", "[1, 4, 9]");
    eq("[1,2,3,4,5].reduce(0) { |a,b| a + b }", "15");
    eq("[3,1,2].sort", "[1, 2, 3]");
    eq("[1,2,2,3,3,3].uniq", "[1, 2, 3]");
    eq("[1,[2,[3,4]]].flatten", "[1, 2, 3, 4]");
}

#[test]
fn closures_mutate_enclosing_scope() {
    // Ruby blocks capture and mutate the surrounding locals.
    eq("sum = 0; [1,2,3,4].each { |x| sum += x }; sum", "10");
}

#[test]
fn hashes() {
    eq("h = {a: 1, b: 2}; h[:c] = 3; h.keys.length", "3");
    eq("h = {a: 1, b: 2}; h[:b]", "2");
    eq("{x: 10}.merge({y: 20}).values.sum", "30");
}

#[test]
fn hash_equality_is_order_independent() {
    // Hash#== compares contents, not heap identity or insertion order.
    eq("{a: 1, b: 2} == {a: 1, b: 2}", "true");
    eq("{a: 1, b: 2} == {b: 2, a: 1}", "true");
    eq("{a: 1} == {a: 2}", "false");
    eq("{} == {}", "true");
    eq("{a: [1, 2]} == {a: [1, 2]}", "true");
    eq(
        "[\"a\", \"a\", \"b\"].tally == {\"a\" => 2, \"b\" => 1}",
        "true",
    );
}

#[test]
fn string_scan_block_and_gsub_hash() {
    // scan with a block yields each match and returns the string (self).
    eq(
        "r = []; \"a1b2c3\".scan(/[a-z]\\d/) { |m| r << m }; r",
        "[\"a1\", \"b2\", \"c3\"]",
    );
    eq("\"a1b2\".scan(/[a-z]\\d/) { |m| }", "\"a1b2\"");
    eq(
        "r = []; \"x1y2\".scan(/([a-z])(\\d)/) { |l, d| r << \"#{l}=#{d}\" }; r",
        "[\"x=1\", \"y=2\"]",
    );
    // gsub / sub with a hash maps each match through the hash (missing => empty).
    eq(
        "\"hello\".gsub(/[el]/, \"e\" => \"3\", \"l\" => \"1\")",
        "\"h311o\"",
    );
    eq("\"cat\".sub(/[aeiou]/, \"a\" => \"@\")", "\"c@t\"");
    eq("\"aXbYc\".gsub(/[A-Z]/, \"X\" => \"1\")", "\"a1bc\"");
}

#[test]
fn ranges() {
    eq("(1..5).to_a", "[1, 2, 3, 4, 5]");
    eq("(1...5).to_a", "[1, 2, 3, 4]");
    eq("(1..100).sum", "5050");
    eq("(1..10).select { |n| n % 3 == 0 }", "[3, 6, 9]");
}

#[test]
fn methods_and_recursion() {
    eq(
        "def fib(n); n < 2 ? n : fib(n-1) + fib(n-2); end; (0..10).map { |i| fib(i) }",
        "[0, 1, 1, 2, 3, 5, 8, 13, 21, 34, 55]",
    );
}

#[test]
fn early_return_from_block() {
    eq(
        "def first_even(a); a.each { |x| return x if x.even? }; nil; end; first_even([1,3,4,7])",
        "4",
    );
}

#[test]
fn yield_invokes_the_block() {
    eq(
        "def add; yield(2) + yield(3); end; add { |n| n * 10 }",
        "50",
    );
}

#[test]
fn yield_operator_spacing_matches_mri() {
    // `yield` before a tight `+`/`-` is the binary operator, not a yield arg,
    // unless a space precedes and none follows (MRI's `foo +1` command-arg rule).
    eq(r#"def m; "["+yield+"]"; end; m { "X" }"#, r#""[X]""#);
    eq(r#"def m; "[" + yield + "]"; end; m { "X" }"#, r#""[X]""#);
    eq("def m; yield+1; end; m { 5 }", "6");
    eq("def m; yield + 1; end; m { 5 }", "6");
    // Guards — unchanged behavior:
    eq("def m; yield +1; end; m { 5 }", "5"); // space-before/none-after => yield(+1); block ignores arg
    eq("def m; yield 1; end; m { |x| x }", "1");
    eq("def m; yield(1, 2); end; m { |a, b| a + b }", "3");
    eq("def m; yield; end; m { 42 }", "42");
    eq("def m; x = yield; x; end; m { 7 }", "7");
}

#[test]
fn while_with_break() {
    eq("i = 0; while true; i += 1; break if i > 5; end; i", "6");
}

#[test]
fn case_when_with_ranges() {
    eq(
        "n = 7; case n; when 1..5 then :low; when 6..10 then :high; else :other; end",
        ":high",
    );
}

#[test]
fn block_captures_lexical_scope_through_a_method() {
    // The block mutates `total`, which lives in the caller's scope, even though
    // it is invoked (via yield) from inside `repeat` — Ruby captures the frame
    // where the block is written, not where it runs.
    eq(
        "def repeat(n); i = 0; while i < n; yield i; i += 1; end; end; \
         total = 0; repeat(4) { |x| total += x }; total",
        "6",
    );
}

#[test]
fn multi_param_block_destructures_a_single_array() {
    // `|a, b|` over `[a, b]` pairs auto-splats, matching Ruby.
    eq("[[1, 10], [2, 20]].map { |k, v| k + v }", "[11, 22]");
}

#[test]
fn classes_with_initialize_attrs_and_methods() {
    eq(
        "class Point; attr_accessor :x, :y; def initialize(a, b); @x = a; @y = b; end; \
         def to_s; \"(#{@x}, #{@y})\"; end; end; \
         p = Point.new(3, 4); p.x = 10; p.to_s",
        "\"(10, 4)\"",
    );
}

#[test]
fn inheritance_and_implicit_self_dispatch() {
    eq(
        "class Animal; def speak; \"...\"; end; def describe; \"I say #{speak}\"; end; end; \
         class Dog < Animal; def speak; \"woof\"; end; end; Dog.new.describe",
        "\"I say woof\"",
    );
}

#[test]
fn method_chaining_returning_self() {
    eq(
        "class Counter; def initialize; @n = 0; end; def inc; @n += 1; self; end; \
         def value; @n; end; end; Counter.new.inc.inc.inc.value",
        "3",
    );
}

#[test]
fn exceptions_rescue_and_ensure() {
    eq(
        "begin; raise \"boom\"; rescue => e; e.message; end",
        "\"boom\"",
    );
    eq(
        "class MyError < StandardError; end; \
         begin; raise MyError, \"x\"; rescue MyError => e; e.message; end",
        "\"x\"",
    );
    // A rescue only catches matching classes; ensure always runs.
    eq(
        "r = begin; 1 / 0; rescue ZeroDivisionError; :caught; end; r",
        ":caught",
    );
}

#[test]
fn method_body_rescue_without_begin() {
    eq(
        "def safe(a, b); a / b; rescue ZeroDivisionError; -1; end; safe(6, 0)",
        "-1",
    );
}

#[test]
fn default_arguments() {
    eq(
        "def g(name = \"world\"); \"hi #{name}\"; end; g",
        "\"hi world\"",
    );
    eq(
        "def g(name = \"world\"); \"hi #{name}\"; end; g(\"ruby\")",
        "\"hi ruby\"",
    );
}

#[test]
fn parallel_assignment() {
    eq("a, b = 1, 2; a, b = b, a; [a, b]", "[2, 1]");
    eq("x, y, z = [10, 20, 30]; x + y + z", "60");
    eq("a, b = 5; [a, b]", "[5, nil]");
}

#[test]
fn super_forwards_and_extends() {
    eq(
        "class A; def initialize(n); @n = n; end; def val; @n; end; end; \
         class B < A; def initialize(n); super(n); @x = 2; end; def val; super + @x; end; end; \
         B.new(10).val",
        "12",
    );
}

#[test]
fn module_include_mixes_in_methods() {
    eq(
        "module M; def doubled; value * 2; end; end; \
         class C; include M; def initialize(v); @v = v; end; def value; @v; end; end; \
         C.new(21).doubled",
        "42",
    );
}

// Namespaced constants / nested modules. Each expected value was confirmed
// against the reference `ruby` (4.x). See BUGS.md "Namespaces" for the scheme.
#[test]
fn namespaced_constants_and_nested_modules() {
    // A constant defined inside a nested module is reachable by its qualified
    // path; the constant is stored under `A::B::X`.
    eq("module A; module B; X = 1; end; end; A::B::X", "1");
    // Three levels deep.
    eq(
        "module A; module B; module C; X = 9; end; end; end; A::B::C::X",
        "9",
    );
    // The compact form `class A::B::C` registers the class under its qualified
    // name; `Module#name` returns that path.
    eq(
        "module A; module B; end; end; class A::B::C; end; A::B::C.name",
        "\"A::B::C\"",
    );
    // `module A::B` compact-form name is likewise qualified.
    eq("module A; module B; end; end; A::B.name", "\"A::B\"");
    // `include Namespaced::Module` finds the module and mixes its methods in.
    eq(
        "module F; module M; def hi; 1; end; end; end; \
         class C; include F::M; end; C.new.hi",
        "1",
    );
    // A class inheriting a namespaced superclass (`< Foo::Base`).
    eq(
        "module F; class Base; def b; 9; end; end; end; \
         class D < F::Base; end; D.new.b",
        "9",
    );
    // A bare constant read inside a namespace resolves against the lexical
    // nesting (here `M::V`), not just the top level.
    eq("module M; V = 42; def self.read; V; end; end; M.read", "42");
    // A nested class opened inside a class body (`class Outer; class Inner`).
    eq(
        "class Outer; class Inner; def v; 7; end; end; end; Outer::Inner.new.v",
        "7",
    );
    // A namespaced class used as a value / hash key.
    eq(
        "module A; class C; end; end; h = { A::C => \"x\" }; h[A::C]",
        "\"x\"",
    );
    // `const_get` with a qualified string resolves the nested path.
    eq(
        "module A; module B; end; end; Object.const_get(\"A::B\").name",
        "\"A::B\"",
    );
    // `A.const_get(\"B\")` resolves a name relative to the receiver's namespace.
    eq("module A; X = 5; end; A.const_get(\"X\")", "5");
    // A namespaced exception class raised and rescued by its qualified name.
    eq(
        "module E; class Boom < StandardError; end; end; \
         (begin; raise E::Boom, \"x\"; rescue E::Boom => e; e.message; end)",
        "\"x\"",
    );
    // `Class < Module`: a class reference is both a Class and a Module.
    eq("String.is_a?(Module)", "true");
    // `Module.nesting` is best-effort; empty at the top level (matches MRI).
    eq("Module.nesting", "[]");
}

#[test]
fn class_methods_via_def_self() {
    eq(
        "class Factory; def self.make; new; end; def initialize; @ok = true; end; \
         def ok?; @ok; end; end; Factory.make.ok?",
        "true",
    );
}

#[test]
fn splat_parameters() {
    eq("def f(a, *rest); [a, rest]; end; f(1, 2, 3)", "[1, [2, 3]]");
    eq("def f(a, *rest); rest; end; f(1)", "[]");
}

#[test]
fn symbol_to_proc_block_pass() {
    eq("[1, 2, 3].map(&:to_s)", "[\"1\", \"2\", \"3\"]");
    eq("[1, 2, 3, 4].select(&:even?)", "[2, 4]");
}

#[test]
fn sprintf_and_string_percent() {
    eq("format(\"%05d\", 42)", "\"00042\"");
    eq("\"%-6s|\" % \"hi\"", "\"hi    |\"");
    eq("\"%+d\" % 7", "\"+7\"");
    eq("\"%.2f\" % 3.14159", "\"3.14\"");
}

#[test]
fn case_when_class_and_is_a() {
    eq(
        "case 42; when String then :s; when Integer then :i; end",
        ":i",
    );
    eq("5.is_a?(Numeric)", "true");
    eq("\"x\".is_a?(Comparable)", "true");
    eq("class B; end; class S < B; end; S.new.is_a?(B)", "true");
}

#[test]
fn enumerable_breadth() {
    eq("(1..6).partition(&:even?)", "[[2, 4, 6], [1, 3, 5]]");
    eq(
        "[1, 2, 3, 4].group_by { |n| n.even? }",
        "{false => [1, 3], true => [2, 4]}",
    );
    eq("\"aab\".chars.tally", "{\"a\" => 2, \"b\" => 1}");
    eq("[1, 2, 3].zip([4, 5, 6])", "[[1, 4], [2, 5], [3, 6]]");
    eq(
        "[1, 2, 3, 4].each_with_object([]) { |x, m| m << x * x }",
        "[1, 4, 9, 16]",
    );
    eq(
        "{ a: 1, b: 2 }.transform_values { |v| v * 10 }",
        "{a: 10, b: 20}",
    );
}

#[test]
fn shovel_operator_mutates() {
    eq("a = []; a << 1 << 2 << 3; a", "[1, 2, 3]");
    eq("s = \"ab\"; s << \"c\"; s", "\"abc\"");
    eq("1 << 4", "16");
}

#[test]
fn call_site_and_target_splat() {
    eq("def f(a, b, c); a + b + c; end; f(*[1, 2, 3])", "6");
    eq("p = [2, 3]; [1, *p, 4]", "[1, 2, 3, 4]");
    eq(
        "first, *rest = [1, 2, 3, 4]; [first, rest]",
        "[1, [2, 3, 4]]",
    );
    eq(
        "a, *mid, z = [1, 2, 3, 4, 5]; [a, mid, z]",
        "[1, [2, 3, 4], 5]",
    );
}

#[test]
fn keyword_arguments() {
    eq(
        "def g(name:, greeting: \"hi\"); \"#{greeting}, #{name}\"; end; g(name: \"Ann\")",
        "\"hi, Ann\"",
    );
    // Order-independent, with an explicit override.
    eq(
        "def g(name:, greeting: \"hi\"); \"#{greeting}, #{name}\"; end; g(greeting: \"yo\", name: \"Bob\")",
        "\"yo, Bob\"",
    );
    // Mixed positional + keyword.
    eq(
        "def f(a, b, unit: \"px\"); \"#{a + b}#{unit}\"; end; f(1, 2)",
        "\"3px\"",
    );
    eq(
        "def f(a, b, unit: \"px\"); \"#{a + b}#{unit}\"; end; f(3, 4, unit: \"em\")",
        "\"7em\"",
    );
}

#[test]
fn parenless_keyword_args() {
    // Paren-less command call carrying keyword args.
    eq(
        "def g(name:, greeting: \"hi\"); \"#{greeting}, #{name}\"; end; g name: \"Ann\"",
        "\"hi, Ann\"",
    );
    eq(
        "def g(name:, greeting: \"hi\"); \"#{greeting}, #{name}\"; end; g greeting: \"yo\", name: \"Bob\"",
        "\"yo, Bob\"",
    );
    // Mixed positional + keyword, no parens.
    eq("def f(x, k:); \"#{x}-#{k}\"; end; f 10, k: 20", "\"10-20\"");
    // `**hash` splat as a paren-less command arg.
    eq(
        "h = {x: 1, y: 2}; def m(**o); o; end; m **h",
        "{x: 1, y: 2}",
    );
    // Tight `**` is a splat here, but a spaced `**` stays exponentiation.
    eq("x = 2; y = 3; x ** y", "8");
}

#[test]
fn word_and_symbol_arrays() {
    eq(
        "%w[apple banana cherry]",
        "[\"apple\", \"banana\", \"cherry\"]",
    );
    eq("%i[a b c]", "[:a, :b, :c]");
    eq("%w(one two).reverse", "[\"two\", \"one\"]");
    eq("%w[].length", "0");
    eq("%w[a b c].map(&:upcase)", "[\"A\", \"B\", \"C\"]");
}

#[test]
fn operator_methods_and_comparable() {
    // User `+` overloading.
    eq(
        "class V; attr_reader :n; def initialize(n); @n = n; end; def +(o); V.new(@n + o.n); end; end; \
         (V.new(2) + V.new(3)).n",
        "5",
    );
    // Comparable: `<` / `>=` derived from `<=>`.
    eq(
        "class V; include Comparable; attr_reader :n; def initialize(n); @n = n; end; \
         def <=>(o); @n <=> o.n; end; end; [V.new(1) < V.new(2), V.new(3) >= V.new(3)]",
        "[true, true]",
    );
    // Sorting user objects through `<=>`.
    eq(
        "class V; include Comparable; attr_reader :n; def initialize(n); @n = n; end; \
         def <=>(o); @n <=> o.n; end; end; [V.new(3), V.new(1), V.new(2)].sort.map(&:n)",
        "[1, 2, 3]",
    );
}

#[test]
fn sort_min_max_with_block() {
    eq("[3, 1, 2].sort { |a, b| b <=> a }", "[3, 2, 1]");
    eq(
        "[\"bb\", \"a\", \"ccc\"].sort_by(&:length)",
        "[\"a\", \"bb\", \"ccc\"]",
    );
    eq("[5, 3, 8, 1].max { |a, b| a <=> b }", "8");
    eq("(1 <=> 2)", "-1");
    eq("(\"b\" <=> \"a\")", "1");
}

#[test]
fn double_splat_keyword_args() {
    // `**opts` collector.
    eq("def f(**o); o; end; f(a: 1, b: 2)", "{a: 1, b: 2}");
    // `**hash` call-site splat into explicit keyword params.
    eq("def g(a:, b:); a + b; end; h = {a: 4, b: 5}; g(**h)", "9");
    // Explicit keyword param + `**rest` collector.
    eq(
        "def m(a:, **rest); [a, rest]; end; m(a: 1, x: 2, y: 3)",
        "[1, {x: 2, y: 3}]",
    );
    // Positional + `**opts`.
    eq(
        "def d(name, **o); [name, o]; end; d(\"z\", k: 9)",
        "[\"z\", {k: 9}]",
    );
}

#[test]
fn nested_string_interpolation() {
    eq("x = 5; \"outer #{\"inner #{x}\"}\"", "\"outer inner 5\"");
    eq(
        "\"#{[1, 2].map { |n| \"n=#{n}\" }.join(\",\")}\"",
        "\"n=1,n=2\"",
    );
}

#[test]
fn block_param_and_block_given() {
    eq("def f(&b); b.call(20); end; f { |x| x + 1 }", "21");
    eq(
        "def m; block_given? ? yield : :none; end; m { :yes }",
        ":yes",
    );
    eq("def m; block_given? ? yield : :none; end; m", ":none");
    eq("def maybe(&b); b.nil?; end; maybe", "true");
}

#[test]
fn lambdas() {
    eq(
        "sq = ->(x) { x * x }; [sq.call(5), sq.(6), sq[7]]",
        "[25, 36, 49]",
    );
    eq("add = ->(a, b) { a + b }; add.call(3, 4)", "7");
    eq("g = -> { :hi }; g.call", ":hi");
    eq(
        "d = ->(n) { n * 2 }; [1, 2, 3].map { |n| d.call(n) }",
        "[2, 4, 6]",
    );
}

#[test]
fn integer_step() {
    eq(
        "acc = []; 1.step(10, 3) { |n| acc << n }; acc",
        "[1, 4, 7, 10]",
    );
    eq(
        "acc = []; 10.step(1, -3) { |n| acc << n }; acc",
        "[10, 7, 4, 1]",
    );
}

#[test]
fn escaping_closures_keep_their_scope() {
    // A lambda returned from a method keeps the method's locals alive and shared.
    eq(
        "def counter; c = 0; -> { c += 1 }; end; f = counter; f.call; f.call; f.call",
        "3",
    );
    // A lambda capturing an outer lambda's parameter.
    eq(
        "make = ->(n) { ->(x) { x + n } }; make.call(5).call(10)",
        "15",
    );
    // Each block iteration captures its own `n`.
    eq(
        "adders = (1..3).map { |n| ->(x) { x + n } }; adders.map { |f| f.call(10) }",
        "[11, 12, 13]",
    );
    // A block mutates an enclosing local; a block param stays block-local.
    eq("s = 0; [1, 2, 3].each { |x| s += x }; s", "6");
    eq("n = 99; [1, 2, 3].each { |n| n * 2 }; n", "99");
}

#[test]
fn method_breadth_batch() {
    eq("\"ab\".center(6, \"*\")", "\"**ab**\"");
    eq("\"a-b-c\".tr(\"-\", \"_\")", "\"a_b_c\"");
    eq("\"a\\nb\\nc\".lines", "[\"a\\n\", \"b\\n\", \"c\"]");
    eq("{ a: { b: 1 } }.dig(:a, :b)", "1");
    eq("[[1, [2]]].dig(0, 1, 0)", "2");
    eq("[5, 3, 8, 1].min(2)", "[1, 3]");
    eq("[5, 3, 8, 1].max(2)", "[8, 5]");
    eq("[1, 2, 3, 4, 5].first(3)", "[1, 2, 3]");
    eq("[1, 2, 3].sum { |x| x * 2 }", "12");
    eq("255.to_s(16)", "\"ff\"");
    eq("\"1010\".to_i(2)", "10");
    eq("?A", "\"A\"");
}

#[test]
fn regexp_batch() {
    // Literals, matching operators, and String regex methods.
    eq("\"Hello World\".scan(/\\w+/)", "[\"Hello\", \"World\"]");
    eq(
        "\"a1b2c3\".scan(/([a-z])(\\d)/)",
        "[[\"a\", \"1\"], [\"b\", \"2\"], [\"c\", \"3\"]]",
    );
    eq("\"a1b2\".gsub(/\\d/, \"#\")", "\"a#b#\"");
    eq("\"foo123\" =~ /\\d+/", "3");
    eq("\"abc\" =~ /\\d/", "nil");
    eq("\"a,b;c\".split(/[,;]/)", "[\"a\", \"b\", \"c\"]");
    eq("\"hello\".match?(/l+/)", "true");
    eq(
        "\"hello world\".gsub(/o/) { |m| m.upcase }",
        "\"hellO wOrld\"",
    );
    eq(
        "\"cat dog\".scan(/\\w+/).map(&:upcase)",
        "[\"CAT\", \"DOG\"]",
    );
    // Regexp object + case-equality.
    eq("/\\d+/.class", "Regexp");
    eq("/ab/.source", "\"ab\"");
    eq("/AB/i.match?(\"xabx\")", "true");
    eq(
        "case \"word\"; when /\\d/ then 1; when /[a-z]+/ then 2; end",
        "2",
    );
}

#[test]
fn matchdata_batch() {
    eq("\"hello\".match(/l(l)/).class", "MatchData");
    eq("\"hello\".match(/l(l)/)[0]", "\"ll\"");
    eq("\"hello\".match(/l(l)/)[1]", "\"l\"");
    eq("\"hello\".match(/l(l)/).pre_match", "\"he\"");
    eq("\"hello\".match(/l(l)/).post_match", "\"o\"");
    eq("\"hello\".match(/l(l)/).to_a", "[\"ll\", \"l\"]");
    eq("\"hello\".match(/l(l)/).captures", "[\"l\"]");
    eq("\"xyz\".match(/\\d/)", "nil");
    eq("/(\\d+)/.match(\"id 42\")[1]", "\"42\"");
}

#[test]
fn integer_math_batch() {
    eq("12.gcd(8)", "4");
    eq("4.lcm(6)", "12");
    eq("123.digits", "[3, 2, 1]");
    eq("100.digits(16)", "[4, 6]");
    eq("255.bit_length", "8");
    eq("256.bit_length", "9");
    eq("0.bit_length", "0");
    eq("(-1).bit_length", "0");
    eq("17.divmod(5)", "[3, 2]");
    eq("(-17).divmod(5)", "[-4, 3]");
    eq("7.fdiv(2)", "3.5");
    eq("5.pow(3, 7)", "6"); // modular exponentiation
    eq("5.pow(0, 7)", "1");
    eq("(-5).pow(3, 7)", "1");
    eq("5.clamp(1, 3)", "3");
    eq("3.between?(1, 5)", "true");
    eq("5.succ", "6");
    eq("5.pred", "4");
    eq("r = 0; 1.upto(3) { |i| r += i }; r", "6");
    eq("r = 0; 3.downto(1) { |i| r += i }; r", "6");
    eq("r = []; 1.step(10, 3) { |i| r << i }; r", "[1, 4, 7, 10]");
}

#[test]
fn string_case_batch() {
    // Case transforms.
    eq("\"Hello\".swapcase", "\"hELLO\"");
    eq("\"MixEd\".swapcase", "\"mIXeD\"");
    eq("\"hello world\".capitalize", "\"Hello world\"");
    // chomp: no arg removes one trailing separator; arg removes that suffix.
    eq("\"line\\n\".chomp", "\"line\"");
    eq("\"string\\n\\n\".chomp", "\"string\\n\"");
    eq("\"test\\r\\n\".chomp", "\"test\"");
    eq("\"hello.rb\".chomp(\".rb\")", "\"hello\"");
    eq("\"a\\n\\n\\n\".chomp(\"\")", "\"a\"");
    // chop: drop last char, "\r\n" counts as one.
    eq("\"string\".chop", "\"strin\"");
    eq("\"string\\n\".chop", "\"string\"");
    eq("\"x\\r\\n\".chop", "\"x\"");
    eq("\"\".chop", "\"\"");
    // strip family.
    eq("\"  hi  \".strip", "\"hi\"");
    eq("\"  hi  \".lstrip", "\"hi  \"");
    eq("\"  hi  \".rstrip", "\"  hi\"");
    // justify with pad.
    eq("\"5\".rjust(3, \"0\")", "\"005\"");
    eq("\"abc\".ljust(5, \".\")", "\"abc..\"");
    // delete / squeeze / count with selectors (ranges, negation, intersection).
    eq("\"aaabbb\".squeeze", "\"ab\"");
    eq("\"yellow moon\".squeeze", "\"yelow mon\"");
    eq("\"  now   is  the\".squeeze(\" \")", "\" now is the\"");
    eq("\"aaabbbccc\".squeeze(\"a-b\")", "\"abccc\"");
    eq("\"aaabbbccc\".squeeze(\"^a\")", "\"aaabc\"");
    eq("\"hello\".count(\"l\")", "2");
    eq("\"hello world\".count(\"lo\")", "5");
    eq("\"hello world\".count(\"^l\")", "8");
    eq("\"hello world\".count(\"a-y\")", "10");
    eq("\"hello\".count(\"l\", \"lo\")", "2");
    eq("\"hello world\".delete(\"l\", \"lo\")", "\"heo word\"");
    eq("\"hello\".delete(\"a-y\")", "\"\"");
}

#[test]
fn array_transform_batch() {
    // Each expected string is the `.inspect` form, byte-matched against `ruby`.
    eq("[1,[2,[3]]].flatten(1)", "[1, 2, [3]]");
    eq("[1,[2,[3,[4]]]].flatten(2)", "[1, 2, 3, [4]]");
    eq("[1,[2,[3]]].flatten", "[1, 2, 3]");
    eq("[1,nil,2,nil].compact", "[1, 2]");
    eq("[1,2,3,4,5].rotate(2)", "[3, 4, 5, 1, 2]");
    eq("[1,2,3,4].rotate", "[2, 3, 4, 1]");
    eq("[1,2,3,4].each_slice(2).to_a", "[[1, 2], [3, 4]]");
    eq("[1,2,3,4,5,6].partition(&:even?)", "[[2, 4, 6], [1, 3, 5]]");
    eq(
        "[\"a\",\"a\",\"b\",\"c\",\"c\",\"c\"].tally",
        "{\"a\" => 2, \"b\" => 1, \"c\" => 3}",
    );
    eq("[1,2,3,4,5].take(3)", "[1, 2, 3]");
    eq("[1,2,3,4,5].drop(2)", "[3, 4, 5]");
    eq("[1,2,3,4,1].take_while {|x| x < 3}", "[1, 2]");
    eq("[1,2,3,4,1].drop_while {|x| x < 3}", "[3, 4, 1]");
    eq(
        "[1,2,4,9,10,11,12,0].chunk_while {|i,j| i+1==j}.to_a",
        "[[1, 2], [4], [9, 10, 11, 12], [0]]",
    );
    eq("[1,2,3].flat_map {|x| [x,-x]}", "[1, -1, 2, -2, 3, -3]");
}

#[test]
fn array_combine_batch() {
    // zip with multiple others.
    eq("[1, 2].zip([3, 4], [5, 6])", "[[1, 3, 5], [2, 4, 6]]");
    // product: cartesian, first list slowest-varying.
    eq("[1, 2].product([3, 4])", "[[1, 3], [1, 4], [2, 3], [2, 4]]");
    eq(
        "[1, 2].product([3, 4], [5])",
        "[[1, 3, 5], [1, 4, 5], [2, 3, 5], [2, 4, 5]]",
    );
    eq("[1, 2].product", "[[1], [2]]");
    // combination(n).to_a in MRI order.
    eq("[1, 2, 3].combination(2).to_a", "[[1, 2], [1, 3], [2, 3]]");
    eq("[1, 2, 3].combination(0).to_a", "[[]]");
    eq("[1, 2, 3].combination(4).to_a", "[]");
    // permutation(n).to_a in MRI order.
    eq(
        "[1, 2, 3].permutation(2).to_a",
        "[[1, 2], [1, 3], [2, 1], [2, 3], [3, 1], [3, 2]]",
    );
    eq(
        "[1, 2, 3].permutation.to_a",
        "[[1, 2, 3], [1, 3, 2], [2, 1, 3], [2, 3, 1], [3, 1, 2], [3, 2, 1]]",
    );
    // each_with_object.
    eq(
        "[1, 2, 3, 4].each_with_object([]) { |x, a| a << x * 2 }",
        "[2, 4, 6, 8]",
    );
    // find_index value and block forms.
    eq("[10, 20, 30].find_index(20)", "1");
    eq("[10, 20, 30].find_index { |x| x > 15 }", "1");
    // assoc / rassoc.
    eq("[[1, \"a\"], [2, \"b\"]].assoc(2)", "[2, \"b\"]");
    eq("[[1, \"a\"], [2, \"b\"]].assoc(9)", "nil");
    eq("[[1, \"a\"], [2, \"b\"]].rassoc(\"b\")", "[2, \"b\"]");
    // fill: whole, from-start, start+length, block.
    eq("[1, 2, 3].fill(0)", "[0, 0, 0]");
    eq("[1, 2, 3, 4, 5].fill(9, 2)", "[1, 2, 9, 9, 9]");
    eq("[1, 2, 3, 4, 5].fill(9, 1, 2)", "[1, 9, 9, 4, 5]");
    eq("[1, 2, 3].fill { |i| i * i }", "[0, 1, 4]");
    // insert (positive, negative, past-end padding).
    eq("a = [1, 2, 3]; a.insert(1, :x, :y); a", "[1, :x, :y, 2, 3]");
    eq("a = [1, 2, 3]; a.insert(-2, :z); a", "[1, 2, :z, 3]");
    eq(
        "a = [1, 2, 3]; a.insert(5, :x); a",
        "[1, 2, 3, nil, nil, :x]",
    );
    // delete_at returns the removed value.
    eq("a = [1, 2, 3]; a.delete_at(1)", "2");
    eq("a = [1, 2, 3]; a.delete_at(1); a", "[1, 3]");
    eq("a = [1, 2, 3]; a.delete_at(9)", "nil");
    // delete_if mutates and returns self.
    eq("a = [1, 2, 3, 4]; a.delete_if { |x| x.even? }", "[1, 3]");
}

#[test]
fn symbol_methods_batch() {
    eq(":hello.to_s", "\"hello\"");
    eq(":hello.id2name", "\"hello\"");
    eq(":hello.to_sym", ":hello");
    eq(":hello.upcase", ":HELLO");
    eq(":HELLO.downcase", ":hello");
    eq(":hello.capitalize", ":Hello");
    eq(":hello.length", "5");
    eq(":hello.size", "5");
    eq(":hello.empty?", "false");
    eq(":abc[1]", "\"b\"");
    eq(":abc[-1]", "\"c\"");
    eq(":hello[1, 3]", "\"ell\"");
    eq(":hello.succ", ":hellp");
    eq(":az.succ", ":ba");
    eq(":hello.start_with?(\"he\")", "true");
    eq(":hello.start_with?(\"xy\")", "false");
    eq("(:a <=> :b)", "-1");
    eq("(:b <=> :a)", "1");
    eq("(:a <=> :a)", "0");
    eq("(:a <=> 5)", "nil");
    // `Symbol#to_proc` (`&:upcase`) sends the method to its argument.
    eq(":upcase.to_proc.call(\"x\")", "\"X\"");
}

#[test]
fn hash_methods_batch() {
    // Transforms.
    eq(
        "{a: 1, b: 2}.transform_values { |v| v * 10 }",
        "{a: 10, b: 20}",
    );
    eq(
        "{a: 1, b: 2}.transform_keys { |k| k.to_s }",
        "{\"a\" => 1, \"b\" => 2}",
    );
    eq("{a: 1, b: 2}.invert", "{1 => :a, 2 => :b}");
    // Filtering.
    eq("{a: 1, b: 2}.select { |k, v| v > 1 }", "{b: 2}");
    eq("{a: 1, b: 2}.reject { |k, v| v > 1 }", "{a: 1}");
    eq(
        "{a: 1, b: 2, c: 3}.filter_map { |k, v| v * 2 if v > 1 }",
        "[4, 6]",
    );
    // Ordering.
    eq("{a: 1, b: 2}.min_by { |k, v| v }", "[:a, 1]");
    eq("{a: 1, b: 2}.max_by { |k, v| v }", "[:b, 2]");
    eq("{a: 1, b: 2}.sort_by { |k, v| -v }", "[[:b, 2], [:a, 1]]");
    // Aggregation / predicates.
    eq("{a: 1, b: 2}.sum { |k, v| v }", "3");
    eq("{a: 1, b: 2, c: 3}.count { |k, v| v > 1 }", "2");
    eq("{a: 1, b: 2}.any? { |k, v| v > 1 }", "true");
    eq("{a: 1, b: 2}.all? { |k, v| v > 0 }", "true");
    eq("{a: 1, b: 2}.none? { |k, v| v > 5 }", "true");
    // fetch: hit, default, and block-on-miss.
    eq("{a: 1, b: 2}.fetch(:a)", "1");
    eq("{a: 1, b: 2}.fetch(:z, 99)", "99");
    eq("{a: 1, b: 2}.fetch(:z) { |k| \"no #{k}\" }", "\"no z\"");
    // each_with_object yields the [key, value] pair and the memo.
    eq(
        "{a: 1, b: 2}.each_with_object([]) { |kv, acc| acc << kv }",
        "[[:a, 1], [:b, 2]]",
    );
}

#[test]
fn exceptions_batch() {
    // raise Class, msg / rescue Class => e / #message
    eq(
        "begin; raise ArgumentError, \"bad\"; rescue ArgumentError => e; e.message; end",
        "\"bad\"",
    );
    // Kernel Integer() raises ArgumentError on garbage
    eq(
        "begin; Integer(\"x\"); rescue ArgumentError; :caught; end",
        ":caught",
    );
    // Hash#fetch on a missing key raises KeyError (with the Ruby message)
    eq(
        "begin; {}.fetch(:x); rescue KeyError; :nokey; end",
        ":nokey",
    );
    eq(
        "begin; {}.fetch(:x); rescue KeyError => e; e.message; end",
        "\"key not found: :x\"",
    );
    // Hash#fetch default and block forms
    eq("{}.fetch(:x, 99)", "99");
    eq("{}.fetch(:x) { :dflt }", ":dflt");
    // Array#fetch out of bounds raises IndexError; defaults/blocks otherwise
    eq(
        "begin; [1,2].fetch(5); rescue IndexError => e; e.message; end",
        "\"index 5 outside of array bounds: -2...2\"",
    );
    eq("[1,2].fetch(5, :d)", ":d");
    eq("[1,2].fetch(5) { |i| i * 10 }", "50");
    eq("[1,2,3].fetch(-1)", "3");
    // raise "msg" and bare rescue bind to RuntimeError
    eq(
        "begin; raise \"boom\"; rescue => e; e.message; end",
        "\"boom\"",
    );
    // raise Class with no message uses the class name
    eq(
        "begin; raise RuntimeError; rescue RuntimeError => e; e.message; end",
        "\"RuntimeError\"",
    );
    // rescue naming several classes
    eq(
        "begin; raise TypeError, \"t\"; rescue ArgumentError, TypeError => e; e.message; end",
        "\"t\"",
    );
    // StandardError catches every builtin subclass
    eq(
        "begin; raise KeyError, \"kk\"; rescue StandardError => e; e.message; end",
        "\"kk\"",
    );
    // Custom exception subclass carries its message; superclass rescue matches
    eq(
        "class MyErr < StandardError; end; begin; raise MyErr, \"custom\"; rescue MyErr => e; e.message; end",
        "\"custom\"",
    );
    eq(
        "class E1 < StandardError; end; class E2 < E1; end; begin; raise E2, \"deep\"; rescue E1 => e; e.message; end",
        "\"deep\"",
    );
    // Exception.new(msg).message, and raising an instance
    eq("RuntimeError.new(\"hi\").message", "\"hi\"");
    eq("ArgumentError.new(\"z\").message", "\"z\"");
    eq(
        "begin; raise ArgumentError.new(\"na\"); rescue => e; e.message; end",
        "\"na\"",
    );
    // Bounded retry re-runs the begin body
    eq(
        "i = 0; begin; i += 1; raise \"x\" if i < 3; i; rescue; retry if i < 3; end",
        "3",
    );
    eq(
        "n = 0; begin; n += 1; raise \"e\"; rescue; retry if n < 3; n; end",
        "3",
    );
    // ensure runs but a return from the body still wins
    eq("def f; begin; return 1; ensure; nil; end; end; f", "1");
    // first matching rescue clause wins
    eq(
        "begin; raise ArgumentError; rescue TypeError; :t; rescue ArgumentError; :a; end",
        ":a",
    );
}

#[test]
fn enumerable_core_batch() {
    // inject/reduce with an operator symbol.
    eq("[1, 2, 3, 4].inject(:+)", "10");
    eq("[1, 2, 3].reduce(10, :+)", "16");
    eq("[1, 2, 3, 4].inject(:*)", "24");
    eq("[10, 3].inject(:-)", "7");
    eq("[10, 3].inject(:/)", "3");
    eq("[\"a\", \"b\", \"c\"].inject(:+)", "\"abc\"");
    // each_with_index without a block yields `[elem, index]` pairs.
    eq(
        "[1, 2, 3].each_with_index.map { |x, i| x * i }",
        "[0, 2, 6]",
    );
    eq(
        "[1, 2, 3, 4].each_with_index.to_a",
        "[[1, 0], [2, 1], [3, 2], [4, 3]]",
    );
    // minmax, count(&:pred), sum(init).
    eq("[1, 2, 3, 4].minmax", "[1, 4]");
    eq("[5, 3, 8, 1].minmax", "[1, 8]");
    eq("[1, 2, 3, 4].count(&:even?)", "2");
    eq("[1, 2, 3, 4].count(2)", "1");
    eq("[1, 2, 3, 4].sum(100)", "110");
    // find/detect, find_index with a block.
    eq("[1, 2, 3, 4].find { |x| x.even? }", "2");
    eq("[1, 2, 3, 4].detect { |x| x > 10 }", "nil");
    eq("[1, 2, 3, 4].find_index { |x| x > 2 }", "2");
    eq("[10, 20, 30].find_index(20)", "1");
    // cycle(n) { … } runs the block n times and returns nil.
    eq("s = 0; [1, 2, 3].cycle(2) { |x| s += x }; s", "12");
    eq("[1, 2, 3].cycle(2) { |x| }", "nil");
    // chunk groups consecutive runs by the block's value.
    eq(
        "[1, 1, 2, 3, 3].chunk { |x| x }.to_a",
        "[[1, [1, 1]], [2, [2]], [3, [3, 3]]]",
    );
}

#[test]
fn kernel_convert_batch() {
    // Kernel conversion functions: Integer/Float/String/Array with the full
    // Ruby radix-prefix, base-argument, underscore, and sign handling.
    eq("Integer(\"42\")", "42");
    eq("Integer(\"ff\", 16)", "255");
    eq("Integer(\"0xff\", 16)", "255");
    eq("Integer(\"100\", 2)", "4");
    eq("Integer(\"z\", 36)", "35");
    eq("Integer(\"0d99\")", "99");
    eq("Integer(\"-0b101\")", "-5");
    eq("Integer(\"077\")", "63"); // bare leading zero is octal
    eq("Integer(\"077\", 10)", "77"); // explicit base overrides
    eq("Integer(\"1_000\")", "1000");
    eq("Integer(\"  42  \")", "42");
    eq("Integer(3.9)", "3");
    eq("Float(\"3.14\")", "3.14");
    eq("Float(\"1_000.5\")", "1000.5");
    eq("Float(\".5\")", "0.5");
    eq("Float(\"5.\")", "5.0");
    eq("Float(\"0x1.8p3\")", "12.0"); // C99 hex float
    eq("Float(42)", "42.0");
    eq("String(42)", "\"42\"");
    eq("String(nil)", "\"\"");
    eq("Array(nil)", "[]");
    eq("Array([1, 2])", "[1, 2]");
    // Utility methods: tap returns the receiver, then/yield_self return the block.
    eq("5.tap { |x| x }", "5");
    eq("3.then { |x| x * 2 }", "6");
    eq("42.yield_self { |x| x + 1 }", "43");
    eq("x = 0; loop { x += 1; break if x > 3 }; x", "4");
    // Bad input raises the right exception class.
    raises(
        "Integer(\"3.14\")",
        "ArgumentError",
        "invalid value for Integer(): \"3.14\"",
    );
    raises(
        "Integer(\"abc\")",
        "ArgumentError",
        "invalid value for Integer(): \"abc\"",
    );
    raises(
        "Integer(nil)",
        "TypeError",
        "can't convert nil into Integer",
    );
    raises(
        "Float(\"inf\")",
        "ArgumentError",
        "invalid value for Float(): \"inf\"",
    );
}

#[test]
fn object_model_batch() {
    // instance_variable_get / _set / instance_variables (symbols keep the @ sigil)
    eq(
        "class C; def initialize; @x=5; end; end; C.new.instance_variable_get(:@x)",
        "5",
    );
    eq(
        "class C; def initialize; @x=5; @y=6; end; end; C.new.instance_variables",
        "[:@x, :@y]",
    );
    eq(
        "class C; end; o=C.new; o.instance_variable_set(:@z, 9); o.instance_variable_get(:@z)",
        "9",
    );
    // is_a? / kind_of? / instance_of?
    eq("5.instance_of?(Integer)", "true");
    eq("5.instance_of?(Numeric)", "false");
    eq("5.kind_of?(Numeric)", "true");
    eq("5.is_a?(Integer)", "true");
    // send / public_send
    eq("\"hi\".send(:upcase)", "\"HI\"");
    eq("\"hi\".public_send(:upcase)", "\"HI\"");
    eq("[1,2,3].send(:length)", "3");
    // respond_to?
    eq("\"hi\".respond_to?(:upcase)", "true");
    // dup makes an independent shallow copy (mutating the copy does not leak)
    eq("a=[1,2]; b=a.dup; b<<3; a", "[1, 2]");
    eq("a=[1,2]; b=a.dup; b<<3; b", "[1, 2, 3]");
    // frozen? — immediates and symbols are frozen; mutable containers are not
    eq("5.frozen?", "true");
    eq("nil.frozen?", "true");
    eq(":sym.frozen?", "true");
    eq("\"x\".frozen?", "false");
    eq("[1].frozen?", "false");
    // itself returns the receiver
    eq("[1,2].itself", "[1, 2]");
}

#[test]
fn string_iter_batch() {
    // chars / bytes / each_char
    eq("\"abc\".chars", "[\"a\", \"b\", \"c\"]");
    eq("\"abc\".bytes", "[97, 98, 99]");
    eq(
        "s = \"\"; \"abc\".each_char { |c| s << c.upcase }; s",
        "\"ABC\"",
    );
    // ord / chr
    eq("\"A\".ord", "65");
    eq("\"a\".ord", "97");
    eq("\"hello\".chr", "\"h\"");
    // succ / next
    eq("\"az\".succ", "\"ba\"");
    eq("\"az\".next", "\"ba\"");
    eq("\"Az\".succ", "\"Ba\"");
    eq("\"zz\".succ", "\"aaa\"");
    eq("\"a9\".succ", "\"b0\"");
    eq("\"Zz\".succ", "\"AAa\"");
    eq("\"Az9\".succ", "\"Ba0\"");
    eq("\"\".succ", "\"\"");
    // insert / prepend (mutating)
    eq("\"hello\".insert(2, \"XY\")", "\"heXYllo\"");
    eq("\"hello\".insert(-1, \"!\")", "\"hello!\"");
    eq("\"hello\".insert(-2, \"!\")", "\"hell!o\"");
    eq("\"world\".prepend(\"hello \")", "\"hello world\"");
    // slice (i,len) / slice(range) — same as []
    eq("\"hello\".slice(1, 3)", "\"ell\"");
    eq("\"hello\".slice(1..3)", "\"ell\"");
    eq("\"hello\".slice(1...3)", "\"el\"");
    eq("\"hello\"[1, 3]", "\"ell\"");
    eq("\"hello\"[1..3]", "\"ell\"");
    eq("\"hello\"[1...3]", "\"el\"");
    // []= (int / int,len / range) mutating
    eq("s = \"hello\"; s[1..3] = \"XYZ\"; s", "\"hXYZo\"");
    eq("s = \"hello\"; s[1, 2] = \"Q\"; s", "\"hQlo\"");
    eq("s = \"hello\"; s[0] = \"H\"; s", "\"Hello\"");
    // index / rindex
    eq("\"hello\".index(\"l\")", "2");
    eq("\"hello\".rindex(\"l\")", "3");
    eq("\"hello\".index(\"lo\")", "3");
    eq("\"abcabc\".rindex(\"bc\")", "4");
    eq("\"hello\".index(\"z\")", "nil");
    // start_with? / end_with? multiple args
    eq("\"file.rb\".start_with?(\".\", \"file\")", "true");
    eq("\"file.rb\".end_with?(\".rb\", \".py\")", "true");
    eq("\"file.rb\".end_with?(\".py\", \".c\")", "false");
}

#[test]
fn float_math_batch() {
    // round/ceil/floor/truncate with ndigits keep a Float; without, give an Integer.
    eq("3.14159.round(2)", "3.14");
    eq("3.14159.floor(1)", "3.1");
    eq("3.14159.ceil(2)", "3.15");
    eq("3.99.truncate(1)", "3.9");
    eq("2.5.round", "3");
    eq("(-2.5).round", "-3");
    eq("3.7.to_i", "3");
    eq("3.7.abs", "3.7");
    // nan?/infinite?/finite? classification.
    eq("(1.0/0).infinite?", "1");
    eq("(-1.0/0).infinite?", "-1");
    eq("3.infinite?", "nil");
    eq("(0.0/0).nan?", "true");
    eq("(0.0/0).finite?", "false");
    eq("3.finite?", "true");
    // divmod / modulo / clamp.
    eq("7.5.divmod(2)", "[3, 1.5]");
    eq("5.divmod(3)", "[1, 2]");
    eq("7.5.modulo(2)", "1.5");
    eq("(-2.7).clamp(-1.0, 1.0)", "-1.0");
}

#[test]
fn proc_methods_batch() {
    // call / .() / [] invocation forms.
    eq("add = ->(a, b) { a + b }; add.call(1, 2)", "3");
    eq("sq = ->(x) { x * x }; sq.(3)", "9");
    eq("sq = ->(x) { x * x }; sq[4]", "16");
    // arity: all params are required, so it is the exact count.
    eq("l = ->(a, b) { a }; l.arity", "2");
    eq("g = -> { 42 }; g.arity", "0");
    // lambda?: true for `->`/`lambda`, false for a plain block.
    eq("->(x) { x }.lambda?", "true");
    eq("proc { |a| a }.lambda?", "false");
    eq("lambda { |a| a }.lambda?", "true");
    // curry (best-effort): partial application across successive calls.
    eq("add = ->(a, b) { a + b }; add.curry[1][2]", "3");
    eq("add = ->(a, b) { a + b }; add.curry[1, 2]", "3");
    eq("add = ->(a, b) { a + b }; add.curry.arity", "-1");
    // >> and << composition.
    eq(
        "f = ->(x) { x + 1 }; g = ->(x) { x * 2 }; (f >> g).call(3)",
        "8",
    );
    eq(
        "f = ->(x) { x + 1 }; g = ->(x) { x * 2 }; (f << g).call(3)",
        "7",
    );
    // to_proc on a Proc is the identity (same proc, still callable).
    eq("l = ->(x) { x + 1 }; l.to_proc.call(5)", "6");
}

#[test]
fn sprintf_full_batch() {
    // Base conversions, `#` alternate prefixes, and the `..` two's-complement
    // notation for negative integers.
    eq("format(\"%b\", 10)", "\"1010\"");
    eq("format(\"%x\", 255)", "\"ff\"");
    eq("format(\"%#o\", 8)", "\"010\"");
    eq("format(\"%#b\", 10)", "\"0b1010\"");
    eq("format(\"%#X\", 255)", "\"0XFF\"");
    eq("\"%#x\" % 255", "\"0xff\"");
    eq("format(\"%x\", -255)", "\"..f01\"");
    eq("format(\"%o\", -8)", "\"..70\"");
    eq("format(\"%b\", -1)", "\"..1\"");
    // Float conversions: fixed, scientific (Ruby exponent style), general.
    eq("format(\"%08.3f\", 3.14159)", "\"0003.142\"");
    eq("format(\"%+.2e\", 12345.678)", "\"+1.23e+04\"");
    eq("format(\"%E\", 12345.678)", "\"1.234568E+04\"");
    eq("format(\"%g\", 12345.678)", "\"12345.7\"");
    eq("format(\"%g\", 1000000.0)", "\"1e+06\"");
    eq("format(\"%g\", 0.0001)", "\"0.0001\"");
    // Character conversion (codepoint or first char of a string). A non-numeric,
    // non-string operand is refused rather than read as codepoint 0.
    //
    // ```console
    // $ /opt/homebrew/opt/ruby/bin/ruby -e 'format("%c", :sym)'
    // -e:1:in 'Kernel#format': no implicit conversion of Symbol into Integer (TypeError)
    // ```
    eq("format(\"%c\", 65)", "\"A\"");
    eq("format(\"%c\", \"hello\")", "\"h\"");
    raises(
        "format(\"%c\", :sym)",
        "TypeError",
        "no implicit conversion of Symbol into Integer",
    );
    // Width, precision, flags, and `*` dynamic width/precision.
    eq("format(\"%-8d|\", 42)", "\"42      |\"");
    eq("format(\"% d\", 42)", "\" 42\"");
    eq("format(\"%+d\", 42)", "\"+42\"");
    eq("format(\"%.3d\", 5)", "\"005\"");
    eq("format(\"%*d\", 5, 42)", "\"   42\"");
    eq("format(\"%.*f\", 2, 3.14159)", "\"3.14\"");
    eq("format(\"%#08x\", 255)", "\"0x0000ff\"");
    // Strings, inspect, literal percent, and String#% with an array.
    eq("format(\"%5s\", \"ab\")", "\"   ab\"");
    eq("format(\"%.2s\", \"abcdef\")", "\"ab\"");
    eq("format(\"%p\", \"hi\")", "\"\\\"hi\\\"\"");
    eq("format(\"%d%%\", 50)", "\"50%\"");
    eq("\"%d-%d\" % [1, 2]", "\"1-2\"");
}

#[test]
fn radix_batch() {
    // Integer#to_s(base) and #digits(base) in radix 2..36.
    eq("255.to_s(16)", "\"ff\"");
    eq("255.to_s(2)", "\"11111111\"");
    eq("35.to_s(36)", "\"z\"");
    eq("255.digits(16)", "[15, 15]");
    // String#to_i(base): matching prefixes, underscores, base 0 auto-detect.
    eq("\"ff\".to_i(16)", "255");
    eq("\"-ff\".to_i(16)", "-255");
    eq("\"z\".to_i(36)", "35");
    eq("\"0xff\".to_i(16)", "255");
    eq("\"ff_ff\".to_i(16)", "65535");
    eq("\"0xff\".to_i(0)", "255");
    eq("\"777\".to_i(0)", "777");
    eq("\"1_000\".to_i", "1000");
    // String#hex / #oct.
    eq("\"0xff\".hex", "255");
    eq("\"foo\".hex", "15");
    eq("\"777\".oct", "511");
    eq("\"0b101\".oct", "5");
    eq("\"0o17\".oct", "15");
    eq("\"0x1f\".oct", "31");
    eq("\"9\".oct", "0");
    // Integer#chr and String#ord round-trip.
    eq("65.chr", "\"A\"");
    eq("\"A\".ord", "65");
    // Kernel#Integer(str, base): strict, honours prefixes and signs.
    eq("Integer(\"ff\", 16)", "255");
    eq("Integer(\"0xff\", 16)", "255");
    eq("Integer(\"1010\", 2)", "10");
    eq("Integer(\"777\")", "777");
    eq("Integer(\"010\")", "8");
    eq("Integer(\"-0x10\")", "-16");
    // Integer() is strict: trailing garbage raises.
    raises(
        "Integer(\"ff\")",
        "ArgumentError",
        "invalid value for Integer(): \"ff\"",
    );
    raises(
        "Integer(\"099\")",
        "ArgumentError",
        "invalid value for Integer(): \"099\"",
    );
}

#[test]
fn range_methods_batch() {
    // Integer ranges: to_a (inclusive/exclusive), sum, min/max, size.
    eq("(1..10).to_a", "[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]");
    eq("(1...10).to_a", "[1, 2, 3, 4, 5, 6, 7, 8, 9]");
    eq("(1..100).sum", "5050");
    eq("(1..10).min", "1");
    eq("(1..10).max", "10");
    eq("(1...10).max", "9");
    eq("(1..10).size", "10");
    eq("(1...10).size", "9");
    // cover? / include? honor exclusivity.
    eq("(1..5).cover?(3)", "true");
    eq("(1..5).cover?(5)", "true");
    eq("(1...5).cover?(5)", "false");
    eq("(1..5).include?(3)", "true");
    eq("(1..5).include?(9)", "false");
    // step: with a block and via .to_a.
    eq("(1..10).step(2).to_a", "[1, 3, 5, 7, 9]");
    eq("(1..10).step(3).to_a", "[1, 4, 7, 10]");
    eq("s = 0; (1..5).step(2) { |x| s += x }; s", "9");
    // first(n) / last(n) return arrays; the no-arg forms a single element.
    eq("(1..10).first(3)", "[1, 2, 3]");
    eq("(1..10).last(2)", "[9, 10]");
    eq("(1..10).first", "1");
    eq("(1..10).last", "10");
    // Character (String) ranges via String#succ succession.
    eq("('a'..'e').to_a", "[\"a\", \"b\", \"c\", \"d\", \"e\"]");
    eq("('a'...'e').to_a", "[\"a\", \"b\", \"c\", \"d\"]");
    eq("('az'..'bb').to_a", "[\"az\", \"ba\", \"bb\"]");
    eq("('a'..'e').include?('c')", "true");
    eq("('a'..'e').include?('z')", "false");
    eq("('a'..'e').cover?('c')", "true");
    eq("('a'..'e').min", "\"a\"");
    eq("('a'..'e').max", "\"e\"");
    eq("('a'..'e').first(2)", "[\"a\", \"b\"]");
    eq("('a'..'e').last(2)", "[\"d\", \"e\"]");
    eq("('a'..'e').count", "5");
    eq(
        "('a'..'e').map { |c| c.upcase }",
        "[\"A\", \"B\", \"C\", \"D\", \"E\"]",
    );
    eq(
        "r = []; ('a'..'c').each { |c| r << c }; r",
        "[\"a\", \"b\", \"c\"]",
    );
}

#[test]
fn comparable_batch() {
    // sort_by / min_by / max_by with a key block.
    eq("[3, 1, 2].sort_by { |x| -x }", "[3, 2, 1]");
    eq("[3, 1, 2].min_by { |x| -x }", "3");
    eq("[3, 1, 2].max_by { |x| -x }", "1");
    eq(r#"["bb", "a", "ccc"].max_by(&:length)"#, r#""ccc""#);
    // minmax / minmax_by return [min, max].
    eq("[5, 3, 8, 1].minmax", "[1, 8]");
    eq("[].minmax", "[nil, nil]");
    eq("[3, 1, 2].minmax_by { |x| -x }", "[3, 1]");
    eq(
        r#"["bb", "a", "ccc"].minmax_by(&:length)"#,
        r#"["a", "ccc"]"#,
    );
    // sort with a two-arg comparator block, and in-place sort!.
    eq("[3, 1, 2].sort { |a, b| b <=> a }", "[3, 2, 1]");
    eq("[3, 1, 2].sort!", "[1, 2, 3]");
    eq("a = [3, 1, 2]; a.sort!; a", "[1, 2, 3]");
    // A user class mixing in Comparable via `<=>` gets the ordering helpers.
    let t = "class T; include Comparable; attr_reader :v; def initialize(v); @v = v; end; def <=>(o); v <=> o.v; end; end; ";
    eq(&format!("{t}T.new(1) < T.new(2)"), "true");
    eq(&format!("{t}T.new(2) > T.new(1)"), "true");
    eq(&format!("{t}T.new(2) >= T.new(2)"), "true");
    eq(&format!("{t}T.new(2) == T.new(2)"), "true");
    eq(&format!("{t}T.new(2).between?(T.new(1), T.new(3))"), "true");
    eq(&format!("{t}T.new(5).clamp(T.new(1), T.new(3)).v"), "3");
    eq(&format!("{t}T.new(0).clamp(T.new(1), T.new(3)).v"), "1");
    eq(
        &format!("{t}[T.new(3), T.new(1), T.new(2)].sort.map(&:v)"),
        "[1, 2, 3]",
    );
    eq(
        &format!("{t}[T.new(3), T.new(1), T.new(2)].minmax.map(&:v)"),
        "[1, 3]",
    );
}

#[test]
fn op_assign_batch() {
    // ||= and &&= (conditional assignment).
    eq("x = nil; x ||= 5; x", "5");
    eq("x = 3; x ||= 5; x", "3");
    eq("y = nil; y &&= 10; y", "nil");
    eq("z = 4; z &&= 10; z", "10");
    // Arithmetic op-assign on a local, chained.
    eq("n = 5; n += 2; n -= 1; n *= 3; n", "18");
    // On an instance variable.
    eq("@c = 0; @c += 5; @c", "5");
    // On array elements, including nested.
    eq("a = [1,2,3]; a[0] += 10; a", "[11, 2, 3]");
    eq("a = [1,2,3]; a[1] *= 2; a", "[1, 4, 3]");
    eq("a = [[1,2],[3,4]]; a[0][1] += 100; a", "[[1, 102], [3, 4]]");
    // On hash elements.
    eq("h = {n: 1}; h[:n] *= 3; h[:n]", "3");
    eq("h = {a: 1, b: 2}; h[:a] += h[:b]; h", "{a: 3, b: 2}");
    // Hash.new(0) default drives the counter idiom.
    eq("h = Hash.new(0); h[:x] += 1; h[:x] += 1; h[:x]", "2");
    eq("h = Hash.new(0); h[\"z\"] == 0", "true");
    eq(
        r#"h = Hash.new(0); "aab".chars.each { |c| h[c] += 1 }; h"#,
        r#"{"a" => 2, "b" => 1}"#,
    );
}

#[test]
fn construction_batch() {
    eq("Array.new(3)", "[nil, nil, nil]");
    eq("Array.new(3, 0)", "[0, 0, 0]");
    eq("Array.new(4) { |i| i * i }", "[0, 1, 4, 9]");
    eq("Array.new(0)", "[]");
    eq("Hash.new(0)[:missing]", "0");
    // Block default: the block runs on each miss and may mutate the hash.
    eq(
        "h = Hash.new { |hh, k| hh[k] = k.to_s }; h[5]; h",
        "{5 => \"5\"}",
    );
    eq(
        "h = Hash.new { |hh, k| hh[k] = [] }; h[:a] << 1; h[:a] << 2; h",
        "{a: [1, 2]}",
    );
    eq("Hash[[[:a, 1], [:b, 2]]]", "{a: 1, b: 2}");
    eq("Hash[:a, 1, :b, 2]", "{a: 1, b: 2}");
    eq("[[:x, 10], [:y, 20]].to_h", "{x: 10, y: 20}");
}

#[test]
fn string_more_batch() {
    eq("\"a-b-c\".partition(\"-\")", "[\"a\", \"-\", \"b-c\"]");
    eq("\"a-b-c\".rpartition(\"-\")", "[\"a-b\", \"-\", \"c\"]");
    eq("\"xyz\".partition(\"-\")", "[\"xyz\", \"\", \"\"]");
    eq("\"Hello\".casecmp(\"hello\")", "0");
    eq("\"aB\".casecmp(\"ac\")", "-1");
    eq("\"Hello\".casecmp?(\"hello\")", "true");
    eq("\"mississippi\".tr_s(\"sp\", \"*\")", "\"mi*i*i*i\"");
    eq(
        "\"a\\nb\\nc\".each_line.to_a",
        "[\"a\\n\", \"b\\n\", \"c\"]",
    );
    eq("\"hi\".center(6, \"*\")", "\"**hi**\"");
}

#[test]
fn regex_match_globals_batch() {
    // `=~` sets `$~`, `$1`..`$9`, `$&`, `` $` ``, `$'`, `$+`.
    eq("\"foo123bar\" =~ /(\\d+)/; $1", "\"123\"");
    eq("\"foo123bar\" =~ /(\\d+)/; $~[0]", "\"123\"");
    eq("\"foo123bar\" =~ /(\\d+)/; $~.pre_match", "\"foo\"");
    eq(
        "\"2024-01-15\" =~ /(\\d+)-(\\d+)-(\\d+)/; [$1, $2, $3]",
        "[\"2024\", \"01\", \"15\"]",
    );
    eq("\"abc\" =~ /b/; $&", "\"b\"");
    eq("\"abc\" =~ /b/; $`", "\"a\"");
    eq("\"abc\" =~ /b/; $'", "\"c\"");
    eq("\"a1b2\" =~ /([a-z])(\\d)/; $+", "\"1\"");
    // A failed match clears the numbered globals to nil.
    eq("\"hello\" =~ /xyz/; $1", "nil");
    // The globals are visible inside a gsub block.
    eq(
        "\"The Quick Brown\".gsub(/(\\w)(\\w+)/) { $1 }",
        "\"T Q B\"",
    );
    eq(
        "\"hello world\".gsub(/(\\w+)/) { $1.capitalize }",
        "\"Hello World\"",
    );
}

#[test]
fn integer_bits_batch() {
    // Integer bit/math extras, byte-matched against ruby 4.0.6.
    eq("2.pow(10, 1000)", "24"); // modular exponentiation
    eq("10.ceildiv(3)", "4");
    eq("(-10).ceildiv(3)", "-3");
    eq("10.ceildiv(-3)", "-3");
    eq("12.ceildiv(4)", "3");
    eq("12.gcdlcm(8)", "[4, 24]");
    eq("0.gcdlcm(5)", "[5, 0]");
    eq("5[0]", "1");
    eq("5[1]", "0");
    eq("5[2]", "1");
    eq("5[100]", "0");
    eq("(-1)[0]", "1");
    eq("(-1)[100]", "1");
    eq("255.bit_length", "8");
}

#[test]
fn string_bytes_batch() {
    eq("\"abc\".bytes", "[97, 98, 99]");
    eq("\"abc\".bytesize", "3");
    eq("\"héllo\".bytesize", "6");
    eq("\"abc\".getbyte(0)", "97");
    eq("\"abc\".getbyte(-1)", "99");
    eq("\"abc\".getbyte(10)", "nil");
    eq("\"\".getbyte(0)", "nil");
    eq("\"abc\".ascii_only?", "true");
    eq("\"héllo\".ascii_only?", "false");
    eq("\"\".ascii_only?", "true");
    eq("\"abc\".valid_encoding?", "true");
    eq("\"abc\".b", "\"abc\"");
    eq("\"abc\".each_byte.to_a", "[97, 98, 99]");
    eq(
        "a = []; \"abc\".each_byte { |b| a << b }; a",
        "[97, 98, 99]",
    );
    eq("\"héllo\".bytes", "[104, 195, 169, 108, 108, 111]");
    eq("\"\".bytes", "[]");
    eq("\"\".bytesize", "0");
    eq("\"abc\".force_encoding(\"UTF-8\")", "\"abc\"");
    eq("\"abc\".encode(\"UTF-8\")", "\"abc\"");
}

#[test]
fn numeric_predicates_batch() {
    eq("0.zero?", "true");
    eq("5.zero?", "false");
    eq("0.0.zero?", "true");
    eq("5.positive?", "true");
    eq("(-3).negative?", "true");
    eq("5.nonzero?", "5");
    eq("0.nonzero?", "nil");
    eq("4.even?", "true");
    eq("5.odd?", "true");
    eq("5.integer?", "true");
    eq("3.14.integer?", "false");
    eq("(-4).abs2", "16");
    eq("3.abs2", "9");
    eq("3.14.abs2", "9.8596");
    eq("(-4).magnitude", "4");
    eq("(-4.0).magnitude", "4.0");
    eq("6.succ", "7");
    eq("6.pred", "5");
}

#[test]
fn times_upto_arrays_batch() {
    // Block-less integer iterators yield an array of their values (approximating
    // an Enumerator whose .to_a/.map work), verified byte-for-byte vs ruby 4.0.6.
    eq("3.times.to_a", "[0, 1, 2]");
    eq("1.upto(4).to_a", "[1, 2, 3, 4]");
    eq("5.downto(2).to_a", "[5, 4, 3, 2]");
    eq("[10,20].each_with_index.to_a", "[[10, 0], [20, 1]]");
    eq("1.step(10,3).to_a", "[1, 4, 7, 10]");
    // Chaining .map onto the block-less enumerator still works.
    eq("3.times.map { |i| i * 2 }", "[0, 2, 4]");
    eq("2.upto(5).map { |i| i }", "[2, 3, 4, 5]");
    // Block forms are unchanged: they run the block and return the receiver.
    eq("3.times { |i| i }", "3");
    eq("1.upto(3) { |i| i }", "1");
    eq("5.downto(3) { |i| i }", "5");
}

#[test]
fn comparable_range_batch() {
    // Integer/Float#clamp(range) alongside the existing clamp(lo, hi).
    eq("5.clamp(1..3)", "3");
    eq("(-2).clamp(0..10)", "0");
    eq("5.5.clamp(1..3)", "3");
    eq("2.5.clamp(1..3)", "2.5");
    eq("5.clamp(1, 3)", "3");
    eq("(-2.7).clamp(-1.0, 1.0)", "-1.0");
    // between? on numbers.
    eq("3.between?(1, 5)", "true");
    eq("7.between?(1, 5)", "false");
    // String#clamp via range and two-arg, plus between?.
    eq("\"m\".clamp(\"a\"..\"z\")", "\"m\"");
    eq("\"A\".clamp(\"a\"..\"z\")", "\"a\"");
    eq("\"a\".clamp(\"m\", \"z\")", "\"m\"");
    eq("\"b\".between?(\"a\", \"c\")", "true");
    eq("\"z\".between?(\"a\", \"c\")", "false");
    // String comparison operators derive from <=>.
    eq("\"a\" < \"b\"", "true");
    eq("\"abc\" <=> \"abd\"", "-1");
    // minmax on arrays.
    eq("[\"b\", \"a\", \"c\"].minmax", "[\"a\", \"c\"]");
    // Exclusive ranges are rejected by clamp.
    eq(
        "begin; 5.clamp(1...3); rescue => e; e.message; end",
        "\"cannot clamp with an exclusive range\"",
    );
}

#[test]
fn catch_throw_batch() {
    // `throw(tag, val)` unwinds to the matching `catch(tag)`, which returns `val`.
    eq(
        "catch(:done) { 10.times { |i| throw(:done, i) if i == 3 }; :never }",
        "3",
    );
    // A bare `throw tag` carries nil.
    eq("catch(:x) { throw :x }", "nil");
    // The block value is returned when no throw fires.
    eq("catch(:z) { 42 }", "42");
    // A throw unwinds past an inner catch to the one whose tag it names.
    eq("catch(:a) { catch(:b) { throw :a, 1 } }", "1");
    // A throw caught by the inner catch lets the outer catch body continue.
    eq(
        "catch(:a) { catch(:b) { throw :b, 7 }; :a_body }",
        ":a_body",
    );
    // `catch { |tag| … }` yields a fresh unique tag to the block.
    eq("catch { |t| throw t, 99 }", "99");
    // Throw unwinds through a method boundary to reach the catch.
    eq(
        "def go(t); throw t, :from_method; end; catch(:m) { go(:m) }",
        ":from_method",
    );
    // A throw from inside `each` returns its value from the enclosing catch.
    eq(
        "catch(:f) { [1, 2, 3, 4].each { |x| throw(:f, x * 10) if x == 2 }; :nope }",
        "20",
    );
}

#[test]
fn hash_more_batch() {
    // except / slice preserve MRI ordering semantics.
    eq("{a: 1, b: 2, c: 3}.except(:b)", "{a: 1, c: 3}");
    eq("{a: 1, b: 2, c: 3}.slice(:a, :c)", "{a: 1, c: 3}");
    eq("{a: 1, b: 2, c: 3}.slice(:c, :a)", "{c: 3, a: 1}");
    eq("{a: 1, b: 2}.slice(:a, :z)", "{a: 1}");
    eq("{a: 1, b: 2}.except(:z)", "{a: 1, b: 2}");
    // compact drops nil values.
    eq("{a: 1, b: nil, c: 3}.compact", "{a: 1, c: 3}");
    // min_by / max_by / sum with a block.
    eq("{a: 1, b: 2}.min_by { |k, v| v }.inspect", "\"[:a, 1]\"");
    eq("{a: 1, b: 2}.max_by { |k, v| v }.inspect", "\"[:b, 2]\"");
    eq("{a: 1, b: 2}.sum { |k, v| v }", "3");
    // flat_map flattens one level; scalar results are collected.
    eq("{a: 1, b: 2}.flat_map { |k, v| [k, v] }", "[:a, 1, :b, 2]");
    eq("{a: 1, b: 2}.flat_map { |k, v| v }", "[1, 2]");
    // each_with_index without a block yields [[k, v], index] pairs.
    eq(
        "{a: 1, b: 2}.each_with_index.to_a",
        "[[[:a, 1], 0], [[:b, 2], 1]]",
    );
    // find / detect return the matching [key, value] pair, else nil.
    eq("{a: 1, b: 2, c: 3}.find { |k, v| v == 2 }", "[:b, 2]");
    eq("{a: 1, b: 2, c: 3}.detect { |k, v| v == 2 }", "[:b, 2]");
    eq("{a: 1}.find { |k, v| v == 9 }", "nil");
    // tally-like counts via each_with_object.
    eq(
        "%w[a b a c b a].each_with_object(Hash.new(0)) { |w, h| h[w] += 1 }",
        "{\"a\" => 3, \"b\" => 2, \"c\" => 1}",
    );
}

#[test]
fn object_dup_freeze_batch() {
    // dup makes a fresh shallow copy; mutating the copy never leaks back.
    eq("[1, 2, 3].dup.push(4)", "[1, 2, 3, 4]");
    eq("a = [1, 2]; b = a.dup; b << 3; a", "[1, 2]");
    eq("h = {1 => 2}; g = h.dup; g[3] = 4; h", "{1 => 2}");
    eq("s = \"x\"; t = s.dup; t << \"y\"; s", "\"x\"");
    // freeze records the frozen flag; frozen? reports it.
    eq("\"x\".frozen?", "false");
    eq("\"a\".freeze.frozen?", "true");
    eq("a = [1]; a.freeze; a.frozen?", "true");
    // immediates and symbols are always frozen.
    eq("5.frozen?", "true");
    eq(":sym.frozen?", "true");
    eq("nil.frozen?", "true");
    eq("({}).frozen?", "false");
    // clone preserves frozen state; dup never does.
    eq("\"abc\".clone.frozen?", "false");
    eq("a = [1].freeze; b = a.clone; b.frozen?", "true");
    eq("a = [1].freeze; a.dup.frozen?", "false");
    // tap yields self and returns self; itself returns self.
    eq("5.tap { |x| x }.itself", "5");
    eq("5.itself", "5");
    // then / yield_self pass self to the block and return its result.
    eq("5.then { |x| x + 1 }", "6");
    eq("5.yield_self { |x| x * 2 }", "10");
    // equal? is object identity; instance_of? tests the exact class.
    eq("5.equal?(5)", "true");
    eq("5.equal?(6)", "false");
    eq("\"a\".equal?(\"a\")", "false");
    eq("a = [1]; a.equal?(a)", "true");
    eq("[1].instance_of?(Array)", "true");
}

#[test]
fn kernel_more_batch() {
    // `pp` behaves like `p`: prints inspect and returns its argument(s).
    eq("pp(1, 2, 3)", "[1, 2, 3]");
    eq("pp([1, 2, 3])", "[1, 2, 3]");
    // Kernel conversion functions and their edge cases.
    eq("Array({a: 1})", "[[:a, 1]]"); // hash → array of [k, v] pairs
    eq("Array({a: 1, b: 2})", "[[:a, 1], [:b, 2]]");
    eq("Array(nil)", "[]");
    eq("Array(\"x\")", "[\"x\"]");
    eq("Array([1, 2])", "[1, 2]");
    eq("String(:sym)", "\"sym\"");
    eq("String(nil)", "\"\"");
    eq("Integer(\"0b101\", 2)", "5"); // radix prefix honoured under explicit base
    eq("Integer(\"101\", 2)", "5");
    eq("Integer(3.9)", "3");
    eq("Float(\"1.5e3\")", "1500.0");
    // `format` is an alias of `sprintf`.
    eq("format(\"%05.2f\", 3.14159)", "\"03.14\"");
    // `__method__` names the enclosing def.
    eq("def foo; __method__; end; foo", ":foo");
    // `$,` (output field separator) parses, stores, and reads back.
    eq("$, = \"-\"; $,", "\"-\"");
    eq("$\\ = \"!\"; $\\", "\"!\"");
}

#[test]
fn string_justify_batch() {
    // Named references in `String#%` and `Kernel#format`.
    eq(
        "\"%<name>s is %<age>d\" % {name: \"Al\", age: 3}",
        "\"Al is 3\"",
    );
    eq("\"%{greet} world\" % {greet: \"hi\"}", "\"hi world\"");
    eq("\"%{a}%{b}\" % {a: 1, b: 2}", "\"12\"");
    eq("\"%<n>05.2f\" % {n: 3.14159}", "\"03.14\"");
    eq("\"%-10<w>s|\" % {w: \"hi\"}", "\"hi        |\"");
    eq("format(\"%<name>s=%<n>d\", name: \"x\", n: 42)", "\"x=42\"");
    eq("sprintf(\"%{a}-%{b}\", a: \"p\", b: \"q\")", "\"p-q\"");
    // prepend(*strs) and concat(*strs) mutate and return the receiver.
    eq("\"b\".prepend(\"a\")", "\"ab\"");
    eq("\"a\".concat(\"b\", \"c\")", "\"abc\"");
    // `*=` desugars to String#* (repeat).
    eq("s = \"ab\"; s *= 3; s", "\"ababab\"");
}

#[test]
fn string_tr_ranges_batch() {
    // tr/tr_s/delete/count/squeeze expand `a-z` ranges and `^` negation.
    eq(r#""hello".tr("a-y", "*")"#, r#""*****""#);
    eq(r#""hello".tr("a-c", "x")"#, r#""hello""#);
    eq(r#""abc".tr("a-c", "x-z")"#, r#""xyz""#);
    eq(r#""hello".tr("^aeiou", "*")"#, r#""*e**o""#);
    eq(r#""hello".tr("el", "")"#, r#""ho""#);
    eq(r#""hello world".tr("a-z", "A-Z")"#, r#""HELLO WORLD""#);
    eq(r#""hello".delete("a-m")"#, r#""o""#);
    eq(r#""hello".delete("a-y")"#, r#""""#);
    eq(r#""hello".delete("^aeiou")"#, r#""eo""#);
    eq(r#""hello world".count("a-z")"#, "10");
    eq(r#""hello".count("a-z")"#, "5");
    eq(r#""hello".count("^l")"#, "3");
    eq(r#""aaabbbccc".squeeze("a-b")"#, r#""abccc""#);
    eq(r#""aabbcc".tr_s("a-c", "x")"#, r#""x""#);
    eq(r#""hello".tr_s("l", "r")"#, r#""hero""#);
}

#[test]
fn float_format_batch() {
    eq("3.14159.ceil(2)", "3.15");
    eq("3.14159.ceil(3)", "3.142");
    eq("3.14159.truncate(1)", "3.1");
    eq("3.14159.floor(2)", "3.14");
    eq("(-3.7).floor", "-4");
    eq("(-3.14159).ceil(2)", "-3.14");
    eq("2.675.round(2)", "2.68");
    eq("3.7.to_i", "3");
    eq("3.7.to_int", "3");
    eq("2.5.coerce(3)", "[3.0, 2.5]");
    eq("2.5.coerce(3).inspect", "\"[3.0, 2.5]\"");
    eq("3.coerce(2)", "[2, 3]");
    eq("3.coerce(2.5)", "[2.5, 3.0]");
    eq("10.0 % 3", "1.0");
    eq("100.0 % 7", "2.0");
    eq("2.0 ** 3", "8.0");
    eq("7.5.divmod(2)", "[3, 1.5]");
    eq("r=[];1.0.step(2.0,0.5){|x|r<<x};r", "[1.0, 1.5, 2.0]");
    eq("r=[];1.0.step(2.0,0.3){|x|r<<x};r", "[1.0, 1.3, 1.6, 1.9]");
    eq("r=[];2.0.step(1.0,-0.5){|x|r<<x};r", "[2.0, 1.5, 1.0]");
    eq("r=[];1.step(5,2){|x|r<<x};r", "[1, 3, 5]");
}

#[test]
fn begin_while_batch() {
    // `begin … end while/until cond` is a post-test loop: the body runs at
    // least once, then the condition is checked.
    eq("i=0; begin; i+=1; end while i<3; i", "3");
    eq("n=0; begin; n+=1; end until n>=5; n", "5");
    eq(
        "r=[]; i=0; begin; r<<i; i+=1; end while i<3; r",
        "[0, 1, 2]",
    );
    // The body runs once even when the condition is immediately false/true.
    eq("x=10; begin; x+=1; end while false; x", "11");
    eq("y=10; begin; y+=1; end until true; y", "11");
    // `next` jumps to the condition check; `break` exits the loop.
    eq(
        "s=0;i=0; begin; i+=1; next if i==2; s+=i; end while i<4; s",
        "8",
    );
    eq("c=0; begin; c+=1; break if c==3; end while true; c", "3");
}

#[test]
fn array_zip_flat_batch() {
    eq("[1,2,3].each_cons(2).to_a", "[[1, 2], [2, 3]]");
    eq("[1,2,4,5].slice_when{|a,b| b-a>1}.to_a", "[[1, 2], [4, 5]]");
    eq("[1,2].product([3,4],[5]).length", "4");
    eq("[[1,2],[3,4]].flat_map{|x| x}", "[1, 2, 3, 4]");
    eq(
        "r=[]; [1,2,3].zip([4,5,6]){|x| r<<x}; r",
        "[[1, 4], [2, 5], [3, 6]]",
    );
    eq("[1,2,3].zip([4,5,6]){|x| x}", "nil");
    eq("[1,2,3].each_slice(2).to_a", "[[1, 2], [3]]");
}

#[test]
fn array_search_batch() {
    // bsearch: find-minimum (block returns bool) and find-any (block returns Integer)
    eq("[1,2,3,4,5].bsearch { |x| x >= 3 }", "3");
    eq("[1,2,3,4,5].bsearch { |x| x > 10 }", "nil");
    eq("[1,4,4,4,5,7,10,12].bsearch { |x| 4 <=> x }", "4");
    // values_at with ints, negatives, and ranges
    eq("[10,20,30].values_at(0,2)", "[10, 30]");
    eq("[1,2,3,4,5].values_at(1,3,4)", "[2, 4, 5]");
    eq("[1,2,3,4,5].values_at(-1,-2)", "[5, 4]");
    eq("[1,2,3].values_at(1..2)", "[2, 3]");
    eq("[].values_at(0,1)", "[nil, nil]");
    // each_index returns the receiver with a block, indices without
    eq("[10,20,30].each_index { |i| }", "[10, 20, 30]");
    eq("[10,20,30].each_index.to_a", "[0, 1, 2]");
    // deep dig
    eq("[[1,[2]]].dig(0,1,0)", "2");
    // rotate! mutates in place and returns self
    eq("[1,2,3].rotate!(1)", "[2, 3, 1]");
    eq("a = [1,2,3]; a.rotate!(-1); a", "[3, 1, 2]");
    // sum with an initial value
    eq("[1,2,3,4].sum(100)", "110");
    // index / rindex with a block
    eq("[1,2,3].index { |x| x > 1 }", "1");
    eq("[1,2,3,2,1].rindex(2)", "3");
    eq("[\"a\",\"bb\",\"ccc\"].rindex { |s| s.length < 3 }", "1");
    // flatten! / compact! return self on change, nil when nothing changed
    eq("[1,[2,[3]]].flatten!", "[1, 2, 3]");
    eq("[1,2,3].flatten!", "nil");
    eq("[1,nil,2,nil].compact!", "[1, 2]");
    eq("[1,2,3].compact!", "nil");
}

#[test]
fn enumerable_module_batch() {
    // A user class that `include Enumerable` and defines `each` derives the whole
    // Enumerable surface from that one method (mirrors real Ruby).
    const L: &str = "class L; include Enumerable; def initialize(*a); @a=a; end; \
                     def each; @a.each { |x| yield x }; end; end\n";
    let with_l = |expr: &str, expected: &str| eq(&format!("{L}{expr}"), expected);

    with_l("L.new(3, 1, 2).sort", "[1, 2, 3]");
    with_l("L.new(1, 2, 3).map { |x| x * 2 }", "[2, 4, 6]");
    with_l("L.new(1, 2, 3).select(&:odd?)", "[1, 3]");
    with_l("L.new(1, 2, 3).reduce(:+)", "6");
    with_l("L.new(1, 2, 3).reject(&:odd?)", "[2]");
    with_l("L.new(1, 2, 3).to_a", "[1, 2, 3]");
    with_l("L.new(1, 2, 3).find { |x| x > 1 }", "2");
    with_l("L.new(1, 2, 3).count", "3");
    with_l("L.new(3, 1, 2).min", "1");
    with_l("L.new(3, 1, 2).max", "3");
    with_l("L.new(1, 2, 3).include?(2)", "true");
    with_l("L.new(1, 2, 3).include?(9)", "false");
    with_l("L.new(1, 2, 3).first", "1");
    with_l("L.new(1, 2, 3).first(2)", "[1, 2]");
    // reduce with an initial value and a block; sum; sort_by / min_by key blocks.
    with_l("L.new(1, 2, 3).reduce(10) { |s, x| s + x }", "16");
    with_l("L.new(1, 2, 3).sum", "6");
    with_l("L.new(1, 2, 3).min_by { |x| -x }", "3");
    with_l("L.new(1, 2, 3).sort_by { |x| -x }", "[3, 2, 1]");
    with_l("L.new(1, 2, 3).partition(&:odd?)", "[[1, 3], [2]]");
    with_l("L.new(1, 2, 3, 3).tally", "{1 => 1, 2 => 1, 3 => 2}");
    with_l("L.new(1, 2, 3).any? { |x| x > 2 }", "true");
    with_l("L.new(1, 2, 3).all? { |x| x > 0 }", "true");
    with_l(
        "L.new(1, 2, 3).each_with_index.to_a",
        "[[1, 0], [2, 1], [3, 2]]",
    );
}

#[test]
fn symbol_more_batch() {
    // `swapcase` returns a Symbol, inverting case per-character.
    eq(":hello.swapcase", ":HELLO");
    eq(":HELLO.swapcase", ":hello");
    eq(":HeLLo.swapcase", ":hEllO");
    // `end_with?` mirrors `start_with?`.
    eq(":hello.end_with?(\"lo\")", "true");
    eq(":hello.end_with?(\"xy\")", "false");
    // `match?` tests the name against a Regexp without touching `$~`.
    eq(":abc.match?(/b/)", "true");
    eq(":abc.match?(/z/)", "false");
    // Range/index and succ on the name.
    eq(":hello[1..3]", "\"ell\"");
    eq(":abc.succ", ":abd");
    // `Symbol#to_proc` forwards multiple args: arg[0] is the receiver, the rest
    // become method arguments.
    eq(":concat.to_proc.call(\"a\", \"b\")", "\"ab\"");
    eq(":end_with?.to_proc.call(\"hello\", \"lo\")", "true");
}

#[test]
fn method_objects_batch() {
    // `obj.method(:name)` captures a bound, callable Method.
    eq("m = \"hello\".method(:upcase); m.call", "\"HELLO\"");
    eq("[1,2,3].method(:size).call", "3");
    eq("m = 5.method(:+); m.call(3)", "8");
    eq("\"x\".method(:+).call(\"y\")", "\"xy\"");
    // `&method` block-pass: the Method feeds `map`/`each`/… as a proc.
    eq("[\"a\",\"b\"].map(&\"x\".method(:+))", "[\"xa\", \"xb\"]");
    eq("[1,2,3].map(&5.method(:+))", "[6, 7, 8]");
    // `#name`, `#to_proc`, `#is_a?`.
    eq("\"hello\".method(:upcase).name", ":upcase");
    eq("[1,2,3].method(:size).name", ":size");
    eq("\"hello\".method(:upcase).to_proc.call", "\"HELLO\"");
    eq("5.method(:+).to_proc.call(3)", "8");
    eq("\"hello\".method(:upcase).is_a?(Method)", "true");
    // `#arity` and `#call` on a user-defined method.
    eq(
        "class Foo\n  def bar(a,b); a+b; end\n  def baz; 42; end\n  def qux(*a); a; end\nend\nFoo.new.method(:bar).call(3,4)",
        "7",
    );
    eq(
        "class Foo\n  def bar(a,b); a+b; end\nend\nFoo.new.method(:bar).arity",
        "2",
    );
    eq(
        "class Foo\n  def baz; 42; end\nend\nFoo.new.method(:baz).arity",
        "0",
    );
    eq(
        "class Foo\n  def qux(*a); a; end\nend\nFoo.new.method(:qux).arity",
        "-1",
    );
    eq(
        "class Foo\n  def qux(*a); a; end\nend\nFoo.new.method(:qux).call(1,2,3)",
        "[1, 2, 3]",
    );
}

/// A source that yields TWO values per iteration reshapes the block argument and
/// the collected element independently. These assert both halves of MRI's split
/// at once, so a change that "fixes" one by projecting the buffer fails here.
#[test]
fn multi_yield_reshapes_block_and_element_independently() {
    let e = "e = [10, 20].each_with_index\n";
    // Block sees the first value; the answer keeps the packed pair.
    eq(&format!("{e}e.take_while {{ |x| x == 10 }}"), "[[10, 0]]");
    eq(&format!("{e}e.count {{ |x| x.is_a?(Array) }}"), "0");
    eq(&format!("{e}e.find_index {{ |x| x.is_a?(Array) }}"), "nil");
    eq(&format!("{e}e.all? {{ |x| x.is_a?(Array) }}"), "false");
    eq(&format!("{e}e.any? {{ |x| x.is_a?(Array) }}"), "false");
    eq(&format!("{e}e.none? {{ |x| x.is_a?(Array) }}"), "true");
    // The other half of the split: these DO see the packed pair.
    eq(
        &format!("{e}e.select {{ |x| x.is_a?(Array) }}"),
        "[[10, 0], [20, 1]]",
    );
    eq(
        &format!("{e}e.drop_while {{ |x| x == 10 }}"),
        "[[10, 0], [20, 1]]",
    );
    eq(&format!("{e}e.find {{ |x| x == 20 }}"), "nil");
    // Ruby's binding rules do the reshaping, so a splat collects both values.
    eq(&format!("{e}e.map {{ |*a| a }}"), "[[10, 0], [20, 1]]");
    eq(&format!("{e}e.map {{ |x| x }}"), "[10, 20]");
    eq(
        &format!("{e}e.take_while {{ |*a| a[0] == 10 }}"),
        "[[10, 0]]",
    );
    // `y.yield a, b` yields two values; `y << [a, b]` yields one that is an array.
    eq(
        "Enumerator.new { |y| y.yield 1, 2; y.yield 3, 4 }.take_while { |a| a < 3 }",
        "[[1, 2]]",
    );
    eq(
        "Enumerator.new { |y| y << [1, 2]; y << [3, 4] }.map { |a| a }",
        "[[1, 2], [3, 4]]",
    );
    // `each_entry` is the one that always packs.
    eq(
        &format!("{e}got = []\ne.each_entry {{ |x| got << x }}\ngot"),
        "[[10, 0], [20, 1]]",
    );
}

/// An Enumerator answers the object it iterates, which its buffer cannot
/// reconstruct — `each_cons` windows overlap, and `each_with_object` answers the
/// memo. `.lazy` over one has its own split, measured separately from the eager
/// one (lazy `drop_while` sees the first value, eager `drop_while` the pair).
#[test]
fn enumerator_source_and_lazy_pipeline() {
    eq("[1, 2, 3, 4].each_slice(2).each { |x| x }", "[1, 2, 3, 4]");
    eq("[1, 2, 3].each_cons(2).each { |x| x }", "[1, 2, 3]");
    eq("[10, 20].each_with_index.each { |x| x }", "[10, 20]");
    eq("[10, 20].each_with_object([]).each { |x| x }", "[]");
    eq(
        "[1, 2, 3, 4].each_slice(2).inspect",
        "\"#<Enumerator: [1, 2, 3, 4]:each_slice(2)>\"",
    );
    // Block-less `each_with_object` is an Enumerator of `[elem, memo]` pairs.
    eq("[10, 20].each_with_object([]).to_a", "[[10, []], [20, []]]");
    // A lazy pipeline over a source that is not an Array must not be empty.
    eq("{a: 1, b: 2}.lazy.map { |k, v| k }.to_a", "[:a, :b]");
    eq(
        "{a: 1, b: 2}.lazy.select { |k, v| v < 2 }.to_a",
        "[[:a, 1]]",
    );
    eq(
        "Enumerator.new { |y| y << 1; y << 2 }.lazy.map { |x| x * 2 }.to_a",
        "[2, 4]",
    );
    let e = "e = [10, 20].each_with_index\n";
    eq(&format!("{e}e.lazy.map {{ |x| x }}.to_a"), "[10, 20]");
    eq(
        &format!("{e}e.lazy.take_while {{ |x| x == 10 }}.to_a"),
        "[[10, 0]]",
    );
    eq(
        &format!("{e}e.lazy.drop_while {{ |x| x == 10 }}.to_a"),
        "[[20, 1]]",
    );
    eq(
        &format!("{e}e.lazy.select {{ |x| x.is_a?(Array) }}.to_a"),
        "[[10, 0], [20, 1]]",
    );
}

/// A `break` in a block a lazy pipeline stored escapes a call that already
/// returned, so MRI raises instead of unwinding. Before, the signal escaped and
/// silently swallowed the statement.
#[test]
fn break_from_a_stored_lazy_block_raises() {
    eq(
        "begin\n  [1, 2].lazy.map { break 7 }.to_a\nrescue LocalJumpError => e\n  e.message\nend",
        "\"break from proc-closure\"",
    );
    eq(
        "begin\n  [1, 2].lazy.select { break }.first(1)\nrescue LocalJumpError => e\n  e.message\nend",
        "\"break from proc-closure\"",
    );
    // A block written on a real iterating call still breaks out of it.
    eq("[1, 2].map { break 7 }", "7");
    eq("[1, 2].lazy.map { |x| x * 2 }.first(1)", "[2]");
}

/// The same rule, reached the other way: a `break` in a proc whose home
/// invocation has RETURNED raises rather than unwinding, and it raises at the
/// call, so a `rescue` catches it and the program goes on.
///
/// Before, the signal escaped unclaimed and silently abandoned the rest of the
/// statement — `p pr.call` printed nothing and the process exited 0.
///
/// The boundary is a property of the PROC, not of the stack: `[1].each { pr.call }`
/// raises even though `each` owns a `break` of its own, so a count of owners on
/// the stack cannot be the rule. Every case below was measured on ruby 4.0.6.
#[test]
fn break_from_a_proc_whose_home_has_returned_raises() {
    // `Kernel#proc` returns the object, so the invocation the block was passed
    // to is already gone by the time it is called.
    let caught = "begin\n  %s\nrescue LocalJumpError => e\n  [e.class.name, e.reason]\nend";
    for orphan in [
        "pr = proc { break 1 }; pr.call",
        "pr = proc { break 1 }; [1].each(&pr)",
        // An owner on the stack is irrelevant when it is not this proc's.
        "pr = proc { break 1 }; [1].each { pr.call }",
        // A block captured with `&b` and returned outlives the call it was
        // written on, exactly as a `proc` object does.
        "def keep(&b) = b\nkeep { break 1 }.call",
        "def gen = proc { break 7 }\ngen.call",
    ] {
        eq(
            &caught.replace("%s", orphan),
            "[\"LocalJumpError\", :break]",
        );
    }

    // And the column that must NOT raise: a lambda's `break` is a return, and a
    // block whose call is still on the stack breaks out of that call.
    eq("lambda { break 1 }.call", "1");
    eq("def run(&b) = b.call\nrun { break 1 }\n:after", ":after");
    eq("def m(&b) = b.call\nm { break 2 }", "2");
    eq("[1, 2].map { break 9 }", "9");
}

/// An Enumerator and a lazy pipeline name the object they were built from.
#[test]
fn enumerator_and_lazy_inspect_name_their_receiver() {
    eq("[1, 2].lazy.inspect", "\"#<Enumerator::Lazy: [1, 2]>\"");
    eq(
        "[1, 2].lazy.map { }.select { }.inspect",
        "\"#<Enumerator::Lazy: #<Enumerator::Lazy: #<Enumerator::Lazy: [1, 2]>:map>:select>\"",
    );
    eq(
        "[1, 2].lazy.take(2).inspect",
        "\"#<Enumerator::Lazy: #<Enumerator::Lazy: [1, 2]>:take(2)>\"",
    );
    eq("{a: 1}.lazy.inspect", "\"#<Enumerator::Lazy: {a: 1}>\"");
    eq(
        "(1..3).each_with_index.inspect",
        "\"#<Enumerator: 1..3:each_with_index>\"",
    );
    eq(
        "[1, 2].each.map.inspect",
        "\"#<Enumerator: #<Enumerator: [1, 2]:each>:map>\"",
    );
    eq("(1..3).each_with_index.each { |x| x }", "1..3");
}

/// A built-in's `#arity`/`#owner`/`#parameters` come from the table of what MRI
/// declares (`src/arity_table.rs`), so the assertions here are the encoding
/// itself: a fixed count when every parameter is required, `-(required + 1)` once
/// anything is optional or variadic, and the DEFINING module as the owner.
#[test]
fn builtin_method_shapes_match_mri() {
    // Fixed arity, then optional, then variadic-after-one-required.
    eq("3.method(:*).arity", "1");
    eq("3.method(:divmod).arity", "1");
    eq("3.method(:times).arity", "0");
    eq("3.method(:round).arity", "-1");
    eq("[1, 2].method(:pack).arity", "-2");
    // The owner is the module that defines it, which is rarely the receiver's
    // own class.
    eq("3.method(:between?).owner.to_s", "\"Comparable\"");
    eq("3.method(:puts).owner.to_s", "\"Kernel\"");
    eq("3.method(:*).owner.to_s", "\"Integer\"");
    eq("[1, 2].method(:each_slice).owner.to_s", "\"Enumerable\"");
    eq("[1, 2].method(:map).owner.to_s", "\"Array\"");
    eq("{a: 1}.method(:map).owner.to_s", "\"Enumerable\"");
    // A class receiver resolves the singleton chain, then `Class`/`Module`.
    eq("Integer.method(:sqrt).arity", "1");
    eq("Integer.method(:sqrt).owner.to_s", "\"#<Class:Integer>\"");
    eq("Integer.method(:name).owner.to_s", "\"Module\"");
    // `Array` defines its own `new`; `Hash` inherits `Class#new`.
    eq("Array.method(:new).owner.to_s", "\"#<Class:Array>\"");
    eq("Hash.method(:new).owner.to_s", "\"Class\"");
    // An UnboundMethod looks its name up as an INSTANCE method instead.
    eq("Integer.instance_method(:to_s).owner.to_s", "\"Integer\"");
    eq("3.method(:to_s).unbind.owner.to_s", "\"Integer\"");
    eq("Integer.method(:to_s).owner.to_s", "\"Module\"");
    // Native code has no written parameter names: MRI reports one-element entries.
    eq("3.method(:+).parameters", "[[:req]]");
    eq("3.method(:round).parameters", "[[:rest]]");
    eq(
        "[1, 2].method(:pack).parameters",
        "[[:req, :fmt], [:key, :buffer]]",
    );
    // A subclass of a built-in inherits the built-in's owners.
    eq(
        "class ESub < Array; end; ESub.new.method(:each).owner.to_s",
        "\"Array\"",
    );
    eq(
        "class ESub2 < Array; end; ESub2.new.method(:each_slice).owner.to_s",
        "\"Enumerable\"",
    );
    // `curry` reads the same arity.
    eq("3.method(:+).curry[4]", "7");
}

/// A built-in refuses a wrong argument count the way MRI does — a rescuable
/// `ArgumentError` carrying MRI's exact wording — instead of reading a missing
/// `args[0]` and panicking the interpreter. Every case below is one MRI answers
/// identically; each also pins a property of the measured table behind the check
/// that a plausible-looking implementation gets wrong.
#[test]
fn builtin_arg_counts_raise_instead_of_panicking() {
    // A helper that turns the raised message into the value under test.
    let m = |call: &str| format!("begin\n  {call}\nrescue ArgumentError => e\n  e.message\nend");
    let raises = |call: &str, msg: &str| eq(&m(call), &format!("{msg:?}"));

    raises(
        "1.send(:+)",
        "wrong number of arguments (given 0, expected 1)",
    );
    raises(
        "[1, 2].fetch",
        "wrong number of arguments (given 0, expected 1..2)",
    );
    raises(
        "1.respond_to?",
        "wrong number of arguments (given 0, expected 1..2)",
    );
    // `Method#arity` reports -1 here and cannot express the real 1..2, which is
    // why the range is measured against the reference interpreter instead.
    raises(
        "\"abc\".center",
        "wrong number of arguments (given 0, expected 1..2)",
    );
    raises(
        "\"abc\".split(1, 2, 3)",
        "wrong number of arguments (given 3, expected 0..2)",
    );

    // MRI's "expected" clause is its MESSAGE, not its range: `Range#min` prints
    // "expected 1" and still accepts zero arguments. Reading the minimum off the
    // clause would reject the first line here.
    eq("(1..3).min", "1");
    raises(
        "(1..3).min(1, 2)",
        "wrong number of arguments (given 2, expected 1)",
    );

    // `Class#new` forwards to `initialize`, so its shape belongs to the class
    // being constructed. A row measured on `String.new` would cap every
    // constructor in the language at one argument.
    eq("Range.new(1, 3)", "1..3");
    eq("Struct.new(:a, :b).new(1, 2).b", "2");

    // `Data#with` declares `[[:rest]]` and takes nothing but keywords, which the
    // parser hands over as one trailing Hash. A keyword column read off the
    // declaration rather than measured would reject this.
    eq("Data.define(:x).new(x: 1).with(x: 9).x", "9");

    // A block widens `String#sub`: two arguments without one, the pattern alone
    // with one. Both halves are measured, and the widened form is implemented
    // rather than merely permitted.
    raises(
        "\"aXb\".sub(\"X\")",
        "wrong number of arguments (given 1, expected 2)",
    );
    eq("\"aXb\".sub(\"X\") { \"Y\" }", "\"aYb\"");
    eq("\"aXbX\".gsub(\"X\") { |c| c.downcase }", "\"axbx\"");
    // A String pattern is a literal one, and it still sets `$~` for the block.
    eq("\"a.c\".gsub(\".\") { $~[0] * 2 }", "\"a..c\"");
}

/// A written method describes itself: required-vs-optional positionals, required
/// keywords, and the module it was defined in.
#[test]
fn written_method_shapes_match_mri() {
    eq(
        "class EW\n  def m(a, b = 1, *c, d:, e: 2, **f, &g); end\nend\nEW.new.method(:m).parameters",
        "[[:req, :a], [:opt, :b], [:rest, :c], [:keyreq, :d], [:key, :e], [:keyrest, :f], [:block, :g]]",
    );
    eq(
        "class EW2\n  def m(a, *b, c); end\nend\nEW2.new.method(:m).parameters",
        "[[:req, :a], [:rest, :b], [:req, :c]]",
    );
    eq("module EM\n  def mm(a); end\nend\nclass EC\n  include EM\nend\nEC.new.method(:mm).owner.to_s",
        "\"EM\"");
    // A `define_method` body reports the block's shape, checked strictly.
    eq(
        "class ED\n  define_method(:d) { |x, y = 1| }\nend\n[ED.new.method(:d).arity, ED.new.method(:d).parameters]",
        "[-2, [[:req, :x], [:opt, :y]]]",
    );
    // `||` in parameter position is an EMPTY parameter list, not the operator.
    eq("proc { || 1 }.call", "1");
    eq("proc { || }.arity", "0");
    eq("[1, 2].map { || 5 }", "[5, 5]");
}

#[test]
fn block_and_lambda_splat_params() {
    // Symbol#to_proc forwards surplus args, so it works as a reduce operator.
    eq("[1, 2, 3, 4].inject(&:+)", "10");
    eq("[1, 2, 3, 4].reduce(&:*)", "24");
    eq("[1, 2, 3].reduce(10, &:+)", "16");
    // A `*rest` block param collects the surplus positional args into an array.
    eq(
        "r = []; [1, 2, 3].each { |*x| r << x }; r",
        "[[1], [2], [3]]",
    );
    eq("[[1, 2], [3, 4]].map { |*a| a }", "[[[1, 2]], [[3, 4]]]");
    eq(
        "[1, 2, 3].map { |x, *rest| [x, rest] }",
        "[[1, []], [2, []], [3, []]]",
    );
    // Lambda splat params.
    eq("sq = ->(*a) { a.sum }; sq.call(1, 2, 3)", "6");
    eq("f = ->(a, *b) { [a, b] }; f.call(1, 2, 3)", "[1, [2, 3]]");
    // Auto-splat of a two-param block over pair elements still works.
    eq("[[1, 10], [2, 20]].map { |k, v| k + v }", "[11, 22]");
}

#[test]
fn string_split_semantics() {
    // Limit keeps at most N fields; the last holds the remainder.
    eq("\"a,b,c,d\".split(\",\", 2)", "[\"a\", \"b,c,d\"]");
    // A capture group in the pattern is interleaved into the result.
    eq(
        "\"a1b2c\".split(/(\\d)/)",
        "[\"a\", \"1\", \"b\", \"2\", \"c\"]",
    );
    // Trailing empty fields are dropped at the default limit, kept when negative.
    eq("\"a,b,c,,\".split(\",\")", "[\"a\", \"b\", \"c\"]");
    eq("\"a,b,,\".split(\",\", -1)", "[\"a\", \"b\", \"\", \"\"]");
    // Leading empty fields are always kept.
    eq("\",a,b\".split(\",\")", "[\"\", \"a\", \"b\"]");
    // Empty separator splits into characters; awk mode on a single space.
    eq(
        "\"hello\".split(\"\")",
        "[\"h\", \"e\", \"l\", \"l\", \"o\"]",
    );
    eq("\"a b  c\".split(\" \")", "[\"a\", \"b\", \"c\"]");
    eq("\"\".split(\",\")", "[]");
}

#[test]
fn string_slice_bang_and_eql() {
    eq(
        "s = \"hello\"; x = s.slice!(1, 2); [x, s]",
        "[\"el\", \"hlo\"]",
    );
    eq("s = \"hello\"; s.slice!(0); s", "\"ello\"");
    eq("s = \"hello\"; s.slice!(\"ell\"); s", "\"ho\"");
    eq("\"abc\".eql?(\"abc\")", "true");
    eq("\"abc\".eql?(:abc)", "false");
}

#[test]
fn endless_and_beginless_ranges() {
    // Endless / beginless ranges as slice indices for strings and arrays.
    eq("\"hello\"[2..]", "\"llo\"");
    eq("\"hello\"[..2]", "\"hel\"");
    eq("\"hello\"[..-2]", "\"hell\"");
    eq("[1, 2, 3, 4, 5][2..]", "[3, 4, 5]");
    eq("[1, 2, 3, 4, 5][..2]", "[1, 2, 3]");
    eq("[1, 2, 3, 4, 5][1...3]", "[2, 3]");
    eq("s = \"hello\"; s.slice!(2..); s", "\"he\"");
    // Endless-range methods that don't need an upper bound.
    eq("(1..).first(3)", "[1, 2, 3]");
    eq("(1..).take(5)", "[1, 2, 3, 4, 5]");
    eq("(10..).min", "10");
    eq("(5..).include?(100)", "true");
    eq("(5..).cover?(2)", "false");
    eq(
        "r = []; (1..).each { |i| break if i > 4; r << i }; r",
        "[1, 2, 3, 4]",
    );
    // Beginless-range membership.
    eq("(..5).include?(3)", "true");
    eq("(..5).cover?(10)", "false");
    // Materializing an endless range raises rather than hanging.
    raises(
        "(1..).to_a",
        "RangeError",
        "cannot convert endless range to an array",
    );
}

#[test]
fn format_positional_and_case_and_tr() {
    // `%N$` positional arguments; reuse and out-of-order both work.
    eq("\"%2$s %1$s\" % [\"a\", \"b\"]", "\"b a\"");
    eq("\"%1$s %1$s\" % [\"x\"]", "\"x x\"");
    eq("\"%2$s=%1$d\" % [7, \"k\"]", "\"k=7\"");
    eq("\"%1$05d\" % [42]", "\"00042\"");
    // `:ascii` case option leaves non-ASCII untouched; default is full Unicode.
    eq("\"groß\".upcase(:ascii)", "\"GROß\"");
    eq("\"ÜBER\".downcase(:ascii)", "\"Über\"");
    eq("\"groß\".upcase", "\"GROSS\"");
    // A descending tr range raises ArgumentError.
    raises(
        "\"12345\".tr(\"0-9\", \"9-0\")",
        "ArgumentError",
        "invalid range \"9-0\" in string transliteration",
    );
    eq("\"hello\".tr(\"a-y\", \"*\")", "\"*****\"");
}

#[test]
fn bignum_arithmetic() {
    // Integers auto-promote past i64 instead of overflowing.
    eq("9223372036854775807 + 1", "9223372036854775808");
    eq("2 ** 64", "18446744073709551616");
    eq("2 ** 100", "1267650600228229401496703205376");
    eq("1 << 64", "18446744073709551616");
    eq("(10 ** 20) & 255", "0");
    eq("(2 ** 64) + (2 ** 64)", "36893488147419103232");
    eq("(2 ** 64) / 3", "6148914691236517205");
    eq("(2 ** 64) % 7", "2");
    eq("(2 ** 64) > (2 ** 63)", "true");
    eq("(2 ** 64) == (2 ** 64)", "true");
    eq("(2 ** 64).to_s(16)", "\"10000000000000000\"");
    eq("(2 ** 64).bit_length", "65");
    eq("(2 ** 64).class", "Integer");
    // Factorials stay exact.
    eq(
        "def fact(n); (1..n).reduce(1) { |a, b| a * b }; end; fact(30)",
        "265252859812191058636308480000000",
    );
}

#[test]
fn float_to_s_matches_ruby() {
    eq("1e20", "1.0e+20");
    eq("0.00001", "1.0e-05");
    eq("0.0001", "0.0001");
    eq("1000000.0", "1000000.0");
    eq("(2 ** 64).to_f", "1.8446744073709552e+19");
    eq("1.0 / 0", "Infinity");
}

#[test]
fn set_type() {
    eq("Set.new([1, 2, 3, 2, 1]).to_a", "[1, 2, 3]");
    eq("Set[1, 2, 3]", "Set[1, 2, 3]");
    eq(
        "s = Set.new([1, 2]); s.add(3); s << 4; s.to_a",
        "[1, 2, 3, 4]",
    );
    eq("Set[1, 2, 3].include?(2)", "true");
    eq("Set[1, 2, 3] | Set[3, 4, 5]", "Set[1, 2, 3, 4, 5]");
    eq("Set[1, 2, 3] & Set[2, 3, 4]", "Set[2, 3]");
    eq("Set[1, 2, 3] - Set[2]", "Set[1, 3]");
    eq("Set[1, 2, 3] ^ Set[2, 3, 4]", "Set[1, 4]");
    eq("Set[1, 2].subset?(Set[1, 2, 3])", "true");
    eq("Set[1, 2, 3].superset?(Set[1, 2])", "true");
    eq("Set[1, 2, 3] == Set[3, 2, 1]", "true");
    eq("Set[1, 2, 3].size", "3");
    eq("Set[1, 2, 3].map { |x| x * 2 }", "[2, 4, 6]");
    eq("Set[1, 2].disjoint?(Set[3, 4])", "true");
}

#[test]
fn bitwise_operators_dispatch_by_type() {
    // `&`/`|`/`^` are methods: Integer bit ops, Array/Set algebra, boolean logic.
    eq("5 & 3", "1");
    eq("5 | 2", "7");
    eq("[1, 2, 3] & [2, 3, 4]", "[2, 3]");
    eq("[1, 2] | [2, 3]", "[1, 2, 3]");
    eq("[1, 2, 3, 2] - [2]", "[1, 3]");
    eq("true & false", "false");
    eq("true | false", "true");
    eq("false ^ true", "true");
}

#[test]
fn struct_type() {
    eq("Point = Struct.new(:x, :y); Point.new(1, 2).x", "1");
    eq(
        "Point = Struct.new(:x, :y); p = Point.new(1, 2); p.y = 5; p.y",
        "5",
    );
    eq("Point = Struct.new(:x, :y); Point.new(1, 2).to_a", "[1, 2]");
    eq(
        "Point = Struct.new(:x, :y); Point.new(1, 2).to_h",
        "{x: 1, y: 2}",
    );
    eq(
        "Point = Struct.new(:x, :y); Point.new(1, 2).members",
        "[:x, :y]",
    );
    eq(
        "Point = Struct.new(:x, :y); Point.new(1, 2) == Point.new(1, 2)",
        "true",
    );
    eq(
        "Point = Struct.new(:x, :y); Point.new(1, 2) == Point.new(1, 3)",
        "false",
    );
    eq("Point = Struct.new(:x, :y); Point.new(1, 2)[0]", "1");
    eq("Point = Struct.new(:x, :y); Point.new(1, 2)[:y]", "2");
    eq("Config = Struct.new(:host, :port, keyword_init: true); Config.new(host: \"h\", port: 80).port", "80");
    // The anonymous struct is named after the constant it is bound to.
    eq(
        "Point = Struct.new(:x, :y); Point.new(3, 4).inspect",
        "\"#<struct Point x=3, y=4>\"",
    );
}

#[test]
fn heredocs() {
    // Plain heredoc interpolates; the body keeps its own newlines.
    eq("x = <<END\nhello\nworld\nEND\nx", "\"hello\\nworld\\n\"");
    // Squiggly `<<~` strips the common leading indentation.
    eq("x = <<~TXT\n  a\n  b\nTXT\nx", "\"a\\nb\\n\"");
    // Interpolation inside a heredoc.
    eq("n = \"Bob\"\n<<~MSG\n  Hi #{n}\nMSG", "\"Hi Bob\\n\"");
    // Single-quoted delimiter is a literal (no interpolation).
    eq("<<'RAW'\nno #{x} here\nRAW", "\"no \\#{x} here\\n\"");
    // Squiggly keeps relative indentation.
    eq("<<~A\n  x\n    y\n  z\nA", "\"x\\n  y\\nz\\n\"");
    // `<<` is still the shift operator in value context.
    eq("a = []; a << 1 << 2; a", "[1, 2]");
}

#[test]
fn rational_numbers() {
    eq("Rational(1, 2)", "(1/2)");
    eq("Rational(6, 4)", "(3/2)"); // reduced to lowest terms
    eq("Rational(3, 4) + Rational(1, 4)", "(1/1)");
    eq("Rational(1, 2) + Rational(1, 3)", "(5/6)");
    eq("Rational(1, 2) * 4", "(2/1)");
    eq("Rational(1, 2) ** 3", "(1/8)");
    eq("Rational(1, 2) < Rational(2, 3)", "true");
    eq("Rational(2, 4) == Rational(1, 2)", "true");
    eq("Rational(1, 2).to_f", "0.5");
    eq("Rational(1, 2).numerator", "1");
    eq("Rational(1, 2).denominator", "2");
    eq("Rational(3, 2).to_i", "1");
    eq("Rational(-3, 4).abs", "(3/4)");
    // Literal `Nr` suffix; a Float operand demotes the result to Float.
    eq("1r + 2r", "(3/1)");
    eq("3 / 4r", "(3/4)");
    eq("Rational(1, 2) + 0.5", "1.0");
}

#[test]
fn complex_numbers() {
    eq("Complex(3, 4)", "(3+4i)");
    eq("Complex(3, -4)", "(3-4i)");
    eq("Complex(1, 2) + Complex(3, 4)", "(4+6i)");
    eq("Complex(1, 2) - Complex(2, 3)", "(-1-1i)");
    eq("Complex(1, 2) * Complex(3, 4)", "(-5+10i)");
    eq("Complex(3, 4).real", "3");
    eq("Complex(3, 4).imaginary", "4");
    eq("Complex(3, 4).abs", "5.0");
    eq("Complex(3, 4).conjugate", "(3-4i)");
    eq("Complex(3, 4) == Complex(3, 4)", "true");
    // Imaginary literal and real-number promotion.
    eq("1i", "(0+1i)");
    eq("2 + 3i", "(2+3i)");
    eq("[Complex(1, 1), Complex(2, 2)].reduce(:+)", "(3+3i)");
}

#[test]
fn pattern_matching_case_in() {
    // Array patterns bind elements; splat collects the middle/rest.
    eq("case [1, 2]; in [a, b]; a + b; end", "3");
    eq(
        "case [1, 2, 3, 4]; in [first, *rest]; rest; end",
        "[2, 3, 4]",
    );
    eq("case [1, 2, 3]; in [a, *, c]; [a, c]; end", "[1, 3]");
    // Hash patterns bind by key (shorthand) or match a subpattern.
    eq(
        "case {name: \"Al\", age: 30}; in {name:, age:}; \"#{name}:#{age}\"; end",
        "\"Al:30\"",
    );
    eq(
        "case {t: \"c\", r: 5}; in {t: \"c\", r: Integer => n}; n; end",
        "5",
    );
    // Type patterns with binding, ordered by clause.
    eq("case 5; in String; :s; in Integer => n; n * 2; end", "10");
    // Ranges, alternatives, and pins.
    eq("case 7; in 1..5; :lo; in 6..10; :hi; end", ":hi");
    eq("case 3; in 1 | 2 | 3; :small; else; :big; end", ":small");
    eq("x = 5; case 5; in ^x; :pinned; end", ":pinned");
    // Guards, nesting, and the whole-match `=> name` binding.
    eq(
        "case [1, 2]; in [a, b] if a < b; :ok; else; :no; end",
        ":ok",
    );
    eq("case [1, [2, 3]]; in [a, [b, c]]; a + b + c; end", "6");
    eq(
        "case [1, 2]; in [Integer, Integer] => pair; pair; end",
        "[1, 2]",
    );
    // No matching clause and no else raises. A single-pattern match names the
    // unmatched value and why its pattern failed, as MRI's message does.
    raises(
        "case 99; in 1; :x; end",
        "NoMatchingPatternError",
        "99: 1 === 99 does not return true",
    );
}

#[test]
fn method_missing_and_respond_to_missing() {
    // method_missing handles otherwise-undefined calls, with args and a block.
    eq(
        "class P; def method_missing(n, *a); \"#{n}:#{a.inspect}\"; end; end; P.new.foo(1, 2)",
        "\"foo:[1, 2]\"",
    );
    eq(
        "class P; def method_missing(n, *a, &b); b.call(a.first); end; end; P.new.x(5) { |v| v * 2 }",
        "10",
    );
    // respond_to? consults respond_to_missing?.
    eq(
        "class P; def method_missing(n,*a); n; end; def respond_to_missing?(n, _=false); n == :ok; end; end; \
         p = P.new; [p.respond_to?(:ok), p.respond_to?(:no)]",
        "[true, false]",
    );
    // A class with no method_missing still raises.
    raises(
        "class Q; end; Q.new.nope",
        "NoMethodError",
        "undefined method 'nope' for an instance of Q",
    );
    // A proxy forwards calls (incl. a block through a splat) via method_missing.
    eq(
        "class Px; def initialize(t); @t = t; end; def method_missing(n, *a, &b); @t.send(n, *a, &b); end; end; \
         Px.new([1, 2, 3]).map { |x| x * 2 }",
        "[2, 4, 6]",
    );
}

#[test]
fn class_variables() {
    // A class variable is shared across all instances of the class.
    eq(
        "class C; @@n = 0; def initialize; @@n += 1; end; def self.count; @@n; end; end; \
         C.new; C.new; C.new; C.count",
        "3",
    );
    // Shared through the superclass chain.
    eq(
        "class Base; @@v = \"a\"; def self.get; @@v; end; end; \
         class Sub < Base; def self.set(x); @@v = x; end; end; Sub.set(\"b\"); Base.get",
        "\"b\"",
    );
    // Mutating a shared collection is visible everywhere.
    eq(
        "class L; @@items = []; def add(x); @@items << x; end; def all; @@items; end; end; \
         a = L.new; a.add(1); L.new.add(2); a.all",
        "[1, 2]",
    );
    // Class-body statements (constant assignment) now run at definition time.
    eq(
        "class K; MSG = \"hi\"; def m; MSG; end; end; K.new.m",
        "\"hi\"",
    );
}

#[test]
fn define_method_metaprogramming() {
    // A block becomes an instance method taking arguments.
    eq(
        "class C; define_method(:double) { |x| x * 2 }; end; C.new.double(21)",
        "42",
    );
    // The method body runs with self = the receiver (accesses its ivars).
    eq(
        "class C; def initialize; @x = 10; end; define_method(:plus) { |n| @x + n }; end; \
         C.new.plus(5)",
        "15",
    );
    // Defined in a loop, each block captures its own binding.
    eq(
        "class C; [:a, :b].each { |s| define_method(s) { s.to_s } }; end; \
         [C.new.a, C.new.b]",
        "[\"a\", \"b\"]",
    );
    // define_method also works with a dynamically built name.
    eq("class C; define_method(\"m2\") { 99 }; end; C.new.m2", "99");
}

#[test]
fn method_aliases() {
    // alias_method makes a second name for a method.
    eq(
        "class C; def greet; \"hi\"; end; alias_method :hi, :greet; end; C.new.hi",
        "\"hi\"",
    );
    // The `alias` keyword form.
    eq(
        "class C; def size; 42; end; alias length size; end; C.new.length",
        "42",
    );
    // Aliases carry through arguments and access the receiver's ivars.
    eq(
        "class C; def initialize; @b = 100; end; def calc(x); x + @b; end; \
         alias_method :compute, :calc; end; C.new.compute(5)",
        "105",
    );
}

#[test]
fn lazy_enumerators() {
    // Infinite ranges are safe: only as many elements as needed are pulled.
    eq("(1..).lazy.map { |x| x * 2 }.first(5)", "[2, 4, 6, 8, 10]");
    eq("(1..).lazy.select { |x| x.even? }.first(3)", "[2, 4, 6]");
    eq(
        "(1..).lazy.select(&:odd?).map { |x| x * 10 }.first(3)",
        "[10, 30, 50]",
    );
    eq("(1..).lazy.map { |x| x * x }.take(4).to_a", "[1, 4, 9, 16]");
    eq(
        "(1..).lazy.filter_map { |x| x * 2 if x.odd? }.first(3)",
        "[2, 6, 10]",
    );
    eq("(1..).lazy.drop(3).first(2)", "[4, 5]");
    // Finite sources materialize fully with to_a/force.
    eq(
        "[1, 2, 3, 4, 5].lazy.map { |x| x * x }.select { |x| x > 5 }.to_a",
        "[9, 16, 25]",
    );
    eq("(1..20).lazy.take_while { |x| x < 5 }.to_a", "[1, 2, 3, 4]");
    eq(
        "[1, 2, 3].lazy.flat_map { |x| [x, -x] }.force",
        "[1, -1, 2, -2, 3, -3]",
    );
}

#[test]
fn enumerator_external_iteration() {
    // Block-less `each` yields an Enumerator advanced by `next`.
    eq("e = [1, 2, 3].each; [e.next, e.next, e.next]", "[1, 2, 3]");
    // `peek` reads the pending element without advancing the cursor.
    eq(
        "e = [10, 20].each; [e.peek, e.next, e.peek]",
        "[10, 10, 20]",
    );
    // `rewind` resets the cursor to the start.
    eq("e = [1, 2, 3].each; e.next; e.rewind; e.next", "1");
    // `size` reports the buffered length.
    eq("[5, 6, 7].each.size", "3");
    // Running off the end raises StopIteration.
    eq(
        "e = [1].each; e.next; begin; e.next; rescue StopIteration => x; x.message; end",
        "\"iteration reached an end\"",
    );
    // Block-less `map` yields the original elements for external iteration.
    eq("e = [1, 2, 3].map; [e.next, e.next]", "[1, 2]");
    // Block-less `each_with_index` yields `[elem, index]` pairs.
    eq(
        "e = %w[a b].each_with_index; [e.next, e.next]",
        "[[\"a\", 0], [\"b\", 1]]",
    );
    // Enumerable methods still delegate to the buffer.
    eq("[1, 2, 3].each.to_a", "[1, 2, 3]");
    eq(
        "[1, 2, 3].each_with_index.map { |x, i| x * i }",
        "[0, 2, 6]",
    );
}

#[test]
fn enumerator_with_index_and_object() {
    // `map.with_index` collects the block's results.
    eq(
        "[10, 20, 30].map.with_index { |x, i| [x, i] }",
        "[[10, 0], [20, 1], [30, 2]]",
    );
    // An explicit start offset.
    eq(
        "[10, 20, 30].map.with_index(1) { |x, i| \"#{i}:#{x}\" }",
        "[\"1:10\", \"2:20\", \"3:30\"]",
    );
    // `select.with_index` filters by the block's truthiness.
    eq(
        "[10, 20, 30].select.with_index { |x, i| i.even? }",
        "[10, 30]",
    );
    // `reject.with_index` keeps the falsy ones.
    eq("[10, 20, 30].reject.with_index { |x, i| i.even? }", "[20]");
    // `each.with_index` runs for side effects and returns the elements.
    eq("[10, 20, 30].each.with_index { |x, i| x }", "[10, 20, 30]");
    // `with_index` block-less yields `[elem, offset+index]` pairs.
    eq("[10, 20].map.with_index.to_a", "[[10, 0], [20, 1]]");
    // `with_object` threads a memo through the block and returns it.
    eq(
        "[1, 2, 3].map.with_object([]) { |x, memo| memo << x * 2 }",
        "[2, 4, 6]",
    );
}

#[test]
fn time_utc() {
    // Broken-down UTC fields from an epoch.
    eq(
        "t = Time.at(1500000000).utc; [t.year, t.month, t.day, t.hour, t.min, t.sec]",
        "[2017, 7, 14, 2, 40, 0]",
    );
    eq("Time.at(0).utc.year", "1970");
    eq("Time.at(0).utc.wday", "4"); // 1970-01-01 was a Thursday
    eq("Time.at(86400).utc.yday", "2");
    // Building from fields.
    eq("Time.utc(2020, 1, 1).to_i", "1577836800");
    eq("Time.utc(2020, 2, 29, 12, 30, 15).to_i", "1582979415"); // leap day
    eq("Time.gm(1999, 12, 31, 23, 59, 59).to_i", "946684799");
    // to_s (no subsecond) and inspect (with subsecond).
    eq(
        "Time.at(1000000000).utc.to_s",
        "\"2001-09-09 01:46:40 UTC\"",
    );
    eq("Time.at(1.5).utc.inspect", "\"1970-01-01 00:00:01.5 UTC\"");
    // strftime.
    eq(
        "Time.at(1000000000).utc.strftime(\"%Y-%m-%d %H:%M:%S\")",
        "\"2001-09-09 01:46:40\"",
    );
    eq(
        "Time.at(1000000000).utc.strftime(\"%A, %B %d, %Y\")",
        "\"Sunday, September 09, 2001\"",
    );
    eq(
        "Time.at(1000000000).utc.strftime(\"%a %b %e %T %Z\")",
        "\"Sun Sep  9 01:46:40 UTC\"",
    );
    // Arithmetic and comparison.
    eq("Time.at(100) - Time.at(40)", "60.0");
    eq("(Time.at(100) + 3600).to_i", "3700");
    eq("Time.at(100) < Time.at(200)", "true");
    eq("Time.at(100) <=> Time.at(200)", "-1");
    eq("Time.at(100) == Time.at(100)", "true");
    eq(
        "[Time.at(30), Time.at(10), Time.at(20)].sort.map(&:to_i)",
        "[10, 20, 30]",
    );
    // Negative epoch (before 1970) via floor-division calendar math.
    eq("Time.at(-1).utc.year", "1969");
    eq(
        "t = Time.at(-1).utc; [t.month, t.day, t.hour, t.min, t.sec]",
        "[12, 31, 23, 59, 59]",
    );
}

#[test]
fn string_inspect_escaping() {
    // Named control escapes round-trip through inspect.
    eq("\"\\e[0m\"", "\"\\e[0m\""); // ESC -> \e
    eq("\"\\a\\b\\f\\v\\r\"", "\"\\a\\b\\f\\v\\r\"");
    eq("\"tab\\there\"", "\"tab\\there\"");
    eq("\"a\\nb\"", "\"a\\nb\"");
    // Control chars without a named escape use \uXXXX (uppercase, UTF-8).
    eq("\"\\x00\"", "\"\\u0000\"");
    eq("\"\\x01\\x1f\\x7f\"", "\"\\u0001\\u001F\\u007F\"");
    // `#` is escaped only before `{`/`@`/`$` (so the literal is unambiguous).
    eq("\"\\#{x}\"", "\"\\#{x}\"");
    eq("\"a # b\"", "\"a # b\"");
    // Quotes and backslashes.
    eq("\"say \\\"hi\\\"\"", "\"say \\\"hi\\\"\"");
    eq("\"a\\\\b\"", "\"a\\\\b\"");
    // Multibyte UTF-8 is verbatim.
    eq("\"café\"", "\"café\"");
    // Nested in a collection.
    eq("[\"a\\tb\", \"c\\x01d\"]", "[\"a\\tb\", \"c\\u0001d\"]");
}

#[test]
fn defined_operator() {
    // Undefined names return nil; defined ones return a description string.
    eq("defined?(nonexistent_xyz)", "nil");
    eq("x = 5; defined?(x)", "\"local-variable\"");
    eq("defined?(also_undefined)", "nil");
    // Constants (user, builtin class, module).
    eq("defined?(String)", "\"constant\"");
    eq("defined?(Math)", "\"constant\"");
    eq("CONST = 1; defined?(CONST)", "\"constant\"");
    eq("defined?(NoSuchConst)", "nil");
    // Instance / global variables.
    eq("defined?(@unset)", "nil");
    eq("@ivar = 1; defined?(@ivar)", "\"instance-variable\"");
    // Kernel methods and keyword literals.
    eq("defined?(puts)", "\"method\"");
    eq("defined?(nil)", "\"nil\"");
    eq("defined?(true)", "\"true\"");
    eq("defined?(self)", "\"self\"");
    // Assignment / method call / expression classifications (no evaluation).
    eq("x = 1; defined?(x = 10)", "\"assignment\"");
    eq("defined?(String.new)", "\"method\"");
    eq("defined?(1 + 1)", "\"method\"");
    eq("defined?([1, 2, 3])", "\"expression\"");
    // The bare (paren-less) form.
    eq("y = 1; defined? y", "\"local-variable\"");
    // Common guard patterns.
    eq("defined?(unknown_thing) ? :y : :n", ":n");
    eq("defined?(Integer) && :ok", ":ok");
}

#[test]
fn math_module() {
    // Functions.
    eq("Math.sqrt(25)", "5.0");
    eq("Math.sqrt(2)", "1.4142135623730951");
    eq("Math.cbrt(27)", "3.0");
    eq("Math.sin(0)", "0.0");
    eq("Math.cos(0)", "1.0");
    eq("Math.exp(0)", "1.0");
    eq("Math.log(Math::E)", "1.0");
    eq("Math.log(100, 10)", "2.0"); // change-of-base
    eq("Math.log2(8)", "3.0");
    eq("Math.log10(1000)", "3.0");
    eq("Math.hypot(3, 4)", "5.0");
    eq("Math.atan2(1, 1)", "0.7853981633974483");
    // Constants.
    eq("Math::PI", "3.141592653589793");
    eq("Math::E", "2.718281828459045");
    eq("Math::PI.round(5)", "3.14159");
    // Composed usage.
    eq("Math.sqrt(3 ** 2 + 4 ** 2)", "5.0");
    eq(
        "[1, 4, 9, 16].map { |n| Math.sqrt(n) }",
        "[1.0, 2.0, 3.0, 4.0]",
    );
    eq("r = 5; (Math::PI * r ** 2).round(2)", "78.54");
    eq("Math.sin(Math::PI / 2)", "1.0");
}

#[test]
fn endless_method_definitions() {
    // `def name(params) = expression` (Ruby 3+): single-expression body, no end.
    eq("def square(x) = x * x; square(5)", "25");
    eq("def greeting = \"hi\"; greeting", "\"hi\"");
    eq("def add(a, b) = a + b; add(3, 4)", "7");
    eq(
        "def double(x) = x * 2; [1, 2, 3].map { |n| double(n) }",
        "[2, 4, 6]",
    );
    // A ternary body and self-recursion.
    eq(
        "def fib(n) = n < 2 ? n : fib(n - 1) + fib(n - 2); fib(10)",
        "55",
    );
    // Inside a class, and a singleton (`def self.`) endless def.
    eq(
        "class C; def area(w, h) = w * h; end; C.new.area(3, 4)",
        "12",
    );
    eq(
        "class C; def self.build(n) = new; end; C.build(1).class == C",
        "true",
    );
    // Default arguments in an endless def.
    eq("def compute(x, y = 10) = x + y; compute(5)", "15");
    // Mixed with a normal def in the same class.
    eq(
        "class T; def initialize(c) = @c = c; def f = @c * 2; end; T.new(21).f",
        "42",
    );
}

#[test]
fn percent_literals() {
    // %q — single-quoted (no interpolation), various delimiters.
    eq("%q(hello world)", "\"hello world\"");
    eq("%q{braces}", "\"braces\"");
    eq("%q[brackets]", "\"brackets\"");
    eq("%q<angle>", "\"angle\"");
    eq("%q!bang!", "\"bang\"");
    eq("%q(nested (parens) work)", "\"nested (parens) work\"");
    // %Q — double-quoted (interpolation).
    eq("%Q(sum=#{2 * 3})", "\"sum=6\"");
    eq("x = 5; %Q(val is #{x})", "\"val is 5\"");
    // %r — Regexp, including flags and a paren-less command position.
    eq("%r{ab+c} =~ \"xabbbc\"", "1");
    eq("%r{[0-9]+}.match?(\"abc123\")", "true");
    eq("%r{ABC}i =~ \"xabc\"", "1");
    eq("\"Hello World\".scan(%r{\\w+})", "[\"Hello\", \"World\"]");
    // %s — Symbol.
    eq("%s(hello)", ":hello");
    // A plain regex literal as a paren-less command arg now parses.
    eq("/\\d+/.match(\"abc123\")[0]", "\"123\"");
    // Modulo is unaffected.
    eq("10 % 3", "1");
    eq("\"%05.2f\" % 3.14", "\"03.14\"");
}

#[test]
fn filter_map_transpose_string_index_radix() {
    // Array#filter_map maps and keeps truthy results.
    eq("[1, 2, 3, 4].filter_map { |x| x * 2 if x.even? }", "[4, 8]");
    eq("(1..10).filter_map { |x| x if x.odd? }", "[1, 3, 5, 7, 9]");
    // Array#transpose.
    eq("[[1, 2], [3, 4]].transpose", "[[1, 3], [2, 4]]");
    eq(
        "[[1, 2, 3], [4, 5, 6]].transpose",
        "[[1, 4], [2, 5], [3, 6]]",
    );
    eq("[].transpose", "[]");
    // String#[] with a Regexp or substring.
    eq("\"hello\"[/l+/]", "\"ll\"");
    eq("\"hello world\"[/\\w+/]", "\"hello\"");
    eq("\"hello\"[/xyz/]", "nil");
    eq("\"2024-01-15\"[/(\\d+)-(\\d+)/, 2]", "\"01\"");
    eq("\"hello\"[\"ll\"]", "\"ll\"");
    eq("\"hello\"[\"xyz\"]", "nil");
    // Radix integer literals.
    eq("0b1010", "10");
    eq("0o17", "15");
    eq("0xff", "255");
    eq("0b1111_0000", "240");
    eq("017", "15"); // leading-zero octal
    eq("0xDEAD", "57005");
    eq("0d99", "99");
    eq("0xff + 1", "256");
    eq("[0b1, 0b10, 0b100]", "[1, 2, 4]");
}

#[test]
fn composite_hash_keys() {
    // Arrays as Hash keys — structural equality, round-trip, nesting.
    eq("{[1, 2] => \"a\", [3, 4] => \"b\"}[[3, 4]]", "\"b\"");
    eq("{[1, [2, 3]] => \"nested\"}[[1, [2, 3]]]", "\"nested\"");
    eq("{[1, 2] => \"x\"}.keys", "[[1, 2]]");
    eq("{[1, 2] => \"x\"}.inspect", "\"{[1, 2] => \\\"x\\\"}\"");
    eq("{[:a, :b] => 1}[[:a, :b]]", "1");
    // A default-0 hash counted by array key.
    eq("h = {}; h[[1, 2]] = 1; h[[1, 2]] += 1; h", "{[1, 2] => 2}");
    // group_by(&:itself) over arrays dedups equal arrays.
    eq(
        "[[1, 2], [1, 2], [3, 4]].group_by(&:itself)",
        "{[1, 2] => [[1, 2], [1, 2]], [3, 4] => [[3, 4]]}",
    );
    // Ranges as Hash keys.
    eq("{(1..3) => \"r\"}[(1..3)]", "\"r\"");
    eq("{(1..3) => \"x\"}.keys", "[1..3]");
    eq("{(1...5) => \"e\"}.inspect", "\"{1...5 => \\\"e\\\"}\"");
    eq("{(\"a\"..\"c\") => 1}[(\"a\"..\"c\")]", "1");
    // Duplicate literal keys keep the last value.
    eq("{[1, 2] => 1, [1, 2] => 2}", "{[1, 2] => 2}");
    // Memoization keyed by an argument array.
    eq(
        "cache = {}; f = ->(a, b) { cache[[a, b]] ||= a + b }; [f.call(1, 2), f.call(1, 2), cache.size]",
        "[3, 3, 1]",
    );
}

#[test]
fn class_objects_as_hash_keys() {
    // A Class object works as a Hash key (compares by class, round-trips).
    eq("{Integer => 1, String => 2}[Integer]", "1");
    eq("{Integer => 1}[5.class]", "1");
    eq("{Integer => \"int\"}.keys.first", "Integer");
    eq("{Integer => 1}.inspect", "\"{Integer => 1}\"");
    // group_by(&:class) — the common idiom — keys by the actual class.
    eq(
        "[1, \"a\", :b, 2].group_by(&:class)",
        "{Integer => [1, 2], String => [\"a\"], Symbol => [:b]}",
    );
    eq(
        "[1, \"a\", :b, 2].group_by(&:class).keys",
        "[Integer, String, Symbol]",
    );
    // Counting by class through a default-0 hash.
    eq(
        "h = Hash.new(0); [1, 2.0, \"x\", 3].each { |v| h[v.class] += 1 }; h",
        "{Integer => 2, Float => 1, String => 1}",
    );
    eq(
        "[1, 2, 3, \"a\", \"b\"].group_by(&:class).transform_values(&:size)",
        "{Integer => 3, String => 2}",
    );
}

#[test]
fn class_reflection() {
    // superclass walks the class chain (skipping modules).
    eq("Integer.superclass", "Numeric");
    eq("String.superclass", "Object");
    eq("Numeric.superclass", "Object");
    eq("Object.superclass", "BasicObject");
    eq("BasicObject.superclass", "nil");
    eq("class A; end; A.superclass", "Object");
    eq("class A; end; class B < A; end; B.superclass", "A");
    // ancestors includes modules.
    eq(
        "Integer.ancestors",
        "[Integer, Numeric, Comparable, Object, Kernel, BasicObject]",
    );
    eq(
        "String.ancestors",
        "[String, Comparable, Object, Kernel, BasicObject]",
    );
    eq(
        "Array.ancestors",
        "[Array, Enumerable, Object, Kernel, BasicObject]",
    );
    eq(
        "class A; end; class B < A; end; B.ancestors",
        "[B, A, Object, Kernel, BasicObject]",
    );
    eq(
        "module M; end; class C; include M; end; C.ancestors",
        "[C, M, Object, Kernel, BasicObject]",
    );
    eq("Integer.ancestors.include?(Numeric)", "true");
    eq("5.class.ancestors.first", "Integer");
    // The class comparison operators: subclass (<), self-or-subclass (<=),
    // unrelated (nil).
    eq("Integer < Numeric", "true");
    eq("Integer <= Integer", "true");
    eq("Integer < Integer", "false");
    eq("Numeric > Integer", "true");
    eq("String < Numeric", "nil");
    eq("class A; end; class B < A; end; B < A", "true");
    eq("Object > Integer", "true");
}

#[test]
fn object_class_returns_class_object() {
    // `.class` is a Class object (prints the bare name), not its String name.
    eq("5.class", "Integer");
    eq("\"x\".class", "String");
    eq("[1].class", "Array");
    eq(":s.class", "Symbol");
    eq("nil.class", "NilClass");
    eq("3.14.class", "Float");
    eq("(2 ** 64).class", "Integer");
    eq("{}.class", "Hash");
    // Class-object identity: `obj.class == SomeClass`.
    eq("5.class == Integer", "true");
    eq("\"x\".class == String", "true");
    eq("5.class == String", "false");
    eq("1.0.class == Float", "true");
    eq("Integer == Integer", "true");
    // `.class.name` / `.class.to_s` give the name String.
    eq("5.class.name", "\"Integer\"");
    eq("[].class.to_s", "\"Array\"");
    // A user class instance.
    eq("class Widget; end; Widget.new.class == Widget", "true");
    eq("class Widget; end; Widget.new.class.name", "\"Widget\"");
    // Rescued exceptions report their Class.
    eq(
        "begin; raise ArgumentError, \"y\"; rescue => e; e.class == ArgumentError; end",
        "true",
    );
    // Interpolation and mapping.
    eq("\"#{5.class}\"", "\"Integer\"");
    eq(
        "[1, \"a\", :b].map { |x| x.class }",
        "[Integer, String, Symbol]",
    );
}

#[test]
fn numeric_rational_conversions() {
    // Integer#to_r is n/1; Float#to_r is the exact rational the f64 represents.
    eq("3.to_r", "(3/1)");
    eq("(-4).to_r", "(-4/1)");
    eq("0.5.to_r", "(1/2)");
    eq("0.75.to_r", "(3/4)");
    eq("0.1.to_r", "(3602879701896397/36028797018963968)");
    eq("(-1.5).to_r", "(-3/2)");
    // String#to_r parses a leading rational/decimal.
    eq("\"3/4\".to_r", "(3/4)");
    eq("\"3.14\".to_r", "(157/50)");
    eq("\"-5/10\".to_r", "(-1/2)");
    eq("\"abc\".to_r", "(0/1)");
    // rationalize finds the simplest rational within a tolerance.
    eq("3.14.rationalize(0.01)", "(22/7)");
    eq("0.3.rationalize", "(3/10)");
    eq("0.1.rationalize", "(1/10)");
    // to_c wraps a real number as a Complex.
    eq("10.to_c", "(10+0i)");
    eq("3.5.to_c", "(3.5+0i)");
    // nil conversions.
    eq("nil.to_a", "[]");
    eq("nil.to_h", "{}");
    // Round-trips through arithmetic.
    eq("0.5.to_r + 0.25.to_r", "(3/4)");
    eq("\"1/3\".to_r * 3", "(1/1)");
}

#[test]
fn hash_enumerable_and_default() {
    // Hash#reduce/inject iterate the `[k, v]` pairs.
    eq("{a: 1, b: 2, c: 3}.reduce(0) { |s, (k, v)| s + v }", "6");
    eq("{a: 1, b: 2}.inject(0) { |s, (k, v)| s + v }", "3");
    eq(
        "{a: 1, b: 2}.reduce([]) { |acc, (k, v)| acc << k }",
        "[:a, :b]",
    );
    // group_by / partition / find_all over pairs.
    eq(
        "{a: 1, b: 2}.group_by { |k, v| v.even? }",
        "{false => [[:a, 1]], true => [[:b, 2]]}",
    );
    eq(
        "{a: 1, b: 2}.partition { |k, v| v > 1 }",
        "[[[:b, 2]], [[:a, 1]]]",
    );
    eq("{a: 1, b: 2}.find_all { |k, v| v > 1 }", "[[:b, 2]]");
    eq("[1, 2, 3, 4].find_all { |x| x > 2 }", "[3, 4]");
    // Hash#default / #default= for missing keys.
    eq("h = {}; h.default = 5; [h[:x], h[:y]]", "[5, 5]");
    eq("h = Hash.new; h.default = 0; h[:a] += 1; h", "{a: 1}");
    eq("{a: 1}.default", "nil");
    eq("Hash.new(9).default", "9");
    // default= does not affect present keys.
    eq("h = {a: 1}; h.default = 0; h[:a]", "1");
}

#[test]
fn float_ranges() {
    // Float ranges support step (with Ruby's drift-free count).
    eq("(1.0..2.0).step(0.5).to_a", "[1.0, 1.5, 2.0]");
    eq("(0.0..1.0).step(0.25).to_a", "[0.0, 0.25, 0.5, 0.75, 1.0]");
    eq("(1.0...2.0).step(0.5).to_a", "[1.0, 1.5]");
    // An Integer range with a Float step steps in Float space.
    eq("(1..3).step(0.5).to_a", "[1.0, 1.5, 2.0, 2.5, 3.0]");
    // Endpoints and containment.
    eq("(1.0..2.0).min", "1.0");
    eq("(1.0..2.0).max", "2.0");
    eq("(1.0..2.0).begin", "1.0");
    eq("(1.5..4.5).include?(3.2)", "true");
    eq("(1.0...5.0).include?(5.0)", "false");
    eq("(1.0..5.0).include?(5.0)", "true");
    eq("(1.0...2.0).exclude_end?", "true");
    eq("(1.0..2.0).to_s", "\"1.0..2.0\"");
    eq("(1.0..2.0).inspect", "\"1.0..2.0\"");
}

#[test]
fn case_equality_operator() {
    // `===` is case-equality, NOT `==`: a Range covers, a Class matches
    // instances, a Regexp matches a string.
    eq("(1..5) === 3", "true");
    eq("(1..5) === 9", "false");
    eq("(1.5..4.5) === 3.0", "true");
    eq("Integer === 5", "true");
    eq("Integer === \"x\"", "false");
    eq("Numeric === 5", "true");
    eq("/ab/ === \"xabc\"", "true");
    // `==` stays structural equality (unaffected by the `===` fix).
    eq("(1..5) == (1..5)", "true");
    eq("(1..5) == 3", "false");
    // case/when uses `===`.
    eq("case 3.0; when 1.5..4.5 then :in; else :out; end", ":in");
    eq(
        "case 42; when Integer then :int; when String then :str; end",
        ":int",
    );
}

#[test]
fn symproc_over_array_elements() {
    // `&:sym` must send the method to each element as a whole — an array
    // element is the receiver, never auto-splatted into (recv, *args).
    eq(
        "[[\"a\", \"b\"], [\"c\", \"d\"]].map(&:join)",
        "[\"ab\", \"cd\"]",
    );
    eq("[[1, 2], [3, 4]].map(&:sum)", "[3, 7]");
    eq("[[1, 2, 3], [4, 5]].map(&:max)", "[3, 5]");
    // Chained through Enumerators (each_slice yields sub-arrays).
    eq("(1..10).each_slice(3).map(&:sum)", "[6, 15, 24, 10]");
    eq(
        "\"abcdef\".each_char.each_slice(2).map(&:join)",
        "[\"ab\", \"cd\", \"ef\"]",
    );
    // Surplus-argument forwarding still works: reduce yields (acc, x).
    eq("[1, 2, 3, 4].reduce(&:+)", "10");
    eq("[1, 2, 3, 4].reduce(&:*)", "24");
    // Scalar elements unchanged.
    eq("[1, -2, 3].map(&:abs)", "[1, 2, 3]");
    eq("[\"x\", \"y\"].map(&:upcase)", "[\"X\", \"Y\"]");
    // A pair element: `&:first` takes the whole pair as receiver.
    eq("[[1, 2], [3, 4]].map(&:first)", "[1, 3]");
}

#[test]
fn block_parameter_destructuring() {
    // A `(a, b)` block parameter unpacks the corresponding array argument.
    eq("[[1, 2], [3, 4]].map { |(a, b)| a + b }", "[3, 7]");
    // Nested destructuring.
    eq("[[1, [2, 3]]].map { |(a, (b, c))| a + b + c }", "[6]");
    // Splat inside a destructuring group.
    eq("[[1, 2, 3]].map { |(a, *rest)| rest }", "[[2, 3]]");
    // Destructure the first param, keep a plain second param.
    eq(
        "[[1, 2], [3, 4]].each_with_index.map { |(a, b), i| [a, b, i] }",
        "[[1, 2, 0], [3, 4, 1]]",
    );
    // The classic each_with_object over hash pairs.
    eq(
        "{a: 1, b: 2}.each_with_object([]) { |(k, v), acc| acc << \"#{k}=#{v}\" }",
        "[\"a=1\", \"b=2\"]",
    );
    // A single destructuring param over a hash pair.
    eq("{x: 1}.map { |(k, v)| \"#{k}=#{v}\" }", "[\"x=1\"]");
    // Lambda and proc destructuring.
    eq("f = ->((a, b)) { a + b }; f.call([1, 2])", "3");
    eq("pr = proc { |(a, b)| a * b }; pr.call([3, 4])", "12");
    // Auto-splat of a hash pair to a 2-param block still works.
    eq("{a: 1, b: 2}.map { |k, v| v * 10 }", "[10, 20]");
    // A single plain param receives the whole pair.
    eq("{a: 1}.map { |pair| pair }", "[[:a, 1]]");
}

#[test]
fn blockless_iterators_return_enumerators() {
    // String#each_char without a block yields an Enumerator, not the string.
    eq(
        "\"Hello\".each_char.to_a",
        "[\"H\", \"e\", \"l\", \"l\", \"o\"]",
    );
    eq("e = \"ab\".each_char; [e.next, e.next]", "[\"a\", \"b\"]");
    eq("\"hi\".each_char.map { |c| c.upcase }", "[\"H\", \"I\"]");
    eq(
        "\"ab\".each_char.with_index.to_a",
        "[[\"a\", 0], [\"b\", 1]]",
    );
    // each_line / each_byte likewise.
    eq("\"a\\nb\".each_line.to_a", "[\"a\\n\", \"b\"]");
    eq("\"AB\".each_byte.to_a", "[65, 66]");
    eq("e = \"AB\".each_byte; [e.next, e.next]", "[65, 66]");
    // Integer#times / upto / downto / step yield Enumerators.
    eq("e = 3.times; [e.next, e.next, e.next]", "[0, 1, 2]");
    eq("3.times.map { |i| i * i }", "[0, 1, 4]");
    eq("5.upto(8).to_a", "[5, 6, 7, 8]");
    eq("e = 5.upto(8); e.next", "5");
    eq("8.downto(5).to_a", "[8, 7, 6, 5]");
    eq("1.step(10, 3).to_a", "[1, 4, 7, 10]");
    eq("e = 1.step(10, 3); [e.next, e.next]", "[1, 4]");
    // With a block, these still run eagerly and return the receiver.
    eq("s = \"ab\"; s.each_char { |c| c }; s", "\"ab\"");
    eq("3.times { |i| i }", "3");
}

#[test]
fn no_method_error_messages() {
    // Ruby 4.0 message form: instances say "for an instance of <Class>". Each
    // pins the CLASS as well as the wording: `rescue => e` catches every
    // StandardError, so a message-only assertion is satisfied by a NameError —
    // or by any other class — carrying the same sentence.
    raises(
        "\"x\".nope",
        "NoMethodError",
        "undefined method 'nope' for an instance of String",
    );
    raises(
        "5.nope",
        "NoMethodError",
        "undefined method 'nope' for an instance of Integer",
    );
    raises(
        "[].nope",
        "NoMethodError",
        "undefined method 'nope' for an instance of Array",
    );
    // Range/Set/Enumerator name their own class, not the delegated Array.
    raises(
        "(1..2).nope",
        "NoMethodError",
        "undefined method 'nope' for an instance of Range",
    );
    raises(
        "[1].each.nope",
        "NoMethodError",
        "undefined method 'nope' for an instance of Enumerator",
    );
    // nil/true/false use the bare-value form (not "an instance of").
    raises(
        "nil.nope",
        "NoMethodError",
        "undefined method 'nope' for nil",
    );
    raises(
        "true.nope",
        "NoMethodError",
        "undefined method 'nope' for true",
    );
    // A class/module reference says "for class <Name>".
    raises(
        "Integer.nope",
        "NoMethodError",
        "undefined method 'nope' for class Integer",
    );
    // A receiverless call names `main`, which the terminal Kernel arm used to
    // omit entirely.
    raises(
        "no_such_top_level(1)",
        "NoMethodError",
        "undefined method 'no_such_top_level' for main",
    );
    // The exception class is NoMethodError (rescuable specifically).
    eq(
        "begin; 1.nope; rescue NoMethodError; :caught; end",
        ":caught",
    );
}

#[test]
fn date_calendar() {
    // Construction and field readers.
    eq(
        "d = Date.new(2024, 2, 29); [d.year, d.month, d.day, d.wday, d.yday]",
        "[2024, 2, 29, 4, 60]",
    );
    eq("Date.new(2024, 1, 1).leap?", "true");
    eq("Date.new(2023, 1, 1).leap?", "false");
    eq("Date.new(2024, 3, 1).jd", "2460371");
    eq("Date.new(2024, 3, 1).cwday", "5"); // Friday
                                           // Arithmetic: Date - Date is a Rational day count; Date ± Integer shifts days.
    eq("Date.new(2024, 3, 1) - Date.new(2024, 2, 1)", "(29/1)");
    eq("(Date.new(2024, 1, 1) + 40).to_s", "\"2024-02-10\"");
    eq("Date.new(2024, 2, 29).next_day.to_s", "\"2024-03-01\"");
    // Month arithmetic clamps the day to the target month's length.
    eq("Date.new(2024, 1, 31).next_month.to_s", "\"2024-02-29\"");
    eq("(Date.new(2024, 1, 31) >> 1).to_s", "\"2024-02-29\"");
    eq("(Date.new(2024, 3, 31) << 1).to_s", "\"2024-02-29\"");
    eq("Date.new(2024, 2, 29).next_year.to_s", "\"2025-02-28\"");
    // Formatting and parsing.
    eq(
        "Date.new(2024, 7, 4).strftime(\"%A %B %-d, %Y\")",
        "\"Thursday July 4, 2024\"",
    );
    eq("Date.new(2024, 7, 4).to_s", "\"2024-07-04\"");
    eq("Date.parse(\"2024-07-04\").month", "7");
    eq("Date.parse(\"2024/12/25\").day", "25");
    // inspect uses the Julian Day Number form.
    eq(
        "Date.new(2024, 7, 4).inspect",
        "\"#<Date: 2024-07-04 ((2460496j,0s,0n),+0s,2299161j)>\"",
    );
    // Comparison and sort.
    eq("Date.new(2024, 1, 1) < Date.new(2024, 2, 1)", "true");
    eq("Date.new(2024, 1, 1) <=> Date.new(2024, 2, 1)", "-1");
    eq(
        "[Date.new(2024, 3, 1), Date.new(2024, 1, 1), Date.new(2024, 2, 1)].sort.map(&:to_s)",
        "[\"2024-01-01\", \"2024-02-01\", \"2024-03-01\"]",
    );
}

#[test]
fn float_constants_and_leading_dot_chains() {
    eq("Float::INFINITY", "Infinity");
    eq("5 < Float::INFINITY", "true");
    eq("Float::NAN.nan?", "true");
    // An infinite Float range is an endless range.
    eq(
        "(1..Float::INFINITY).lazy.map { |x| x * x }.first(4)",
        "[1, 4, 9, 16]",
    );
    // A newline before `.method` continues the chain.
    eq(
        "[1, 2, 3, 4, 5]\n  .map { |x| x * 2 }\n  .select { |x| x > 4 }\n  .reduce(0) { |a, b| a + b }",
        "24",
    );
    eq(
        "(1..)\n  .lazy\n  .select(&:even?)\n  .first(3)",
        "[2, 4, 6]",
    );
    // A range `..` on a new line is NOT a leading-dot chain.
    eq("x = 1\n2\n[x, 2]", "[1, 2]");
}

#[test]
fn safe_navigation() {
    // `&.` short-circuits to nil when the receiver is nil.
    eq("a = nil; a&.upcase", "nil");
    eq("b = \"hi\"; b&.upcase", "\"HI\"");
    // Chains stop at the first nil.
    eq("a = nil; a&.foo&.bar", "nil");
    eq("s = \"Hello\"; s&.downcase&.reverse", "\"olleh\"");
    // Works with arguments, blocks, and after an index.
    eq("x = [1, 2, 3]; x&.map { |n| n * 2 }", "[2, 4, 6]");
    eq("h = {x: {y: 5}}; h[:x]&.fetch(:y)", "5");
    // The receiver is evaluated once; the call is skipped entirely on nil.
    eq("n = 0; a = nil; a&.tap { n += 1 }; n", "0");
}

#[test]
fn no_panic_on_edge_inputs() {
    // These all used to panic (abort the process); they must degrade gracefully.
    // Multibyte string content near operators (was a lexer char-boundary panic).
    eq("\"café\".count(\"é\")", "1");
    eq("\"café\".index(\"é\")", "3");
    // Negative justify width returns the string unchanged (was a capacity overflow).
    eq("\"hi\".ljust(-3, \"x\")", "\"hi\"");
    eq("\"hi\".rjust(-3)", "\"hi\"");
    // merge with no args returns a copy; multiple hash args merge left-to-right.
    eq("{a: 1, b: 2}.merge", "{a: 1, b: 2}");
    eq("{a: 1}.merge({b: 2}, {c: 3})", "{a: 1, b: 2, c: 3}");
    // A required argument omitted raises ArgumentError instead of panicking.
    raises(
        "10.gcd",
        "ArgumentError",
        "wrong number of arguments (given 0, expected 1)",
    );
    raises(
        "10.ceildiv",
        "ArgumentError",
        "wrong number of arguments (given 0, expected 1)",
    );
    eq(
        "begin; 10.gcd; rescue ArgumentError; :caught; end",
        ":caught",
    );
}

#[test]
fn undefined_method_is_an_error() {
    raises(
        "no_such_method_here(1)",
        "NoMethodError",
        "undefined method 'no_such_method_here' for main",
    );
}

// --- Fanout completion: numeric / Math -------------------------------------

#[test]
fn srand_makes_rand_reproducible() {
    // Reseeding with the same value replays the sequence; srand returns the
    // previous seed (MRI semantics), and rand(n) stays in range.
    eq("srand(1); a = rand; srand(1); b = rand; a == b", "true");
    eq("srand(5); srand(10)", "5");
    eq("srand(42); r = rand(10); r >= 0 && r < 10", "true");
}

#[test]
fn integer_pow_with_modulus() {
    eq("3.pow(4, 5)", "1"); // 81 % 5
    eq("2.pow(10, 1000)", "24"); // 1024 % 1000
                                 // MRI raises RangeError for a negative exponent with a modulus (no inverse).
    eq(
        "begin; 3.pow(-1, 7); rescue RangeError; :raised; end",
        ":raised",
    );
    eq(
        "begin; 2.pow(-1, 4); rescue RangeError; :raised; end",
        ":raised",
    );
}

#[test]
fn clamp_with_open_ranges() {
    eq("15.clamp(..10)", "10");
    eq("1.clamp(3..)", "3");
    eq("5.clamp(3..10)", "5");
    eq("5.clamp(..10)", "5");
    eq("5.clamp(3..)", "5");
}

/// Assert that `src` evaluates to a float within `rel` relative error of
/// `expected`.
///
/// For libm-backed results only. `erf`/`erfc` are not bit-identical across
/// libms — glibc and Apple's libm disagree by a few ulp on erf(1.0) and
/// erfc(1.0) — and MRI inherits exactly the same spread, since its math.c
/// calls the same entries. An equality pin on one platform's digits is a
/// pin on the runner, not on the implementation.
fn close(src: &str, expected: f64, rel: f64) {
    let text = ev(src).unwrap_or_else(|e| panic!("eval error for `{src}`: {e}"));
    let got: f64 = text
        .parse()
        .unwrap_or_else(|e| panic!("`{src}` evaluated to {text:?}, not a float: {e}"));
    let err = (got - expected).abs() / expected.abs();
    assert!(
        err <= rel,
        "`{src}` = {got:e}, {err:e} away from {expected:e} (allowed {rel:e})"
    );
}

#[test]
fn math_gamma_is_exact_and_erf_matches_libm() {
    // These used to be a Lanczos gamma and an Abramowitz & Stegun 7.1.26 erf,
    // neither of which reaches MRI's trailing digits, so they could only be
    // asserted within a tolerance — and a tolerance of 1e-6 accepts an erf that
    // is wrong from the seventh digit, which is exactly what was shipping.
    // They now bind the same libm entries MRI's math.c calls.
    eq("Math.gamma(5)", "24.0");
    eq("Math.gamma(10)", "362880.0");
    // The libm entries are pinned at 1e-15 relative — about four ulp, which
    // covers the glibc/Apple-libm spread and nothing else. The A&S series this
    // replaced is off by ~1e-7 relative, eight orders of magnitude outside, so
    // it fails this assertion exactly as hard as it failed the equality one.
    close("Math.erf(1.0)", 0.842_700_792_949_714_9, 1e-15);
    close("Math.erfc(1.0)", 0.157_299_207_050_285_13, 1e-15);
    // `erfc` is its own libm entry, not `1 - erf(x)`: that subtraction cancels
    // catastrophically once erf(x) approaches 1. A `1 - erf(x)` erfc(5.0) lands
    // near 1e-12 with no correct digits at all, so the tolerance still names it.
    close("Math.erfc(5.0)", 1.537_459_794_428_035e-12, 1e-15);
    // The integral arguments come from MRI's exact factorial table, which no
    // series lands on — a Lanczos gamma made this 23.999999999999996.
    eq(
        "(1..23).map { |i| Math.gamma(i) }.all? { |v| v == v.round }",
        "true",
    );
    // `lgamma` is libm too: pin the sign exactly and the log-gamma value at the
    // same four-ulp tolerance.
    close("Math.lgamma(5.0)[0]", 3.178_053_830_347_945_3, 1e-15);
    eq("Math.lgamma(5.0)[1]", "1");
    close("Math.lgamma(-0.5)[0]", 1.265_512_123_484_645_4, 1e-15);
    eq("Math.lgamma(-0.5)[1]", "-1");
    // frexp/ldexp are exponent arithmetic, exact on every platform.
    eq("Math.frexp(8.0)", "[0.5, 4]");
    eq("Math.ldexp(0.5, 4)", "8.0");
}

// --- Fanout completion: lexer ----------------------------------------------

#[test]
fn bare_percent_string_literal() {
    eq("%(hi)", "\"hi\"");
    eq("%{a}", "\"a\"");
    eq("%[a]", "\"a\"");
    eq("%<a>", "\"a\"");
    eq("x = %(a#{1 + 1}b); x", "\"a2b\"");
    // After a value, `%` stays the modulo operator.
    eq("10 %(3)", "1");
    eq("v = 10; v % 3", "1");
}

#[test]
fn end_marker_stops_the_program() {
    // Everything after a line of `__END__` is the DATA section and is not lexed.
    eq("1\n__END__\nboom(", "1");
}

// --- Fanout completion: parser (numeric-literal binding, modifier rescue) ---

#[test]
fn negative_literal_method_binding() {
    eq("-7.abs", "7"); // (-7).abs, not -(7.abs)
    eq("-2.abs", "2");
    eq("-7.5.abs", "7.5");
    eq("-3.5e2.abs", "350.0");
    eq("-0xff.abs", "255");
    eq("-2**2", "-4"); // ** binds tighter than the sign
    eq("-2.abs**2", "4"); // fuse, method, then power
    eq("-2**2.abs", "-4");
    eq("(-7).abs", "7");
    eq("1 - 2.abs", "-1"); // binary minus untouched
    eq("-7 / 2", "-4");
    eq("x = 5\n-x.abs", "-5"); // a variable stays -(x.abs)
}

#[test]
fn modifier_rescue_binds_inside_assignment() {
    eq("x = 1/0 rescue 99", "99"); // x = (1/0 rescue 99)
    eq("x = 1/0 rescue 99\nx", "99");
    eq("y = (1/0 rescue 5)\ny", "5"); // grouping-paren rescue parses
    eq("1/0 rescue 42", "42"); // statement-level still works
    eq("foo = 1 rescue 2\nfoo", "1"); // non-raising RHS unaffected
}

// --- Fanout completion: mixins (extend / prepend / class << self) ----------

#[test]
fn extend_adds_module_methods_as_class_methods() {
    eq(
        "module Greet; def hello; \"hi\"; end; end; \
         class C; extend Greet; end; C.hello",
        "\"hi\"",
    );
}

#[test]
fn prepend_overrides_and_super_reaches_class() {
    eq(
        "module Loud; def name; super.upcase; end; end; \
         class C; prepend Loud; def name; \"bob\"; end; end; C.new.name",
        "\"BOB\"",
    );
}

#[test]
fn prepend_and_include_super_chain() {
    eq(
        "module P; def who; \"P(\" + super + \")\"; end; end; \
         module M; def who; \"M\"; end; end; \
         class C; prepend P; include M; end; C.new.who",
        "\"P(M)\"",
    );
    eq(
        "module P; end; class C; prepend P; end; C.ancestors.map(&:to_s)",
        "[\"P\", \"C\", \"Object\", \"Kernel\", \"BasicObject\"]",
    );
}

#[test]
fn prepend_super_reaches_superclass_method() {
    eq(
        "module P; def val; \"P>\" + super; end; end; \
         class B; def val; \"B\"; end; end; \
         class C < B; prepend P; end; C.new.val",
        "\"P>B\"",
    );
}

#[test]
fn singleton_class_defs_are_class_methods() {
    eq(
        "class C; class << self; def build; \"b\"; end; def kind; \"k\"; end; end; end; \
         C.build + C.kind",
        "\"bk\"",
    );
    eq(
        "class C; def self.a; \"A\"; end; class << self; def b; \"B\"; end; end; end; \
         C.a + C.b",
        "\"AB\"",
    );
}

// --- Fanout completion: pattern matching (find pattern, **nil, alternation) -

#[test]
fn find_pattern_two_sided() {
    eq("case [1, 2, 3, 4]; in [*, x, *]; x; end", "1");
    eq(
        "case [1, 2, 3, 4, 5]; in [*a, 3, *b]; [a, 3, b]; end",
        "[[1, 2], 3, [4, 5]]",
    );
    eq("case [1, 2, 3, 4]; in [*, x, y, *]; [x, y]; end", "[1, 2]");
    eq("case [1, 2, 2, 3]; in [*, 2 => x, *]; x; end", "2");
    // Empty / too-short array does not match a find pattern.
    raises(
        "case []; in [*, x, *]; x; end",
        "NoMatchingPatternError",
        "[]: [] length mismatch (given 0, expected 1+)",
    );
}

#[test]
fn hash_pattern_exact_key_enforcement() {
    eq("case {a: 1}; in {a:, **nil}; a; end", "1");
    eq(
        "case {a: 1, b: 2}; in {a:, **nil}; :m; else; :no; end",
        ":no",
    );
    eq("case {}; in {**nil}; :m; else; :no; end", ":m");
    eq("case {a: 1}; in {}; :m; else; :no; end", ":no");
    eq("case {}; in {}; :m; end", ":m");
}

#[test]
fn alternation_binding_and_capture_rejection() {
    // `=>` binds the whole alternation (looser than `|`).
    eq("case 5; in Integer | Float => n; n; end", "5");
    eq("case 2.5; in Integer | Float => n; n; end", "2.5");
    eq("case 5; in 1 | Integer => n; n; end", "5");
    // A bare `|` in a value pattern is alternation, not bitwise-or.
    eq("case 2; in 1 | 2; :m; end", ":m");
    // Chained `=>` binds the subject repeatedly.
    eq("case 5; in Integer => a => b; [a, b]; end", "[5, 5]");
    // Variable capture inside an alternation branch is rejected (MRI SyntaxError).
    // Rejected at PARSE time, so no rescue can see it; MRI rejects it too, with
    // its own multi-line syntax-error rendering.
    rejects(
        "case 5; in a | Integer; :x; end",
        "line 1: variable capture in alternative pattern",
    );
}

// --- Fanout round 2: reserved-word keyword labels --------------------------

#[test]
fn reserved_word_keyword_labels() {
    // reserved-word keyword parameter with a default
    eq("def f(in: 5); :ok; end; f", ":ok");
    // reserved-word required keyword parameter, called with reserved-word kwarg
    eq("def opts(in:); :ok; end; opts(in: 9)", ":ok");
    // reserved-word kwarg value flows through **opts (value observable)
    eq(
        "def g(**o); o; end; g(class: 1, if: 2)",
        "{class: 1, if: 2}",
    );
    // reserved-word symbol hash keys
    eq("{if: 1, class: 2, end: 3}", "{if: 1, class: 2, end: 3}");
    // multiple reserved kwparams
    eq("def f(if: 1, unless: 2); :ok; end; f", ":ok");
    // no space before colon
    eq(r#"def f(class:"x"); :ok; end; f"#, ":ok");
    // GUARD: ternary is untouched (the `:` is not adjacent to a bare keyword).
    eq("x = 5; x > 3 ? :big : :small", ":big");
}

// --- Fanout round 2: AOP method-intercept weave ----------------------------

#[test]
fn aop_intercept_weave() {
    // before appends, after appends, around transforms the result; all fire.
    eq(
        r#"
        $log = []
        def audit(*a); $log << :before; end
        def note(r);   $log << :after;  end
        def double(*a); r = yield; r * 2; end
        def compute(x); x + 1; end
        intercept("compute", :before, :audit)
        intercept("compute", :after,  :note)
        intercept("compute", :around, :double)
        r = compute(10)
        [r, $log]
        "#,
        "[22, [:before, :after]]",
    );

    // No advice registered on an unmatched name: body runs untouched.
    eq(
        r#"
        def audit(*a); end
        def plain(x); x + 1; end
        intercept("compute", :before, :audit)
        plain(41)
        "#,
        "42",
    );
}

#[test]
fn aop_true_around_advice() {
    // around handler that yields: before/after side effects fire and the
    // original result passes through unchanged.
    eq(
        r#"
        $log = []
        def wrap(*a)
          $log << :in
          r = yield
          $log << :out
          r
        end
        def compute(x); x + 1; end
        intercept("compute", :around, :wrap)
        r = compute(10)
        [r, $log]
        "#,
        "[11, [:in, :out]]",
    );

    // around handler transforms the yielded result.
    eq(
        r#"
        def wrap(*a); r = yield; r * 3; end
        def compute(x); x + 1; end
        intercept("compute", :around, :wrap)
        compute(4)
        "#,
        "15",
    );

    // around handler receives the ORIGINAL call args.
    eq(
        r#"
        def wrap(x); r = yield; r + x; end
        def compute(y); y * 2; end
        intercept("compute", :around, :wrap)
        compute(5)
        "#,
        "15",
    );

    // around handler that does NOT yield: the original body never runs
    // (side-effect flag stays false) and the handler's own value is the result.
    eq(
        r#"
        $ran = false
        def wrap(*a); 99; end
        def compute(x); $ran = true; x + 1; end
        intercept("compute", :around, :wrap)
        r = compute(10)
        [r, $ran]
        "#,
        "[99, false]",
    );

    // before/after advice unchanged when no around is present: body runs, both fire.
    eq(
        r#"
        $log = []
        def audit(*a); $log << :before; end
        def note(r);   $log << :after;  end
        def compute(x); x + 1; end
        intercept("compute", :before, :audit)
        intercept("compute", :after,  :note)
        r = compute(10)
        [r, $log]
        "#,
        "[11, [:before, :after]]",
    );
}

// --- Fanout round 2: DateTime ----------------------------------------------

#[test]
fn datetime_calendar() {
    // Construction and field readers.
    eq(
        "d = DateTime.new(2020, 1, 1, 12, 30, 45); \
         [d.year, d.month, d.day, d.hour, d.min, d.sec, d.wday, d.yday, d.cwday, d.jd, d.leap?]",
        "[2020, 1, 1, 12, 30, 45, 3, 1, 3, 2458850, true]",
    );
    eq("DateTime.new(2020, 1, 1).class.to_s", "\"DateTime\"");
    eq("DateTime.new(2020, 1, 1).is_a?(Date)", "true");
    eq("DateTime.new(2020, 1, 1).is_a?(Comparable)", "true");
    // to_s / iso8601 / inspect (ISO8601, UTC offset +00:00).
    eq(
        "DateTime.new(2020, 1, 1, 12, 30, 45).to_s",
        "\"2020-01-01T12:30:45+00:00\"",
    );
    eq(
        "DateTime.new(2020, 1, 1, 12, 30, 45).iso8601",
        "\"2020-01-01T12:30:45+00:00\"",
    );
    eq(
        "DateTime.new(2020, 1, 1, 12, 30, 45).inspect",
        "\"#<DateTime: 2020-01-01T12:30:45+00:00 ((2458850j,45045s,0n),+0s,2299161j)>\"",
    );
    // strftime reuses the Date/Time directive engine.
    eq(
        "DateTime.new(2020, 1, 1, 12, 30, 45).strftime(\"%Y-%m-%dT%H:%M:%S\")",
        "\"2020-01-01T12:30:45\"",
    );
    // Constructors: default year, jd, ISO8601 parse.
    eq("DateTime.new.to_s", "\"-4712-01-01T00:00:00+00:00\"");
    eq("DateTime.jd(2458850).to_s", "\"2020-01-01T00:00:00+00:00\"");
    eq(
        "DateTime.parse(\"2020-01-01T12:30:00\").to_s",
        "\"2020-01-01T12:30:00+00:00\"",
    );
    // Arithmetic: ± day, month shift keep the time of day.
    eq(
        "(DateTime.new(2020, 1, 1, 12, 30, 45) + 1).to_s",
        "\"2020-01-02T12:30:45+00:00\"",
    );
    eq(
        "(DateTime.new(2020, 1, 1, 12, 30, 45) - 1).to_s",
        "\"2019-12-31T12:30:45+00:00\"",
    );
    eq(
        "(DateTime.new(2020, 1, 1, 12, 30, 45) >> 1).to_s",
        "\"2020-02-01T12:30:45+00:00\"",
    );
    eq(
        "(DateTime.new(2020, 1, 1, 12, 30, 45) << 2).to_s",
        "\"2019-11-01T12:30:45+00:00\"",
    );
    eq(
        "DateTime.new(2020, 1, 1, 12, 30, 45).next_day.to_s",
        "\"2020-01-02T12:30:45+00:00\"",
    );
    // DateTime - DateTime is a Rational day count (with sub-day precision).
    eq(
        "DateTime.new(2020, 1, 5, 0, 0, 0) - DateTime.new(2020, 1, 1, 12, 30, 45)",
        "(6679/1920)",
    );
    // Conversions.
    eq(
        "DateTime.new(2020, 1, 1, 12, 30, 45).to_date.to_s",
        "\"2020-01-01\"",
    );
    eq(
        "DateTime.new(2020, 1, 1, 12, 30, 45).to_date.class.to_s",
        "\"Date\"",
    );
    eq(
        "DateTime.new(2020, 1, 1, 12, 30, 45).to_time.to_i",
        "1577881845",
    );
    eq(
        "DateTime.new(2020, 1, 1, 12, 30, 45).to_time.class.to_s",
        "\"Time\"",
    );
    // Comparison, equality, and sort.
    eq(
        "DateTime.new(2020, 1, 1, 12, 30, 45) < DateTime.new(2020, 1, 5)",
        "true",
    );
    eq(
        "DateTime.new(2020, 1, 1, 12, 30, 45) <=> DateTime.new(2020, 1, 5)",
        "-1",
    );
    eq(
        "DateTime.new(2020, 1, 1) == DateTime.new(2020, 1, 1)",
        "true",
    );
    eq(
        "d = DateTime.new(2020, 1, 1, 12, 30, 45); \
         e = DateTime.new(2020, 1, 5, 0, 0, 0); \
         [d, e, DateTime.new(2019, 1, 1)].sort.map(&:to_s)",
        "[\"2019-01-01T00:00:00+00:00\", \"2020-01-01T12:30:45+00:00\", \"2020-01-05T00:00:00+00:00\"]",
    );
}

// --- Fanout round 2: case/in deconstruct protocol --------------------------

#[test]
fn case_in_deconstruct_protocol() {
    // Array pattern fires user `deconstruct` (exact arity).
    eq(
        "class P; def deconstruct; [1,2]; end; end; case P.new; in [a,b]; [a,b]; end",
        "[1, 2]",
    );
    // Arity mismatch (too few / too many, no splat) falls through to else.
    eq(
        "class P; def deconstruct; [1]; end; end; case P.new; in [a,b]; 1; else; :no; end",
        ":no",
    );
    eq(
        "class P; def deconstruct; [1,2,3]; end; end; case P.new; in [a,b]; 1; else; :no; end",
        ":no",
    );
    // Splat binds the tail slice.
    eq(
        "class P; def deconstruct; [1,2,3,4]; end; end; case P.new; in [a,*b]; b; end",
        "[2, 3, 4]",
    );
    // Nested: inner user object deconstructs inside an outer array.
    eq(
        "class Pt; def deconstruct; [1,2]; end; end; case [Pt.new, 9]; in [[a,b], c]; [a,b,c]; end",
        "[1, 2, 9]",
    );
    // Find pattern over a user object.
    eq(
        "class P; def deconstruct; [1,2,3,4,5]; end; end; case P.new; in [*pre, 3, *post]; [pre,post]; end",
        "[[1, 2], [4, 5]]",
    );
    // Hash pattern fires user `deconstruct_keys`.
    eq(
        "class P; def deconstruct_keys(k); {x:1,y:2}; end; end; case P.new; in {x:}; x; end",
        "1",
    );
    // Hash value subpattern against a deconstructed key.
    eq(
        "class P; def deconstruct_keys(k); {x:5}; end; end; case P.new; in {x: Integer => n}; n; else; :no; end",
        "5",
    );
    // `**rest` binds remaining keys from the deconstructed hash.
    eq(
        "class P; def deconstruct_keys(k); {x:1,y:2,z:3}; end; end; case P.new; in {x:, **rest}; [x, rest]; end",
        "[1, {y: 2, z: 3}]",
    );
    // GUARD: plain arrays/hashes still match; non-array/hash receivers fall through.
    eq("case [1,2]; in [a,b]; [a,b]; end", "[1, 2]");
    eq("case({a:1}); in {a:}; a; end", "1");
    eq("case 5; in [a,b]; 1; else; :no; end", ":no");
    eq("case 5; in {a:}; 1; else; :no; end", ":no");
}

// --- Fanout round 3: Enumerator.new generators + cycle ---------------------

#[test]
fn enumerator_new_block_generators() {
    // Finite generator: to_a collects every yielded value.
    eq(
        "Enumerator.new { |y| y << 1; y << 2; y << 3 }.to_a",
        "[1, 2, 3]",
    );
    // `Yielder#yield` is an alias of `<<` (paren-less and parenthesized forms
    // both parse — see `parenless_command_call_on_dot_and_const_receiver`).
    eq(
        "Enumerator.new { |y| y.yield(1); y.yield(2) }.to_a",
        "[1, 2]",
    );
    // first(n) with an explicit count returns an array.
    eq(
        "Enumerator.new { |y| y << 10; y << 20; y << 30 }.first(2)",
        "[10, 20]",
    );
    // Bare next on a finite generator (materialize + cursor).
    eq("Enumerator.new { |y| y << 1 }.next", "1");
    // Infinite fib generator bounded by first(n) via the loop{} early-stop.
    eq(
        "fib = Enumerator.new { |y| a,b=0,1; loop { y << a; a,b = b,a+b } }; fib.first(8)",
        "[0, 1, 1, 2, 3, 5, 8, 13]",
    );
    // Non-terminal Enumerable method over a finite generator delegates to Array.
    eq(
        "Enumerator.new { |y| y << 1; y << 2 }.map { |x| x * 10 }",
        "[10, 20]",
    );
}

#[test]
fn enumerator_new_infinite_lazy() {
    // Infinite generator + lazy pipeline, bounded by first(n).
    eq(
        "g = Enumerator.new { |y| a=0; loop { y << a; a+=1 } }; g.lazy.map { |x| x*2 }.first(3)",
        "[0, 2, 4]",
    );
}

#[test]
fn array_cycle_count() {
    eq("[1, 2].cycle(3).to_a", "[1, 2, 1, 2, 1, 2]");
    eq("[1, 2].cycle(0).to_a", "[]");
    eq("[].cycle(3).to_a", "[]");
    // Block form (already worked) — regression guard.
    eq("s = 0; [1, 2].cycle(2) { |x| s += x }; s", "6");
}

#[test]
fn enumerator_block_less_still_works() {
    // Guard: block-less each/lazy on real collections is unaffected.
    eq("[1, 2, 3].each.to_a", "[1, 2, 3]");
    eq(
        "(1..Float::INFINITY).lazy.map { |x| x * x }.first(3)",
        "[1, 4, 9]",
    );
    eq("[10, 20, 30].each.next", "10");
}

// --- Fanout round 4: Struct patterns, reflection, symbol sort --------------

#[test]
fn struct_deconstruct_patterns() {
    // Struct instances honour the deconstruction protocol in patterns.
    eq(
        "S = Struct.new(:a, :b); case S.new(1, 2); in [x, y]; [x, y]; end",
        "[1, 2]",
    );
    eq(
        "S = Struct.new(:a, :b); case S.new(1, 2); in {a:, b:}; [a, b]; end",
        "[1, 2]",
    );
    // A hash-pattern subset requests only some keys.
    eq(
        "S = Struct.new(:a, :b); case S.new(1, 2); in {a:}; a; end",
        "1",
    );
    // The class/find pattern deconstructs positionally.
    eq(
        "S = Struct.new(:a, :b); case S.new(1, 2); in S[x, y]; [x, y]; end",
        "[1, 2]",
    );
    // deconstruct_keys filters to the requested keys (in request order); nil = all.
    eq(
        "S = Struct.new(:a, :b); S.new(1, 2).deconstruct_keys([:a])",
        "{a: 1}",
    );
    eq(
        "S = Struct.new(:a, :b); S.new(1, 2).deconstruct_keys([:b, :a])",
        "{b: 2, a: 1}",
    );
    eq(
        "S = Struct.new(:a, :b); S.new(1, 2).deconstruct_keys(nil)",
        "{a: 1, b: 2}",
    );
    // Guard: plain Array/Hash and user-object deconstruct patterns still work.
    eq("case [1, 2]; in [x, y]; [x, y]; end", "[1, 2]");
    eq(
        "class C; def deconstruct; [7, 8]; end; end; case C.new; in [a, b]; [a, b]; end",
        "[7, 8]",
    );
    eq("case 5; in [a, b]; :bad; else; :ok; end", ":ok");
}

#[test]
fn instance_methods_reflection() {
    eq(
        "class Foo; def a; end; def b; end; end; Foo.instance_methods(false).sort",
        "[:a, :b]",
    );
    // inherited=true walks superclass + included module (user-defined portion;
    // rubylang does not enumerate builtin Kernel methods).
    eq(
        "module M; def mm; end; end; \
         class Base; def bb; end; end; \
         class Foo < Base; include M; def a; end; def b; end; end; \
         Foo.instance_methods(true).sort",
        "[:a, :b, :bb, :mm]",
    );
    // no-arg defaults to inherited=true
    eq(
        "module M; def mm; end; end; \
         class Base; def bb; end; end; \
         class Foo < Base; include M; def a; end; def b; end; end; \
         Foo.instance_methods.sort",
        "[:a, :b, :bb, :mm]",
    );
    // attr_accessor generated methods appear as own methods
    eq(
        "class Foo; attr_accessor :x; end; Foo.instance_methods(false).sort",
        "[:x, :x=]",
    );
    // instance-side Object#methods
    eq(
        "module M; def mm; end; end; \
         class Base; def bb; end; end; \
         class Foo < Base; include M; def a; end; def b; end; end; \
         Foo.new.methods.sort",
        "[:a, :b, :bb, :mm]",
    );
    // synthetic __class_body__ never leaks into instance_methods
    eq(
        "class C; X = 1; def a; end; end; C.instance_methods(false)",
        "[:a]",
    );
}

#[test]
fn method_defined_predicate() {
    eq(
        "module M; def mm; end; end; \
         class Base; def bb; end; end; \
         class Foo < Base; include M; def a; end; end; \
         [Foo.method_defined?(:a), Foo.method_defined?(:bb), \
          Foo.method_defined?(:mm), Foo.method_defined?(:nope)]",
        "[true, true, true, false]",
    );
    eq(
        "class Foo; def a; end; end; Foo.method_defined?(\"a\")",
        "true",
    );
}

#[test]
fn symbols_sort_by_name() {
    eq("[:mm, :bb, :a].sort", "[:a, :bb, :mm]");
    eq("%i[x y a].sort", "[:a, :x, :y]");
    eq("[:c, :a, :b].min", ":a");
    eq("[:c, :a, :b].max", ":c");
}

// --- Fanout round 4: JSON module -------------------------------------------

#[test]
fn json_module() {
    // --- generate (compact) ---
    eq(
        "require \"json\"; JSON.generate({\"a\" => 1, \"b\" => [1,2]})",
        "\"{\\\"a\\\":1,\\\"b\\\":[1,2]}\"",
    );
    eq(
        "require \"json\"; JSON.generate([1,\"x\",true,nil])",
        "\"[1,\\\"x\\\",true,null]\"",
    );
    eq("require \"json\"; JSON.generate(1.5)", "\"1.5\"");
    eq("require \"json\"; JSON.generate(2)", "\"2\"");
    eq(
        "require \"json\"; JSON.generate({a: 1, b: {c: [1,2]}})",
        "\"{\\\"a\\\":1,\\\"b\\\":{\\\"c\\\":[1,2]}}\"",
    );
    // string escaping: " \ \n \t
    eq(
        "require \"json\"; JSON.generate(\"he\\\"llo\\n\\tx\\\\y\")",
        "\"\\\"he\\\\\\\"llo\\\\n\\\\tx\\\\\\\\y\\\"\"",
    );
    eq("require \"json\"; JSON.generate(nil)", "\"null\"");
    eq("require \"json\"; JSON.generate(true)", "\"true\"");
    eq("require \"json\"; JSON.generate({})", "\"{}\"");
    eq("require \"json\"; JSON.generate([])", "\"[]\"");

    // --- to_json (generic receiver + symbol-key hash) ---
    eq(
        "require \"json\"; {a: 1, b: 2}.to_json",
        "\"{\\\"a\\\":1,\\\"b\\\":2}\"",
    );
    eq(
        "require \"json\"; [1,\"x\",true,nil].to_json",
        "\"[1,\\\"x\\\",true,null]\"",
    );
    eq("require \"json\"; 1.5.to_json", "\"1.5\"");
    eq("require \"json\"; 2.to_json", "\"2\"");
    eq("require \"json\"; :sym.to_json", "\"\\\"sym\\\"\"");
    eq("require \"json\"; nil.to_json", "\"null\"");
    eq("require \"json\"; true.to_json", "\"true\"");
    eq("require \"json\"; false.to_json", "\"false\"");

    // --- parse (string keys, scalars, nested) ---
    eq(
        "require \"json\"; JSON.parse('{\"a\":1,\"b\":[2,3]}')",
        "{\"a\" => 1, \"b\" => [2, 3]}",
    );
    eq(
        "require \"json\"; JSON.parse('{\"a\":1}', symbolize_names: true)",
        "{a: 1}",
    );
    eq("require \"json\"; JSON.parse('[1,2,3]')", "[1, 2, 3]");
    eq("require \"json\"; JSON.parse('42')", "42");
    eq("require \"json\"; JSON.parse('-3.14e2')", "-314.0");
    eq("require \"json\"; JSON.parse('\"hi\\n\"')", "\"hi\\n\"");
    eq("require \"json\"; JSON.parse('true')", "true");
    eq("require \"json\"; JSON.parse('null')", "nil");
    eq(
        "require \"json\"; JSON.parse('{\"a\":{\"b\":[1,{\"c\":2}]}}')",
        "{\"a\" => {\"b\" => [1, {\"c\" => 2}]}}",
    );
    eq(
        "require \"json\"; JSON.parse('{\"a\":{\"b\":2}}', symbolize_names: true)",
        "{a: {b: 2}}",
    );

    // --- round-trip ---
    eq(
        "require \"json\"; JSON.parse(JSON.generate({\"x\" => [1, {\"y\" => 2}]}))",
        "{\"x\" => [1, {\"y\" => 2}]}",
    );

    // --- malformed input raises JSON::ParserError ---
    eq(
        "require \"json\"; begin; JSON.parse('[1,2'); rescue => e; e.class.name; end",
        "\"JSON::ParserError\"",
    );
}

// --- Fanout round 5: Fiber (stackful coroutines) ---------------------------

#[test]
fn fiber_resume_and_yield() {
    // Finite resume sequence: two yields then a return.
    eq(
        "f = Fiber.new { Fiber.yield(1); Fiber.yield(2); 3 }; [f.resume, f.resume, f.resume]",
        "[1, 2, 3]",
    );
    // resume(v) supplies Fiber.yield's return; the first resume is the block param.
    eq(
        "f = Fiber.new { |a| b = Fiber.yield(a + 1); Fiber.yield(b + 1); :done }; \
         [f.resume(10), f.resume(20), f.resume(30)]",
        "[11, 21, :done]",
    );
    // alive? transitions to false once the block returns.
    eq(
        "f = Fiber.new { Fiber.yield(nil) }\n\
         before = f.alive?\n\
         f.resume\n\
         f.resume\n\
         [before, f.alive?]",
        "[true, false]",
    );
    // A Fibonacci generator over an infinite loop, driven by resume.
    eq(
        "fib = Fiber.new { a, b = 0, 1; loop { Fiber.yield(a); a, b = b, a + b } }; \
         8.times.map { fib.resume }",
        "[0, 1, 1, 2, 3, 5, 8, 13]",
    );
    // A fiber captures its defining scope.
    eq(
        "x = 100; f = Fiber.new { Fiber.yield(x + 1); x + 2 }; [f.resume, f.resume]",
        "[101, 102]",
    );
    // Nested fibers resume each other; each keeps its own execution state.
    eq(
        "inner = Fiber.new { Fiber.yield(:i1); :i_done }; \
         outer = Fiber.new { Fiber.yield(inner.resume); Fiber.yield(inner.resume); :o_done }; \
         [outer.resume, outer.resume, outer.resume]",
        "[:i1, :i_done, :o_done]",
    );
}

#[test]
fn fiber_error_conditions() {
    // Resuming a dead fiber raises FiberError.
    eq(
        "f = Fiber.new { 42 }; f.resume; begin; f.resume; rescue FiberError; :raised; end",
        ":raised",
    );
    // Fiber.yield at the root (no running fiber) raises FiberError.
    eq(
        "begin; Fiber.yield(1); rescue FiberError; :raised; end",
        ":raised",
    );
}

// --- Fanout round 5: surface-completeness fixes ----------------------------

#[test]
fn break_value_short_circuits_iterators() {
    // `break value` inside a block becomes the iterator's result.
    eq("[1, 2, 3, 4].map { |x| break x if x == 3; x }", "3");
    eq(
        "[1, 2, 3, 4].select { |x| break :stop if x == 3; x.odd? }",
        ":stop",
    );
    eq(
        "[1, 2, 3, 4].filter_map { |x| break 99 if x == 3; x if x.even? }",
        "99",
    );
    eq(
        "[1, 2, 3, 4].inject { |a, b| break b if b == 3; a + b }",
        "3",
    );
    eq("loop { break 42 }", "42");
    // Bare `break` before a closing delimiter now parses.
    eq("[1, 2].each { break }", "nil");
    eq("loop { break }", "nil");
    // `Kernel#loop` silently rescues StopIteration (external iterator exhausted).
    eq("e = [1, 2].each; s = 0; loop { s += e.next }; s", "3");
}

#[test]
fn object_id_identity() {
    eq("5.object_id", "11");
    eq("nil.object_id", "4");
    eq("true.object_id", "20");
    eq("s = \"x\"; s.object_id == s.object_id", "true");
    eq("\"a\".object_id == \"a\".object_id", "false");
    eq("\"x\".object_id.class", "Integer");
}

#[test]
fn hash_merge_and_transform_keys_variants() {
    // merge with a conflict-resolution block.
    eq(
        "{a: 1, b: 2}.merge({b: 3, c: 4}) { |k, o, n| o + n }",
        "{a: 1, b: 5, c: 4}",
    );
    // transform_keys with a mapping hash, and hash + block.
    eq("{a: 1, b: 2}.transform_keys({a: :x})", "{x: 1, b: 2}");
    eq(
        "{a: 1, b: 2, c: 3}.transform_keys({a: :x}) { |k| k.upcase }",
        "{x: 1, B: 2, C: 3}",
    );
}

#[test]
fn array_to_h_block_and_lazy_zip() {
    eq(
        "[1, 2, 3].to_h { |x| [x, x * x] }",
        "{1 => 1, 2 => 4, 3 => 9}",
    );
    eq(
        "[1, 2, 3].lazy.zip([4, 5, 6]).to_a",
        "[[1, 4], [2, 5], [3, 6]]",
    );
    eq(
        "[1, 2, 3].lazy.zip([4, 5], [7, 8, 9]).to_a",
        "[[1, 4, 7], [2, 5, 8], [3, nil, 9]]",
    );
    eq(
        "(1..Float::INFINITY).lazy.zip([9, 8, 7]).first(2)",
        "[[1, 9], [2, 8]]",
    );
}

#[test]
fn parenless_command_call_on_dot_and_const_receiver() {
    // Paren-less args on a dot receiver: single, multiple, kwargs, splat.
    eq("3.between? 1, 5", "true");
    eq("[1, 2, 3].include? 2", "true");
    eq(r#""hi".sub "i", "o""#, r#""ho""#);
    eq(r#""abc".slice 1, 2"#, r#""bc""#);
    eq("[1, 2].push 3", "[1, 2, 3]");
    eq("10.gcd 4", "2");
    // Operator method name with a paren-less arg.
    eq("2.+ 3", "5");
    // Trailing keyword args collect into an implicit hash.
    eq("{}.merge a: 1", "{a: 1}");
    // `*splat` as a paren-less command arg.
    eq("[0].concat *[[1, 2]]", "[0, 1, 2]");
    // Chained: the arg is itself a dot chain (`a.b c.d`).
    eq(r#""a".concat "b".upcase"#, r#""aB""#);
    eq("[1, 2].push [3].first", "[1, 2, 3]");
    // A method defined on a class, invoked paren-less on an instance.
    eq("class C; def go(x); x * 2; end; end; C.new.go 21", "42");
    // Const receiver + paren-less command (`Const.meth arg`).
    eq("Math.sqrt 16", "4.0");
    // Safe navigation carries paren-less args too.
    eq(r#""hi"&.sub "h", "b""#, r#""bi""#);
    // Enumerator::Yielder#yield and Fiber.yield, paren-less (previously
    // required parentheses — see BUGS.md).
    eq("Enumerator.new { |y| y.yield 1; y.yield 2 }.to_a", "[1, 2]");
    eq("Fiber.new { |x| Fiber.yield x + 1 }.resume 5", "6");
}

#[test]
fn parenless_dot_call_guards_no_regression() {
    // No args, then a terminator — a plain method call, no slurped argument.
    eq("[9, 8].first", "9");
    // `[` with no leading space is indexing, not `first([0])`.
    eq("[[1], [2]].first[0]", "1");
    // A tight/spaced binary `-` after a dot call stays binary.
    eq("1 - 2.abs", "-1");
    eq("5.abs - 3", "2");
    // Parenthesized calls still parse (no space before `(`).
    eq("{}.merge(a: 1)", "{a: 1}");
    eq("5.between?(1, 9)", "true");
    eq("[1].push(2)", "[1, 2]");
    // `= x` after a dot call is a setter, not a command arg.
    eq(
        "class C; attr_accessor :x; end; c = C.new; c.x = 5; c.x",
        "5",
    );
    // Blocks bind to the dot call, not consumed as args.
    eq("3.tap { |n| }", "3");
    eq("[1, 2].map { |x| x * 2 }.first", "2");
    eq("[3, 1, 2].sort { |a, b| a <=> b }.last", "3");
    // Method chains with no args.
    eq(r#""abc".upcase.reverse"#, r#""CBA""#);
    // A dot call followed by a low-precedence operator, not an argument.
    eq("5.between?(1, 9) && true", "true");
}

// ---- metaprogramming: singleton methods, hooks, reflection, eval ----------

#[test]
fn singleton_method_on_object() {
    // `def obj.foo` defines a per-object singleton method.
    eq("o = Object.new; def o.foo; 7; end; o.foo", "7");
    // The singleton is bound to that object only; a sibling does not get it.
    eq(
        "o = Object.new; def o.foo; 7; end; p2 = Object.new; p2.respond_to?(:foo)",
        "false",
    );
    // `@ivar` inside a singleton method reads the receiver's own state.
    eq(
        "o = Object.new; o.instance_variable_set(:@v, 5); def o.d; @v * 2; end; o.d",
        "10",
    );
}

#[test]
fn singleton_method_on_class_is_a_class_method() {
    // `def Klass.bar` registers a class method.
    eq("class Klass; end; def Klass.bar; 8; end; Klass.bar", "8");
}

#[test]
fn singleton_class_body_on_object() {
    // `class << obj; def m; end; end` defines singleton methods on the object.
    eq(
        "o = Object.new; class << o; def baz; 9; end; end; o.baz",
        "9",
    );
}

#[test]
fn const_missing_is_called_for_unresolved_scoped_const() {
    eq(
        r#"class C; def self.const_missing(name); "missing:#{name}"; end; end; C::Nope"#,
        r#""missing:Nope""#,
    );
}

#[test]
fn inherited_hook_fires_with_the_subclass() {
    eq(
        "$log = nil; class Base; def self.inherited(sub); $log = sub.name; end; end; class Sub < Base; end; $log",
        r#""Sub""#,
    );
}

#[test]
fn included_hook_fires_with_the_including_class() {
    eq(
        "$log = nil; module M; def self.included(base); $log = base.name; end; end; class Host; include M; end; $log",
        r#""Host""#,
    );
}

#[test]
fn extended_and_prepended_hooks_fire() {
    eq(
        "$log = nil; module E; def self.extended(base); $log = base.name; end; end; class HE; extend E; end; $log",
        r#""HE""#,
    );
    eq(
        "$log = nil; module P; def self.prepended(base); $log = base.name; end; end; class HP; prepend P; end; $log",
        r#""HP""#,
    );
}

#[test]
fn constant_reflection() {
    eq("Object.const_get(:String)", "String");
    eq("X = 5; Object.const_get(:X)", "5");
    eq("Object.const_set(:Y, 42); Y", "42");
    eq("Object.const_defined?(:String)", "true");
    eq("Object.const_defined?(:NoSuchConst)", "false");
    // A nested path resolves against the flat constant store by its last segment.
    eq("module A; B = 99; end; A.const_get(\"A::B\")", "99");
    eq(
        "Object.const_set(:Zeta, 1); Object.constants.include?(:Zeta)",
        "true",
    );
}

#[test]
fn top_level_self_is_an_object_named_main() {
    // MRI's top-level `self` is `main`, an Object — not nil.
    eq("self.class.name", r#""Object""#);
    eq("self.is_a?(Object)", "true");
    eq("self.nil?", "false");
    // …and it is actually NAMED `main`, which is the half this test asserted
    // nothing about while `to_s` still answered the generic `#<Object>`.
    eq("self.to_s", r#""main""#);
    eq("self.inspect", r#""main""#);
    eq(r##""#{self}""##, r#""main""#);
    // The name reaches error messages too: MRI says `for main`, not `for an
    // instance of Object`.
    eq(
        "begin; self.nope; rescue NoMethodError => e; e.message; end",
        r#""undefined method 'nope' for main""#,
    );
    // Only `main` is special-cased; an ordinary Object still prints generically.
    eq(r##"Object.new.to_s.start_with?("#<Object")"##, "true");
}

#[test]
fn eval_runs_a_string_on_the_current_host() {
    eq("eval(\"1 + 2\")", "3");
    // A method defined inside eval persists and is callable afterward.
    eq("eval(\"def em; 111; end\"); em", "111");
    // A constant defined inside eval persists.
    eq("eval(\"K = 21\"); K * 2", "42");
}

#[test]
fn class_eval_block_defines_instance_methods() {
    eq(
        "class CE; end; CE.class_eval { def hi; 42; end }; CE.new.hi",
        "42",
    );
}

#[test]
fn instance_eval_block_sees_receiver_state_and_defines_singletons() {
    // `@ivar` in an instance_eval block hits the receiver.
    eq(
        "o = Object.new; o.instance_variable_set(:@x, 3); o.instance_eval { @x }",
        "3",
    );
    // A bare `def` in an instance_eval block defines a singleton on the receiver.
    eq(
        "o = Object.new; o.instance_eval { def s; 9; end }; o.s",
        "9",
    );
}

#[test]
fn instance_exec_passes_arguments() {
    eq(
        "o = Object.new; o.instance_variable_set(:@x, 4); o.instance_exec(3) { |n| n * @x }",
        "12",
    );
}

#[test]
fn instance_exec_rebinds_self_for_dispatch_ivars_and_args() {
    // A block run under `instance_exec` rebinds `self` to the receiver: bare-name
    // calls dispatch on it, `@ivar` reads its state, `self` is it, and explicit
    // args still bind. Verified against MRI (ruby 4.0.6): 99 / 7 / Foo / 12.
    let cls = "class Foo; def initialize; @n = 7; end; def bar; 99; end; end; f = Foo.new; ";
    eq(&format!("{cls}f.instance_exec {{ bar }}"), "99");
    eq(&format!("{cls}f.instance_exec {{ @n }}"), "7");
    eq(&format!("{cls}f.instance_exec {{ self }}.class"), "Foo");
    eq(&format!("{cls}f.instance_exec(5) {{ |x| x + @n }}"), "12");
}

#[test]
fn instance_eval_block_dispatches_to_receiver_singleton() {
    // Under `instance_eval`, a bare-name call resolves the receiver's singleton
    // method (not the lexical self), and `self` is the receiver. MRI: 42 / D.
    eq(
        "class D; end; o = D.new; def o.m; 42; end; o.instance_eval { m }",
        "42",
    );
    eq(
        "class D2; end; o = D2.new; o.instance_eval { self }.class",
        "D2",
    );
    // An ivar write under instance_eval still lands on the receiver (regression
    // guard for the previously-working write path).
    eq(
        "o = Object.new; o.instance_eval { @v = 3 }; o.instance_variable_get(:@v)",
        "3",
    );
}

#[test]
fn define_method_on_class_receiver_rebinds_self() {
    // `Klass.define_method(:m) { ... }` (explicit class receiver) registers an
    // instance method whose block rebinds `self` to the invoking instance: it
    // reads that instance's `@ivar` and dispatches its other methods. MRI:
    // "hi" / 1.
    eq(
        "class C; def helper; 1; end; end; C.define_method(:r) { @name }; \
         c = C.new; c.instance_variable_set(:@name, \"hi\"); c.r",
        "\"hi\"",
    );
    eq(
        "class C2; def helper; 1; end; end; C2.define_method(:g) { helper }; C2.new.g",
        "1",
    );
}

#[test]
fn ordinary_iteration_block_keeps_lexical_self_unchanged() {
    // Regression: a plain `each` block is NOT under instance_exec/eval/
    // define_method, so its `self` stays the lexically enclosing method's self —
    // `@ivar` and bare calls resolve against that, and the accumulation works.
    // MRI: 6 / [11, 12] / 30.
    eq(
        "class E; def initialize; @base = 0; end; def go; s = @base; \
         [1,2,3].each { |x| s += x }; s; end; end; E.new.go",
        "6",
    );
    eq(
        "class F; def bump(x); x + 10; end; def run; a = []; \
         [1,2].each { |x| a << bump(x) }; a; end; end; F.new.run",
        "[11, 12]",
    );
    eq("t = 0; [10, 20].each { |x| t += x }; t", "30");
}

// ---- stdlib modules: Digest / Base64 / SecureRandom / OpenStruct ----------

#[test]
fn digest_hexdigest_matches_reference() {
    // Deterministic vectors verified byte-for-byte against MRI `ruby`.
    eq(
        "Digest::MD5.hexdigest(\"abc\")",
        "\"900150983cd24fb0d6963f7d28e17f72\"",
    );
    eq(
        "Digest::MD5.hexdigest(\"\")",
        "\"d41d8cd98f00b204e9800998ecf8427e\"",
    );
    eq(
        "Digest::SHA1.hexdigest(\"abc\")",
        "\"a9993e364706816aba3e25717850c26c9cd0d89d\"",
    );
    eq(
        "Digest::SHA1.hexdigest(\"\")",
        "\"da39a3ee5e6b4b0d3255bfef95601890afd80709\"",
    );
    eq(
        "Digest::SHA256.hexdigest(\"abc\")",
        "\"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\"",
    );
    eq(
        "Digest::SHA256.hexdigest(\"The quick brown fox jumps over the lazy dog\")",
        "\"d7a8fbb307d7809469ca9abcb0082e4f8d5651e46d3cdb762d02d0bf37c9e592\"",
    );
    eq(
        "Digest::SHA256.base64digest(\"abc\")",
        "\"ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0=\"",
    );
}

#[test]
fn base64_encode_decode_matches_reference() {
    eq("Base64.encode64(\"hello\")", "\"aGVsbG8=\\n\"");
    eq("Base64.encode64(\"\")", "\"\"");
    eq(
        "Base64.strict_encode64(\"hello world\")",
        "\"aGVsbG8gd29ybGQ=\"",
    );
    // Line-wrap at 60 output chars with a trailing newline.
    eq(
        "Base64.encode64(\"a\" * 50)",
        "\"YWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFh\\nYWFhYWE=\\n\"",
    );
    eq(
        "Base64.urlsafe_encode64(\"subjects?_d\")",
        "\"c3ViamVjdHM_X2Q=\"",
    );
    eq(
        "Base64.urlsafe_encode64(\"subjects?_d\", padding: false)",
        "\"c3ViamVjdHM_X2Q\"",
    );
    eq("Base64.decode64(\"aGVsbG8=\\n\")", "\"hello\"");
    eq("Base64.strict_decode64(\"aGVsbG8=\")", "\"hello\"");
    eq(
        "Base64.urlsafe_decode64(\"c3ViamVjdHM_X2Q=\")",
        "\"subjects?_d\"",
    );
    // Round-trip.
    eq(
        "Base64.strict_decode64(Base64.strict_encode64(\"round trip!\"))",
        "\"round trip!\"",
    );
}

#[test]
fn securerandom_shapes() {
    // Random output can't match MRI byte-for-byte; assert length/format instead.
    eq("SecureRandom.hex(8).length == 16", "true");
    eq("SecureRandom.hex.length == 32", "true");
    eq(
        "SecureRandom.hex(8) =~ /\\A[0-9a-f]{16}\\z/ ? true : false",
        "true",
    );
    eq(
        "SecureRandom.uuid =~ /\\A[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}\\z/ ? true : false",
        "true",
    );
    eq("SecureRandom.alphanumeric(20).length == 20", "true");
    eq(
        "SecureRandom.alphanumeric(20) =~ /\\A[0-9A-Za-z]{20}\\z/ ? true : false",
        "true",
    );
    eq("SecureRandom.base64(6).length == 8", "true");
    eq("SecureRandom.random_number(100).between?(0, 99)", "true");
    eq("SecureRandom.random_number.class == Float", "true");
    eq(
        "n = SecureRandom.random_number(5.0); n >= 0.0 && n < 5.0",
        "true",
    );
}

#[test]
fn openstruct_dynamic_attributes() {
    eq("OpenStruct.new(a: 1, b: 2).a", "1");
    eq("os = OpenStruct.new(a: 1); os.a = 9; os.a", "9");
    // A new attribute is created on assignment; unknown readers return nil.
    eq("os = OpenStruct.new; os.x = 5; os.x", "5");
    eq("OpenStruct.new(a: 1).z", "nil");
    eq("OpenStruct.new(a: 1, b: 2).to_h", "{a: 1, b: 2}");
    eq("os = OpenStruct.new(a: 1, b: 2); os[:b]", "2");
    eq("os = OpenStruct.new; os[:k] = 7; os.k", "7");
    eq("OpenStruct.new(a: 1, b: 2).members", "[:a, :b]");
    eq("OpenStruct.new(a: 1).respond_to?(:a)", "true");
    eq("OpenStruct.new(a: 1).respond_to?(:z)", "false");
    // A writer responds only for an already-set attribute (MRI semantics).
    eq("OpenStruct.new(a: 1).respond_to?(\"a=\")", "true");
    eq("OpenStruct.new(a: 1).respond_to?(\"x=\")", "false");
    eq(
        "OpenStruct.new(a: 1, b: 2).inspect",
        "\"#<OpenStruct a=1, b=2>\"",
    );
    eq("OpenStruct.new.inspect", "\"#<OpenStruct>\"");
    // Attribute-wise equality, order-independent, including inside collections.
    eq(
        "OpenStruct.new(a: 1, b: 2) == OpenStruct.new(a: 1, b: 2)",
        "true",
    );
    eq("OpenStruct.new(a: 1) == OpenStruct.new(a: 2)", "false");
    eq("[OpenStruct.new(a: 1)] == [OpenStruct.new(a: 1)]", "true");
    // Nested dig.
    eq("OpenStruct.new(a: OpenStruct.new(b: 5)).dig(:a, :b)", "5");
}

/// ERB templating: `ERB.new(...).result` / `#result_with_hash`, tag syntax
/// (`<%= %>`, `<% %>`, `<%# %>`), `<%%` escaping, and the `"-"` trim mode. Every
/// expected value was confirmed byte-for-byte against MRI (`ruby -rerb`).
#[test]
fn erb_templating() {
    // `<%= expr %>` evaluates and inserts; `result` returns the buffer String.
    eq(r#"require "erb"; ERB.new("<%= 1+1 %>").result"#, "\"2\"");
    // Literal text passthrough around an interpolation tag.
    eq(
        r#"require "erb"; ERB.new("Hello, <%= 2*3 %>!").result"#,
        "\"Hello, 6!\"",
    );
    // `<% code %>` drives a loop without inserting; `<%= %>` inserts each pass.
    eq(
        r#"require "erb"; ERB.new("<% 3.times do |i| %>row<%= i %> <% end %>").result"#,
        "\"row0 row1 row2 \"",
    );
    // `<%# comment %>` is dropped entirely.
    eq(
        r#"require "erb"; ERB.new("a<%# note %>b").result"#,
        "\"ab\"",
    );
    // `<%%` is an escaped literal `<%` (the trailing `%>` stays literal text).
    eq(
        r#"require "erb"; ERB.new("<%% literal %>").result"#,
        "\"<% literal %>\"",
    );
    // `result_with_hash` binds hash keys as template locals.
    eq(
        r#"require "erb"; ERB.new("Hi <%= name %>").result_with_hash(name: "Ann")"#,
        "\"Hi Ann\"",
    );
    eq(
        r#"require "erb"; ERB.new("<%= a %>-<%= b %>").result_with_hash(a: 10, b: 20)"#,
        "\"10-20\"",
    );
    // `result` sees the caller's instance variables (evaluated in current scope).
    eq(
        r#"require "erb"; @x = 42; ERB.new("x=<%= @x %>").result"#,
        "\"x=42\"",
    );
    // `result` sees caller-defined methods too.
    eq(
        r#"require "erb"; def greet(n); "Hi #{n}"; end; ERB.new("<%= greet('Bo') %>").result"#,
        "\"Hi Bo\"",
    );
    // Template text keeps MRI's `#{...}` interpolation (embedded in a Ruby string).
    eq(
        r#"require "erb"; ERB.new("a #{1+1} b").result"#,
        "\"a 2 b\"",
    );
    // `"-"` trim mode: `-%>` chomps the trailing newline, so only the `L<%= i %>`
    // lines survive — output is "L1\nL2\n".
    eq(
        r#"require "erb"; ERB.new("<% [1,2].each do |i| -%>\nL<%= i %>\n<% end -%>\n", trim_mode: "-").result"#,
        "\"L1\\nL2\\n\"",
    );
    // Without trim mode, the newline after `%>` is preserved.
    eq(
        r#"require "erb"; ERB.new("<% x=1 %>\nB").result"#,
        "\"\\nB\"",
    );
    // A full HTML fragment: a loop over an array rendered into list items.
    eq(
        r#"require "erb"; ERB.new("<ul>\n<% %w[a b].each do |it| -%>\n<li><%= it %></li>\n<% end -%>\n</ul>", trim_mode: "-").result"#,
        "\"<ul>\\n<li>a</li>\\n<li>b</li>\\n</ul>\"",
    );
    // `#src` exposes the generated buffer-building Ruby source.
    eq(
        r#"require "erb"; ERB.new("hi").src.include?("_erbout")"#,
        "true",
    );
}

#[test]
fn splat_only_params_parse_and_collect() {
    // Anonymous and named splat-only params on lambdas, blocks, and methods.
    eq("->(*a) { a }.call(1, 2)", "[1, 2]");
    eq("->(*) { 42 }.call(1, 2)", "42");
    eq("proc { |*x| x }.call(1, 2)", "[1, 2]");
    eq("proc { |*| :ok }.call(1, 2)", ":ok");
    eq("def m1(*); 9; end; m1(1, 2)", "9");
    eq("def m2(**); :kw; end; m2(a: 1)", ":kw");
    eq("def m3(*, **); :both; end; m3(1, a: 2)", ":both");
    // Arity of a splat block is -(required + 1), negative like MRI.
    eq("proc { |a, *b| }.arity", "-2");
    eq("proc { |*| }.arity", "-1");
    eq("->(a, *b) {}.arity", "-2");
}

#[test]
fn reopening_a_class_merges_methods() {
    // Both methods survive a reopening (MRI keeps `a` and `b`).
    eq(
        "class A1; def a; 1; end; end; class A1; def b; 2; end; end; [A1.new.a, A1.new.b]",
        "[1, 2]",
    );
    // Reopening a module and mixing it in exposes methods from both openings.
    eq(
        "module M1; def m1; :one; end; end; module M1; def m2; :two; end; end; \
         class C1; include M1; end; [C1.new.m1, C1.new.m2]",
        "[:one, :two]",
    );
    // Constants accumulate across reopenings.
    eq(
        "class E1; X = 1; end; class E1; Y = 2; end; [E1::X, E1::Y]",
        "[1, 2]",
    );
    // Each opening's class body runs (separate `__class_body__` entries).
    eq(
        "class D1; @@log = []; def self.log; @@log; end; @@log << :first; end; \
         class D1; @@log << :second; end; D1.log",
        "[:first, :second]",
    );
    // Class methods merge too.
    eq(
        "class F1; def self.a; 1; end; end; class F1; def self.b; 2; end; end; [F1.a, F1.b]",
        "[1, 2]",
    );
}

#[test]
fn shift_operator_versus_heredoc_disambiguation() {
    // `s<<"x"` glued to a value is String#<< append, not a heredoc start.
    eq("s = \"a\"; s << \"b\"", "\"ab\"");
    eq("s = \"a\"; s<<\"b\"; s", "\"ab\"");
    eq("a = []; a<<1; a", "[1]");
    // A quoted heredoc still works in value position.
    eq("x = <<\"E\"\nhi\nE\nx", "\"hi\\n\"");
}

#[test]
fn label_colon_glued_to_keyword_or_constant_value() {
    // `key:value` with no space, where the value is a keyword/constant, is a
    // label (was mis-lexed as a symbol like `:true`).
    eq("def f(x:); x; end; f(x:true)", "true");
    eq("def f(x:); x; end; f(x:nil)", "nil");
    eq("{a:true}", "{a: true}");
    eq("{k:String}", "{k: String}");
    eq("S = Struct.new(:a, keyword_init:true); S.new(a: 5).a", "5");
    // Bare symbols in value position are unaffected.
    eq("[:a, :b]", "[:a, :b]");
    eq("{a: :b}", "{a: :b}");
}

#[test]
fn parallel_assignment_with_leading_splat() {
    eq("*x, y = 1, 2, 3; [x, y]", "[[1, 2], 3]");
    eq("*x = 1, 2, 3; x", "[1, 2, 3]");
    eq("a, *b, c = 1, 2, 3, 4, 5; [a, b, c]", "[1, [2, 3, 4], 5]");
    eq("a, *b = 1, 2, 3; [a, b]", "[1, [2, 3]]");
}

#[test]
fn lambda_literal_as_command_argument() {
    // `p ->(x){ }` — a lambda literal begins a command argument (was rejected
    // with "unexpected '->'"). `p` returns its argument, so the last-expression
    // value is the lambda-call result.
    eq("p ->(x) { x + 1 }.call(5)", "6");
    eq("p ->(*a) { a }.call(1, 2)", "[1, 2]");
    eq("->(a, b) {}.arity", "2");
}

#[test]
fn array_uniq_with_block_uses_key() {
    eq("[1, 2, 3, 4].uniq { |x| x % 2 }", "[1, 2]");
    eq("%w[a bb cc ddd].uniq(&:length)", "[\"a\", \"bb\", \"ddd\"]");
    eq("[1, 1, 2, 3, 3].uniq", "[1, 2, 3]");
}

/// Framework-shaped runtime gaps a real web library (Rack / ActiveRecord-style)
/// trips on. Every expected value confirmed against ruby 4.0.6.
#[test]
fn setter_method_definitions() {
    // Instance setter def `def x=(v)` — dispatched by `obj.x = v`.
    eq(
        "class C; def x=(v); @x = v; end; def x; @x; end; end; c = C.new; c.x = 7; c.x",
        "7",
    );
    // Singleton/class-method setter `def self.x=(v)`.
    eq(
        "class C; def self.x=(v); @x = v; end; def self.x; @x; end; end; C.x = 5; C.x",
        "5",
    );
    // `class << self; attr_accessor` — class-level attributes.
    eq(
        "class C; class << self; attr_accessor :cfg; end; end; C.cfg = 1; C.cfg",
        "1",
    );
    // A setter reached through `send`.
    eq(
        "class C; def x=(v); @x = v; end; def x; @x; end; end; c = C.new; c.send(:x=, 9); c.x",
        "9",
    );
}

#[test]
fn multiline_parenthesized_call_arguments() {
    // A newline after `(` and before `)` inside a CALL arg list must parse (the
    // #1 blocker both framework libraries hit).
    eq("def f(a, b); a + b; end; f(\n  1,\n  2\n)", "3");
    // Trailing comma + closing paren on its own line.
    eq("[1, 2, 3].map { |x|\n  x * 2\n}", "[2, 4, 6]");
    // Nested multi-line call.
    eq(
        "def g(x); x; end; def f(a, b); a + b; end; g(\n  f(\n    10,\n    20\n  )\n)",
        "30",
    );
}

#[test]
fn framework_metaprogramming_idioms() {
    // alias_method.
    eq(
        "class C; def a; 1; end; alias_method :b, :a; end; C.new.b",
        "1",
    );
    // prepend + super.
    eq(
        "module M; def g; \"M\" + super; end; end; class C; def g; \"C\"; end; prepend M; end; C.new.g",
        "\"MC\"",
    );
    // define_singleton_method.
    eq(
        "o = Object.new; o.define_singleton_method(:h) { 42 }; o.h",
        "42",
    );
    // Anonymous class instantiation (Class.new { ... }.new).
    eq("Class.new { def z; 9; end }.new.z", "9");
    // superclass.
    eq("class B; end; class D < B; end; D.superclass", "B");
    // instance_eval — literal block rebinds self.
    eq(
        "o = Object.new; o.instance_eval { @v = 3 }; o.instance_variable_get(:@v)",
        "3",
    );
    // instance_eval — a forwarded &block also rebinds self.
    eq("def d(&b); Object.new.instance_eval(&b); end; d { 5 }", "5");
}

#[test]
fn dir_and_env_builtins() {
    // ENV pseudo-hash over the process environment.
    eq("ENV[\"PATH\"].nil?", "false");
    eq("ENV.fetch(\"RUBYLANG_NOPE_XYZ\", \"d\")", "\"d\"");
    eq("ENV.key?(\"RUBYLANG_NOPE_XYZ\")", "false");
    // Dir.tmpdir (needs `require \"tmpdir\"`, a no-op) returns a String path.
    eq("require \"tmpdir\"; Dir.tmpdir.is_a?(String)", "true");
    eq("require \"tmpdir\"; Dir.respond_to?(:mktmpdir)", "true");
}

#[test]
fn string_new_is_a_real_mutable_string() {
    // `String.new` / `String.new("x")` must produce a real mutable String
    // (backed by the same representation as a literal), not an opaque object.
    eq("String.new", "\"\"");
    eq("String.new(\"x\")", "\"x\"");
    eq("String.new.length", "0");
    eq("String.new(\"x\").length", "1");
    eq("a = String.new; a << \"hi\"; a << \"!\"; a", "\"hi!\"");
    eq("String.new(\"ab\") + \"cd\"", "\"abcd\"");
    eq("String.new(\"hi\").upcase", "\"HI\"");
}

#[test]
fn array_reverse_each() {
    // Block form yields elements in reverse, returns the receiver.
    eq(
        "r = []; [1,2,3].reverse_each { |x| r << x }; r",
        "[3, 2, 1]",
    );
    // Block-less form is a reverse Enumerator (chainable).
    eq("[1,2,3].reverse_each.to_a", "[3, 2, 1]");
    eq("[1,2,3].reverse_each.map { |x| x * 2 }", "[6, 4, 2]");
    // Enumerable derives it for a user class with its own `each`.
    eq(
        "class C1; include Enumerable; def initialize(*a); @a=a; end; \
         def each(&b); @a.each(&b); end; end; C1.new(1,2,3).reverse_each.to_a",
        "[3, 2, 1]",
    );
}

#[test]
fn kernel_warn_returns_nil() {
    // `warn` writes to $stderr and returns nil; no error, multiple args allowed.
    eq("warn(\"a\", \"b\")", "nil");
    eq("warn", "nil");
    eq("x = warn(\"msg\"); x.nil?", "true");
}

#[test]
fn array_reverse_bang_and_uniq_bang() {
    // In-place reverse returns the receiver, mutated.
    eq("[3,1,2].reverse!", "[2, 1, 3]");
    eq("x = [3,1,2]; x.reverse!; x", "[2, 1, 3]");
    // In-place uniq: receiver when a dup was removed, nil when unchanged.
    eq("[1,1,2,3,3,3].uniq!", "[1, 2, 3]");
    eq("[1,2,3].uniq!", "nil");
    eq("x = [1,1,2]; x.uniq!; x", "[1, 2]");
}

#[test]
fn array_of_arrays_sorts_element_wise() {
    // `Array#<=>` compares element-wise, so sorting `[key, value]` pairs
    // (the `hash.to_a.sort` idiom) orders by the first element.
    eq("[[:b, 2], [:a, 1]].sort", "[[:a, 1], [:b, 2]]");
    eq("{ b: 2, a: 1 }.to_a.sort", "[[:a, 1], [:b, 2]]");
    eq("[[1, 2], [1, 1], [0, 9]].sort", "[[0, 9], [1, 1], [1, 2]]");
    eq("[[1], [1, 0], [1, 0, 0]].sort", "[[1], [1, 0], [1, 0, 0]]");
}

#[test]
fn kernel_printf_writes_and_returns_nil() {
    // `printf` returns nil (the formatting itself is covered by `format`).
    eq("printf(\"%d\", 1)", "nil");
    eq("format(\"%08.3f\", 3.14159)", "\"0003.142\"");
    eq("format(\"%-5d|\", 42)", "\"42   |\"");
}

#[test]
fn enumerable_chunk_and_slice_when_via_user_each() {
    let prelude = "class C2; include Enumerable; def initialize(*a); @a=a; end; \
                   def each(&b); @a.each(&b); end; end; ";
    eq(
        &format!("{prelude}C2.new(1,1,2,3,3,3).chunk {{ |x| x }}.to_a"),
        "[[1, [1, 1]], [2, [2]], [3, [3, 3, 3]]]",
    );
    eq(
        &format!("{prelude}C2.new(1,2,4,5).slice_when {{ |a, b| b > a + 1 }}.to_a"),
        "[[1, 2], [4, 5]]",
    );
}

#[test]
fn respond_to_consults_user_method_table() {
    // Own instance method, included-module method, define_method'd method,
    // alias, and per-object singleton all report true; an undefined name false.
    let prelude = "module M; def mixed; end; end; \
                   class C; def foo; end; include M; \
                   define_method(:dyn) { 42 }; alias_method :dyn2, :dyn; end; ";
    eq(&format!("{prelude}C.new.respond_to?(:foo)"), "true");
    eq(&format!("{prelude}C.new.respond_to?(:mixed)"), "true");
    eq(&format!("{prelude}C.new.respond_to?(:dyn)"), "true");
    eq(&format!("{prelude}C.new.respond_to?(:dyn2)"), "true");
    eq(&format!("{prelude}C.new.respond_to?(:nope)"), "false");
    eq(
        "o = Object.new; def o.sing; end; o.respond_to?(:sing)",
        "true",
    );
    // Inherited user method (through the superclass chain) also responds.
    eq(
        "class A; def a; end; end; class B < A; end; B.new.respond_to?(:a)",
        "true",
    );
}

#[test]
fn super_in_exception_initialize_sets_message() {
    let prelude = "class E < StandardError; def initialize(x); super(\"boom: #{x}\"); end; end; ";
    eq(&format!("{prelude}E.new(5).message"), "\"boom: 5\"");
    eq(
        &format!("{prelude}begin; raise E.new(7); rescue => e; e.message; end"),
        "\"boom: 7\"",
    );
    // `raise E, 9` routes through the user initialize (message becomes "boom: 9").
    eq(
        &format!("{prelude}begin; raise E, 9; rescue => e; e.message; end"),
        "\"boom: 9\"",
    );
    // A plain builtin raise still carries its message.
    eq(
        "begin; raise ArgumentError, \"bad\"; rescue => e; e.message; end",
        "\"bad\"",
    );
}

#[test]
fn hash_merge_bang_and_update() {
    eq(
        "h = {a: 1, b: 2}; h.merge!({b: 3, c: 4}); h",
        "{a: 1, b: 3, c: 4}",
    );
    // Returns the receiver (same object).
    eq("h = {a: 1}; h.merge!({b: 2}).equal?(h)", "true");
    // Block resolves collisions; `update` is the alias.
    eq(
        "h = {a: 1, b: 2}; h.update({b: 10}) { |k, old, new| old + new }; h",
        "{a: 1, b: 12}",
    );
    // Multiple hash arguments, left-to-right.
    eq(
        "h = {a: 1}; h.merge!({b: 2}, {c: 3}); h",
        "{a: 1, b: 2, c: 3}",
    );
    // Non-bang merge with a block is unaffected.
    eq(
        "{x: 1}.merge({x: 2, y: 3}) { |k, o, n| o + n }",
        "{x: 3, y: 3}",
    );
}

#[test]
fn stringio_read_write_buffer() {
    let req = "require \"stringio\"; ";
    eq(
        &format!("{req}io = StringIO.new; io.write(\"a\"); io << \"b\"; io.puts(\"c\"); io.string"),
        "\"abc\\n\"",
    );
    eq(
        &format!("{req}r = StringIO.new(\"x\\ny\\n\"); r.gets"),
        "\"x\\n\"",
    );
    eq(
        &format!("{req}r = StringIO.new(\"abcdef\"); r.read(3)"),
        "\"abc\"",
    );
    // read advances the cursor; pos and rewind track it.
    eq(
        &format!("{req}r = StringIO.new(\"abc\"); r.read(2); r.pos"),
        "2",
    );
    eq(
        &format!("{req}r = StringIO.new(\"abc\"); r.read; r.rewind; r.read"),
        "\"abc\"",
    );
    // write returns the byte count.
    eq(&format!("{req}StringIO.new.write(\"12345\")"), "5");
}

#[test]
fn array_pack_and_string_unpack_round_trip() {
    eq("[72, 105].pack(\"C*\")", "\"Hi\"");
    eq("\"ABC\".unpack(\"C*\")", "[65, 66, 67]");
    eq("\"Hi\".unpack1(\"a*\")", "\"Hi\"");
    // Hex directive (used by digests): decode then re-encode.
    eq(
        "[\"deadbeef\"].pack(\"H*\").unpack1(\"H*\")",
        "\"deadbeef\"",
    );
    // Big/little-endian fixed-width integers.
    eq("[1].pack(\"N\").unpack1(\"N\")", "1");
    eq("[65535].pack(\"n\").unpack1(\"n\")", "65535");
    eq("[1].pack(\"V\").unpack1(\"V\")", "1");
    eq("[513].pack(\"v\").unpack1(\"v\")", "513");
    // Every byte value round-trips (the crypto/web property).
    eq(
        "(0..255).to_a.pack(\"C*\").unpack(\"C*\") == (0..255).to_a",
        "true",
    );
    // Integer#chr for a high byte round-trips through unpack.
    eq("200.chr.unpack(\"C*\")", "[200]");
    eq("[\"hi\"].pack(\"A5\")", "\"hi   \"");
}

#[test]
fn script_file_constant_reports_running_file() {
    // Under `-e`-style evaluation MRI reports `__FILE__` as "-e".
    eq("__FILE__", "\"-e\"");
    eq("File.dirname(__FILE__)", "\".\"");
}

/// Three rubylang↔MRI parity fixes: Integer ** negative → Rational, negative-range
/// slice underflow → empty, and Array#<=>. All confirmed against ruby 4.0.6.
#[test]
fn integer_pow_negative_is_rational() {
    eq("5 ** -7", "(1/78125)");
    eq("2 ** -1", "(1/2)");
    eq("(-5) ** -3", "(-1/125)");
    // Non-negative integer power stays an exact Integer.
    eq("10 ** 3", "1000");
    eq("2 ** 70", "1180591620717411303424");
    // Float base keeps Float semantics.
    eq("2.0 ** -1", "0.5");
}

#[test]
fn negative_range_slice_underflow_is_empty() {
    // A negative endpoint that underflows past index 0 yields an empty slice.
    eq("\"foo\"[1...-4]", "\"\"");
    eq("[1, 2, 3][1...-4]", "[]");
    // In-range negative endpoints still work.
    eq("\"foo\"[1..-1]", "\"oo\"");
    eq("\"hello\"[1...-1]", "\"ell\"");
}

#[test]
fn array_spaceship_operator() {
    eq("[1, 2] <=> [1, 2]", "0");
    eq("[1, 2] <=> [1, 3]", "-1");
    eq("[1] <=> [1, 2]", "-1");
    eq("[1, 2, 3] <=> [1, 2]", "1");
    // Non-array operand → nil.
    eq("([1, 2] <=> 5).inspect", "\"nil\"");
}

/// Fuzzer-found parity fixes (differential MRI fuzz across arith/reduce/slice/
/// sorting/symbols). Every expected value confirmed against ruby 4.0.6.
#[test]
fn reduce_symbol_promotes_and_never_panics() {
    // reduce(:*) factorial promotes to BigInt instead of panicking on overflow.
    eq("(1..25).reduce(:*)", "15511210043330985984000000");
    eq("(1..25).reduce(1, :*)", "15511210043330985984000000");
    eq("[100, 2, 5].reduce(:/)", "10");
    eq("[17, 5].reduce(:%)", "2");
    eq("[2, 3, 2].reduce(:**)", "64");
    eq("[1.5, 2.0].reduce(:*)", "3.0");
}

#[test]
fn negation_of_heap_numbers() {
    // Negating a BigInt or Rational (the VM forwards Negate for heap numbers).
    eq("-(2 ** 70)", "-1180591620717411303424");
    eq("-2 ** -7", "(-1/128)");
    eq("-9 ** 2", "-81");
}

#[test]
fn integer_pow_edge_cases() {
    // |base| == 1 short-circuits at any exponent; base 0 has 0**0==1, 0**+ ==0.
    eq("1 ** -7", "1");
    eq("(-1) ** -7", "-1");
    eq("(-1) ** -8", "1");
    eq("1 ** -3 ** -1", "(1/1)"); // Rational exponent -> Rational (1/1)
    eq("0 ** 42 ** 42", "0");
    eq("0 ** 0", "1");
    // Rational contagion through % and mixed integer division.
    eq("10 ** -3 % 5", "(1/1000)");
    eq("10 % 9 ** -3", "(0/1)");
    eq("7 / 42 ** 42", "0");
}

#[test]
fn max_by_returns_first_on_tie() {
    // Ruby max_by returns the FIRST element on a key tie (Rust's returns last).
    eq("[5, -7, 7, 2].max_by { |x| x.abs }", "-7");
    eq("[-7, 7].max_by { |x| x.abs }", "-7");
    eq("[-7, 7].min_by { |x| x.abs }", "-7");
}

#[test]
fn capitalized_symbol_hash_keys() {
    eq("h = { Ruby: 5 }; h[:Ruby]", "5");
    eq("{ Lang: 10, Ruby: 2 }", "{Lang: 10, Ruby: 2}");
}

/// Float formatting / rounding parity fixes from the differential fuzzer.
/// Confirmed against ruby 4.0.6.
#[test]
fn float_scientific_notation_threshold() {
    // Ruby switches to scientific notation at magnitude >= 1e15 (and < 1e-4).
    eq("1e15", "1.0e+15");
    eq("9.9e14", "990000000000000.0");
    eq("1.5e15", "1.5e+15");
    eq("1e14", "100000000000000.0");
    eq("1e-4", "0.0001");
    eq("9e-5", "9.0e-05");
}

#[test]
fn float_round_domain_and_promotion() {
    // Non-finite floats raise FloatDomainError on Integer-producing conversions;
    // round(positive) passes them through.
    eq("(1.0 / 0.0).round(2)", "Infinity");
    // A round/to_i past the i64 range promotes to BigInt (not i64 saturation).
    eq("(1e10 * 1e10).round", "100000000000000000000");
    eq("(2.0 ** 70).round", "1180591620717411303424");
    eq("1e20.to_i", "100000000000000000000");
    // Natural IEEE rounding preserves sign: a normal-magnitude negative that
    // rounds to zero is -0.0 (like MRI); a ±0.0 input keeps its sign.
    eq("(-0.01).round(1)", "-0.0");
    eq("(-0.0).round(2)", "-0.0");
    // Ordinary rounds unaffected.
    eq("3.14159.round(2)", "3.14");
}

/// String#-@ (frozen copy) and String#+@ (mutable copy) — Ruby's frozen-string
/// operators, found missing by running a real MVC app. vs ruby 4.0.6.
#[test]
fn string_unary_freeze_operators() {
    eq("(-\"foo\").frozen?", "true");
    eq("-\"foo\"", "\"foo\"");
    eq("(+\"bar\").frozen?", "false");
    eq("+\"bar\"", "\"bar\"");
    // -@ on an already-frozen string returns a frozen string.
    eq("s = \"x\".freeze; (-s).frozen?", "true");
}

/// Enumerable#grep/grep_v and Module visibility directives with arguments —
/// found missing while loading real gems onto the load path. vs ruby 4.0.6.
#[test]
fn grep_and_visibility_directives() {
    eq("[1, 2, \"a\", \"b\", 3].grep(Integer)", "[1, 2, 3]");
    eq("[\"x1\", \"y\", \"x2\"].grep(/x/)", "[\"x1\", \"x2\"]");
    eq("(1..10).to_a.grep(3..6)", "[3, 4, 5, 6]");
    eq(
        "[1, 2, 3, 4].grep(Integer) { |x| x * 10 }",
        "[10, 20, 30, 40]",
    );
    eq("[1, \"a\", 2].grep_v(Integer)", "[\"a\"]");
    // `send` reaches a private method — that is `send`'s contract, in MRI as
    // much as here, so this pins the BYPASS and says nothing about enforcement.
    eq(
        "class C1; def a; 1; end; private :a; end; C1.new.send(:a)",
        "1",
    );
    // Enforcement itself, which the line above cannot see. An ordinary call to
    // the same method raises, so a regression that stopped honouring `private`
    // would land here instead of passing unnoticed.
    eq(
        "class C1b; def a; 1; end; private :a; end; \
         begin; C1b.new.a; rescue NoMethodError => e; e.message; end",
        "\"private method 'a' called for an instance of C1b\"",
    );
    eq(
        "class C1c; def a; 1; end; protected :a; end; \
         begin; C1c.new.a; rescue NoMethodError => e; e.message; end",
        "\"protected method 'a' called for an instance of C1c\"",
    );
    // Reading a `private_constant` from INSIDE the module is legal in MRI too,
    // so this pins the read path, not the privacy.
    eq(
        "module M1; X = 5; private_constant :X; def self.g; X; end; end; M1.g",
        "5",
    );
    // Known divergence: the constant is not actually made private. MRI raises
    // `NameError: private constant M1b::X referenced` for the outside read.
    // Pinned so implementing it turns this red rather than leaving it silent.
    eq("module M1b; X = 5; private_constant :X; end; M1b::X", "5");
    // What each directive ANSWERS. The name-list spellings echo their arguments
    // (a single one by identity, so a String stays a String); the constant- and
    // class-method-level ones answer the receiver; `ruby2_keywords` answers nil.
    // Verified against MRI 4.0.6. The result is captured in a global rather than
    // read off the `class` expression, because a class body's *value* is a
    // separate divergence (rubylang answers nil where MRI answers the last
    // statement) that would otherwise mask what these lines measure.
    eq("class C2; def a; end; $r = (private :a); end; $r", ":a");
    eq(
        "class C2b; def a; end; def b; end; $r = (private :a, :b); end; $r",
        "[:a, :b]",
    );
    eq("class C2c; $r = private; end; $r", "nil");
    eq(
        "class C2d; def a; end; $r = (private \"a\"); end; $r",
        "\"a\"",
    );
    eq(
        "module M2; def a; end; $r = (module_function :a); end; $r",
        ":a",
    );
    eq("module M2b; $r = module_function; end; $r", "nil");
    eq(
        "module M3; X = 1; $r = (private_constant :X); end; $r",
        "M3",
    );
    eq(
        "class C3; def self.a; end; $r = (private_class_method :a); end; $r",
        "C3",
    );
    eq(
        "class C3b; def self.a; end; $r = (public_class_method :a); end; $r",
        "C3b",
    );
    eq(
        "class C4; def a(*x); end; $r = (ruby2_keywords :a); end; $r",
        "nil",
    );
    // The explicit-receiver spelling answers the same way.
    eq("class C5; def a; end; end; C5.send(:private, :a)", ":a");
    eq(
        "module M5; X = 1; end; M5.send(:private_constant, :X)",
        "M5",
    );
    eq(
        "class C6; def self.a; end; end; C6.private_class_method(:a)",
        "C6",
    );
}

/// Operator symbols (`:-@`, `:+@`, `:!~`) and operator method-name defs (`def =~`)
/// — found parsing real gem source (tzinfo). vs ruby 4.0.6.
#[test]
fn operator_symbols_and_operator_method_defs() {
    eq(":-@", ":-@");
    eq(":+@", ":+@");
    eq("\"x\".respond_to?(:-@)", "true");
    // Existing operator symbols still lex correctly after the reorder.
    eq("[1, 2, 3].reduce(:-)", "-4");
    eq("[:+, :-, :*, :<=>].length", "4");
    // `def =~` (and other operator method names) parse.
    eq("class C9; def =~(o); 42; end; end; (C9.new =~ 5)", "42");
}

/// `super { block }` — passing a new block to super (not forwarding the current
/// one). Found in real gem code (tzinfo). vs ruby 4.0.6.
#[test]
fn super_with_a_block() {
    // super { blk } passes a fresh block to the superclass method.
    eq(
        "class A; def each; yield 1; yield 2; end; end; \
         class B < A; def each; r = []; super { |x| r << x * 10 }; r; end; end; \
         B.new.each",
        "[10, 20]",
    );
    // super(args) { blk } — explicit args + new block.
    eq(
        "class A; def go(n); n.times { |i| yield i }; end; end; \
         class B < A; def go(n); r = []; super(n) { |i| r << i + 100 }; r; end; end; \
         B.new.go(3)",
        "[100, 101, 102]",
    );
    // Plain super still forwards args and block.
    eq(
        "class A; def m; yield 5; end; end; class B < A; def m; super; end; end; \
         v = nil; B.new.m { |x| v = x }; v",
        "5",
    );
    eq(
        "class A; def f(x); x + 1; end; end; class B < A; def f(x); super; end; end; B.new.f(10)",
        "11",
    );
}

/// Multi-line `while/until/for … do` — the optional `do` keyword binds to the
/// loop, not to a call in the condition. Found in real gem code (tzinfo). vs MRI.
#[test]
fn loop_with_optional_do_keyword() {
    eq("i = 0; while i < 3 do\n  i += 1\nend\ni", "3");
    eq("i = 5; until i <= 0 do\n  i -= 2\nend\ni", "-1");
    eq("s = 0; for x in [1, 2, 3] do\n  s += x\nend\ns", "6");
    // A brace/do block in the condition still attaches to its call.
    eq("r = []; [1, 2].each do |x| r << x end; r", "[1, 2]");
    eq("while [1].any? { |x| x > 5 } do\n  break\nend\n:ok", ":ok");
}

// --- Fanout round 3: reserved-word keyword labels, quoted/op-symbol branches ---

/// The quoted (`class:"x"`) and op-symbol (`if:+1`) colon branches must treat a
/// glued keyword as a label, not a symbol — the same guard the alphabetic-label
/// branch uses. Regression for the lexer emitting `:x`/`:+` symbols after a
/// keyword. vs MRI 4.0.6.
#[test]
fn reserved_word_labels_quoted_and_glued() {
    // quoted label value, no space before the colon (the fixed branch)
    eq(r#"{class:"x"}"#, r#"{class: "x"}"#);
    eq(r#"{def:"y", if:"z"}"#, r#"{def: "y", if: "z"}"#);
    // glued alphabetic keyword label (`class:foo` — foo is a call → nil here)
    eq("{class:nil, unless:nil}", "{class: nil, unless: nil}");
    // keyword kwarg with a quoted default and no space; value observed via **o
    eq(r#"def f(class:"x"); :ok; end; f"#, ":ok");
    eq(r#"def g(**o); o; end; g(class: "x")"#, r#"{class: "x"}"#);
    // `return:` glued is a label, matching MRI (`{return: 5}`)
    eq("{return:5}", "{return: 5}");
    // GUARD: a real symbol at expression start is untouched
    eq("[:class, :if, :+]", "[:class, :if, :+]");
    // GUARD: spaced command-arg symbol after a value is still a symbol
    eq("[1].push :end", "[1, :end]");
    // GUARD: ternary colon (spaced, not glued to a keyword) is untouched
    eq("x = 5; x > 3 ? :big : :small", ":big");
}

// --- Fanout round 3: additive Enumerable/Array + String method arms ---------

/// `collect_concat` (flat_map alias), `each_entry` (each-yielding), and `chain`
/// (concatenating Enumerator). vs MRI 4.0.6.
#[test]
fn enumerable_collect_concat_each_entry_chain() {
    // collect_concat splices one array level, like flat_map
    eq(
        "[1, 2, 3].collect_concat { |x| [x, x] }",
        "[1, 1, 2, 2, 3, 3]",
    );
    eq("[1, 2].collect_concat { |x| x }", "[1, 2]");
    // each_entry yields each element and returns the receiver
    eq(
        "r = []; [1, 2, 3].each_entry { |x| r << x }; r",
        "[1, 2, 3]",
    );
    eq("[1, 2, 3].each_entry { |x| }", "[1, 2, 3]");
    // block-less each_entry is an Enumerator whose to_a is the elements
    eq("[1, 2].each_entry.to_a", "[1, 2]");
    // chain concatenates the receiver with each argument's elements
    eq("[1, 2, 3].chain([4, 5]).to_a", "[1, 2, 3, 4, 5]");
    eq("[1, 2, 3].chain([4, 5], [6]).to_a", "[1, 2, 3, 4, 5, 6]");
    eq("[1, 2, 3].chain.to_a", "[1, 2, 3]");
}

/// `String#delete_prefix` / `#delete_suffix` strip one exact leading/trailing
/// match; a non-match returns an unchanged copy. vs MRI 4.0.6.
#[test]
fn string_delete_prefix_suffix() {
    eq(r#""hello".delete_prefix("hel")"#, r#""lo""#);
    eq(r#""hello".delete_prefix("xyz")"#, r#""hello""#);
    eq(r#""hello".delete_suffix("llo")"#, r#""he""#);
    eq(r#""hello".delete_suffix("xyz")"#, r#""hello""#);
    // only one occurrence is stripped
    eq(r#""aa".delete_prefix("a")"#, r#""a""#);
    eq(r#""aaa".delete_suffix("a")"#, r#""aa""#);
    // empty receiver / empty argument edge cases
    eq(r#""".delete_prefix("a")"#, r#""""#);
    eq(r#""abc".delete_prefix("")"#, r#""abc""#);
}

/// `super` inside a singleton/class method (`def self.m`) resolves through the
/// superclass's singleton (the class-method chain), not the instance chain.
/// Every value byte-verified against MRI 4.0.6.
#[test]
fn super_from_class_method() {
    // Basic: B.f's super reaches A.f.
    eq(
        "class A; def self.f; 10; end; end; \
         class B < A; def self.f; super + 1; end; end; \
         B.f",
        "11",
    );
    // Forwarded args: bare `super` passes B.f's argument up to A.f.
    eq(
        "class A; def self.f(x); x * 2; end; end; \
         class B < A; def self.f(x); super + 1; end; end; \
         B.f(5)",
        "11",
    );
    // Explicit args: `super(x)`.
    eq(
        "class A; def self.build(x); x * 2; end; end; \
         class B < A; def self.build(x); super(x) + 1; end; end; \
         B.build(5)",
        "11",
    );
    // Three-level chain: C inherits B.f; the super in B.f still reaches A.f once
    // (def_class is the defining class B, not the lookup-origin C).
    eq(
        "class A; def self.f; 10; end; end; \
         class B < A; def self.f; super + 1; end; end; \
         class C < B; end; \
         C.f",
        "11",
    );
    // A `super { … }` block override reaches the superclass singleton method that
    // yields.
    eq(
        "class A; def self.f; yield 5; end; end; \
         class B < A; def self.f; super { |x| x + 100 }; end; end; \
         B.f",
        "105",
    );
    // `super` from a class method that extends a module reaches the module method.
    eq(
        "module M; def greet; \"hi\"; end; end; \
         class A; extend M; end; \
         class B < A; extend M; def self.greet; super + \"!\"; end; end; \
         B.greet",
        "\"hi!\"",
    );
}

/// One-line pattern matching at the statement / expression level: rightward
/// assignment (`expr => pattern`, raises on no match, binds) and the boolean
/// match (`expr in pattern`, yields true/false, binds). vs MRI 4.0.6.
#[test]
fn one_line_pattern_matching() {
    // `expr in pattern` yields a boolean.
    eq("5 in Integer", "true");
    eq("5 in String", "false");
    // Bindings from `in` persist into the surrounding scope.
    eq("{a: 1} in {a: Integer => v}; v", "1");
    // `and`/`or` are looser than the one-line pattern, so each side is its own
    // match.
    eq("(1 in Integer) && (2 in Integer)", "true");
    // Rightward assignment binds and yields nil.
    eq(
        "{name: \"Alice\", age: 30} => {name:, age:}; [name, age]",
        "[\"Alice\", 30]",
    );
    // Array destructuring via `=>`.
    eq("[1, 2, 3] => [a, b, c]; [a, b, c]", "[1, 2, 3]");
    // Nested destructuring.
    eq(
        "config = {db: {host: \"x\", port: 5}}; \
         config => {db: {host:, port:}}; [host, port]",
        "[\"x\", 5]",
    );
    // A non-matching `=>` raises NoMatchingPatternError, saying why.
    raises(
        "1 => String",
        "NoMatchingPatternError",
        "1: String === 1 does not return true",
    );
    // The `=>` inside a hash literal stays a pair separator (no regression).
    eq("{1 => 2, 3 => 4}", "{1 => 2, 3 => 4}");
    eq("({:a => 1, :b => 2})", "{a: 1, b: 2}");
    // The `=>` inside an argument list stays a keyword/hash arg (no regression).
    eq("[{one: 1}].map { |h| h }", "[{one: 1}]");
}

/// `String#each_grapheme_cluster` / `#grapheme_clusters` segment by UAX #29
/// extended grapheme clusters (base + combining marks count as one). vs MRI.
/// Structural assertions (cluster count / codepoint length) avoid depending on
/// how a combining mark renders in `inspect`.
#[test]
fn string_grapheme_clusters() {
    // "é" as base 'e' + U+0301 combining acute is ONE cluster of two codepoints,
    // so "éllo" is 4 clusters and the first has length 2.
    eq("\"e\\u0301llo\".each_grapheme_cluster.to_a.length", "4");
    eq(
        "\"e\\u0301llo\".each_grapheme_cluster.to_a.first.length",
        "2",
    );
    eq("\"e\\u0301llo\".grapheme_clusters.length", "4");
    // Per-cluster codepoint lengths for a mixed string.
    eq(
        "\"cafe\\u0301\".grapheme_clusters.map(&:length)",
        "[1, 1, 1, 2]",
    );
    // ASCII degenerates to per-character.
    eq(
        "\"abc\".each_grapheme_cluster.to_a",
        "[\"a\", \"b\", \"c\"]",
    );
    // With a block, returns self.
    eq("\"ab\".each_grapheme_cluster { |g| g }", "\"ab\"");
}

/// `String#unicode_normalize` to NFC (default), NFD, NFKC, NFKD. Verified via the
/// resulting byte sequences against MRI 4.0.6.
#[test]
fn string_unicode_normalize() {
    // NFC (default) composes 'e' + combining acute into precomposed "é" (2 bytes).
    eq("\"e\\u0301\".unicode_normalize.bytes", "[195, 169]");
    eq("\"e\\u0301\".unicode_normalize(:nfc).bytes", "[195, 169]");
    // NFD decomposes precomposed "é" into 'e' + combining acute (3 bytes).
    eq(
        "\"\\u00e9\".unicode_normalize(:nfd).bytes",
        "[101, 204, 129]",
    );
    eq("\"\\u00e9\".unicode_normalize(:nfkc).bytes", "[195, 169]");
    eq(
        "\"\\u00e9\".unicode_normalize(:nfkd).bytes",
        "[101, 204, 129]",
    );
    // `unicode_normalized?` reports whether the string already equals its form.
    eq("\"abc\".unicode_normalized?", "true");
    // An unknown form raises ArgumentError.
    raises(
        "\"x\".unicode_normalize(:bogus)",
        "ArgumentError",
        "Invalid normalization form bogus.",
    );
}

/// `String#b` returns an ASCII-8BIT (BINARY) copy; `#encoding` tracks the tag and
/// `force_encoding` sets/clears it. vs MRI 4.0.6.
#[test]
fn string_binary_encoding() {
    // A default String is UTF-8.
    eq("\"abc\".encoding.inspect", "\"#<Encoding:UTF-8>\"");
    // `#b` yields a BINARY-tagged copy whose Encoding inspects with the alias.
    eq(
        "\"abc\".b.encoding.inspect",
        "\"#<Encoding:BINARY (ASCII-8BIT)>\"",
    );
    eq("\"abc\".b.encoding.name", "\"ASCII-8BIT\"");
    // The copy is still a usable String.
    eq("\"abc\".b.length", "3");
    eq("\"abc\".b", "\"abc\"");
    // `force_encoding` sets the BINARY tag (name string or alias).
    eq(
        "\"x\".force_encoding(\"ASCII-8BIT\").encoding.name",
        "\"ASCII-8BIT\"",
    );
    eq(
        "\"x\".force_encoding(\"BINARY\").encoding.name",
        "\"ASCII-8BIT\"",
    );
    // Passing an Encoding object works too.
    eq(
        "\"x\".force_encoding(Encoding::ASCII_8BIT).encoding.name",
        "\"ASCII-8BIT\"",
    );
    // Forcing back to UTF-8 clears the tag.
    eq(
        "\"x\".b.force_encoding(\"UTF-8\").encoding.name",
        "\"UTF-8\"",
    );
}

/// The byte-string representation invariant: a String tagged with a non-UTF-8
/// encoding stores ONE CHARACTER PER BYTE, so its character sequence IS its byte
/// sequence — which is what MRI's binary strings are.
///
/// The whole point is the collision on `U+0080..=U+00FF`, where the two readings
/// of the same storage disagree and only the tag separates them: `"é".b` is the
/// TWO bytes of the UTF-8 text, `233.chr` is the ONE byte 233. Every assertion
/// here was taken from `/opt/homebrew/opt/ruby/bin/ruby` (4.0.6).
#[test]
fn a_byte_string_stores_one_character_per_byte() {
    // `#b` transcodes: the copy holds the receiver's UTF-8 BYTES as characters.
    eq(
        "\"héllo\".b.bytes.inspect",
        "\"[104, 195, 169, 108, 108, 111]\"",
    );
    eq("\"héllo\".b.bytesize", "6");
    eq("\"héllo\".b.length", "6");
    // ... while a byte that was never text stays one byte.
    eq("233.chr.bytes.inspect", "\"[233]\"");
    eq("233.chr.bytesize", "1");
    eq("[11, 169].pack(\"C*\").bytes.inspect", "\"[11, 169]\"");
    eq("[11, 169].pack(\"C*\").length", "2");

    // Character-oriented methods therefore answer byte-wise for free, which is
    // how MRI answers them on a binary string.
    eq("\"héllo\".b.inspect", "\"\\\"h\\\\xC3\\\\xA9llo\\\"\"");
    eq("\"héllo\".b[1]", "\"\\xC3\"");
    eq("\"héllo\".b.index(\"l\")", "3");
    eq(
        "\"héllo\".b.reverse.bytes.inspect",
        "\"[111, 108, 108, 169, 195, 104]\"",
    );
    eq("\"héllo\".b.chars.length", "6");
    // A byte string and the text it came from are NOT equal, because their
    // contents are not the same sequence.
    eq("\"héllo\".b == \"héllo\"", "false");
    eq("\"abc\".b == \"abc\"", "true");

    // The trip is reversible while the bytes remain valid UTF-8.
    eq("\"héllo\".b.force_encoding(\"UTF-8\")", "\"héllo\"");
    eq("\"héllo\".force_encoding(\"BINARY\").bytes.length", "6");
    // `#b` on a receiver that is already a byte string is idempotent, not a
    // second round of transcoding.
    eq(
        "\"héllo\".b.b.bytes.inspect",
        "\"[104, 195, 169, 108, 108, 111]\"",
    );

    // `setbyte` writes a byte, and on a byte string it lands exactly.
    eq(
        "s = \"abc\".b; s.setbyte(0, 233); [s.bytes, s.bytesize].inspect",
        "\"[[233, 98, 99], 3]\"",
    );
}

/// `rb_enc_compatible` has a failure case: two operands that BOTH carry
/// non-ASCII content in different encodings decide nothing, and MRI raises
/// rather than picking one. Reachable only from `String#+`.
#[test]
fn concatenating_incompatible_encodings_raises() {
    let caught = |src: &str| {
        format!(
            "begin; {src}; rescue Exception => e; [e.class.to_s, e.message]; else; :no_raise; end"
        )
    };
    eq(
        &caught("248.chr + \"é\""),
        "[\"Encoding::CompatibilityError\", \"incompatible character encodings: BINARY (ASCII-8BIT) and UTF-8\"]",
    );
    // One ASCII-only side is always compatible: the other one decides.
    eq("(248.chr + \"a\").bytes.inspect", "\"[248, 97]\"");
    eq("\"abc\".b + \"é\"", "\"abcé\"");
    eq("(\"abc\".b + \"é\").encoding.name", "\"UTF-8\"");
    // The error class sits under EncodingError, so a bare rescue catches it.
    eq(
        "begin; 248.chr + \"é\"; rescue EncodingError; \"caught\"; end",
        "\"caught\"",
    );
}

/// An append negotiates encodings the same way `+` does, so it can raise — and
/// it can go the way the RECEIVER does not: an ASCII-only byte string handed
/// UTF-8 text becomes UTF-8, which is a tag coming OFF the receiver.
#[test]
fn appending_negotiates_the_receivers_encoding() {
    let caught = |src: &str| {
        format!(
            "begin; {src}; rescue Exception => e; [e.class.to_s, e.message]; else; :no_raise; end"
        )
    };
    let incompatible =
        "[\"Encoding::CompatibilityError\", \"incompatible character encodings: BINARY (ASCII-8BIT) and UTF-8\"]";
    eq(&caught("248.chr.dup << \"é\""), incompatible);
    eq(&caught("248.chr.dup.concat(\"é\")"), incompatible);
    // The check runs per argument, so a later one still raises.
    eq(&caught("248.chr.dup.concat(\"a\", \"é\")"), incompatible);
    // An ASCII-only byte receiver yields to the text instead.
    eq("\"abc\".b.concat(\"é\", \"é\")", "\"abcéé\"");
    eq("\"abc\".b.concat(\"é\").encoding.name", "\"UTF-8\"");
    eq(
        "(\"abc\".b.dup << \"é\").bytes.inspect",
        "\"[97, 98, 99, 195, 169]\"",
    );
    // …and a non-ASCII byte receiver keeps its own, including for an Integer
    // operand, which has no encoding to offer.
    eq("(248.chr.dup << 233).bytes.inspect", "\"[248, 233]\"");
    eq("(248.chr.dup << 233).encoding.name", "\"ASCII-8BIT\"");
    eq("(248.chr.dup << \"a\").encoding.name", "\"ASCII-8BIT\"");
}

/// `String#encode` is a real transcode, not `force_encoding`'s relabel: it keeps
/// the characters and changes the bytes, and refuses when the target cannot
/// spell them. Every expectation here is MRI 4.0.6's, including the three
/// different sentences it uses for the three failure shapes.
#[test]
fn encode_transcodes_or_refuses() {
    let caught = |src: &str| {
        format!(
            "begin; {src}; rescue Exception => e; [e.class.to_s, e.message]; else; :no_raise; end"
        )
    };
    // No argument is no conversion, so the receiver's encoding survives.
    eq("\"é\".b.encode.encoding.name", "\"ASCII-8BIT\"");
    eq("\"é\".b.encode.bytes.inspect", "\"[195, 169]\"");
    eq("\"é\".b.dup.encode!.encoding.name", "\"ASCII-8BIT\"");
    // ASCII-only content converts between all of them.
    eq("\"abc\".b.encode(\"UTF-8\").encoding.name", "\"UTF-8\"");
    eq(
        "\"abc\".b.encode(\"US-ASCII\").encoding.name",
        "\"US-ASCII\"",
    );
    eq("\"abc\".encode(\"US-ASCII\")", "\"abc\"");
    // A non-ASCII string converts only to the encoding it already has.
    eq("\"é\".b.encode(\"BINARY\").bytes.inspect", "\"[195, 169]\"");
    eq("\"é\".encode(\"UTF-8\")", "\"é\"");
    // …and every other pair raises, each with its own sentence.
    eq(
        &caught("\"é\".b.encode(\"UTF-8\")"),
        "[\"Encoding::UndefinedConversionError\", \"\\\"\\\\xC3\\\" from ASCII-8BIT to UTF-8\"]",
    );
    eq(
        &caught("\"é\".encode(\"US-ASCII\")"),
        "[\"Encoding::UndefinedConversionError\", \"U+00E9 from UTF-8 to US-ASCII\"]",
    );
    eq(
        &caught("\"日\".encode(\"US-ASCII\")"),
        "[\"Encoding::UndefinedConversionError\", \"U+65E5 from UTF-8 to US-ASCII\"]",
    );
    eq(
        &caught("\"é\".force_encoding(\"US-ASCII\").encode(\"UTF-8\")"),
        "[\"Encoding::InvalidByteSequenceError\", \"\\\"\\\\xC3\\\" on US-ASCII\"]",
    );
    eq(
        &caught("\"é\".b.encode(\"US-ASCII\")"),
        "[\"Encoding::UndefinedConversionError\", \"\\\"\\\\xC3\\\" to UTF-8 in conversion from ASCII-8BIT to UTF-8 to US-ASCII\"]",
    );
    // Only the option that names the failure waives it, and the unit is then
    // replaced rather than the call refused. `invalid:` does NOT waive an
    // unconvertible character.
    eq("\"é\".b.encode(\"UTF-8\", undef: :replace)", "\"��\"");
    eq("\"é\".encode(\"US-ASCII\", undef: :replace)", "\"?\"");
    eq(
        "\"é\".b.encode(\"UTF-8\", undef: :replace).encoding.name",
        "\"UTF-8\"",
    );
    eq(
        &caught("\"é\".b.encode(\"UTF-8\", invalid: :replace)"),
        "[\"Encoding::UndefinedConversionError\", \"\\\"\\\\xC3\\\" from ASCII-8BIT to UTF-8\"]",
    );
}

/// `valid_encoding?` is not a constant: storage is always valid UTF-8 and every
/// byte sequence is valid ASCII-8BIT, but a US-ASCII LABEL is violated by any
/// byte past 0x7f.
#[test]
fn valid_encoding_reads_the_label_not_the_storage() {
    eq(
        "\"é\".force_encoding(\"US-ASCII\").valid_encoding?",
        "false",
    );
    eq(
        "[200].pack(\"C*\").force_encoding(\"US-ASCII\").valid_encoding?",
        "false",
    );
    eq(
        "\"abc\".force_encoding(\"US-ASCII\").valid_encoding?",
        "true",
    );
    eq("\"é\".b.valid_encoding?", "true");
    eq("\"é\".valid_encoding?", "true");
}

/// Each character of a byte string is a byte and carries the receiver's
/// encoding. `chars` gets that from the Array-aware propagation step; neither
/// `each_char` shape is an Array, so it has to tag at the source.
#[test]
fn each_char_of_a_byte_string_yields_bytes() {
    eq(
        "\"é\".b.each_char.to_a.inspect",
        "\"[\\\"\\\\xC3\\\", \\\"\\\\xA9\\\"]\"",
    );
    eq(
        "\"é\".b.each_char.to_a.map { |c| c.encoding.to_s }.inspect",
        "\"[\\\"ASCII-8BIT\\\", \\\"ASCII-8BIT\\\"]\"",
    );
    eq(
        "a = []; \"é\".b.each_char { |c| a << c }; a.inspect",
        "\"[\\\"\\\\xC3\\\", \\\"\\\\xA9\\\"]\"",
    );
    // A UTF-8 receiver is untouched by this: its characters are characters.
    eq("\"é\".each_char.to_a.inspect", "\"[\\\"é\\\"]\"");
    eq("\"abc\".b.each_char.to_a.length", "3");
}

/// `Array#pack` / `String#unpack` beyond the byte and integer directives. Every
/// expectation is MRI 4.0.6's; the odd ones (`B`'s NUL-grow, `M`'s wrap column,
/// `H`'s acceptance of non-hex characters) are ports of `pack.c`, not guesses.
#[test]
fn pack_text_directives_match_mri() {
    // Base64: `m0` unbroken, `m` wrapped at 60 with a trailing newline.
    eq("[\"abc\"].pack(\"m0\")", "\"YWJj\"");
    eq("[\"ab\"].pack(\"m0\")", "\"YWI=\"");
    eq("[\"abc\"].pack(\"m\")", "\"YWJj\\n\"");
    eq("\"YWJj\".unpack1(\"m0\")", "\"abc\"");
    // A template of only text directives is US-ASCII; mixing loses that.
    eq("[\"abc\"].pack(\"m0\").encoding.name", "\"US-ASCII\"");
    eq("[\"abc\", 65].pack(\"mC\").encoding.name", "\"ASCII-8BIT\"");

    // `Z*` appends a terminator; `Z<n>` does not reserve room for one.
    eq("[\"ab\"].pack(\"Z*\").bytes.inspect", "\"[97, 98, 0]\"");
    eq(
        "[\"abcde\"].pack(\"Z5\").bytes.inspect",
        "\"[97, 98, 99, 100, 101]\"",
    );
    eq(
        "\"ab\\0cd\\0\".unpack(\"Z*Z*\").inspect",
        "\"[\\\"ab\\\", \\\"cd\\\"]\"",
    );

    // Bit strings read each character's LOW BIT, so "ab" is the bits 1, 0.
    eq("[\"ab\"].pack(\"B2\").bytes.inspect", "\"[128]\"");
    eq(
        "\"ab\".unpack(\"B*\").inspect",
        "\"[\\\"0110000101100010\\\"]\"",
    );
    // A count past the end NUL-grows by pack.c's `(len - plen + 1) / 2`, which
    // is neither `count / 8` nor zero.
    eq("[\"1\"].pack(\"B4\").bytes.inspect", "\"[128, 0, 0]\"");
    // `H`'s own grow formula is different again, and comes to `(count + 1) / 2`
    // bytes in total.
    eq("[\"1\"].pack(\"H4\").bytes.inspect", "\"[16, 0]\"");
    // `H` accepts any character: a letter is `((c & 15) + 9) & 15`.
    eq("[\"hi\"].pack(\"H2\").bytes.inspect", "\"[18]\"");

    // BER-compressed integers.
    eq(
        "[0, 127, 128, 300].pack(\"w*\").bytes.inspect",
        "\"[0, 127, 129, 0, 130, 44]\"",
    );
    eq("[130, 44].pack(\"C*\").unpack(\"w*\").inspect", "\"[300]\"");

    // Quoted-printable wraps at count + 1 characters and never splits an escape.
    eq("[\"ab=cd\"].pack(\"M2\")", "\"ab=3D=\\ncd=\\n\"");
    eq("[\"\"].pack(\"M\")", "\"\"");
    eq("\"a=20b=\\ne\".unpack1(\"M\")", "\"a be\"");

    // uuencode: the count is a line length rounded down to a 3-byte group.
    eq("[\"abcdef\"].pack(\"u3\")", "\"#86)C\\n#9&5F\\n\"");
    eq("\"#86)C\\n\".unpack1(\"u\")", "\"abc\"");
    // Decoding stops at a line whose leading character is not a length.
    eq("\"abc\".unpack(\"u*\").inspect", "\"[\\\"\\\"]\"");

    // The DIRECTIVE names an unpack result's encoding, not the receiver.
    eq(
        "[97].pack(\"C\").unpack(\"B*\")[0].encoding.name",
        "\"US-ASCII\"",
    );
    eq(
        "[97].pack(\"C\").unpack(\"a*\")[0].encoding.name",
        "\"ASCII-8BIT\"",
    );
}

/// The bang variants disagree about what "did something" means, and a content
/// comparison answers the wrong one for the pattern-based four: `sub!`, `gsub!`,
/// `tr!` and `tr_s!` answer self whenever the pattern MATCHED, even when the
/// replacement leaves the string identical.
#[test]
fn pattern_bang_variants_answer_self_on_a_match_not_a_change() {
    // Matched, unchanged — self, not nil.
    eq("\"abc\".dup.gsub!(\"a\", \"a\")", "\"abc\"");
    eq("\"abc\".dup.sub!(\"a\", \"a\")", "\"abc\"");
    eq("\"abc\".dup.tr!(\"a\", \"a\")", "\"abc\"");
    eq("\"AaBbCc\".dup.tr!(\"A-Z\", \"A-Z\")", "\"AaBbCc\"");
    eq("\"abc\".dup.tr_s!(\"a\", \"a\")", "\"abc\"");
    // A Regexp pattern reads the same way, and used to answer nil even for a
    // gsub! that genuinely changed the string.
    eq(
        "s = \"abc\".dup; [s.sub!(/a/) { \"a\" }, s].inspect",
        "\"[\\\"abc\\\", \\\"abc\\\"]\"",
    );
    eq(
        "s = \"aXbXc\".dup; [s.gsub!(/X/, \"\"), s].inspect",
        "\"[\\\"abc\\\", \\\"abc\\\"]\"",
    );
    eq(
        "s = \"abc\".dup; [s.gsub!(/(b)/) { $1.upcase }, s].inspect",
        "\"[\\\"aBc\\\", \\\"aBc\\\"]\"",
    );
    eq(
        "s = \"abc\".dup; [s.gsub!(/x*/, \"-\"), s].inspect",
        "\"[\\\"-a-b-c-\\\", \\\"-a-b-c-\\\"]\"",
    );
    eq(
        "s = \"abc\".dup; [s.gsub!(/b/, \"b\" => \"b\"), s].inspect",
        "\"[\\\"abc\\\", \\\"abc\\\"]\"",
    );
    // No match — nil, including a negated `tr` set that catches nothing.
    eq("\"abc\".dup.gsub!(\"x\", \"y\").inspect", "\"nil\"");
    eq("\"abc\".dup.tr!(\"x\", \"y\").inspect", "\"nil\"");
    eq("\"abc\".dup.tr!(\"^abc\", \"z\").inspect", "\"nil\"");
    // The content-based ones are unaffected: no change is still nil.
    eq("\"ABC\".dup.upcase!.inspect", "\"nil\"");
    eq("\"abc\".dup.squeeze!(\"a\").inspect", "\"nil\"");
    eq("\"abc\".dup.delete!(\"x\").inspect", "\"nil\"");
    // …and a real change still answers self.
    eq("\"abc\".dup.upcase!", "\"ABC\"");
    eq("\"aabb\".dup.tr_s!(\"a\", \"a\")", "\"abb\"");
}

/// `String#index`/`rindex` take a Regexp as well as a String, and a Regexp is
/// not a substring of its own source: reading the argument as text searched for
/// the pattern's spelling, which never occurs, so every regexp search answered
/// nil. That also silently broke `sub!`/`gsub!`, which ask `index` whether the
/// pattern matched.
#[test]
fn index_and_rindex_take_a_regexp() {
    eq("\"abcabc\".index(/b/)", "1");
    eq("\"abcabc\".index(/b/, 2)", "4");
    eq("\"abcabc\".index(/b/, -2)", "4");
    eq("\"abcabc\".index(/z/).inspect", "\"nil\"");
    eq("\"abcabc\".index(/b/, 100).inspect", "\"nil\"");
    eq("\"abc\".index(/(?=b)/)", "1");
    eq("\"\".index(/x*/)", "0");
    // Offsets are in CHARACTERS, not bytes.
    eq("\"h\u{e9}llo\".index(/l/)", "2");
    eq("\"h\u{e9}llo\".rindex(/l/)", "3");
    // `rindex` answers the last position a match can BEGIN at, which is not the
    // last match of a forward scan: one forward match of /a+/ begins at 0.
    eq("\"aaa\".rindex(/a+/)", "2");
    eq("\"abcabc\".rindex(/b/)", "4");
    eq("\"abcabc\".rindex(/b/, 3)", "1");
    eq("\"abcabc\".rindex(/b/, -1)", "4");
    eq("\"abcabc\".rindex(/b/, 0).inspect", "\"nil\"");
    eq("\"abc\".rindex(/x*/)", "3");
    // The match globals name the match that was REPORTED, and are cleared when
    // there was none.
    eq(
        "\"abcabc\".index(/b/, 2); [$~[0], $~.begin(0)].inspect",
        "\"[\\\"b\\\", 4]\"",
    );
    eq(
        "\"abcabc\".rindex(/b/, 3); [$~[0], $~.begin(0)].inspect",
        "\"[\\\"b\\\", 1]\"",
    );
    eq("\"abc\".index(/z/); $~.inspect", "\"nil\"");
}

/// A `pack` template that outruns its array, or is handed the wrong kind of
/// element, refuses the call — where substituting `0`/`""` had silently made up
/// bytes MRI never emits.
#[test]
fn pack_refuses_missing_and_mistyped_elements() {
    let caught = |src: &str| {
        format!(
            "begin; {src}; rescue Exception => e; [e.class.to_s, e.message]; else; :no_raise; end"
        )
    };
    for src in [
        "[1].pack(\"NN\")",
        "[].pack(\"a\")",
        "[\"abc\"].pack(\"aa\")",
    ] {
        eq(&caught(src), "[\"ArgumentError\", \"too few arguments\"]");
    }
    eq(
        &caught("[\"abc\"].pack(\"CC\")"),
        "[\"TypeError\", \"no implicit conversion of String into Integer\"]",
    );
    eq(
        &caught("[1].pack(\"a\")"),
        "[\"TypeError\", \"no implicit conversion of Integer into String\"]",
    );
    // A `*` count over an empty array asks for nothing and is fine.
    eq("[].pack(\"C*\").bytes.inspect", "\"[]\"");
    // nil is an empty string for a string directive, but not an Integer.
    eq("[nil].pack(\"a\").bytes.inspect", "\"[0]\"");
    eq(
        &caught("[nil].pack(\"C\")"),
        "[\"TypeError\", \"no implicit conversion of nil into Integer\"]",
    );
}

// ---------------------------------------------------------------------------
// Round-3 discovery-sweep parity fixes (byte-verified against MRI 4.0.6).
// ---------------------------------------------------------------------------

#[test]
fn dollar_bang_is_set_inside_rescue() {
    // `$!` names the exception being handled, even without a `=> e` binding.
    eq(
        r#"begin; raise "boom"; rescue; $!.class.name; end"#,
        "\"RuntimeError\"",
    );
    eq(
        r#"begin; raise "boom"; rescue; $!.message; end"#,
        "\"boom\"",
    );
    // It resets to nil once the begin block completes normally.
    eq(r#"begin; raise "x"; rescue; end; $!"#, "nil");
    // A nested rescue restores the outer `$!` on exit.
    eq(
        r#"begin; raise "a"; rescue; (begin; raise "b"; rescue; nil; end); $!.message; end"#,
        "\"a\"",
    );
    // The `rescue` modifier form also exposes `$!`.
    eq(
        r#"x = (Integer("z") rescue $!.class.name); x"#,
        "\"ArgumentError\"",
    );
}

#[test]
fn rescue_modifier_binds_looser_than_command_call() {
    // `m arg rescue fallback` parses as `(m arg) rescue fallback`, so a raising
    // argument is caught by the modifier, not folded into the call.
    eq(r#"def m(a); "got"; end; (m Integer("z") rescue 99)"#, "99");
    // A non-raising command call returns normally; the modifier does not fire.
    eq(r#"def m(a); a.to_s; end; (m 5 rescue 99)"#, "\"5\"");
}

#[test]
fn low_keywords_bind_looser_than_command_call() {
    // `m x and y` is `(m x) and y`, never `m(x and y)`.
    eq(r#"def m(a); a.to_s; end; (m 1 and 2)"#, "2");
    eq(r#"def m(a); a.to_s; end; (m 5 or 10)"#, "\"5\"");
    // A leading `not` is still a valid command argument.
    eq(r#"def m(a); a; end; (m not true)"#, "false");
}

#[test]
fn instance_variable_defined_predicate() {
    eq(
        "o = Object.new; o.instance_variable_set(:@x, 1); o.instance_variable_defined?(:@x)",
        "true",
    );
    eq("Object.new.instance_variable_defined?(:@z)", "false");
    eq(
        r#"class A; def initialize; @a = 1; end; end; A.new.instance_variable_defined?("@a")"#,
        "true",
    );
}

#[test]
fn frozen_object_rejects_ivar_mutation() {
    eq(
        "begin; Object.new.freeze.instance_variable_set(:@x, 1); rescue => e; e.class.name; end",
        "\"FrozenError\"",
    );
}

#[test]
fn matchdata_names_and_named_captures() {
    eq(r#"/(?<a>\w)(?<b>\w)/.match("xy").names"#, r#"["a", "b"]"#);
    eq(
        r#""2020-01".match(/(?<y>\d+)-(?<m>\d+)/).named_captures"#,
        r#"{"y" => "2020", "m" => "01"}"#,
    );
    // A non-participating optional named group yields nil.
    eq(
        r#""x".match(/(?<a>a)?(?<b>x)/).named_captures"#,
        r#"{"a" => nil, "b" => "x"}"#,
    );
}

#[test]
fn struct_enumerable_and_accessors() {
    // Blockless `each` yields an Enumerator over the member values.
    eq("S = Struct.new(:a, :b); S.new(1, 2).each.to_a", "[1, 2]");
    eq(
        "S = Struct.new(:a, :b, :c); S.new(1, 2, 3).values_at(0, 2)",
        "[1, 3]",
    );
    // Struct includes Enumerable (map/select/sum/reduce/min over the values).
    eq(
        "S = Struct.new(:a, :b); S.new(1, 2).map { |x| x * 2 }",
        "[2, 4]",
    );
    eq(
        "S = Struct.new(:a, :b); S.new(1, 2).select { |x| x > 1 }",
        "[2]",
    );
    eq("S = Struct.new(:a, :b); S.new(3, 4).sum", "7");
    // `#dig` selects a member by name, then descends.
    eq("S = Struct.new(:a, :b); S.new(1, 2).dig(:b)", "2");
    eq("S = Struct.new(:a); S.new([10]).dig(:a, 0)", "10");
}

#[test]
fn rational_floor_ceil_round() {
    eq("Rational(10, 3).floor", "3");
    eq("Rational(10, 3).ceil", "4");
    eq("Rational(-10, 3).floor", "-4");
    eq("Rational(-10, 3).ceil", "-3");
    eq("Rational(7, 2).round", "4");
}

#[test]
fn complex_numeric_conversions_require_real() {
    // A real Complex (imaginary == 0) converts; otherwise RangeError.
    eq("Complex(3, 0).to_i", "3");
    eq("Complex(3, 0).to_f", "3.0");
    eq(
        "begin; Complex(1, 2).to_i; rescue => e; e.class.name; end",
        "\"RangeError\"",
    );
}

#[test]
fn range_cover_accepts_a_range_argument() {
    eq("(1..10).cover?(2..5)", "true");
    eq("(1..10).cover?(2..15)", "false");
    eq("(1..10).cover?(0..5)", "false");
    eq("(1..10).cover?(2...11)", "true");
    eq("(1...10).cover?(2..10)", "false");
    // `include?`/`===` still treat a Range as a plain (non-member) element.
    eq("(1..10) === (2..5)", "false");
    eq("(1..10).include?(2..5)", "false");
}

#[test]
fn ranges_are_frozen() {
    eq("(1..2).frozen?", "true");
    eq("(1.0..2.0).frozen?", "true");
    eq(r#"("a".."z").frozen?"#, "true");
}

#[test]
fn kernel_hash_conversion() {
    eq("Hash(nil)", "{}");
    eq("Hash([])", "{}");
    eq("Hash({a: 1})", "{a: 1}");
    eq(
        r#"begin; Hash("x"); rescue => e; e.class.name; end"#,
        "\"TypeError\"",
    );
}

#[test]
fn data_define_value_class() {
    // Positional and keyword construction, both yielding a frozen instance.
    eq("D = Data.define(:x, :y); D.new(1, 2).x", "1");
    eq("D = Data.define(:x, :y); D.new(x: 1, y: 2).y", "2");
    eq("D = Data.define(:x); D.new(1).frozen?", "true");
    // Value equality, to_h, members, and the `#<data …>` inspect form.
    eq(
        "D = Data.define(:x, :y); D.new(1, 2) == D.new(1, 2)",
        "true",
    );
    eq("D = Data.define(:x, :y); D.new(1, 2).to_h", "{x: 1, y: 2}");
    eq("D = Data.define(:x, :y); D.new(1, 2).members", "[:x, :y]");
    eq(
        "D = Data.define(:x, :y); D.new(1, 2).inspect",
        r##""#<data D x=1, y=2>""##,
    );
    // `#with` returns an updated copy; an unknown member raises ArgumentError.
    eq(
        "D = Data.define(:x, :y); D.new(1, 2).with(x: 9).to_h",
        "{x: 9, y: 2}",
    );
    eq(
        "D = Data.define(:x, :y); begin; D.new(1, 2).with(z: 3); rescue => e; e.class.name; end",
        "\"ArgumentError\"",
    );
    // A define block adds instance methods; pattern-matching deconstructs it.
    eq(
        "D = Data.define(:a) { def double; a * 2; end }; D.new(5).double",
        "10",
    );
    eq(
        "D = Data.define(:x, :y); case D.new(1, 2); in {x:, y:}; x + y; end",
        "3",
    );
}

#[test]
fn eql_is_equality_with_numeric_class_strictness() {
    // MRI: Object#eql? answers what `==` does, but Numeric#eql? also demands
    // the same class — `1 == 1.0` is true while `1.eql?(1.0)` is false.
    eq("1.eql?(1)", "true");
    eq("1.eql?(1.0)", "false");
    eq("1.0.eql?(1)", "false");
    eq("1 == 1.0", "true");
    eq("Rational(1, 1).eql?(1)", "false");
    eq("(2 ** 70).eql?(2 ** 70)", "true");
    // Non-numeric values keep `==`'s answer.
    eq("[1, [2]].eql?([1, [2]])", "true");
    eq("({a: 1}).eql?({a: 1})", "true");
    eq("(1..2).eql?(1..3)", "false");
    eq(":a.eql?(:a)", "true");
    eq("\"a\".eql?(:a)", "false");
    // A class that overrides only `==` does NOT get value `eql?` (MRI keeps the
    // Object default), but one that defines `eql?` itself wins.
    eq(
        "class Z; def ==(o); true; end; end; Z.new.eql?(Z.new)",
        "false",
    );
    eq(
        "class Y; def eql?(o); true; end; end; Y.new.eql?(1)",
        "true",
    );
}

#[test]
fn symbol_inspect_quotes_names_that_would_not_round_trip() {
    // MRI writes `:name` bare only when the name is an identifier, a sigil'd
    // variable name, or an operator method name; anything else is quoted.
    eq(
        "[:\"weird sym\", :\"\", :\"1a\"].inspect",
        "\"[:\\\"weird sym\\\", :\\\"\\\", :\\\"1a\\\"]\"",
    );
    eq(
        "[:a, :a?, :b!, :c=, :Const, :_x].inspect",
        "\"[:a, :a?, :b!, :c=, :Const, :_x]\"",
    );
    eq("[:@iv, :@@cv, :$gv].inspect", "\"[:@iv, :@@cv, :$gv]\"");
    eq(
        "[:+, :[], :[]=, :<=>, :+@, :`].inspect",
        "\"[:+, :[], :[]=, :<=>, :+@, :`]\"",
    );
    // A Hash symbol key keeps the `key:` shorthand but quotes the name.
    eq(
        "{:\"a b\" => 1, :ok => 2}.inspect",
        "\"{\\\"a b\\\": 1, ok: 2}\"",
    );
}

#[test]
fn sigil_shorthand_interpolation_matches_mri() {
    // `#@ivar` / `#@@cvar` / `#$gvar` interpolate; a sigil not followed by a
    // variable name stays a literal `#`.
    eq("@n = 7; \"count #@n\"", "\"count 7\"");
    eq("$g = \"G\"; \"gv #$g\"", "\"gv G\"");
    eq(
        "class C; @@c = \"CC\"; def m; \"cv #@@c\"; end; end; C.new.m",
        "\"cv CC\"",
    );
    // (`inspect` escapes a `#` that precedes `$`/`@`, as MRI does.)
    eq("\"lit #$ x\"", "\"lit \\#$ x\"");
    eq("\"lit #@ x\"", "\"lit \\#@ x\"");
    eq("\"bare # hash\"", "\"bare # hash\"");
    // Punctuation and numbered globals work through the shorthand too.
    eq("\"abcdef\" =~ /cd/; \"#$`|#$'|#$&\"", "\"ab|ef|cd\"");
    eq("\"abc\" =~ /(b)/; \"#$1\"", "\"b\"");
    // Every interpolating literal form honours it.
    eq("@n = 1; :\"s#@n\".inspect", "\":s1\"");
    eq("@n = 1; /r#@n/.source", "\"r1\"");
    eq("@n = 1; %W[a#@n b]", "[\"a1\", \"b\"]");
    eq("@n = 1; %I[a#@n]", "[:a1]");
    // The lowercase word-array forms stay literal.
    eq("%w[a#{1}]", "[\"a\\#{1}\"]");
}

#[test]
fn string_ranges_count_numerically_when_both_ends_are_digits() {
    // MRI's rb_str_upto_each: all-digit endpoints iterate as numbers, zero
    // padded to the *beginning* string's width.
    eq("(\"9\"..\"11\").to_a", "[\"9\", \"10\", \"11\"]");
    eq("(\"08\"..\"11\").to_a", "[\"08\", \"09\", \"10\", \"11\"]");
    eq("(\"099\"..\"101\").to_a", "[\"099\", \"100\", \"101\"]");
    eq("(\"1\"...\"3\").to_a", "[\"1\", \"2\"]");
    eq("(\"10\"..\"9\").to_a", "[]");
    // Non-digit endpoints keep the `succ` succession.
    eq("(\"a\"..\"e\").step(2).to_a", "[\"a\", \"c\", \"e\"]");
    eq("(\"a\"..\"e\").step(0).to_a", "[\"a\"]");
    eq(
        "\"a8\".upto(\"b1\").to_a",
        "[\"a8\", \"a9\", \"b0\", \"b1\"]",
    );
    eq("\"a\".upto(\"c\", true).to_a", "[\"a\", \"b\"]");
    eq("\"b\".upto(\"a\").to_a", "[]");
    eq(
        "r = []; \"x\".upto(\"z\") { |s| r << s }; r",
        "[\"x\", \"y\", \"z\"]",
    );
}

#[test]
fn range_new_builds_the_same_value_as_the_literal() {
    eq("Range.new(1, 3).to_a", "[1, 2, 3]");
    eq("Range.new(1, 3, true).to_a", "[1, 2]");
    eq("Range.new(\"a\", \"c\").to_a", "[\"a\", \"b\", \"c\"]");
    eq("Range.new(1, 3) == (1..3)", "true");
    eq("Range.new(1.0, 2.0).step(0.5).to_a", "[1.0, 1.5, 2.0]");
}

#[test]
fn repeated_combination_and_permutation_follow_mri_order() {
    eq(
        "[1, 2, 3].repeated_combination(2).to_a",
        "[[1, 1], [1, 2], [1, 3], [2, 2], [2, 3], [3, 3]]",
    );
    eq(
        "[1, 2].repeated_permutation(2).to_a",
        "[[1, 1], [1, 2], [2, 1], [2, 2]]",
    );
    // `n == 0` is one empty tuple; a negative `n` yields none; an empty
    // receiver yields none for `n > 0`.
    eq("[1, 2].repeated_combination(0).to_a", "[[]]");
    eq("[1, 2].repeated_permutation(0).to_a", "[[]]");
    eq("[1, 2].repeated_combination(-1).to_a", "[]");
    eq("[].repeated_permutation(2).to_a", "[]");
    // `n` may exceed the receiver's length (unlike `combination`).
    eq(
        "[1, 2].repeated_combination(3).to_a",
        "[[1, 1, 1], [1, 1, 2], [1, 2, 2], [2, 2, 2]]",
    );
    // The block form returns the receiver.
    eq("[1, 2].repeated_permutation(2) { |x| }", "[1, 2]");
}

#[test]
fn sample_and_shuffle_stay_within_the_receiver() {
    eq("[].sample", "nil");
    eq("[].sample(2)", "[]");
    eq("[7].sample", "7");
    eq("[1, 2, 3].sample(0)", "[]");
    // `sample(n)` draws distinct elements and never more than are available.
    eq("[1, 2, 3].sample(9).sort", "[1, 2, 3]");
    eq("[1, 2, 3].shuffle.sort", "[1, 2, 3]");
    eq("[].shuffle", "[]");
    eq("a = [1, 2, 3]; a.shuffle!; a.sort", "[1, 2, 3]");
}

#[test]
fn hash_assoc_and_rassoc_return_the_matching_pair() {
    eq("{a: 1, b: 2}.assoc(:a)", "[:a, 1]");
    eq("{a: 1, b: 2}.rassoc(2)", "[:b, 2]");
    eq("{a: 1}.assoc(:zz)", "nil");
    eq("{a: 1}.rassoc(99)", "nil");
    eq("{\"x\" => 1}.assoc(\"x\")", "[\"x\", 1]");
}

#[test]
fn raise_records_the_handled_exception_as_the_cause() {
    // MRI links a new exception to the one being handled, so a wrapper keeps
    // the original reachable.
    eq(
        "begin; begin; raise \"inner\"; rescue; raise ArgumentError, \"outer\"; end; \
         rescue => e; e.cause.message; end",
        "\"inner\"",
    );
    eq(
        "begin; begin; raise \"inner\"; rescue; raise ArgumentError, \"outer\"; end; \
         rescue => e; e.cause.class.name; end",
        "\"RuntimeError\"",
    );
    // No enclosing rescue means no cause; a bare re-raise is not its own cause.
    eq("begin; raise \"solo\"; rescue => e; e.cause; end", "nil");
    eq(
        "begin; begin; raise \"a\"; rescue; raise; end; rescue => e; e.cause; end",
        "nil",
    );
    // The chain nests.
    eq(
        "begin; begin; begin; raise \"L1\"; rescue; raise \"L2\"; end; rescue; raise \"L3\"; end; \
         rescue => e; e.cause.cause.message; end",
        "\"L1\"",
    );
}

#[test]
fn class_sits_under_module_in_the_ancestry() {
    eq("Class.superclass.name", "\"Module\"");
    eq(
        "Class.ancestors.inspect",
        "\"[Class, Module, Object, Kernel, BasicObject]\"",
    );
    eq("Module.superclass.name", "\"Object\"");
}

#[test]
fn regexp_is_a_value_not_an_identity() {
    // MRI compares a Regexp by source + options (+ encoding), so two separately
    // written literals are the SAME value. Every case below answered the other
    // way while Regexp fell through to the object-identity arm of `eq_values`.
    eq("/a/ == /a/", "true");
    eq("/a/ == /b/", "false");
    eq("/a/ == /a/i", "false");
    eq("/a/i == /a/i", "true");
    // Options are a normalized bitmask, so flag ORDER does not matter. A
    // comparison written on the stored flag text ("im" vs "mi") gets this wrong
    // while still passing every single-flag case above.
    eq("/a/im == /a/mi", "true");
    eq("/a/imx == /a/xmi", "true");
    // `x` is a distinct option, not decoration.
    eq("/a/x == /a/", "false");
    // A Regexp built at runtime equals the literal with the same source.
    eq("Regexp.new('a') == /a/", "true");
    // Interpolation builds a fresh object with the same source.
    eq(r##"/#{"a"}/ == /a/"##, "true");
    // Never equal across types.
    eq("/a/ == 'a'", "false");
    eq("/a/ == nil", "false");
    // `eql?` follows `==` for a Regexp (no numeric-style class strictness).
    eq("/a/.eql?(/a/)", "true");
    eq("/a/.eql?(/a/i)", "false");
}

#[test]
fn regexp_hash_and_eql_agree_so_it_works_as_a_key() {
    // `hash` must agree with `==` or a Regexp cannot be a Hash key, and `uniq`,
    // `-`, `include?` and Set membership (all defined via hash/eql?) all break.
    eq("/a/.hash == /a/.hash", "true");
    eq("/a/im.hash == /a/mi.hash", "true");
    eq("/a/.hash == /a/i.hash", "false");
    eq("/a/.hash == /b/.hash", "false");

    eq("{/a/ => 1}[/a/]", "1");
    eq("{/a/ => 1}[/a/i]", "nil");
    eq("[/a/, /b/, /a/].uniq.size", "2");
    eq("[/a/, /a/i, /a/].uniq.size", "2");
    eq("([/a/, /b/] - [/a/]).size", "1");
    eq("[/a/].include?(/a/)", "true");
    eq("[/a/].include?(/a/m)", "false");
    eq("require 'set'; Set[/a/, /a/].size", "1");

    // A Regexp taken back OUT of a Hash key must still be a Regexp that
    // inspects as it went in -- the key round-trip used to yield the debug text
    // of the heap handle ("Obj(78)").
    eq("{/a/mi => 1}.keys.first.inspect", "\"/a/mi\"");
    eq("{/a/ => 1}.inspect", "\"{/a/ => 1}\"");
}

#[test]
fn regexp_options_is_the_bitmask_equality_uses() {
    // IGNORECASE 1, EXTENDED 2, MULTILINE 4 -- shared with the equality path, so
    // these pin the encoder both of them read.
    eq("/a/.options", "0");
    eq("/a/i.options", "1");
    eq("/a/x.options", "2");
    eq("/a/m.options", "4");
    eq("/a/imx.options", "7");
    eq("/a/mi.options", "5");
    // Flag text is rendered in Ruby's canonical `mix` order regardless of how
    // it was written.
    eq("/a/im.inspect", "\"/a/mi\"");
    eq("/a/xmi.inspect", "\"/a/mix\"");
}

#[test]
fn set_spaceship_is_the_subset_relation_not_an_ordering() {
    let pre = "require 'set'; ";
    let eqs = |src: &str, want: &str| eq(&format!("{pre}{src}"), want);
    // Equal sets compare 0 regardless of insertion order.
    eqs("Set[1, 2] <=> Set[2, 1]", "0");
    eqs("Set[] <=> Set[]", "0");
    // Proper subset / proper superset.
    eqs("Set[1, 2] <=> Set[1, 2, 3]", "-1");
    eqs("Set[1, 2, 3] <=> Set[1, 2]", "1");
    eqs("Set[] <=> Set[1]", "-1");
    eqs("Set[1] <=> Set[]", "1");
    // Neither contains the other: nil, NOT an ordered answer. This is the case
    // an element-wise fallback gets wrong, since it always answers -1/0/1.
    eqs("Set[1] <=> Set[2]", "nil");
    eqs("Set[1, 2] <=> Set[2, 3]", "nil");
    eqs("Set[1, 2, 3] <=> Set[1, 4]", "nil");
    // A non-Set operand is nil. An Array used to pass through to Array#<=> and
    // answer 0 here.
    eqs("Set[1, 2] <=> [1, 2]", "nil");
    eqs("Set[1, 2] <=> nil", "nil");
    eqs("Set[1] <=> 1", "nil");
    eqs("Set[1] <=> 'a'", "nil");
}

#[test]
fn set_ordering_predicates_still_answer_booleans() {
    // `<=>` shares its subset/superset computation with these four, and they
    // arrive as NATIVE comparison ops rerouted into Set dispatch rather than
    // through the method path, so they are pinned separately: dropping any one
    // of them raises NoMethodError rather than answering wrong.
    let pre = "require 'set'; ";
    let eqs = |src: &str, want: &str| eq(&format!("{pre}{src}"), want);
    eqs("Set[1] < Set[1, 2]", "true");
    eqs("Set[1, 2] < Set[1, 2]", "false");
    eqs("Set[1, 2] > Set[1]", "true");
    eqs("Set[1, 2] > Set[1, 2]", "false");
    eqs("Set[1] <= Set[1]", "true");
    eqs("Set[1, 2] <= Set[1]", "false");
    eqs("Set[1, 2] >= Set[1, 2]", "true");
    eqs("Set[1] >= Set[1, 2]", "false");
    eqs("Set[1].subset?(Set[1, 2])", "true");
    eqs("Set[1, 2].superset?(Set[1])", "true");
    eqs("Set[1].proper_subset?(Set[1, 2])", "true");
    eqs("Set[1, 2].proper_superset?(Set[1])", "true");
    // `==` stays value equality, independent of `<=>`.
    eqs("Set[1, 2] == Set[2, 1]", "true");
    eqs("Set[1] == Set[2]", "false");
}

#[test]
fn rational_ordering_raises_when_the_operands_cannot_be_ranked() {
    // Rational takes `< <= > >=` from Comparable, so they are DERIVED from
    // `<=>`. When `<=>` answers nil the operator raises ArgumentError; it does
    // not answer false. These all returned false, because the Float branch of
    // the numeric hook compared `to_f` values and NaN loses every IEEE test.
    let msg = |src: &str| {
        format!("begin; {src}; rescue ArgumentError => e; e.message; else; :no_raise; end")
    };
    for op in ["<", ">", "<=", ">="] {
        eq(
            &msg(&format!("Rational(1, 2) {op} Float::NAN")),
            "\"comparison of Rational with NaN failed\"",
        );
    }
    // Reached as a method rather than as a native operator -- a separate path.
    eq(
        &msg("Rational(1, 2).send(:<, Float::NAN)"),
        "\"comparison of Rational with NaN failed\"",
    );
    // An operand with no rational value at all raised NoMethodError before.
    eq(
        &msg("Rational(1, 2) < 'x'"),
        "\"comparison of Rational with String failed\"",
    );
    // `<=>` itself answers nil rather than raising -- the value the operators
    // are derived from.
    eq("Rational(1, 2) <=> Float::NAN", "nil");
}

#[test]
fn only_the_rational_receiver_raises_float_stays_ieee() {
    // The asymmetry is the whole point, and it is what makes "raise whenever an
    // operand is NaN" the wrong fix: `Float#<` is its own method and never
    // consults `<=>`, so a NaN on the LEFT is plain IEEE and answers false.
    eq("Float::NAN < Rational(1, 2)", "false");
    eq("Float::NAN > Rational(1, 2)", "false");
    eq("Float::NAN <= Rational(1, 2)", "false");
    eq("Float::NAN >= Rational(1, 2)", "false");
    // Integer and Float receivers are IEEE against a NaN too, and must not have
    // been dragged into raising.
    eq("1 < Float::NAN", "false");
    eq("1.0 < Float::NAN", "false");
    eq("Float::NAN < 1", "false");
}

#[test]
fn rational_ordering_that_succeeds_still_succeeds() {
    // Pinned so a fix cannot satisfy the raising cases by making Rational
    // refuse to compare with anything. Every numeric class, both directions.
    eq("Rational(1, 2) < Rational(2, 3)", "true");
    eq("Rational(1, 2) < 1", "true");
    eq("Rational(1, 2) < 0.75", "true");
    eq("Rational(1, 2) > 0.25", "true");
    eq("Rational(1, 2) <= Rational(1, 2)", "true");
    eq("Rational(1, 2) >= Rational(1, 2)", "true");
    eq("Rational(3, 2) > 1", "true");
    eq("Rational(1, 2) < (10 ** 20)", "true");
    eq("1 < Rational(3, 2)", "true");
    eq("0.25 < Rational(1, 2)", "true");
    eq("Rational(1, 2) == 0.5", "true");
}

#[test]
fn comparison_failure_names_the_operand_the_way_mri_does() {
    // MRI's rb_cmperr prints the operand by `inspect` when it is a Float or a
    // special constant and by its CLASS otherwise. Naming everything by class
    // reports a NaN as "Float", which is the wrong value entirely.
    let msg = |src: &str| {
        format!("begin; {src}; rescue ArgumentError => e; e.message; else; :no_raise; end")
    };
    // Rendered by inspect.
    eq(
        &msg("Rational(1, 2) < Float::NAN"),
        "\"comparison of Rational with NaN failed\"",
    );
    eq(
        &msg("Rational(1, 2) < nil"),
        "\"comparison of Rational with nil failed\"",
    );
    eq(
        &msg("Rational(1, 2) < :sym"),
        "\"comparison of Rational with :sym failed\"",
    );
    // Rendered by class.
    eq(
        &msg("Rational(1, 2) < 'x'"),
        "\"comparison of Rational with String failed\"",
    );
    eq(
        &msg("Rational(1, 2) < [1]"),
        "\"comparison of Rational with Array failed\"",
    );
    eq(
        &msg("Rational(1, 2) < Object.new"),
        "\"comparison of Rational with Object failed\"",
    );
    // The same renderer serves a user Comparable class, which used to name the
    // operand by class unconditionally.
    eq(
        &msg("class K; include Comparable; def <=>(o); nil; end; end; K.new < Float::NAN"),
        "\"comparison of K with NaN failed\"",
    );
}

#[test]
fn comparable_between_reports_the_operand_that_failed() {
    // `between?` compares against min FIRST and returns false immediately when
    // the receiver is below it, so an uncomparable max is never reached in that
    // case. When it is reached, the message names max -- blaming min for a max
    // that failed names the wrong value.
    let src = "class J; include Comparable; attr_reader :v; def initialize(v); @v = v; end; \
               def <=>(o); o.is_a?(J) ? v <=> o.v : nil; end; end; ";
    let msg = |body: &str| {
        format!("{src}begin; {body}; rescue ArgumentError => e; e.message; else; :no_raise; end")
    };
    eq(
        &format!("{src}J.new(2).between?(J.new(1), J.new(3))"),
        "true",
    );
    eq(
        &format!("{src}J.new(4).between?(J.new(1), J.new(3))"),
        "false",
    );
    // Below min: short-circuits to false without ever ranking the bad max.
    eq(&format!("{src}J.new(0).between?(J.new(1), 'bad')"), "false");
    // Above min: the bad max IS reached, and it is what the message names.
    eq(
        &msg("J.new(2).between?(J.new(1), 'bad')"),
        "\"comparison of J with String failed\"",
    );
    // A bad min is named too.
    eq(
        &msg("J.new(2).between?('bad', J.new(3))"),
        "\"comparison of J with String failed\"",
    );
}

#[test]
fn a_nil_spaceship_splits_ordering_from_equality_on_the_native_path() {
    // A native `x < y` on a user Comparable class went through the numeric hook,
    // which read the `<=>` result with as_i -- turning nil into 0. So `<`
    // answered false and, worse, `==` answered TRUE: two values that cannot be
    // compared reported themselves equal. The method forms already raised, so
    // the operator disagreed with its own method.
    let k = "class K; include Comparable; def <=>(o); nil; end; end; ";
    let msg = |body: &str| {
        format!("{k}begin; {body}; rescue ArgumentError => e; e.message; else; :no_raise; end")
    };
    // The four ordering operators raise, natively and as methods alike.
    for op in ["<", ">", "<=", ">="] {
        eq(
            &msg(&format!("K.new {op} 1")),
            "\"comparison of K with 1 failed\"",
        );
        eq(
            &msg(&format!("K.new.send(:{op}, 1)")),
            "\"comparison of K with 1 failed\"",
        );
    }
    // `==` and `!=` answer instead of raising -- Comparable#== rescues the
    // incomparable case, so an unrankable pair is simply not equal.
    eq(&format!("{k}K.new == 1"), "false");
    eq(&format!("{k}K.new != 1"), "true");
    // The operand rendering is the shared rb_cmperr one here too.
    eq(
        &msg("K.new < Float::NAN"),
        "\"comparison of K with NaN failed\"",
    );
    eq(
        &msg("K.new < 'x'"),
        "\"comparison of K with String failed\"",
    );
}

#[test]
fn a_ranking_spaceship_still_drives_the_native_comparable_operators() {
    // Pinned so the nil handling above cannot be satisfied by making every
    // user Comparable comparison raise.
    let n = "class N; include Comparable; attr_reader :v; def initialize(v); @v = v; end; \
             def <=>(o); v <=> o.v; end; end; ";
    eq(&format!("{n}N.new(1) < N.new(2)"), "true");
    eq(&format!("{n}N.new(2) < N.new(1)"), "false");
    eq(&format!("{n}N.new(2) > N.new(1)"), "true");
    eq(&format!("{n}N.new(1) <= N.new(1)"), "true");
    eq(&format!("{n}N.new(1) >= N.new(1)"), "true");
    eq(&format!("{n}N.new(1) == N.new(1)"), "true");
    eq(&format!("{n}N.new(1) != N.new(2)"), "true");
    eq(&format!("{n}N.new(2).between?(N.new(1), N.new(3))"), "true");
    eq(&format!("{n}N.new(2).clamp(N.new(3), N.new(4)).v"), "3");
    eq(&format!("{n}[N.new(3), N.new(1)].sort.map(&:v)"), "[1, 3]");
}

#[test]
fn lazy_uniq_is_a_stateful_stage_that_stays_lazy() {
    // `uniq` was declared in the arity table and absent from lazy dispatch, so
    // every one of these raised NoMethodError. It is the one stage that carries
    // state ACROSS elements, so it does not fit the per-element shape of the
    // others.
    eq("[1, 1, 2, 4, 2, 1, 5].lazy.uniq.to_a", "[1, 2, 4, 5]");
    eq("[1, 2, 3].lazy.uniq.to_a", "[1, 2, 3]");
    eq("[].lazy.uniq.to_a", "[]");
    // First-occurrence order is preserved.
    eq("[3, 1, 3, 2, 1].lazy.uniq.to_a", "[3, 1, 2]");
    // Over an INFINITE source, bounded by first: only a stage that really is
    // lazy terminates here at all.
    eq(
        "(1..).lazy.map { |x| x % 5 }.uniq.first(5)",
        "[1, 2, 3, 4, 0]",
    );
    eq(
        "(1..Float::INFINITY).lazy.map { |x| x % 3 }.uniq.first(3)",
        "[1, 2, 0]",
    );
    // Composed with the stages either side.
    eq(
        "(1..).lazy.map { |x| x % 5 }.uniq.drop(1).first(2)",
        "[2, 3]",
    );
    eq("[3, 1, 3, 2].lazy.uniq.take(2).to_a", "[3, 1]");
    eq("[1, 1, 2].lazy.uniq.map { |x| x * 2 }.to_a", "[2, 4]");
    // Two uniq stages in one pipeline keep separate state.
    eq(
        "(1..).lazy.map { |x| x % 6 }.uniq.map { |x| x % 3 }.uniq.first(3)",
        "[1, 2, 0]",
    );
}

#[test]
fn lazy_uniq_keys_on_the_block_but_yields_the_element() {
    // The block supplies the KEY; the value that passes through is the original
    // element, not the key.
    eq(
        "[1, 2, 3, 4, 5, 6].lazy.uniq { |x| x % 3 }.to_a",
        "[1, 2, 3]",
    );
    eq("(1..10).lazy.uniq { |x| x % 3 }.first(3)", "[1, 2, 3]");
    eq(
        "%w[apple avocado berry].lazy.uniq { |s| s[0] }.to_a",
        "[\"apple\", \"berry\"]",
    );
    // No block: the element is its own key.
    eq("[\"a\", \"b\", \"a\"].lazy.uniq.to_a", "[\"a\", \"b\"]");
    eq("[[1], [1], [2]].lazy.uniq.to_a", "[[1], [2]]");
}

#[test]
fn lazy_uniq_uses_eql_semantics_not_loose_equality() {
    // The seen-set keys the way Array#uniq and Hash keys do (hash/eql?), so
    // `1` and `1.0` are DISTINCT even though `1 == 1.0`. Keying on `==` would
    // collapse them.
    eq("[1, 1.0, 1, 2].lazy.uniq.to_a", "[1, 1.0, 2]");
    eq("[1, 1.0].lazy.uniq.to_a.size", "2");
    eq("[:a, \"a\"].lazy.uniq.to_a.size", "2");
    // Matches the eager Array#uniq it mirrors.
    eq("[1, 1.0, 1, 2].uniq", "[1, 1.0, 2]");
}

#[test]
fn lazy_uniq_state_resets_between_pulls_of_the_same_pipeline() {
    // A stored pipeline is pulled more than once, and a generator source is
    // re-driven in growing batches WITHIN one pull. Either way the seen-set
    // belongs to the pull, not to the op: leaking it across would make the
    // second pull answer empty.
    eq(
        "e = [1, 1, 2, 3].lazy.uniq; [e.to_a, e.to_a]",
        "[[1, 2, 3], [1, 2, 3]]",
    );
    eq(
        "e = [1, 1, 2, 3].lazy.uniq; e.first(2); e.to_a",
        "[1, 2, 3]",
    );
    // Generator source: the re-drive loop replays from the start, so the reset
    // has to happen there too.
    let gen = "e = Enumerator.new { |y| i = 0; loop { y << (i % 4); i += 1 } }; ";
    eq(&format!("{gen}e.lazy.uniq.first(4)"), "[0, 1, 2, 3]");
    eq(&format!("{gen}e.lazy.uniq.first(2)"), "[0, 1]");
    eq(
        &format!("{gen}e.lazy.map {{ |x| x }}.uniq.first(3)"),
        "[0, 1, 2]",
    );
}

#[test]
fn lazy_uniq_inspects_as_a_named_stage() {
    // MRI tags the stage `uniq` with no argument, block or not.
    eq(
        "[1, 2].lazy.uniq.inspect",
        "\"#<Enumerator::Lazy: #<Enumerator::Lazy: [1, 2]>:uniq>\"",
    );
    eq(
        "[1, 2].lazy.uniq { |x| x }.inspect",
        "\"#<Enumerator::Lazy: #<Enumerator::Lazy: [1, 2]>:uniq>\"",
    );
}

/// The exact ArgumentError message for `src`, or `:no_raise`, as a Ruby literal.
fn cmp_msg(src: &str) -> String {
    format!("begin; {src}; rescue ArgumentError => e; e.message; else; :no_raise; end")
}

#[test]
fn sorting_raises_on_a_pair_it_cannot_rank() {
    // `sort`/`min`/`max` are DEFINED by `<=>`, and when `<=>` answers nil the
    // caller raises `comparison of X with Y failed`. Every one of these
    // ANSWERED before: the comparator returned a bare Ordering, so it had to
    // invent a ranking for a pair Ruby refuses to rank, and `[1, "a"].sort`
    // came back `["a", 1]` from comparing `0.0` against `1.0`.
    for m in ["sort", "sort!", "min", "max", "minmax"] {
        eq(
            &cmp_msg(&format!("[1, \"a\"].{m}")),
            match m {
                // `min`/`max` name the element under test first; the rest name
                // the pair in source order.
                "min" | "max" => "\"comparison of String with 1 failed\"",
                _ => "\"comparison of Integer with String failed\"",
            },
        );
    }
    for m in ["sort_by", "min_by", "max_by", "minmax_by"] {
        eq(
            &cmp_msg(&format!("[1, \"a\"].{m} {{ |e| e }}")),
            match m {
                "min_by" | "max_by" => "\"comparison of String with 1 failed\"",
                _ => "\"comparison of Integer with String failed\"",
            },
        );
    }
    // `min(n)`/`max(n)` sort internally -- a third path, which also answered.
    eq(
        &cmp_msg("[1, \"a\"].min(1)"),
        "\"comparison of String with 1 failed\"",
    );
    eq(
        &cmp_msg("[1, \"a\"].max(1)"),
        "\"comparison of String with 1 failed\"",
    );
    // The block forms rank by what the BLOCK answers, and a nil from the block
    // is the same unrankable pair -- it was read through `as_i` as 0, which
    // silently kept the original order.
    eq(
        &cmp_msg("[1, \"a\"].sort { |a, b| a <=> b }"),
        "\"comparison of Integer with String failed\"",
    );
    eq(
        &cmp_msg("[1, \"a\"].max { |a, b| a <=> b }"),
        "\"comparison of String with 1 failed\"",
    );
    eq(
        &cmp_msg("[1, \"a\"].minmax { |a, b| a <=> b }"),
        "\"comparison of Integer with String failed\"",
    );
    // Every cross-domain pair, not just String: each was ANSWERED before.
    for (rhs, msg) in [
        ("nil", "\"comparison of Integer with nil failed\""),
        (":s", "\"comparison of Integer with :s failed\""),
        ("true", "\"comparison of Integer with true failed\""),
        ("[9]", "\"comparison of Integer with Array failed\""),
        ("Object.new", "\"comparison of Integer with Object failed\""),
        // A NaN ranks against nothing at all, itself included.
        ("Float::NAN", "\"comparison of Integer with NaN failed\""),
    ] {
        eq(&cmp_msg(&format!("[1, {rhs}].sort")), msg);
    }
    // Two Arrays whose elements cannot be ranked are themselves unrankable.
    eq(
        &cmp_msg("[[1, 2], [1, \"a\"]].sort"),
        "\"comparison of Array with Array failed\"",
    );
    // A key the block computes is ranked the same way as an element.
    eq(
        &cmp_msg("(1..3).min_by { |x| x == 2 ? nil : x }"),
        "\"comparison of NilClass with 1 failed\"",
    );
}

#[test]
fn the_operand_order_of_a_sort_failure_follows_the_method() {
    // MRI raises from inside whichever loop the method uses, so which operand
    // it names FIRST is per entry point -- and, for the block-less `min`/`max`,
    // per operand KIND. Measured against ruby 4.0.6 over every ordered pair of
    // `1 "a" nil :s 2.5 [9] true 1r Float::NAN 2**70`.
    // Both special constants: the running extreme leads.
    eq(
        &cmp_msg("[1, nil].min"),
        "\"comparison of Integer with nil failed\"",
    );
    eq(
        &cmp_msg("[nil, 1].min"),
        "\"comparison of NilClass with 1 failed\"",
    );
    // Not both: the element under test leads instead.
    eq(
        &cmp_msg("[1, [9]].max"),
        "\"comparison of Array with 1 failed\"",
    );
    eq(
        &cmp_msg("[[9], 1].max"),
        "\"comparison of Integer with Array failed\"",
    );
    // A Rational sits on the special-constant side of that split even though it
    // is a heap object, and a non-finite Float sits on the other side.
    eq(
        &cmp_msg("[nil, 1r].min"),
        "\"comparison of NilClass with Rational failed\"",
    );
    eq(
        &cmp_msg("[nil, Float::NAN].min"),
        "\"comparison of Float with nil failed\"",
    );
    // `sort` names the pair in source order, both ways round.
    eq(
        &cmp_msg("[\"a\", 1].sort"),
        "\"comparison of String with 1 failed\"",
    );
    eq(
        &cmp_msg("[1, \"a\"].sort"),
        "\"comparison of Integer with String failed\"",
    );
}

#[test]
fn ranking_that_succeeds_still_succeeds() {
    // Pinned so the raising above cannot be satisfied by refusing to rank
    // anything. Every pair here IS rankable in Ruby.
    eq("[3, 1, 2].sort", "[1, 2, 3]");
    eq(
        "[1, 2.0, 1r, 2**70].sort",
        "[1, (1/1), 2.0, 1180591620717411303424]",
    );
    eq("[1, 2**70].max", "1180591620717411303424");
    eq("[2**70, 1r].min", "(1/1)");
    // `<=>` across the integer widths and Rational, which answered nil for a
    // BigInt against a Rational and made the pair unrankable.
    eq("(2**70) <=> 1r", "1");
    eq("1r <=> (2**70)", "-1");
    // `Object#<=>`: 0 for a pair that is `==`, nil otherwise. Every receiver
    // that defines no `<=>` of its own inherits it, so these sort rather than
    // raising NoMethodError from a bare `a <=> b`.
    eq("[nil, nil].sort", "[nil, nil]");
    eq("[{}, {}].sort", "[{}, {}]");
    eq("nil <=> nil", "0");
    eq("{} <=> {}", "0");
    eq("true <=> false", "nil");
    eq("(1..2) <=> (1..3)", "nil");
    // A Complex ranks only where the complex plane has an order.
    eq("(1+0i) <=> 1", "0");
    eq("1 <=> (1+0i)", "0");
    eq("(1+2i) <=> (1+2i)", "nil");
    eq(
        &cmp_msg("[(1+2i), (1+2i)].sort"),
        "\"comparison of Complex with Complex failed\"",
    );
    // `Array#<=>` answers nil for an unrankable element pair rather than
    // raising -- the one caller that does NOT raise. It answered -1/1 before.
    eq("[1, \"a\"] <=> [1, 2]", "nil");
    eq("[1, 2] <=> [1, \"a\"]", "nil");
    eq("[1, \"a\"] <=> [1, \"a\"]", "0");
    // An earlier pair that DOES rank decides the order, so the later
    // unrankable pair is never reached.
    eq("[1, \"a\"] <=> [2, 3]", "-1");
    // A NaN receiver answers nil rather than 0: the guard only checked the
    // argument, so `Float::NAN <=> 1.0` reported the two as EQUAL.
    eq("Float::NAN <=> 1.0", "nil");
    eq("1.0 <=> Float::NAN", "nil");
    eq("Float::NAN <=> Float::NAN", "nil");
    // Ties keep the FIRST element, which reading an ascending sort backwards
    // did not: `[1, 1r].max(1)` answered `[(1/1)]`.
    eq("[1, 1r].max(1)", "[1]");
    eq("[1r, 1].max(1)", "[(1/1)]");
    eq("[1, 1r, 2.5].max(3)", "[2.5, (1/1), 1]");
}

/// `public_send` is not a synonym for `send`. `send`/`__send__` reach every
/// method by design; `public_send` refuses anything non-public, and it is
/// stricter than an ordinary `recv.m` call — the self-receiver exemption that
/// makes `self.priv` legal since Ruby 2.7 does not apply to it.
///
/// Every expected string is byte-matched against ruby 4.0.6.
#[test]
fn public_send_enforces_visibility_where_send_does_not() {
    // `send` still bypasses: that is the whole contract of `send`.
    eq(
        "class PsA; def p1; 1; end; private :p1; def go; send(:p1); end; end; PsA.new.go",
        "1",
    );
    eq(
        "class PsB; def x; 7; end; end; PsB.new.public_send(:x)",
        "7",
    );

    eq(
        "class PsC; def p1; 1; end; private :p1; end; \
         begin; PsC.new.public_send(:p1); rescue NoMethodError => e; e.message; end",
        "\"private method 'p1' called for an instance of PsC\"",
    );
    eq(
        "class PsD; def r1; 1; end; protected :r1; end; \
         begin; PsD.new.public_send(:r1); rescue NoMethodError => e; e.message; end",
        "\"protected method 'r1' called for an instance of PsD\"",
    );
    // The exemption an ordinary call gets is NOT granted here: the receiver is
    // the current self and it still raises.
    eq(
        "class PsE; def p1; 1; end; private :p1; def go; public_send(:p1); end; end; \
         begin; PsE.new.go; rescue NoMethodError => e; e.message; end",
        "\"private method 'p1' called for an instance of PsE\"",
    );
    // A name nothing defines keeps reporting `undefined method`, not `private`.
    eq(
        "begin; Object.new.public_send(:nope); rescue NoMethodError => e; e.message; end",
        "\"undefined method 'nope' for an instance of Object\"",
    );
}

/// `private_class_method` / `public_class_method` write a real store, and the
/// class-method namespace is independent of the instance one.
///
/// Every expected string is byte-matched against ruby 4.0.6.
#[test]
fn private_class_method_restricts_the_class_method_namespace() {
    eq(
        "class CmA; def self.h; 1; end; private_class_method :h; end; \
         begin; CmA.h; rescue NoMethodError => e; e.message; end",
        "\"private method 'h' called for class CmA\"",
    );
    // Reachable from inside the class's own class methods, bare or via `self`.
    eq(
        "class CmB; def self.h; 5; end; private_class_method :h; def self.go; h; end; end; CmB.go",
        "5",
    );
    eq(
        "class CmC; def self.h; 5; end; private_class_method :h; \
         def self.go; self.h; end; end; CmC.go",
        "5",
    );
    // The `def self.…` expression form gems use.
    eq(
        "class CmD; private_class_method def self.b; \"b\"; end; end; \
         begin; CmD.b; rescue NoMethodError => e; e.message; end",
        "\"private method 'b' called for class CmD\"",
    );
    // `public_class_method` lifts it again.
    eq(
        "class CmE; def self.h; 1; end; private_class_method :h; end; \
         CmE.public_class_method(:h); CmE.h",
        "1",
    );
    // Inherited: the restriction follows the subclass, and the message names the
    // RECEIVER class, not the owner.
    eq(
        "class CmF; def self.mk; 1; end; private_class_method :mk; end; class CmG < CmF; end; \
         begin; CmG.mk; rescue NoMethodError => e; e.message; end",
        "\"private method 'mk' called for class CmG\"",
    );
    // A subclass that redefines the class method defines it public again.
    eq(
        "class CmH; def self.mk; 1; end; private_class_method :mk; end; \
         class CmI < CmH; def self.mk; 2; end; end; CmI.mk",
        "2",
    );
    // `new` is an ordinary class method and can be hidden — the documented way
    // to force a factory.
    eq(
        "class CmJ; private_class_method :new; end; \
         begin; CmJ.new; rescue NoMethodError => e; e.message; end",
        "\"private method 'new' called for class CmJ\"",
    );
    // The two namespaces are separate: hiding the class method leaves the
    // same-named instance method public.
    eq(
        "class CmK; def h; 1; end; def self.h; 2; end; private_class_method :h; end; \
         [CmK.new.h, (begin; CmK.h; rescue NoMethodError; :raised; end)].inspect",
        "\"[1, :raised]\"",
    );
    // Reflection follows: `respond_to?` hides it unless asked for the private
    // surface, and `public_send` refuses it.
    eq(
        "class CmL; def self.h; 1; end; private_class_method :h; end; \
         [CmL.respond_to?(:h), CmL.respond_to?(:h, true)].inspect",
        "\"[false, true]\"",
    );
    eq(
        "class CmM; def self.h; 1; end; private_class_method :h; end; \
         begin; CmM.public_send(:h); rescue NoMethodError => e; e.message; end",
        "\"private method 'h' called for class CmM\"",
    );
}

/// A module's singleton class is created LAZILY. Until something has to live in
/// it, `module M; end` leaves `M` an ordinary instance of `Module`, and that is
/// the class MRI names in a failed method lookup. A class is never lazy this
/// way — `#<Class:C>` holds `new`/`allocate` from the start.
///
/// Every expected string is byte-matched against ruby 4.0.6.
#[test]
fn a_module_singleton_class_is_materialized_on_demand() {
    eq(
        "module LzA; end; begin; LzA.method(:nope); rescue NameError => e; e.message; end",
        "\"undefined method 'nope' for class 'Module'\"",
    );
    // A class always has one.
    eq(
        "class LzB; end; begin; LzB.method(:nope); rescue NameError => e; e.message; end",
        "\"undefined method 'nope' for class '#<Class:LzB>'\"",
    );
    // Each way of putting an entry in the singleton class materializes it.
    eq(
        "module LzC; def self.x; 1; end; end; \
         begin; LzC.method(:nope); rescue NameError => e; e.message; end",
        "\"undefined method 'nope' for class '#<Class:LzC>'\"",
    );
    eq(
        "module LzD; end; def LzD.q; 1; end; \
         begin; LzD.method(:nope); rescue NameError => e; e.message; end",
        "\"undefined method 'nope' for class '#<Class:LzD>'\"",
    );
    eq(
        "module LzE; end; LzE.extend(Comparable); \
         begin; LzE.method(:nope); rescue NameError => e; e.message; end",
        "\"undefined method 'nope' for class '#<Class:LzE>'\"",
    );
    eq(
        "module LzF; end; LzF.define_singleton_method(:y) { 1 }; \
         begin; LzF.method(:nope); rescue NameError => e; e.message; end",
        "\"undefined method 'nope' for class '#<Class:LzF>'\"",
    );
    eq(
        "module LzG; end; class << LzG; def z; 1; end; end; \
         begin; LzG.method(:nope); rescue NameError => e; e.message; end",
        "\"undefined method 'nope' for class '#<Class:LzG>'\"",
    );
    eq(
        "module LzH; module_function; def mf; 1; end; end; \
         begin; LzH.method(:nope); rescue NameError => e; e.message; end",
        "\"undefined method 'nope' for class '#<Class:LzH>'\"",
    );
    // `instance_method` is an UNBOUND lookup, which names the module itself and
    // never the singleton class — lazy or not.
    eq(
        "module LzI; end; begin; LzI.instance_method(:nope); rescue NameError => e; e.message; end",
        "\"undefined method 'nope' for module 'LzI'\"",
    );
}

#[test]
fn clamp_rejects_a_min_above_its_max_on_every_receiver() {
    // `clamp` is not `between?`: it checks min against max BEFORE ranking the
    // receiver against either. Every receiver answered the max instead --
    // `5.clamp(3, 1)` gave `1`.
    let want = "\"min argument must be less than or equal to max argument\"";
    eq(&cmp_msg("5.clamp(3, 1)"), want);
    eq(&cmp_msg("0.clamp(3, 1)"), want);
    eq(&cmp_msg("5.0.clamp(3.0, 1.0)"), want);
    eq(&cmp_msg("5.clamp(3..1)"), want);
    eq(&cmp_msg("\"m\".clamp(\"z\", \"a\")"), want);
    eq(
        &cmp_msg("Rational(5, 1).clamp(Rational(3, 1), Rational(1, 1))"),
        want,
    );
    eq(
        &cmp_msg(
            "class J; include Comparable; attr_reader :v; def initialize(v); @v = v; end; \
             def <=>(o); o.is_a?(J) ? v <=> o.v : nil; end; end; \
             J.new(2).clamp(J.new(3), J.new(1))",
        ),
        want,
    );
    // `between?` has no such rule -- it answers false and does not raise.
    eq("5.between?(3, 1)", "false");
    eq("\"m\".between?(\"z\", \"a\")", "false");
    eq(
        "Rational(5, 1).between?(Rational(3, 1), Rational(1, 1))",
        "false",
    );
}

#[test]
fn clamp_treats_a_nil_bound_as_no_bound_where_between_ranks_against_it() {
    // The two disagree deliberately. `clamp` skips a nil bound; `between?` ranks
    // against it and so reports a pair it cannot rank. `5.clamp(1, nil)`
    // answered nil, and `5.between?(nil, 9)` answered true.
    eq("5.clamp(nil, 9)", "5");
    eq("5.clamp(1, nil)", "5");
    eq("5.clamp(nil, nil)", "5");
    eq("Rational(1, 1).clamp(2, nil)", "2");
    eq("\"m\".clamp(nil, \"z\")", "\"m\"");
    eq(
        &cmp_msg("5.between?(nil, 9)"),
        "\"comparison of Integer with nil failed\"",
    );
    eq(
        &cmp_msg("5.between?(1, nil)"),
        "\"comparison of Integer with nil failed\"",
    );
    eq(
        &cmp_msg("\"m\".between?(nil, \"z\")"),
        "\"comparison of String with nil failed\"",
    );
    // A bound from another `<=>` domain is reported, not coerced. These
    // answered: the numeric copy compared `as_f` values and the String copy
    // called `arg_str` on its bounds.
    eq(
        &cmp_msg("5.clamp(\"a\", \"z\")"),
        "\"comparison of Integer with String failed\"",
    );
    eq(
        &cmp_msg("5.between?(\"a\", \"z\")"),
        "\"comparison of Integer with String failed\"",
    );
    eq(
        &cmp_msg("Rational(5, 1).clamp(\"a\", \"z\")"),
        "\"comparison of Rational with String failed\"",
    );
    // A NaN receiver ranks against neither bound.
    eq(
        &cmp_msg("Float::NAN.clamp(1, 3)"),
        "\"comparison of Float with 1 failed\"",
    );
    eq(
        &cmp_msg("5.clamp(Float::NAN, 3)"),
        "\"comparison of Float with 3 failed\"",
    );
}

#[test]
fn rational_has_between_and_clamp_at_all() {
    // Both raised NoMethodError: Rational reaches Comparable through its own
    // dispatch, which had neither.
    eq("Rational(1, 2).between?(0, 1)", "true");
    eq("Rational(3, 2).between?(0, 1)", "false");
    eq(
        "Rational(1, 2).between?(Rational(1, 3), Rational(2, 3))",
        "true",
    );
    eq("Rational(5, 1).clamp(1, 3)", "3");
    eq("Rational(1, 2).clamp(1, 3)", "1");
    eq("Rational(2, 1).clamp(1, 3)", "(2/1)");
    eq("Rational(5, 1).clamp(1..3)", "3");
    eq("Rational(5, 1).clamp(1..)", "(5/1)");
}

#[test]
fn clamp_range_forms_cover_every_range_flavour() {
    // An exclusive range has no representable maximum -- but only when it HAS
    // an end: `5.clamp(1...)` is legal, `5.clamp(...9)` is not.
    eq("5.clamp(1..3)", "3");
    eq("5.clamp(1..)", "5");
    eq("5.clamp(..9)", "5");
    eq("5.clamp(1...)", "5");
    eq("\"m\".clamp(\"a\"..\"z\")", "\"m\"");
    eq(
        &cmp_msg("5.clamp(1...3)"),
        "\"cannot clamp with an exclusive range\"",
    );
    eq(
        &cmp_msg("\"m\".clamp(\"a\"...\"z\")"),
        "\"cannot clamp with an exclusive range\"",
    );
    eq(
        &cmp_msg("5.clamp(...9)"),
        "\"cannot clamp with an exclusive range\"",
    );
    // A single non-Range argument names its class, with nil spelled as the
    // literal. The message was a bare "wrong argument type".
    let type_msg =
        |src: &str| format!("begin; {src}; rescue TypeError => e; e.message; else; :no_raise; end");
    eq(
        &type_msg("5.clamp(3)"),
        "\"wrong argument type Integer (expected Range)\"",
    );
    eq(
        &type_msg("\"m\".clamp(3)"),
        "\"wrong argument type Integer (expected Range)\"",
    );
    eq(
        &type_msg("5.clamp(nil)"),
        "\"wrong argument type nil (expected Range)\"",
    );
}

#[test]
fn a_missing_operator_names_its_receiver_the_way_every_other_message_does() {
    // MRI has ONE receiver phrasing for NoMethodError -- `an instance of C`, or
    // the bare literal for nil/true/false. Four sites printed the class name on
    // its own, which is the phrasing MRI uses for nothing: unary minus and the
    // arithmetic operators in the numeric hook, the user-method lookup, and
    // `Proc#curry`. They now share the renderer with method dispatch.
    let nome = |src: &str| {
        format!("begin; {src}; rescue NoMethodError => e; e.message; else; :no_raise; end")
    };
    // `plus_is_nome` is false for the one receiver that HAS `+`: Array. MRI
    // reports `[] + 1` as a TypeError about the operand, not as a missing
    // method, and it is asserted separately below.
    for (recv, phrase, plus_is_nome) in [
        ("{}", "an instance of Hash", true),
        ("(1..2)", "an instance of Range", true),
        (":s", "an instance of Symbol", true),
        ("[]", "an instance of Array", false),
        ("Object.new", "an instance of Object", true),
        ("proc {}", "an instance of Proc", true),
        ("nil", "nil", true),
        ("true", "true", true),
        ("false", "false", true),
    ] {
        eq(
            &nome(&format!("-{recv}")),
            &format!("\"undefined method '-@' for {phrase}\""),
        );
        if plus_is_nome {
            eq(
                &nome(&format!("{recv} + 1")),
                &format!("\"undefined method '+' for {phrase}\""),
            );
        }
    }
    // Array defines `+`, so a non-Array operand is a conversion failure. Pinning
    // this as a NoMethodError had frozen a divergence from MRI:
    //   $ /opt/homebrew/opt/ruby/bin/ruby -e '[] + 1'
    //   -e:1:in 'Array#+': no implicit conversion of Integer into Array (TypeError)
    let type_err =
        |src: &str| format!("begin; {src}; rescue TypeError => e; e.message; else; :no_raise; end");
    eq(
        &type_err("[] + 1"),
        "\"no implicit conversion of Integer into Array\"",
    );
    eq(
        &type_err("[] + nil"),
        "\"no implicit conversion of nil into Array\"",
    );
    // A binary operator other than `+` takes the same phrasing.
    eq(
        &nome("\"a\" - 1"),
        "\"undefined method '-' for an instance of String\"",
    );
    // And it matches what an ordinary method lookup on the same receiver says,
    // which is the point of sharing the renderer.
    eq(&nome("nil.zzz"), "\"undefined method 'zzz' for nil\"");
    eq(
        &nome("{}.zzz"),
        "\"undefined method 'zzz' for an instance of Hash\"",
    );
}

/// An argument position that MRI converts with `to_int` must REJECT a value
/// that has no integer conversion instead of silently reading it as 0.
///
/// Every expectation below was captured from the reference MRI, e.g.
///   $ /opt/homebrew/opt/ruby/bin/ruby -e 'p "ab" * nil'
///   -e:1:in 'String#*': no implicit conversion from nil to integer (TypeError)
/// Before the check existed these answered a WRONG VALUE and exited 0 —
/// `"ab" * nil` was `""`, `[1,2].first(nil)` was `[]` — which is the failure a
/// stdout+exit-code differential harness is built to catch, and could not,
/// because no generator emits a type-mismatched operand.
#[test]
fn an_integer_argument_position_rejects_a_value_with_no_integer_conversion() {
    let msg =
        |src: &str| format!("begin; {src}; rescue TypeError => e; e.message; else; :no_raise; end");
    // nil takes MRI's `from nil to integer` wording ...
    for src in [
        "\"abc\" * nil",
        "\"abc\"[nil]",
        "\"abc\".center(nil)",
        "\"abc\".ljust(nil)",
        "\"abc\".rjust(nil)",
        "[1, 2] * nil",
        "[1, 2][nil]",
        "[1, 2].first(nil)",
        "[1, 2].last(nil)",
        "[1, 2].take(nil)",
        "[1, 2].drop(nil)",
        "[1, 2].fetch(nil)",
        "[1, 2].rotate(nil)",
        "[1, 2].combination(nil).to_a",
        "255.to_s(nil)",
        "\"ff\".to_i(nil)",
        "Array.new(nil)",
    ] {
        eq(&msg(src), "\"no implicit conversion from nil to integer\"");
    }
    // ... every other type is named by class.
    eq(
        &msg("\"abc\" * \"b\""),
        "\"no implicit conversion of String into Integer\"",
    );
    eq(
        &msg("\"abc\" * true"),
        "\"no implicit conversion of true into Integer\"",
    );
    // A Float still converts, by truncation, exactly as `Float#to_int` does.
    eq("\"ab\" * 2.7", "\"abab\"");
    eq("\"abc\"[1.7]", "\"b\"");
    eq("[1, 2, 3].first(1.9)", "[1]");
}

/// `String#+` demands a String and `Hash#merge` a Hash. Both used to coerce the
/// operand instead — `"a" + 1` answered `"a1"` and `{a: 1}.merge(1)` answered a
/// copy of the receiver, each exiting 0 where MRI raises:
///   $ /opt/homebrew/opt/ruby/bin/ruby -e 'p "a" + 1'
///   -e:1:in 'String#+': no implicit conversion of Integer into String (TypeError)
#[test]
fn a_typed_operand_position_rejects_the_wrong_class_rather_than_coercing_it() {
    let msg =
        |src: &str| format!("begin; {src}; rescue TypeError => e; e.message; else; :no_raise; end");
    for (src, want) in [
        ("\"a\" + 1", "Integer into String"),
        ("\"a\" + nil", "nil into String"),
        ("\"a\" + :b", "Symbol into String"),
        ("\"a\" + []", "Array into String"),
        ("({a: 1}).merge(1)", "Integer into Hash"),
        ("({a: 1}).merge!(nil)", "nil into Hash"),
    ] {
        eq(&msg(src), &format!("\"no implicit conversion of {want}\""));
    }
    // `<<` and `concat` are the APPEND forms, and they take an Integer as a
    // codepoint — so they must NOT share `+`'s rule.
    eq("\"a\" << 98", "\"ab\"");
    eq("\"a\".concat(98)", "\"ab\"");
    eq("\"a\" << \"b\"", "\"ab\"");
    eq(
        &msg("\"a\" << nil"),
        "\"no implicit conversion of nil into String\"",
    );
    eq(
        &msg("\"a\" << :b"),
        "\"no implicit conversion of Symbol into String\"",
    );
    // `Array#*` joins on a String operand and repeats on an Integer.
    eq("[1, 2] * \"x\"", "\"1x2\"");
    eq("[1, 2] * 2", "[1, 2, 1, 2]");
}

/// A numeric receiver whose operand cannot be coerced is a TypeError naming
/// both sides, not a NoMethodError about an operator Integer plainly has:
///   $ /opt/homebrew/opt/ruby/bin/ruby -e '1 + "a"'
///   -e:1:in 'Integer#+': String can't be coerced into Integer (TypeError)
#[test]
fn an_uncoercible_operand_on_a_numeric_receiver_names_both_sides() {
    let msg =
        |src: &str| format!("begin; {src}; rescue TypeError => e; e.message; else; :no_raise; end");
    for (src, want) in [
        ("1 + \"a\"", "String can't be coerced into Integer"),
        ("1 - nil", "nil can't be coerced into Integer"),
        ("1 * :a", ":a can't be coerced into Integer"),
        ("1 / \"a\"", "String can't be coerced into Integer"),
        ("1 % \"a\"", "String can't be coerced into Integer"),
        ("1 + true", "true can't be coerced into Integer"),
        ("1 + []", "Array can't be coerced into Integer"),
        ("1.0 + \"a\"", "String can't be coerced into Float"),
        ("1.5 * nil", "nil can't be coerced into Float"),
    ] {
        eq(&msg(src), &format!("\"{want}\""));
    }
    // `gcd`/`lcm` are the exception: MRI words theirs `not an integer`, and they
    // do not accept a Float either.
    eq(&msg("5.gcd(nil)"), "\"not an integer\"");
    eq(&msg("5.lcm(\"a\")"), "\"not an integer\"");
}

/// The ten `strftime` directives that were emitted verbatim (`"%c"` for `%c`)
/// because no generator in the differential harness ever produced a `Time`.
///
/// Every expectation is the reference MRI's, e.g.
///   $ TZ=UTC /opt/homebrew/opt/ruby/bin/ruby -e \
///       'print Time.at(1234567890).utc.strftime("%c")'
///   Fri Feb 13 23:31:30 2009
#[test]
fn strftime_covers_the_composite_and_week_number_directives() {
    let t = "Time.at(1234567890).utc";
    for (fmt, want) in [
        ("%c", "Fri Feb 13 23:31:30 2009"),
        ("%x", "02/13/09"),
        ("%r", "11:31:30 PM"),
        ("%v", "13-FEB-2009"),
        ("%N", "000000000"),
        ("%U", "06"),
        ("%W", "06"),
        ("%V", "07"),
        ("%G", "2009"),
        ("%g", "09"),
    ] {
        eq(&format!("{t}.strftime({fmt:?})"), &format!("{want:?}"));
    }
    // `%c` and `%v` space-pad a single-digit day, as MRI does.
    eq(
        "Time.utc(2009, 2, 3, 1, 5, 7).strftime(\"%c|%v|%r\")",
        "\"Tue Feb  3 01:05:07 2009| 3-FEB-2009|01:05:07 AM\"",
    );
    // The ISO week-based year is NOT the calendar year at a year boundary:
    // 2010-01-01 belongs to week 53 of 2009, and 2007-12-31 to week 1 of 2008.
    eq("Time.utc(2010, 1, 1).strftime(\"%G-W%V\")", "\"2009-W53\"");
    eq(
        "Time.utc(2007, 12, 31).strftime(\"%G-W%V\")",
        "\"2008-W01\"",
    );
    // %U counts from the first Sunday, %W from the first Monday, so they differ
    // for a year starting mid-week.
    eq("Time.utc(2007, 12, 31).strftime(\"%U|%W\")", "\"52|53\"");
}

/// `Array.new` tries `to_ary` BEFORE `to_int`, so a single Array argument is a
/// copy request and not a bad size. Tightening the size argument to reject
/// non-integers had made `Array.new([1, 2])` raise where MRI answers a copy:
///   $ /opt/homebrew/opt/ruby/bin/ruby -e 'p Array.new([1, 2])'
///   [1, 2]
/// Found by the `typeerr` fuzz mode on its first run.
#[test]
fn array_new_copies_an_array_argument_but_still_rejects_a_bad_size() {
    eq("Array.new([])", "[]");
    eq("Array.new([1, 2])", "[1, 2]");
    eq("Array.new(3)", "[nil, nil, nil]");
    eq("Array.new(2, 0)", "[0, 0]");
    eq("Array.new(3) { |i| i }", "[0, 1, 2]");
    let msg =
        |src: &str| format!("begin; {src}; rescue TypeError => e; e.message; else; :no_raise; end");
    eq(
        &msg("Array.new(\"x\")"),
        "\"no implicit conversion of String into Integer\"",
    );
    eq(
        &msg("Array.new(nil)"),
        "\"no implicit conversion from nil to integer\"",
    );
}

/// Every `Kernel#Rational` rejection MRI makes, and the wording it makes it in.
/// The previous implementation converted through `as_bigint`, so it accepted
/// only Integers and answered ONE invented sentence — `can't convert to
/// Rational` — for every other argument, a phrasing MRI never prints. MRI uses
/// four different classes here, and only the String case names the value:
///   $ /opt/homebrew/opt/ruby/bin/ruby -e 'p Rational("3/4"); p Rational(1.5)'
///   (3/4)
///   (3/2)
///   $ /opt/homebrew/opt/ruby/bin/ruby -e 'Rational("x")'
///   -e:1:in 'Kernel#Rational': invalid value for convert(): "x" (ArgumentError)
///   $ /opt/homebrew/opt/ruby/bin/ruby -e 'Rational([])'
///   -e:1:in 'Kernel#Rational': can't convert Array into Rational (TypeError)
#[test]
fn kernel_rational_accepts_what_mri_accepts_and_refuses_in_mris_wording() {
    // Accepted forms: Integer, Float (exactly), Rational, and the string
    // grammar — including an exponent, which is exact rather than float-rounded.
    eq("Rational(3, 4)", "(3/4)");
    eq("Rational(3)", "(3/1)");
    eq("Rational(1.5)", "(3/2)");
    eq("Rational(1.5, 2)", "(3/4)");
    eq("Rational(3, 1.5)", "(2/1)");
    eq("Rational(4, -2)", "(-2/1)");
    eq("Rational(Rational(3, 4), Rational(1, 2))", "(3/2)");
    eq("Rational(Complex(3, 0))", "(3/1)");
    eq("Rational(2 ** 70, 3)", "(1180591620717411303424/3)");
    eq("Rational(\"3/4\")", "(3/4)");
    eq("Rational(\"2/4\")", "(1/2)");
    eq("Rational(\"-3/4\")", "(-3/4)");
    eq("Rational(\"  3/4  \")", "(3/4)");
    eq("Rational(\"1.5\")", "(3/2)");
    eq("Rational(\".5\")", "(1/2)");
    eq("Rational(\"5.\")", "(5/1)");
    eq("Rational(\"1_0\")", "(10/1)");
    eq("Rational(\"1e3\")", "(1000/1)");
    eq("Rational(\"1e-3\")", "(1/1000)");
    eq("Rational(\"3/4.5\")", "(2/3)");

    // Both halves of every rejection: a test that checked only the message
    // would pass with the wrong exception class, and one that checked only the
    // class would pass with an invented sentence.
    let caught = |src: &str| {
        format!(
            "begin; {src}; rescue Exception => e; [e.class.to_s, e.message]; else; :no_raise; end"
        )
    };
    eq(
        &caught("Rational(\"x\")"),
        "[\"ArgumentError\", \"invalid value for convert(): \\\"x\\\"\"]",
    );
    eq(
        &caught("Rational(\"3 / 4\")"),
        "[\"ArgumentError\", \"invalid value for convert(): \\\"3 / 4\\\"\"]",
    );
    // A denominator may be a decimal but may not carry a sign.
    eq(
        &caught("Rational(\"3/-4\")"),
        "[\"ArgumentError\", \"invalid value for convert(): \\\"3/-4\\\"\"]",
    );
    // An underscore is grouping only between digits.
    eq(
        &caught("Rational(\"1__0\")"),
        "[\"ArgumentError\", \"invalid value for convert(): \\\"1__0\\\"\"]",
    );
    eq(
        &caught("Rational(nil)"),
        "[\"TypeError\", \"can't convert nil into Rational\"]",
    );
    eq(
        &caught("Rational([])"),
        "[\"TypeError\", \"can't convert Array into Rational\"]",
    );
    eq(
        &caught("Rational(:a)"),
        "[\"TypeError\", \"can't convert Symbol into Rational\"]",
    );
    eq(
        &caught("Rational(3, 0)"),
        "[\"ZeroDivisionError\", \"divided by 0\"]",
    );
    eq(
        &caught("Rational(\"3/0\")"),
        "[\"ZeroDivisionError\", \"divided by 0\"]",
    );
    eq(
        &caught("Rational(1.0 / 0)"),
        "[\"FloatDomainError\", \"Infinity\"]",
    );
    eq(
        &caught("Rational(Float::NAN)"),
        "[\"FloatDomainError\", \"NaN\"]",
    );
    eq(
        &caught("Rational(Complex(3, 1))"),
        "[\"RangeError\", \"can't convert 3+1i into Rational\"]",
    );
}

/// A receiverless `Kernel` conversion had no argument-count check at all, so
/// `Rational()` indexed `args[0]` on an empty slice and PANICKED the
/// interpreter where MRI raises a rescuable ArgumentError:
///   $ /opt/homebrew/opt/ruby/bin/ruby -e 'Rational()'
///   -e:1:in 'Kernel#Rational': wrong number of arguments (given 0, expected 1..2) (ArgumentError)
/// `check_builtin_arity` could not cover these: it is keyed by the receiver's
/// builtin owner, and these calls have no receiver.
#[test]
fn receiverless_kernel_conversions_check_their_argument_count() {
    let caught = |src: &str| {
        format!(
            "begin; {src}; rescue Exception => e; [e.class.to_s, e.message]; else; :no_raise; end"
        )
    };
    for (src, expected) in [
        ("Rational()", "1..2"),
        ("Integer()", "1..2"),
        ("Float()", "1"),
        ("String()", "1"),
        ("Array()", "1"),
        ("Complex()", "1..2"),
    ] {
        eq(
            &caught(src),
            &format!(
                "[\"ArgumentError\", \"wrong number of arguments (given 0, expected {expected})\"]"
            ),
        );
    }
    eq(
        &caught("Integer(\"1\", 2, 3)"),
        "[\"ArgumentError\", \"wrong number of arguments (given 3, expected 1..2)\"]",
    );
    eq(
        &caught("Float(\"1\", 2)"),
        "[\"ArgumentError\", \"wrong number of arguments (given 2, expected 1)\"]",
    );
    // `exception: false` is a keyword, so it must not count as a positional —
    // and it turns each of these rejections into nil rather than a raise.
    eq("Integer(\"ff\", 16, exception: false)", "255");
    eq("Integer(\"x\", exception: false)", "nil");
    eq("Integer(nil, exception: false)", "nil");
    eq("Float(\"x\", exception: false)", "nil");
    eq("Rational(\"x\", exception: false)", "nil");
    eq("Rational(nil, exception: false)", "nil");
}

/// Ruby's whitespace is not Rust's whitespace, and the two disagree three
/// different ways. `String#strip` was `str::trim`, whose name matches but whose
/// character set is the Unicode `White_Space` property:
///   $ /opt/homebrew/opt/ruby/bin/ruby -e 'p "\u00a0x\u00a0".strip; p "\0x\0".strip'
///   " x "
///   "x"
/// Rust `trim` answered the opposite on both — it removed the NBSP MRI keeps and
/// kept the NUL MRI removes. The numeric scanners had a third variant: Rust's
/// `is_ascii_whitespace` omits the vertical tab, so `"\v12".to_i` read 0 where
/// MRI reads 12.
#[test]
fn the_strip_and_scan_character_sets_are_rubys_not_rusts() {
    // NUL is stripped; every non-ASCII space is kept.
    eq(r#""\0x\0".strip"#, r#""x""#);
    eq(r#""\0x".lstrip"#, r#""x""#);
    eq(r#""x\0".rstrip"#, r#""x""#);
    eq(r#""\0".strip"#, r#""""#);
    eq(r#""\u00a0x\u00a0".strip"#, "\"\u{a0}x\u{a0}\"");
    eq(r#""\u3000x\u3000".strip"#, "\"\u{3000}x\u{3000}\"");
    eq(r#""\u2028x".lstrip"#, r#""\u2028x""#);
    eq(r#""\u0085x".lstrip"#, r#""\u0085x""#);
    // The whole ASCII set, including the vertical tab, still goes.
    eq(r#""\0\t\n\v\f\r x \0".strip"#, r#""x""#);
    // `strip!` answers nil only when it changed nothing, so the set drives the
    // return value too, not just the content.
    eq(r#""\0x".strip!"#, r#""x""#);
    eq(r#""\u00a0x".strip!"#, "nil");
    // Awk-mode split is the same set: an NBSP is a FIELD, not a separator.
    eq(r#""\u00a0 a b".split(" ")"#, "[\"\u{a0}\", \"a\", \"b\"]");
    // The numeric scanners skip the vertical tab.
    eq(r#""\v12".to_i"#, "12");
    eq(r#""\v1.5".to_f"#, "1.5");
    eq(r#"Integer("\v12")"#, "12");
    eq(r#"Float("\v1.5")"#, "1.5");
    // …and skip nothing outside ASCII, so these are refused rather than read.
    let caught = |src: &str| {
        format!(
            "begin; {src}; rescue Exception => e; [e.class.to_s, e.message]; else; :no_raise; end"
        )
    };
    eq(
        &caught(r#"Integer("\u00a012")"#),
        "[\"ArgumentError\", \"invalid value for Integer(): \\\"\u{a0}12\\\"\"]",
    );
    eq(
        &caught(r#"Float("\u30001.5")"#),
        "[\"ArgumentError\", \"invalid value for Float(): \\\"\u{3000}1.5\\\"\"]",
    );
    eq(r#""\u00a03/4".to_r"#, "(0/1)");
    // A NUL is refused by Float() with its own sentence, before the value is
    // quoted back.
    eq(
        &caught(r#"Float("\0001.5")"#),
        "[\"ArgumentError\", \"string for Float contains null byte\"]",
    );
}

/// `inspect` escapes what MRI cannot print, and the conversion diagnostics quote
/// through the same function. Two bugs met here: the C1 controls and the line
/// and paragraph separators were emitted RAW, and `Integer()`/`Float()` quoted
/// their argument with Rust's `{:?}` — a Debug format that looks like inspect
/// and is not, spelling U+0085 as `\u{85}` where Ruby spells it `\u0085`.
///   $ /opt/homebrew/opt/ruby/bin/ruby -e 'p "\u0085"; Integer("\u008512")'
///   "\u0085"
///   -e:1:in 'Kernel#Integer': invalid value for Integer(): "\u008512" (ArgumentError)
#[test]
fn inspect_escapes_the_unprintables_and_the_diagnostics_use_it() {
    eq(r#""\u0080""#, r#""\u0080""#);
    eq(r#""\u0085""#, r#""\u0085""#);
    eq(r#""\u008a""#, r#""\u008A""#);
    eq(r#""\u009f""#, r#""\u009F""#);
    eq(r#""\u2028""#, r#""\u2028""#);
    eq(r#""\u2029""#, r#""\u2029""#);
    eq(r#""\x00""#, r#""\u0000""#);
    eq(r#""\x7f""#, r#""\u007F""#);
    // Assigned printable characters above ASCII are NOT escaped — an escape-
    // everything rule would pass the cases above and fail these.
    eq(r#""\u00a0""#, "\"\u{a0}\"");
    eq(r#""\u00ff""#, "\"\u{ff}\"");
    eq(r#""\u3000""#, "\"\u{3000}\"");
    eq(r#""\ufeff""#, "\"\u{feff}\"");
    // The diagnostic quotes with Ruby's spelling, not Rust's `\u{85}`.
    eq(
        "begin; Integer(\"\\u008512\"); rescue ArgumentError => e; e.message; end",
        r#""invalid value for Integer(): \"\\u008512\"""#,
    );
}

/// The `i64` boundary. Ruby's Integer is unbounded, so every one of these is an
/// ordinary expression MRI answers with a bignum:
///   $ /opt/homebrew/opt/ruby/bin/ruby -e 'p((-2**63).abs); p((-2**63) / -1)'
///   9223372036854775808
///   9223372036854775808
/// In Rust each was `i64` arithmetic, which does not answer at all — it PANICS,
/// killing the interpreter where MRI returns a number. Five distinct operations
/// crashed on the same value.
#[test]
fn integer_arithmetic_promotes_at_the_i64_boundary_instead_of_panicking() {
    eq("(-2**63).abs", "9223372036854775808");
    eq("(-2**63).magnitude", "9223372036854775808");
    eq("(-2**63).abs.class", "Integer");
    eq("(-2**63) / -1", "9223372036854775808");
    eq("(-2**63).divmod(-1)", "[9223372036854775808, 0]");
    eq("(-2**63) % -1", "0");
    eq("(-2**63).pred", "-9223372036854775809");
    eq("(-2**63) * -1", "9223372036854775808");
    eq("9223372036854775807.succ", "9223372036854775808");
    // The ordinary cases keep their exact previous answers, including the two
    // places Ruby and Rust disagree on sign: `/` floors and `%` takes the
    // divisor's sign, where Rust truncates and takes the dividend's.
    eq("-7 / 2", "-4");
    eq("7 / -2", "-4");
    eq("-7 % 3", "2");
    eq("7 % -3", "-2");
    eq("-7.divmod(2)", "[-4, 1]");
    eq("0 / -3", "0");
}

/// `div` and `remainder` were missing outright, and `remainder` is the exact
/// lookalike this sweep was looking for: it is the OTHER modulo, taking the sign
/// of the dividend — which is Rust's `%` and not Ruby's.
///   $ /opt/homebrew/opt/ruby/bin/ruby -e 'p(-7 % 3); p((-7).remainder(3))'
///   2
///   -1
#[test]
fn integer_div_and_remainder_are_the_two_different_modulos() {
    eq("7.div(2)", "3");
    eq("(-7).div(2)", "-4");
    eq("7.div(-2)", "-4");
    // `div` floors to an Integer whatever the operand types.
    eq("7.0.div(2)", "3");
    eq("7.div(2.0)", "3");
    eq("(2**70).div(3)", "393530540239137101141");
    eq("7.remainder(3)", "1");
    eq("(-7).remainder(3)", "-1");
    eq("7.remainder(-3)", "1");
    eq("7.0.remainder(3)", "1.0");
    eq("(-7.5).remainder(3)", "-1.5");
    let caught = |src: &str| {
        format!(
            "begin; {src}; rescue Exception => e; [e.class.to_s, e.message]; else; :no_raise; end"
        )
    };
    for src in [
        "7.div(0)",
        "7.0.div(0)",
        "7.remainder(0)",
        "7.0.remainder(0.0)",
    ] {
        eq(&caught(src), "[\"ZeroDivisionError\", \"divided by 0\"]");
    }
}

/// `Float#%` and `Float#divmod` by zero RAISE in Ruby; only `/` and `fdiv`
/// answer Infinity. Computing the modulo as `x - (x/y).floor()*y` gave IEEE's
/// answer instead — NaN, on a zero exit:
///   $ /opt/homebrew/opt/ruby/bin/ruby -e '1.0 % 0'
///   -e:1:in 'Float#%': divided by 0 (ZeroDivisionError)
#[test]
fn float_modulo_by_zero_raises_where_ieee_answers_nan() {
    let caught = |src: &str| {
        format!(
            "begin; {src}; rescue Exception => e; [e.class.to_s, e.message]; else; :no_raise; end"
        )
    };
    for src in [
        "1.0 % 0",
        "1.0 % 0.0",
        "1 % 0.0",
        "1.0.modulo(0)",
        "1.0.divmod(0)",
        "1.0.divmod(0.0)",
        "1.divmod(0.0)",
    ] {
        eq(&caught(src), "[\"ZeroDivisionError\", \"divided by 0\"]");
    }
    // Division still answers Infinity rather than raising, which is the whole
    // reason the modulo case was easy to miss.
    eq("1.0 / 0", "Infinity");
    eq("1.fdiv(0)", "Infinity");
    eq("(0.0 / 0.0).nan?", "true");
}

/// `Float#round`'s tie mode. Ruby's default is half-UP (away from zero) and it
/// also takes `half: :even` and `half: :down`, neither of which existed here —
/// the keyword was accepted and ignored, so every tie went away from zero:
///   $ /opt/homebrew/opt/ruby/bin/ruby -e 'p 2.5.round(half: :even); p 2.5.round(half: :down)'
///   2
///   2
#[test]
fn round_honours_the_half_keyword_on_exact_ties() {
    // Default: away from zero.
    eq("2.5.round", "3");
    eq("(-2.5).round", "-3");
    eq("2.5.round(half: :up)", "3");
    // To even.
    eq("0.5.round(half: :even)", "0");
    eq("1.5.round(half: :even)", "2");
    eq("2.5.round(half: :even)", "2");
    eq("3.5.round(half: :even)", "4");
    eq("(-2.5).round(half: :even)", "-2");
    eq("(-3.5).round(half: :even)", "-4");
    // Toward zero.
    eq("2.5.round(half: :down)", "2");
    eq("(-2.5).round(half: :down)", "-2");
    eq("3.5.round(half: :down)", "3");
    // A value that is NOT an exact tie ignores the mode entirely — a test using
    // only ties would pass on an implementation that always rounded to even.
    eq("2.675.round(half: :even)", "3");
    eq("2.675.round(half: :down)", "3");
    eq("0.15.round(half: :up)", "0");
    // Integer#round(-n, half:) goes through the exact-integer path.
    eq("1250.round(-2, half: :even)", "1200");
    eq("1350.round(-2, half: :even)", "1400");
    eq("(-1250).round(-2, half: :even)", "-1200");
    eq("250.round(-2, half: :even)", "200");
    eq("150.round(-2, half: :even)", "200");
    eq("1250.round(-2, half: :down)", "1200");
    eq("(-1250).round(-2, half: :down)", "-1200");
    eq("1250.round(-2)", "1300");
    eq("(-1250).round(-2)", "-1300");
    // Digits after the point.
    eq("0.125.round(2, half: :even)", "0.12");
    eq("0.125.round(2, half: :up)", "0.13");
    eq("0.125.round(2, half: :down)", "0.12");
    eq("0.135.round(2, half: :down)", "0.13");
    let caught = |src: &str| {
        format!(
            "begin; {src}; rescue Exception => e; [e.class.to_s, e.message]; else; :no_raise; end"
        )
    };
    eq(
        &caught("2.5.round(half: :bogus)"),
        "[\"ArgumentError\", \"invalid rounding mode: bogus\"]",
    );
    // `half:` belongs to `round` alone: the others take the Hash as `ndigits`
    // and fail converting it, which is what MRI does with it.
    eq(
        &caught("2.5.floor(half: :even)"),
        "[\"TypeError\", \"no implicit conversion of Hash into Integer\"]",
    );
    eq("2.5.floor(1)", "2.5");
    eq("2.5.floor(1.0)", "2.5");
}

/// An ordering operator that cannot rank its operands is not a missing method.
/// `Integer#<` exists, it asked `<=>`, and `<=>` answered nil — MRI reports that
/// as a comparison failure naming both sides. The arithmetic half of the same
/// fallthrough already did this; the ordering half claimed the method was
/// undefined:
///   $ /opt/homebrew/opt/ruby/bin/ruby -e '1 < "a"'
///   -e:1:in 'Integer#<': comparison of Integer with String failed (ArgumentError)
#[test]
fn a_failed_ordering_is_a_comparison_error_not_a_missing_method() {
    let caught = |src: &str| {
        format!(
            "begin; {src}; rescue Exception => e; [e.class.to_s, e.message]; else; :no_raise; end"
        )
    };
    for op in ["<", ">", "<=", ">="] {
        eq(
            &caught(&format!("1 {op} \"a\"")),
            "[\"ArgumentError\", \"comparison of Integer with String failed\"]",
        );
    }
    eq(
        &caught("1.0 < \"a\""),
        "[\"ArgumentError\", \"comparison of Float with String failed\"]",
    );
    // The right-hand side is named by INSPECT when it is a Float or a special
    // constant and by CLASS otherwise, so these two disagree on purpose.
    eq(
        &caught("1 >= nil"),
        "[\"ArgumentError\", \"comparison of Integer with nil failed\"]",
    );
    eq(
        &caught("\"a\" < 1"),
        "[\"ArgumentError\", \"comparison of String with 1 failed\"]",
    );
    // A receiver that genuinely has no `<` still reports a missing method — a
    // blanket comparison error would pass the cases above and fail this one.
    eq(
        &caught("[1] < [2]"),
        "[\"NoMethodError\", \"undefined method '<' for an instance of Array\"]",
    );
}

/// Collection SEARCHES use MRI's `rb_equal`, which answers true for two operands
/// that are the same value before it ever asks `==`. A NaN is not `==` itself
/// but it IS itself, so:
///   $ /opt/homebrew/opt/ruby/bin/ruby -e 'p [Float::NAN].include?(Float::NAN); p Float::NAN == Float::NAN'
///   true
///   false
#[test]
fn collection_searches_find_a_nan_that_is_not_equal_to_itself() {
    eq("[Float::NAN].include?(Float::NAN)", "true");
    eq("[Float::NAN].index(Float::NAN)", "0");
    eq("[Float::NAN].rindex(Float::NAN)", "0");
    eq("[Float::NAN].count(Float::NAN)", "1");
    eq("[Float::NAN] == [Float::NAN]", "true");
    // `==` itself is unchanged — the identity short-circuit belongs to the
    // search, not to the operator.
    eq("Float::NAN == Float::NAN", "false");
    eq("Float::NAN != Float::NAN", "true");
    eq("Float::NAN < 1.0", "false");
    eq("(Float::NAN <=> 1.0).inspect", "\"nil\"");
    // A DIFFERENT NaN bit pattern is still not found by `==`, and equal values
    // that are not identical are still found — so this is not "always true".
    eq("[1.0].include?(1.0)", "true");
    eq("[1.0].include?(2.0)", "false");
    eq("[0.0].include?(-0.0)", "true");
    eq("[1] == [1.0]", "true");
}

/// A size argument MRI REFUSES, clamped instead of checked. `to_int(n)?.max(0)`
/// reads as defensive and is not: it accepts an argument the reference rejects,
/// so a negative size answered an empty collection where MRI raises. Eleven
/// call sites shared the shape, and MRI uses SIX different sentences across
/// them — a single "negative argument" everywhere would be wrong five ways:
///   $ /opt/homebrew/opt/ruby/bin/ruby -e '[1,2,3].take(-1)'
///   -e:1:in 'Array#take': attempt to take negative size (ArgumentError)
#[test]
fn a_negative_size_is_refused_and_not_clamped_to_zero() {
    let caught = |src: &str| {
        format!(
            "begin; {src}; rescue Exception => e; [e.class.to_s, e.message]; else; :no_raise; end"
        )
    };
    for (src, msg) in [
        ("[1,2,3].first(-1)", "negative array size"),
        ("[1,2,3].last(-1)", "negative array size"),
        ("[].first(-1)", "negative array size"),
        ("\"abc\".chars.first(-1)", "negative array size"),
        ("Array.new(-1)", "negative array size"),
        ("[1,2,3].take(-1)", "attempt to take negative size"),
        ("[1,2,3].drop(-1)", "attempt to drop negative size"),
        ("[1,2,3].each_slice(0).to_a", "invalid slice size"),
        ("[1,2,3].each_slice(-1).to_a", "invalid slice size"),
        ("[1,2,3].each_cons(0).to_a", "invalid size"),
        ("[1,2,3].each_cons(-1).to_a", "invalid size"),
        ("[1,2,3].min(-1)", "negative size (-1)"),
        ("[1,2,3].max(-1)", "negative size (-1)"),
        ("\"x\" * -1", "negative argument"),
        ("[1] * -1", "negative argument"),
    ] {
        eq(&caught(src), &format!("[\"ArgumentError\", {msg:?}]"));
    }
    // The valid side is unchanged — a test of only the rejections would pass on
    // an implementation that refused every size.
    eq("[1,2,3].first(2)", "[1, 2]");
    eq("[1,2,3].last(2)", "[2, 3]");
    eq("[1,2,3].first(0)", "[]");
    eq("[1,2,3].take(0)", "[]");
    eq("[1,2,3].drop(0)", "[1, 2, 3]");
    eq("[1,2,3].each_slice(2).to_a", "[[1, 2], [3]]");
    eq("[1,2,3].each_cons(2).to_a", "[[1, 2], [2, 3]]");
    eq("[1,2,3].min(2)", "[1, 2]");
    eq("\"x\" * 3", "\"xxx\"");
    eq("[1] * 2", "[1, 1]");
    eq("Array.new(2)", "[nil, nil]");
    // A `break` out of a summing block is not a summand: it carries the call's
    // value out, and adding the absent one reported a type error for a sum that
    // was not happening.
    eq("[1,2,3].sum { break 5 }", "5");
}

/// Operand TYPE checks that were absent, so each answered a plausible wrong
/// value instead of raising: `[1,2,3].values_at("a")` read the String as index
/// 0 and returned `[1]`, `[1,2].zip(1)` padded with nil, `[1,2].sum("")` added
/// through `as_f` and answered 3.0, `[1].to_h` silently dropped the element.
#[test]
fn an_operand_of_the_wrong_type_raises_instead_of_answering() {
    let caught = |src: &str| {
        format!(
            "begin; {src}; rescue Exception => e; [e.class.to_s, e.message]; else; :no_raise; end"
        )
    };
    eq(
        &caught("[1,2,3].values_at(\"a\")"),
        "[\"TypeError\", \"no implicit conversion of String into Integer\"]",
    );
    eq(
        &caught("[1,2].zip(1)"),
        "[\"TypeError\", \"wrong argument type Integer (must respond to :each)\"]",
    );
    eq(
        &caught("[1,2].sum(\"\")"),
        "[\"TypeError\", \"no implicit conversion of Integer into String\"]",
    );
    eq(
        &caught("[1].to_h"),
        "[\"TypeError\", \"wrong element type Integer at 0 (expected array)\"]",
    );
    eq(
        &caught("[[1,2],[3,4,5]].to_h"),
        "[\"ArgumentError\", \"wrong array length at 1 (expected 2, was 3)\"]",
    );
    eq(
        &caught("Hash[[1,2]]"),
        "[\"ArgumentError\", \"wrong element type Integer at 0 (expected array)\"]",
    );
    eq(
        &caught("Hash[1,2,3]"),
        "[\"ArgumentError\", \"odd number of arguments for Hash\"]",
    );
    eq(
        &caught("String.new(1)"),
        "[\"TypeError\", \"no implicit conversion of Integer into String\"]",
    );
    eq(
        &caught("Struct.new(:a).new(1, 2)"),
        "[\"ArgumentError\", \"struct size differs\"]",
    );
    // The accepting side of each, so none of these is "always raises".
    eq("[1,2,3].values_at(0, 2)", "[1, 3]");
    eq("[1,2].zip([3,4])", "[[1, 3], [2, 4]]");
    eq("[1,2].sum", "3");
    eq("[\"a\",\"b\"].sum(\"\")", "\"ab\"");
    eq("[[1,2]].to_h", "{1 => 2}");
    eq("Hash[[[1,2],[3,4]]]", "{1 => 2, 3 => 4}");
    eq("Hash[1,2]", "{1 => 2}");
    eq("String.new(\"x\")", "\"x\"");
    eq("String.new", "\"\"");
    eq("Struct.new(:a, :b).new(1).to_a", "[1, nil]");
}

/// `Integer#chr` is a BYTE, so only 0..255 is in range; the implementation cast
/// through `as u8`, which WRAPS. `256.chr` answered "\u0000" and `-1.chr`
/// answered a character, both of which MRI refuses:
///   $ /opt/homebrew/opt/ruby/bin/ruby -e '256.chr'
///   -e:1:in 'Integer#chr': 256 out of char range (RangeError)
///
/// The Math functions had the mirror-image problem: an argument outside the
/// domain produced IEEE's NaN on a zero exit, where MRI raises.
#[test]
fn out_of_domain_arguments_raise_rather_than_wrapping_or_answering_nan() {
    let caught = |src: &str| {
        format!(
            "begin; {src}; rescue Exception => e; [e.class.to_s, e.message]; else; :no_raise; end"
        )
    };
    eq(
        &caught("256.chr"),
        "[\"RangeError\", \"256 out of char range\"]",
    );
    eq(
        &caught("-1.chr"),
        "[\"RangeError\", \"-1 out of char range\"]",
    );
    eq("65.chr", "\"A\"");
    // `Integer#chr` is a BYTE, so MRI tags it US-ASCII (0..127) or ASCII-8BIT,
    // and a non-UTF-8 string inspects by byte: `/opt/homebrew/opt/ruby/bin/ruby
    // -e "p 0.chr"` prints `"\\x00"`, not the `\\u0000` codepoint form.
    eq("0.chr", "\"\\x00\"");
    for (src, fname) in [
        ("Math.sqrt(-1)", "sqrt"),
        ("Math.log(-1)", "log"),
        ("Math.acos(2)", "acos"),
        ("Math.asin(2)", "asin"),
    ] {
        eq(
            &caught(src),
            &format!("[\"Math::DomainError\", \"Numerical argument is out of domain - {fname}\"]"),
        );
    }
    // In-domain calls still answer, and an argument that is ITSELF a NaN
    // propagates rather than being reported as out of domain.
    eq("Math.sqrt(9)", "3.0");
    eq("Math.log(1)", "0.0");
    eq("Math.acos(1)", "0.0");
    eq("Math.sqrt(Float::NAN).nan?", "true");
    // `Integer.sqrt` did not exist; it shares the domain rule, and MRI quotes
    // the internal name in its message.
    eq("Integer.sqrt(9)", "3");
    eq("Integer.sqrt(0)", "0");
    eq("Integer.sqrt(15)", "3");
    eq(
        &caught("Integer.sqrt(-1)"),
        "[\"Math::DomainError\", \"Numerical argument is out of domain - \\\"isqrt\\\"\"]",
    );
}

/// A container that reaches ITSELF has no finite rendering, no flat form, and
/// no terminating structural walk. Every one of these operations recursed until
/// the native stack overflowed and the process ABORTED (`fatal runtime error:
/// stack overflow`, rc=134) — an abort, unlike an exception, is invisible to
/// `rescue`, so no Ruby program could defend against it.
///
/// Every value below is a recorded run of ruby 4.0.6 at
/// /opt/homebrew/opt/ruby/bin/ruby, e.g.
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'a=[1];a<<a;p a'
/// [1, [...]]
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'a=[1];a<<a;a.join(",")'
/// -e:1:in 'Array#join': recursive array join (ArgumentError)
/// ```
#[test]
fn a_container_that_holds_itself_answers_instead_of_aborting() {
    // Rendering elides the re-entry rather than recursing.
    eq("a=[1];a<<a;a.inspect", "\"[1, [...]]\"");
    eq("a=[1];a<<a;a.to_s", "\"[1, [...]]\"");
    eq("h={};h[:a]=h;h.inspect", "\"{a: {...}}\"");
    eq(
        "require 'set';s=Set.new;s<<s;s.inspect",
        "\"Set[Set[...]]\"",
    );
    eq(
        "S=Struct.new(:a);x=S.new(nil);x.a=x;x.inspect",
        "\"#<struct S a=#<struct S:...>>\"",
    );
    // A cycle one level down, and a two-object cycle.
    eq("n=[1];n<<[n];n.inspect", "\"[1, [[...]]]\"");
    eq("x=[];y=[x];x<<y;x.inspect", "\"[[[...]]]\"");
    // The marker is for RE-ENTRY, not for repetition: the same array twice in a
    // list renders twice, because the first render pops before the second.
    eq("x=[1];[x,x].inspect", "\"[[1], [1]]\"");

    // Structural walks terminate and answer.
    eq("a=[1];a<<a;a.hash.class", "Integer");
    eq("h={};h[:a]=h;h.hash.class", "Integer");
    eq("a=[1];a<<a;a == a.dup", "true");
    eq("a=[1];a<<a;a.eql?(a)", "true");
    eq("a=[1];a<<a;b=[1];b<<b;a == b", "true");
    eq("a=[1];a<<a;b=[2];b<<b;a == b", "false");
    eq("a=[1];a<<a;[a,a].uniq.size", "1");
    eq("a=[1];a<<a;h={};h[a]=1;h.size", "1");

    // The two operations MRI refuses outright.
    raises(
        "a=[1];a<<a;a.join(\",\")",
        "ArgumentError",
        "recursive array join",
    );
    raises(
        "a=[1];a<<a;a.flatten",
        "ArgumentError",
        "tried to flatten recursive array",
    );
    raises(
        "a=[1];a<<a;a.flatten!",
        "ArgumentError",
        "tried to flatten recursive array",
    );
    // A BOUNDED flatten cannot fail to terminate, so MRI does not guard it: it
    // walks the cycle exactly as many times as asked, however deep.
    eq("a=[1];a<<a;a.flatten(0).size", "2");
    eq("a=[1];a<<a;a.flatten(1)", "[1, 1, [1, [...]]]");
    eq("a=[1];a<<a;a.flatten(3).size", "5");
    eq("a=[1];a<<a;a.flatten(100).size", "102");
}

/// `Array#join` joins a nested Array RECURSIVELY with the same separator; it
/// does not stringify it. Pinned from ruby 4.0.6:
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p [1, [2, [3]]].join("-")'
/// "1-2-3"
/// ```
#[test]
fn join_flattens_nested_arrays_with_the_same_separator() {
    eq("[[1,2],[3]].join(\",\")", "\"1,2,3\"");
    eq("[1,[2,[3]]].join(\"-\")", "\"1-2-3\"");
    eq("[1,nil,2].join(\",\")", "\"1,,2\"");
    eq("[].join(\",\")", "\"\"");
    eq("[[]].join(\",\")", "\"\"");
    eq("[1,[]].join(\",\")", "\"1,\"");
}

/// A radix outside 2..=36 reached `num-bigint`'s `to_str_radix`, which PANICS
/// ("The radix must be within 2...36"); the fixnum path silently answered base
/// 10 instead. MRI refuses both, and distinguishes an out-of-range radix from
/// one that does not fit a C `int`:
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e '255.to_s(37)'
/// -e:1:in 'Integer#to_s': invalid radix 37 (ArgumentError)
/// $ /opt/homebrew/opt/ruby/bin/ruby -e '1.to_s(2**40)'
/// -e:1:in 'Integer#to_s': integer 1099511627776 too big to convert to 'int' (RangeError)
/// ```
#[test]
fn an_out_of_range_radix_is_refused_not_panicked_on() {
    for base in ["1", "0", "-3", "37", "99"] {
        raises(
            &format!("255.to_s({base})"),
            "ArgumentError",
            &format!("invalid radix {base}"),
        );
        raises(
            &format!("(10**30).to_s({base})"),
            "ArgumentError",
            &format!("invalid radix {base}"),
        );
    }
    raises(
        "1.to_s(2**40)",
        "RangeError",
        "integer 1099511627776 too big to convert to 'int'",
    );
    // The radices Ruby does render still render, at both integer widths.
    eq("255.to_s(16)", "\"ff\"");
    eq("255.to_s(2)", "\"11111111\"");
    eq("255.to_s(36)", "\"73\"");
    eq("(10**30).to_s(16)", "\"c9f2c9cd04674edea40000000\"");
    eq("255.to_s", "\"255\"");
}

/// Rust's formatter panics ("Formatting argument out of range") for a precision
/// above `u16::MAX`, and a panic is not a Ruby error. MRI has no such ceiling:
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p sprintf("%.70000f", 1.5).size'
/// 70002
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p sprintf("%.70000e", 1.5).size'
/// 70006
/// ```
#[test]
fn a_precision_past_rusts_formatter_ceiling_still_formats() {
    eq("sprintf(\"%.70000f\", 1.5).size", "70002");
    eq("sprintf(\"%.70000e\", 1.5).size", "70006");
    eq("sprintf(\"%.70000g\", 1.5).size", "3");
    // Exactly at and either side of the ceiling.
    eq("sprintf(\"%.65535f\", 1.0).size", "65537");
    eq("sprintf(\"%.65536f\", 1.0).size", "65538");
    // Everything past the value's exact decimal expansion is zero padding, so
    // the tail the padding produces is the tail MRI produces.
    eq(
        "sprintf(\"%.70000f\", 1.5).end_with?(\"0\" * 60000)",
        "true",
    );
    eq("sprintf(\"%.70000f\", 1.5).start_with?(\"1.5\")", "true");
    // The ordinary precisions are unchanged.
    eq("sprintf(\"%.3f\", 1.5)", "\"1.500\"");
    eq("sprintf(\"%.2e\", 1234.5)", "\"1.23e+03\"");
}

/// An exception's SHAPE, not its wording. A right message under an object that
/// answers no `#key`, `#errno`, `#receiver` or `#result` is a divergence a
/// message audit cannot see: those readers are how a `rescue` body branches.
///
/// Pinned from ruby 4.0.6 at /opt/homebrew/opt/ruby/bin/ruby:
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'begin; {a: 1}.fetch(:k); rescue => e; p [e.key, e.receiver]; end'
/// [:k, {a: 1}]
/// ```
#[test]
fn an_exception_carries_the_structured_fields_mri_puts_on_it() {
    let after = |src: &str, read: &str| format!("begin; {src}; rescue => e; {read}; end");

    // KeyError names the key it missed AND the collection it missed in.
    eq(
        &after("{a: 1}.fetch(:k)", "[e.class.to_s, e.key, e.receiver]"),
        "[\"KeyError\", :k, {a: 1}]",
    );
    eq(&after("{}.fetch(:k)", "e.key"), ":k");
    eq(
        &after("{a: 1}.fetch_values(:a, :k)", "[e.key, e.receiver]"),
        "[:k, {a: 1}]",
    );

    // StopIteration#result is what the underlying `each` answered.
    eq(&after("e2=[1].each; e2.next; e2.next", "e.result"), "[1]");
    eq(
        &after("e2=[].each; e2.next", "[e.class.to_s, e.result]"),
        "[\"StopIteration\", []]",
    );

    // FrozenError names the object that could not be modified.
    eq(
        &after("[1].freeze << 2", "[e.class.to_s, e.receiver]"),
        "[\"FrozenError\", [1]]",
    );
    eq(&after("\"a\".freeze << \"b\"", "e.receiver"), "\"a\"");
    eq(
        &after("h={a: 1}.freeze; h.delete(:a)", "e.receiver"),
        "{a: 1}",
    );
    eq(
        &after(
            "Object.new.freeze.instance_variable_set(:@a, 1)",
            "e.class.to_s",
        ),
        "\"FrozenError\"",
    );

    // LoadError names the path it could not load. It is caught by NAME, not by
    // a bare `rescue`: LoadError descends from ScriptError, not StandardError,
    // in rubylang exactly as in MRI.
    eq(
        "begin; require 'no_such_lib_xyz'; rescue LoadError => e; [e.class.to_s, e.path]; end",
        "[\"LoadError\", \"no_such_lib_xyz\"]",
    );
    eq(
        "begin; (begin; require 'no_such_lib_xyz'; rescue => e; :bare_caught_it; end); rescue LoadError; :fell_through_bare_rescue; end",
        ":fell_through_bare_rescue",
    );

    // LocalJumpError names why the jump had nowhere to go. (`proc { break }.call`
    // is the other shape MRI raises for; rubylang still swallows that one — see
    // BUGS.md — so the reader is pinned on the shape that does raise.)
    eq(
        &after("def m; yield; end; m", "[e.class.to_s, e.reason]"),
        "[\"LocalJumpError\", :noreason]",
    );

    // NoMethodError#args is an Array, never nil, so a caller can splat it.
    eq(
        &after("1.nope", "[e.class.to_s, e.name, e.args]"),
        "[\"NoMethodError\", :nope, []]",
    );

    // NameError#name is nil — not an empty Symbol — when the raise carried none.
    eq(&after("raise NameError, \"x\"", "e.name"), "nil");
}

/// `Exception#inspect` is the class WRAPPING the message, not the message. `p e`
/// in a rescue body printed a bare sentence with no indication of what was
/// raised.
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p RuntimeError.new("x")'
/// #<RuntimeError: x>
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p ArgumentError.new("")'
/// ArgumentError
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p RuntimeError.new("a\nb").inspect'
/// "#<RuntimeError:\"a\\nb\">"
/// ```
#[test]
fn exception_inspect_names_the_class_not_only_the_message() {
    eq("RuntimeError.new(\"x\").inspect", "\"#<RuntimeError: x>\"");
    eq(
        "ArgumentError.new(\"m\").inspect",
        "\"#<ArgumentError: m>\"",
    );
    // An empty message degrades to the bare class name.
    eq("ArgumentError.new(\"\").inspect", "\"ArgumentError\"");
    // A multi-line message is inspected and loses the space, so the form stays
    // on one line.
    eq(
        "RuntimeError.new(\"a\\nb\").inspect",
        "\"#<RuntimeError:\\\"a\\\\nb\\\">\"",
    );
    // `#message` and `#to_s` are unchanged — only `#inspect` wraps.
    eq(
        "e = RuntimeError.new(\"x\"); [e.message, e.to_s, e.inspect]",
        "[\"x\", \"x\", \"#<RuntimeError: x>\"]",
    );
    eq(
        "begin; Integer(\"z\"); rescue => e; e.inspect; end",
        "\"#<ArgumentError: invalid value for Integer(): \\\"z\\\">\"",
    );
    eq(
        "begin; 1.nope; rescue => e; e.inspect; end",
        "\"#<NoMethodError: undefined method 'nope' for an instance of Integer>\"",
    );
}

/// A filesystem failure raises the SPECIFIC `Errno::*` class, under
/// `SystemCallError`, carrying its `errno`. It used to raise one flat
/// `SystemCallError` with no number, so `rescue Errno::ENOENT` — the ordinary
/// way to tell "missing" from "denied" — never matched.
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'begin; File.read("/nope/xyz"); rescue => e; p [e.class, e.class.superclass, e.errno]; end'
/// [Errno::ENOENT, SystemCallError, 2]
/// ```
///
/// The errno NUMBERS come from `libc` at compile time, never from a literal:
/// `ENOTEMPTY` is 66 on macOS and 39 on Linux, so a hardcoded table would name
/// the wrong class on one of the two platforms rubylang targets.
#[test]
fn a_filesystem_failure_raises_its_specific_errno_class() {
    let after = |src: &str, read: &str| format!("begin; {src}; rescue => e; {read}; end");

    eq(
        &after("File.read(\"/nope/xyz\")", "[e.class.to_s, e.errno]"),
        "[\"Errno::ENOENT\", 2]",
    );
    eq(
        &after(
            "File.read(\"/nope/xyz\")",
            "e.class.ancestors[0, 4].map(&:to_s)",
        ),
        "[\"Errno::ENOENT\", \"SystemCallError\", \"StandardError\", \"Exception\"]",
    );
    eq(
        &after("Dir.mkdir(\"/nope/xyz/abc\")", "e.class.to_s"),
        "\"Errno::ENOENT\"",
    );

    // The class is REACHABLE by name, which is the point: each of these rescue
    // clauses has to match (or not) on its own.
    eq(
        "begin; File.read(\"/nope/xyz\"); rescue Errno::EACCES; :wrong; rescue Errno::ENOENT; :right; end",
        ":right",
    );
    eq(
        "begin; File.read(\"/nope/xyz\"); rescue SystemCallError => e; e.class.to_s; end",
        "\"Errno::ENOENT\"",
    );
    // And a bare `rescue` still catches it, because SystemCallError is a
    // StandardError.
    eq(
        &after("File.read(\"/nope/xyz\")", ":caught_by_bare_rescue"),
        ":caught_by_bare_rescue",
    );

    // The constants resolve as values, not as a method call on nil.
    eq("Errno::ENOENT.to_s", "\"Errno::ENOENT\"");
    eq("Errno::ENOENT.superclass.to_s", "\"SystemCallError\"");
    eq("defined?(Errno::ENOENT)", "\"constant\"");
    eq("Errno.to_s", "\"Errno\"");
}

/// `%f`/`%e`/`%g` round the way MRI's `dtoa` does, which is NOT the
/// exactly-correct rounding a libc `printf` performs. Up to `Quick_max` (14)
/// digits `dtoa` takes a floating-point shortcut whose tie-break is
/// half-to-even over the digits that shortcut produced; past it the exact
/// big-integer path runs. Both regimes are observable, and they disagree with
/// each other AND with libc in both directions.
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'printf("%.2f %.2f %.1f\n", 2.345, 2.675, 0.35)'
/// 2.34 2.68 0.4
/// $ printf '%.2f %.2f %.1f\n' 2.345 2.675 0.35     # libc: exact-value rounding
/// 2.35 2.67 0.3
/// ```
#[test]
fn float_formatting_rounds_like_dtoa_not_like_libc() {
    // Exact ties in the SHORTEST digits, resolved half-to-even. `2345` keeps the
    // even `4`; `2675` rounds the odd `7` up. Rounding the exact expansions
    // (2.34500000000000019…, 2.67499999999999982…) would answer the other way
    // for both, so a wrong implementation cannot pass these by accident.
    eq(r#""%.2f" % 2.345"#, r#""2.34""#);
    eq(r#""%.2f" % 2.675"#, r#""2.68""#);
    eq(r#""%.1f" % 0.35"#, r#""0.4""#);
    eq(r#""%.2f" % 1.005"#, r#""1.00""#);
    eq(r#""%.2f" % 8.835"#, r#""8.84""#);
    eq(r#""%.2e" % 2.345"#, r#""2.34e+00""#);

    // Past 14 digits the exact path takes over, so ONE more requested digit
    // flips the answer for the same value:
    //
    // ```console
    // $ /opt/homebrew/opt/ruby/bin/ruby -e 'v = 0.8730584682565505; printf("%.14f %.15f\n", v, v)'
    // 0.87305846825655 0.873058468256551
    // ```
    eq(r#""%.14f" % 0.8730584682565505"#, r#""0.87305846825655""#);
    eq(r#""%.15f" % 0.8730584682565505"#, r#""0.873058468256551""#);
    // Exact digits well past the shortest form, which a shortest-digits-only
    // implementation pads with zeros instead.
    eq(r#""%.20f" % 0.1"#, r#""0.10000000000000000555""#);
    eq(r#""%.17g" % 0.1"#, r#""0.10000000000000001""#);

    // The floating-point shortcut is not merely an optimization: its
    // accumulated error carries a digit the exact value would not.
    //
    // ```console
    // $ /opt/homebrew/opt/ruby/bin/ruby -e 'printf("%.8f\n", 647003.6098933348)'
    // 647003.60989334
    // $ printf '%.8f\n' 647003.6098933348   # exact value is 647003.60989333479…
    // 647003.60989333
    // ```
    eq(r#""%.8f" % 647003.6098933348"#, r#""647003.60989334""#);
    // And when it gives up near a tie it leaves `half` set, which suppresses the
    // exact path's increment on an even last digit even though the remainder is
    // strictly above half (exact: 8.0611754944772535306…e42).
    eq(
        r#""%.13e" % 8.061175494477254e42"#,
        r#""8.0611754944772e+42""#,
    );

    // `%g` shows exactly the digits `dtoa` returned — MRI sets no `ALT` flag for
    // it, so trailing zeros vanish because `dtoa` suppressed them, and the
    // round-off exit that does NOT suppress them leaves one visible.
    eq(
        r#""%.14G" % 8.511594981705056e17"#,
        r#""8.5115949817050E+17""#,
    );
    eq(r#""%.10g" % 1.5"#, r#""1.5""#);
    // `dtoa`'s exact "small integer" exit likewise never trims, and never
    // consults `half`.
    eq(r#""%.9G" % 5531451705.0"#, r#""5.53145170E+09""#);

    // A wide value keeps every digit: `%f` on an Integer or Rational is computed
    // in exact integer arithmetic and never round-trips through a double, while
    // the same magnitude AS a Float shows what the double actually holds.
    eq(
        r#""%f" % 98335312630379694749"#,
        r#""98335312630379694749.000000""#,
    );
    eq(
        r#""%f" % 98335312630379694749.0"#,
        r#""98335312630379692032.000000""#,
    );
    eq(r#""%.3f" % (2**70)"#, r#""1180591620717411303424.000""#);
    eq(r#""%f" % Rational(1, 3)"#, r#""0.333333""#);
    // `#` never applies on that exact path, so an Integer gains no trailing dot
    // where a Float does.
    eq(r#""%#.0f" % 122"#, r#""122""#);
    eq(r#""%#.0f" % 122.5"#, r#""122.""#);
}

/// Integer conversions accept an Integer of ANY width. Reading the operand as
/// an `i64` silently formatted every promoted Integer as `0`.
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p "%x" % (2**70), "%d" % (2**70)'
/// "400000000000000000"
/// "1180591620717411303424"
/// ```
#[test]
fn sprintf_integer_conversions_span_promoted_integers() {
    eq(r#""%d" % (2**70)"#, r#""1180591620717411303424""#);
    eq(r#""%d" % (-2**70)"#, r#""-1180591620717411303424""#);
    eq(r#""%x" % (2**70)"#, r#""400000000000000000""#);
    eq(r#""%X" % (2**70)"#, r#""400000000000000000""#);
    eq(r#""%o" % (2**70)"#, r#""200000000000000000000000""#);
    eq(r#""%#x" % (2**70)"#, r#""0x400000000000000000""#);
    eq(r#""%+d" % (2**70)"#, r#""+1180591620717411303424""#);
    eq(
        r#""%.30d" % (2**70)"#,
        r#""000000001180591620717411303424""#,
    );
    // Two's-complement `..` notation for a negative one, which needs the same
    // arbitrary-width digits.
    eq(r#""%x" % (-2**70)"#, r#""..fc00000000000000000""#);
    eq(
        r#""%b" % (-2**70)"#,
        r#""..10000000000000000000000000000000000000000000000000000000000000000000000""#,
    );
    // Precision counts the `..` marker as two of its own places.
    eq(r#""%.11x" % -137"#, r#""..fffffff77""#);
    eq(r#""%.5x" % -255"#, r#""..f01""#);
    eq(r#""%.10b" % -5"#, r#""..11111011""#);
    // Octal's `#` is a leading digit rather than a prefix, so it survives a zero
    // value that suppresses `0x`/`0b`.
    eq(r#""%#.0o" % 0"#, r#""0""#);
    eq(r#""%.0o" % 0"#, r#""""#);
    eq(r#""%#.0x" % 0"#, r#""""#);
}

/// Every way a format string can fail to match its operands RAISES. Each of
/// these used to substitute a `0` or an empty string, which is the worst
/// possible outcome: the format string is wrong and the program keeps running.
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e '"%s %s" % ["a"]'
/// -e:1:in 'String#%': too few arguments (ArgumentError)
/// ```
#[test]
fn sprintf_rejects_operands_it_cannot_convert() {
    // Operand conversion goes through `rb_Integer`/`rb_Float`, so a String is
    // PARSED (radix prefixes and `_` separators included) and only an
    // unparseable one raises.
    eq(r#""%d" % "0x1f""#, r#""31""#);
    eq(r#""%d" % "1_0""#, r#""10""#);
    eq(r#""%x" % "12""#, r#""c""#);
    raises(
        r#""%d" % "x""#,
        "ArgumentError",
        "invalid value for Integer(): \"x\"",
    );
    raises(
        r#""%f" % "x""#,
        "ArgumentError",
        "invalid value for Float(): \"x\"",
    );
    raises(
        r#""%d" % nil"#,
        "TypeError",
        "can't convert nil into Integer",
    );
    raises(
        r#""%d" % :sym"#,
        "TypeError",
        "can't convert Symbol into Integer",
    );
    raises(r#""%f" % nil"#, "TypeError", "can't convert nil into Float");

    // Running out of operands, in each of the three places one is consumed.
    raises(r#""%s %s" % ["a"]"#, "ArgumentError", "too few arguments");
    raises(r#""%*d" % [5]"#, "ArgumentError", "too few arguments");
    raises(r#""%2$s" % ["a"]"#, "ArgumentError", "too few arguments");

    // A malformed or unterminated specifier.
    raises(
        r#""%" % []"#,
        "ArgumentError",
        "incomplete format specifier; use %% (double %) instead",
    );
    raises(
        r#""%q" % 1"#,
        "ArgumentError",
        "malformed format string - %q",
    );
    // `%0$s` is the `0` FLAG followed by an unknown `$` conversion, because MRI
    // reaches the numbered form from `1`-`9` only.
    raises(
        r#""%0$s" % ["a"]"#,
        "ArgumentError",
        "malformed format string - %$",
    );

    // A named reference with no such key.
    raises(r#""%<a>s" % {b: 1}"#, "KeyError", "key<a> not found");
    raises(r#""%{a}" % {b: 1}"#, "KeyError", "key{a} not found");

    // The three ways of naming an operand cannot be mixed, in either order.
    raises(
        r#""%1$s %s" % ["a", "b"]"#,
        "ArgumentError",
        "unnumbered(1) mixed with numbered",
    );
    raises(
        r#""%s %1$s" % ["a", "b"]"#,
        "ArgumentError",
        "numbered(1) after unnumbered(1)",
    );
    raises(
        r#""%s %s %1$s" % ["a", "b"]"#,
        "ArgumentError",
        "numbered(1) after unnumbered(2)",
    );
    raises(
        r#""%s %<a>s" % {a: 1}"#,
        "ArgumentError",
        "named<a> after unnumbered(1)",
    );
    raises(
        r#""%{a} %s" % {a: 1}"#,
        "ArgumentError",
        "unnumbered(1) mixed with named",
    );
    raises(
        r#""%1$s %{a}" % {a: 1}"#,
        "ArgumentError",
        "named{a} after numbered",
    );
    // Numbered selection stays legal when it is used consistently, including for
    // a `*` width.
    eq(r#""%1$s %2$s" % ["a", "b"]"#, r#""a b""#);
    eq(r#""%1$s %1$s" % ["a"]"#, r#""a a""#);
    eq(r#""%1$*2$d" % [5, 8]"#, r#""       5""#);
    // A Hash operand is BOTH the named source and the single positional one.
    eq(r#""%<a>s" % {a: 1}"#, r#""1""#);
    eq(r#"("%s" % {a: 1}).size > 0"#, "true");
    raises(r#""%s %s" % {a: 1}"#, "ArgumentError", "too few arguments");

    // `%c` takes a codepoint or a String; anything else goes through `NUM2INT`,
    // whose two range failures MRI words differently.
    eq(r#""%c" % 65"#, r#""A""#);
    eq(r#""%c" % "hello""#, r#""h""#);
    raises(
        r#""%c" % :sym"#,
        "TypeError",
        "no implicit conversion of Symbol into Integer",
    );
    raises(
        r#""%c" % nil"#,
        "TypeError",
        "no implicit conversion from nil to integer",
    );
    raises(
        r#""%c" % (2**70)"#,
        "RangeError",
        "bignum too big to convert into 'long'",
    );
    raises(
        r#""%c" % (2**40)"#,
        "RangeError",
        "integer 1099511627776 too big to convert to 'int'",
    );
    raises(r#""%c" % 1114112"#, "ArgumentError", "invalid character");
}

/// `Numeric#step` accepts `to:`/`by:` keywords, and an ABSENT limit means the
/// sequence never ends. The keyword form used to arrive as a single trailing
/// Hash, which measured as a limit of `0` and answered an EMPTY enumeration —
/// a wrong answer with no error anywhere.
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p 1.step(by: 2, to: 7).to_a'
/// [1, 3, 5, 7]
/// ```
#[test]
fn numeric_step_takes_to_and_by_keywords() {
    eq("1.step(by: 2, to: 7).to_a", "[1, 3, 5, 7]");
    eq("1.step(to: 5).to_a", "[1, 2, 3, 4, 5]");
    eq("10.step(by: -2, to: 4).to_a", "[10, 8, 6, 4]");
    eq("1.0.step(by: 0.5, to: 2.5).to_a", "[1.0, 1.5, 2.0, 2.5]");
    // A Float ANYWHERE switches the whole sequence to Float stepping.
    eq("1.step(to: 10.0, by: 3).to_a", "[1.0, 4.0, 7.0, 10.0]");
    eq("1.step(by: 2.0, to: 7).to_a", "[1.0, 3.0, 5.0, 7.0]");
    // The block form and the Enumerator agree.
    eq(
        "a = []; 1.step(by: 2, to: 7) { |i| a << i }; a",
        "[1, 3, 5, 7]",
    );
    eq("1.step(by: 2, to: 7).size", "4");
    eq("1.step(by: 2, to: 7).sum", "16");
    eq(
        "1.step(by: 2, to: 7).each_slice(2).to_a",
        "[[1, 3], [5, 7]]",
    );
    // Positional and keyword forms of the same argument are refused together;
    // `by:` alongside ONE positional (the limit) is fine.
    eq("1.step(1, by: 2).to_a", "[1]");
    raises(
        "1.step(5, to: 7).to_a",
        "ArgumentError",
        "to is given twice",
    );
    raises(
        "1.step(5, 2, by: 3).to_a",
        "ArgumentError",
        "step is given twice",
    );
}

/// A limitless `Numeric#step` — no `to:`, or a limit of Infinity — is INFINITE.
/// Materializing it hung; it has to stay a generator the consumer bounds.
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p 1.step(by: 3).first(4)'
/// [1, 4, 7, 10]
/// ```
#[test]
fn a_limitless_step_stays_unmaterialized() {
    eq("1.step(by: 3).first(4)", "[1, 4, 7, 10]");
    eq("1.step(by: 1).take(3)", "[1, 2, 3]");
    eq(
        "1.step(by: 3).lazy.map { |x| x * 2 }.first(3)",
        "[2, 8, 14]",
    );
    eq(
        "b = []; 1.step(by: 3) { |i| b << i; break if b.size == 4 }; b",
        "[1, 4, 7, 10]",
    );
    eq(
        "d = []; 5.step(by: -2) { |i| d << i; break if d.size == 3 }; d",
        "[5, 3, 1]",
    );
    // An explicit Infinity limit is endless in that direction and EMPTY in the
    // other, and it makes the sequence Float.
    eq(
        "1.step(Float::INFINITY, 3).first(4)",
        "[1.0, 4.0, 7.0, 10.0]",
    );
    eq("1.step(-Float::INFINITY, 3).first(3)", "[]");
    eq("1.step(Float::INFINITY, -3).first(3)", "[]");
    // A Float sequence is `i * by + from`, NOT the running sum: the seventh
    // value is `6 * 0.1`, not `0.1` added six times.
    eq(
        "0.0.step(by: 0.1).first(8)",
        "[0.0, 0.1, 0.2, 0.30000000000000004, 0.4, 0.5, 0.6000000000000001, 0.7000000000000001]",
    );
    eq("0.0.step(Float::INFINITY, 0.1).first(3)", "[0.0, 0.1, 0.2]");
}

/// `Proc#parameters`, which reports a NON-lambda proc's required positionals as
/// `:opt` because a block accepts a call that does not supply them.
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p proc { |a| }.parameters, lambda { |a| }.parameters'
/// [[:opt, :a]]
/// [[:req, :a]]
/// ```
#[test]
fn proc_parameters_reports_the_written_shape() {
    eq(
        "->(a, b = 1, *c, d:, e: 2, **f, &g) {}.parameters",
        "[[:req, :a], [:opt, :b], [:rest, :c], [:keyreq, :d], [:key, :e], [:keyrest, :f], [:block, :g]]",
    );
    eq("proc { |a, b| }.parameters", "[[:opt, :a], [:opt, :b]]");
    eq("lambda { |a, b| }.parameters", "[[:req, :a], [:req, :b]]");
    eq(
        "proc { |a, b = 1, *c, d:| }.parameters",
        "[[:opt, :a], [:opt, :b], [:rest, :c], [:keyreq, :d]]",
    );
    eq("proc { }.parameters", "[]");
    eq("->(*a){}.parameters", "[[:rest, :a]]");
    eq("->(**k){}.parameters", "[[:keyrest, :k]]");
    // The `lambda:` keyword forces either reading.
    eq(
        "proc { |a, b| }.parameters(lambda: true)",
        "[[:req, :a], [:req, :b]]",
    );
    eq(
        "->(a, b){}.parameters(lambda: false)",
        "[[:opt, :a], [:opt, :b]]",
    );
    // A DESTRUCTURING parameter has no written name, so it is a one-element
    // entry — the synthetic name the parser binds it to must not leak.
    eq("->(a, (b, c)){}.parameters", "[[:req, :a], [:req]]");
    eq("proc { |a, (b, c)| }.parameters", "[[:opt, :a], [:opt]]");
    // Procs that are not written parameter lists at all.
    eq(":upcase.to_proc.parameters", "[[:req], [:rest]]");
    eq("1.method(:+).to_proc.parameters", "[[:req]]");
    eq("->(a, b){}.curry.parameters", "[[:rest]]");
    eq("(->(a){} >> ->(b){}).parameters", "[[:rest]]");
}

/// The compiled-regex cache must not leak one pattern's engine into another's
/// evaluation. A regex literal is compiled at every evaluation, so the engine is
/// memoised per pattern; each assertion here fails against a specific way of
/// getting that memo wrong, which is why they are separate lines rather than one
/// round-trip.
#[test]
fn the_regex_cache_keys_on_the_pattern_and_its_flags() {
    // FLAGS are part of the key. Dropping them shares one engine between `/x/`
    // and `/x/i`, and whichever was evaluated FIRST wins — so the pair is
    // asserted in both orders, since either order alone passes on the other
    // being broken.
    eq(r#"[("X" =~ /x/), ("X" =~ /x/i)]"#, "[nil, 0]");
    eq(r#"[("X" =~ /x/i), ("X" =~ /x/)]"#, "[0, nil]");
    // `x` (extended) changes what the same text MEANS, not just how it matches.
    eq(r#"[("a b" =~ /a b/x), ("ab" =~ /a b/x)]"#, "[nil, 0]");
    eq(r#"[("a b" =~ /a b/), ("ab" =~ /a b/)]"#, "[0, nil]");

    // An interpolated literal is a DIFFERENT pattern each time the interpolation
    // produces different text, so the key has to be the interpolated result. Key
    // on the source as written and both iterations share `/a#{i}/`'s first
    // engine, and the second answers nil.
    eq(
        "r = []; 2.times { |i| r << (\"a1\" =~ /a#{i}/) }; r",
        "[nil, 0]",
    );

    // The same pattern text really is reused rather than recompiled into a
    // different meaning: repeated evaluation keeps answering the same thing.
    eq(r#"r = []; 3.times { r << ("aXb" =~ /X/) }; r"#, "[1, 1, 1]");
}

/// An invalid pattern must raise on EVERY evaluation, not just the first.
///
/// Compiling a regex is memoised, and the shape of that memo decides whether a
/// bad pattern keeps failing: an implementation that treats "not in the cache"
/// as "nothing to report" answers the second call with a hole rather than the
/// diagnostic. What is asserted here is the OBSERVABLE requirement — three
/// evaluations, three raises — rather than where the diagnostic is stored, since
/// storing it beside the engine and recompiling on every miss are both correct
/// and only one of them is fast.
#[test]
fn an_invalid_regex_raises_every_time_it_is_evaluated() {
    eq(
        "r = []; 3.times { begin; Regexp.new(\"[\"); r << :no_raise; \
         rescue Exception; r << :raised; end }; r",
        "[:raised, :raised, :raised]",
    );
}

/// `Range#step` / `Range#%` / `Numeric#step` answer an
/// `Enumerator::ArithmeticSequence`, not an Array.
///
/// The distinction is not cosmetic. The class carries four readers no Array or
/// Enumerator has, and an `inspect` that reproduces the CALL rather than the
/// values — so a program that prints one, or asks it for its `step`, sees
/// something an Array cannot answer:
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'a = (1..10).step(3); p a, a.class, a.step, a.begin'
/// ((1..10).step(3))
/// Enumerator::ArithmeticSequence
/// 3
/// 1
/// ```
///
/// What is pinned here is that surface plus the two properties an Array answer
/// silently got wrong: `Range#%` existed at all, and the endless form stayed
/// unmaterialized instead of raising `cannot convert endless range to an array`.
#[test]
fn range_step_answers_an_arithmetic_sequence() {
    eq("(1..10).step(3)", "((1..10).step(3))");
    eq("(1..10).step(3).class", "Enumerator::ArithmeticSequence");
    eq("((1..10) % 3)", "((1..10).%(3))");
    eq("(1.step(10, 3))", "(1.step(10, 3))");
    eq("1.step(by: 3, to: 10)", "(1.step(by: 3, to: 10))");
    // The four readers, including the bare `step` that defaults to 1.
    eq(
        "a = (1...10).step(3); [a.begin, a.end, a.step, a.exclude_end?]",
        "[1, 10, 3, true]",
    );
    eq("(1..10).step.step", "1");
    // Equal by VALUE across the three spellings, so `hash`/`eql?` agree and a
    // Hash keyed on one finds the other.
    eq("(1..10).step(3) == (1..10) % 3", "true");
    eq("(1..10).step(3).hash == ((1..10) % 3).hash", "true");
    eq("{ (1..10).step(3) => :hit }[(1..10) % 3]", ":hit");
    eq("(1..10).step(3) == (1..10).step(4)", "false");
    // An Enumerator subclass: the whole Enumerable + external-iteration surface
    // still works, and `each` answers with the SEQUENCE, not the enumerator.
    eq("(1..10).step(3).is_a?(Enumerator)", "true");
    eq("(1..10).step(3).instance_of?(Enumerator)", "false");
    eq("(1..10).step(3).to_a", "[1, 4, 7, 10]");
    eq("(1..10).step(3).map { |x| x * 2 }", "[2, 8, 14, 20]");
    eq("e = (1..10).step(3); e.next; e.next", "4");
    eq(
        "(1..10).step(3).each { |x| }.class",
        "Enumerator::ArithmeticSequence",
    );
    // The endless form is the one an Array answer could not represent at all.
    eq("(1..).step(3).first(4)", "[1, 4, 7, 10]");
    eq("(1..).step(3).end", "nil");
    eq("(1..).step(3).size", "Infinity");
    eq("(1..).step(3).lazy.first(3)", "[1, 4, 7]");
    raises(
        "(1..).step(3).last",
        "RangeError",
        "cannot get the last element of endless arithmetic sequence",
    );
    raises("(1..10).step(0)", "ArgumentError", "step can't be 0");
    // Beginless: it BUILDS, and only fails when asked for an element.
    eq("(..10).step(3)", "((..10).step(3))");
    eq("(..10).step(3).begin", "nil");
    raises(
        "(..10).step(3).to_a",
        "TypeError",
        "nil can't be coerced into Integer",
    );
}

/// An endless or beginless Range renders its open side as NOTHING.
///
/// Both are stored as an `i64` sentinel, and every rendering path has to know
/// that — the Range itself, and the separate one a Range used as a Hash KEY goes
/// through. Printing the sentinel is not a near-miss; it is a 19-digit integer
/// where MRI writes an empty string.
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p (1..), (..10), { (1..) => 1 }'
/// 1..
/// ..10
/// {1.. => 1}
/// ```
#[test]
fn an_open_range_side_renders_as_nothing() {
    eq("(1..)", "1..");
    eq("(..10)", "..10");
    eq("(1...)", "1...");
    eq("(...10)", "...10");
    eq("[(1..), (..10)]", "[1.., ..10]");
    eq("({ (1..) => 1 })", "{1.. => 1}");
    eq("({ (..10) => 1 }).keys.first", "..10");
}

/// `===` against an ENDLESS Range must not overflow the sentinel its open end
/// is stored as.
///
/// The inclusive upper bound was computed as `hi + 1`, and an endless range's
/// `hi` is `i64::MAX` — so the two most ordinary ways to ask the question,
/// `case n when (4..)` and the `in 4..` pattern, PANICKED the interpreter with
/// `attempt to add with overflow` rather than raising anything catchable.
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p((4..) === 5); case 5; in 4.. then p :hi; end'
/// true
/// :hi
/// ```
#[test]
fn case_equality_against_an_endless_range_does_not_overflow() {
    eq("(4..) === 5", "true");
    eq("(4..) === 3", "false");
    eq("(4...) === 4", "true");
    eq("(..4) === 3", "true");
    eq("(..4) === 5", "false");
    eq("case 5; when (4..) then :yes; else :no; end", ":yes");
    eq("case 5; in 4.. then :hi; end", ":hi");
    eq("[1, 9].grep(4..)", "[9]");
    // The finite forms the overflow never reached still answer as before.
    eq("(1..4) === 4", "true");
    eq("(1...4) === 4", "false");
}

/// Ruby 3 separated keyword arguments from positional ones: a Hash written
/// POSITIONALLY stays positional, even when the callee declares keywords.
///
/// Before Ruby 3 the two were interchangeable, and rubylang still bound any
/// trailing Hash to the keyword params — so a call MRI rejects ran, and one
/// whose Hash belongs in a `*rest` lost it to `**opts`:
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'def k(a, b: 2); end; k(1, {b: 3})'
/// -e:1:in 'Object#k': wrong number of arguments (given 2, expected 1) (ArgumentError)
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'def s(*a, **k); p [a, k]; end; s(1, {a: 2})'
/// [[1, {a: 2}], {}]
/// ```
#[test]
fn a_positionally_written_hash_is_not_keyword_arguments() {
    // Keyword syntax and `**` splat still bind to keyword params.
    eq("def k(a, b: 2, **o); [a, b, o]; end; k(1)", "[1, 2, {}]");
    eq(
        "def k(a, b: 2, **o); [a, b, o]; end; k(1, b: 3)",
        "[1, 3, {}]",
    );
    eq(
        "def k(a, b: 2, **o); [a, b, o]; end; k(1, b: 3, c: 4)",
        "[1, 3, {c: 4}]",
    );
    eq(
        "def k(a, b: 2, **o); [a, b, o]; end; h = {b: 5, c: 6}; k(1, **h)",
        "[1, 5, {c: 6}]",
    );
    // A Hash written positionally is the last POSITIONAL argument.
    eq(
        "def s(*a, **k); [a, k]; end; s(1, {a: 2})",
        "[[1, {a: 2}], {}]",
    );
    eq("def s(*a, **k); [a, k]; end; s(1, a: 2)", "[[1], {a: 2}]");
    // …and the callee's ARITY judges it as one.
    raises(
        "def k(a, b: 2); end; k(1, {b: 3})",
        "ArgumentError",
        "wrong number of arguments (given 2, expected 1)",
    );
    raises(
        "def m(**k); end; m({a: 1})",
        "ArgumentError",
        "wrong number of arguments (given 1, expected 0)",
    );
    // A trailing optional Hash param takes either spelling, since neither is
    // keywords when the signature declares none.
    eq(
        "def o(h = {}); h; end; [o(a: 1), o({a: 1}), o]",
        "[{a: 1}, {a: 1}, {}]",
    );
    eq(
        "def m3(a, o = {}); [a, o]; end; [m3(1, b: 2), m3(1, {b: 2})]",
        "[[1, {b: 2}], [1, {b: 2}]]",
    );
    // The same separation on blocks, lambdas and `...` forwarding.
    eq("->(a, b: 1) { [a, b] }.call(1, b: 2)", "[1, 2]");
    eq(
        "def b(&f); f.call(1, x: 2); end; b { |a, x:| [a, x] }",
        "[1, 2]",
    );
    eq(
        "def k(a, b: 2); [a, b]; end; def f(...) = k(...); f(1, b: 9)",
        "[1, 9]",
    );
    // A MISSING required keyword is reported ahead of an unknown one.
    raises(
        "def k(x:); end; k(a: 1)",
        "ArgumentError",
        "missing keyword: :x",
    );
    raises(
        "def k(x:, y:); end; k(a: 1)",
        "ArgumentError",
        "missing keywords: :x, :y",
    );
    raises(
        "def k(x:); end; k(x: 1, a: 2)",
        "ArgumentError",
        "unknown keyword: :a",
    );
}

/// `send` reaches a top-level `def`.
///
/// MRI makes a top-level `def` a PRIVATE method on `Object`, so `send` runs it
/// from any receiver while a plain call does not. rubylang keeps top-level defs
/// in a flat table that the class lookup never consults, so even `send(:m)` on
/// `main` reported the method undefined:
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'def m; 1; end; p send(:m), 42.send(:m)'
/// 1
/// 1
/// ```
#[test]
fn send_reaches_a_top_level_def() {
    eq("def tl_m; 1; end; send(:tl_m)", "1");
    eq("def tl_m; 1; end; 42.send(:tl_m)", "1");
    eq("def tl_m; 1; end; [].__send__(:tl_m)", "1");
    eq(
        "def tl_k(a, b:); [a, b]; end; send(:tl_k, 1, b: 2)",
        "[1, 2]",
    );
    eq("def tl_m; 1; end; method(:tl_m).call", "1");
    // A method the receiver really has still wins — `send` must not shadow it
    // with a same-named top-level def.
    eq(
        "def tl_s; :top; end; class TLS; def tl_s; :own; end; end; TLS.new.send(:tl_s)",
        ":own",
    );
    eq("1.send(:+, 2)", "3");
}

/// `dup`/`clone` fire the copy hook, and a frozen object refuses ivar writes.
///
/// `initialize_copy` is the documented place to deep-copy a class's mutable
/// state; without it being called, `dup` handed back a copy still SHARING the
/// original's arrays whatever the class said. And freezing a plain object
/// freezes its instance variables, which an `attr_writer` was ignoring.
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'class C; attr_accessor :v; def initialize_copy(o); @v = o.v.dup; end; end; c = C.new; c.v = [1]; p c.dup.v.equal?(c.v)'
/// false
/// ```
#[test]
fn copy_hooks_run_and_a_frozen_object_refuses_writes() {
    let cls = "class CpH; attr_accessor :v; def initialize_copy(o); @v = o.v.dup; end; end; \
               c = CpH.new; c.v = [1]; ";
    eq(&format!("{cls} c.dup.v.equal?(c.v)"), "false");
    eq(&format!("{cls} c.clone.v.equal?(c.v)"), "false");
    eq(&format!("{cls} c.dup.v"), "[1]");
    // No hook defined: the shallow copy still shares, as MRI's default does.
    eq(
        "class CpN; attr_accessor :v; end; c = CpN.new; c.v = [1]; c.dup.v.equal?(c.v)",
        "true",
    );
    // The specific hook wins over `initialize_copy` and suppresses it.
    eq(
        "class CpS; attr_accessor :v; def initialize_dup(o); @v = :dup; end; \
         def initialize_copy(o); @v = :copy; end; end; \
         c = CpS.new; [c.dup.v, c.clone.v]",
        "[:dup, :copy]",
    );
    // `super` from a copy hook reaches Object's, which has nothing left to do.
    eq(
        "class CpU; def initialize_copy(o); super; end; end; CpU.new.dup.class",
        "CpU",
    );
    // Freezing an object freezes its ivars.
    eq(
        "class Fz; attr_accessor :v; end; f = Fz.new; f.v = 1; f.freeze; \
         begin; f.v = 2; :no_raise; rescue FrozenError; :raised; end",
        ":raised",
    );
    eq(
        "class Fz2; attr_accessor :v; end; f = Fz2.new; f.v = 1; f.freeze; f.v",
        "1",
    );
}

/// `Struct#each_pair` without a block, and `Struct#keyword_init?`.
///
/// `keyword_init?` is TRI-state in MRI — `nil` when the definition never wrote
/// `keyword_init:`, which is what distinguishes it from an explicit `false`:
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p Struct.new(:x).keyword_init?, Struct.new(:x, keyword_init: false).keyword_init?'
/// nil
/// false
/// ```
#[test]
fn struct_each_pair_and_keyword_init() {
    eq(
        "S1 = Struct.new(:a, :b); S1.new(1, 2).each_pair.to_a",
        "[[:a, 1], [:b, 2]]",
    );
    eq(
        "S2 = Struct.new(:a, :b); S2.new(1, 2).each_pair.map { |k, v| [k, v] }",
        "[[:a, 1], [:b, 2]]",
    );
    eq(
        "S3 = Struct.new(:a, :b); r = []; S3.new(1, 2).each_pair { |k, v| r << [k, v] }; r",
        "[[:a, 1], [:b, 2]]",
    );
    eq("Struct.new(:x).keyword_init?", "nil");
    eq("Struct.new(:x, keyword_init: true).keyword_init?", "true");
    eq("Struct.new(:x, keyword_init: false).keyword_init?", "false");
    // A `keyword_init: true` struct still constructs from keywords.
    eq(
        "S4 = Struct.new(:a, :b, keyword_init: true); S4.new(a: 1, b: 2).to_a",
        "[1, 2]",
    );
}

/// The `Enumerator::Lazy` stages that stay LAZY, and the terminals that force.
///
/// Sixteen Enumerable methods raised `NoMethodError` on a lazy enumerator.
/// MRI keeps `each_slice`/`each_cons`/`chunk_while`/`slice_when`/`with_index`/
/// `compact`/`grep`/`grep_v` lazy — which is what makes them usable on an
/// endless source at all — and answers the terminals (`sum`, `reduce`,
/// `include?`, …) by running the pipeline out:
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p (1..Float::INFINITY).lazy.each_slice(2).first(2)'
/// [[1, 2], [3, 4]]
/// ```
#[test]
fn lazy_keeps_its_lazy_stages_lazy() {
    // Buffering stages, including the short final group only the end of the
    // source can produce.
    eq(
        "(1..10).lazy.each_slice(3).to_a",
        "[[1, 2, 3], [4, 5, 6], [7, 8, 9], [10]]",
    );
    eq(
        "(1..10).lazy.each_cons(3).first(2)",
        "[[1, 2, 3], [2, 3, 4]]",
    );
    eq(
        "[1, 2, 4, 5, 7].lazy.chunk_while { |x, y| y == x + 1 }.to_a",
        "[[1, 2], [4, 5], [7]]",
    );
    eq(
        "[1, 2, 4, 5, 7].lazy.slice_when { |x, y| y != x + 1 }.to_a",
        "[[1, 2], [4, 5], [7]]",
    );
    // Elementwise stages.
    eq("[1, nil, 2].lazy.compact.to_a", "[1, 2]");
    eq("(1..10).lazy.grep(2..4).to_a", "[2, 3, 4]");
    eq("(1..10).lazy.grep_v(2..9).to_a", "[1, 10]");
    eq("(1..10).lazy.with_index.first(2)", "[[1, 0], [2, 1]]");
    eq("(1..10).lazy.with_index(3).first(2)", "[[1, 3], [2, 4]]");
    eq("(1..10).lazy.each_with_index.first(2)", "[[1, 0], [2, 1]]");
    eq("(1..10).lazy.with_object([]).first(1)", "[[1, []]]");
    // Still lazy: an endless source must not be materialized.
    eq(
        "(1..Float::INFINITY).lazy.each_slice(2).first(2)",
        "[[1, 2], [3, 4]]",
    );
    eq(
        "(1..Float::INFINITY).lazy.map { |x| x * 2 }.each_slice(2).first(2)",
        "[[2, 4], [6, 8]]",
    );
    eq("(1..Float::INFINITY).lazy.compact.first(2)", "[1, 2]");
    // `include?` short-circuits, so it answers on an endless source.
    eq("(1..Float::INFINITY).lazy.include?(3)", "true");
    eq("(1..10).lazy.include?(99)", "false");
    // Terminals force the pipeline and answer as Enumerable does.
    eq("(1..10).lazy.sum", "55");
    eq("(1..10).lazy.reduce(:+)", "55");
    eq("(1..10).lazy.eager.class", "Enumerator");
    eq("[3, 1, 2].lazy.min", "1");
    // The stage names `inspect` shows.
    eq(
        "(1..10).lazy.each_slice(2)",
        "#<Enumerator::Lazy: #<Enumerator::Lazy: 1..10>:each_slice(2)>",
    );
    eq(
        "(1..10).lazy.grep(1..2)",
        "#<Enumerator::Lazy: #<Enumerator::Lazy: 1..10>:grep(1..2)>",
    );
    eq(
        "(1..10).lazy.with_index(3)",
        "#<Enumerator::Lazy: #<Enumerator::Lazy: 1..10>:with_index(3)>",
    );
    eq(
        "(1..10).lazy.each_with_index",
        "#<Enumerator::Lazy: #<Enumerator::Lazy: 1..10>:each_with_index(0)>",
    );
}

/// The `r` / `i` / `ri` numeric-literal suffixes on a DECIMAL.
///
/// Only the integer forms were lexed: `0.5r` failed to parse at all
/// (`unexpected 'r'`), and `2ri` — an imaginary part that is itself a Rational —
/// was not recognized in any form. The decimal rational is EXACT, built from the
/// digits rather than through an f64, which is what makes `0.1r` the number MRI
/// prints rather than the nearest double:
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p 0.1r, 0.5ri, 2ri'
/// (1/10)
/// (0+(1/2)*i)
/// (0+(2/1)*i)
/// ```
#[test]
fn decimal_rational_and_imaginary_literals_lex() {
    eq("0.5r", "(1/2)");
    eq("1.5r", "(3/2)");
    eq("0.1r", "(1/10)");
    eq("1.25r", "(5/4)");
    eq("3.0r", "(3/1)");
    eq("1_000.5r", "(2001/2)");
    eq("-0.5r", "(-1/2)");
    eq("0.5r.class", "Rational");
    eq("1.5r + 1", "(5/2)");
    // Imaginary, and the combined `ri`.
    eq("1.5i", "(0+1.5i)");
    eq("1.5i.class", "Complex");
    eq("2ri", "(0+(2/1)*i)");
    eq("0.5ri", "(0+(1/2)*i)");
    // The integer forms and plain numbers are untouched.
    eq("100r", "(100/1)");
    eq("2i", "(0+2i)");
    eq("[1.5, 2.5, 1e2, 1.5e3]", "[1.5, 2.5, 100.0, 1500.0]");
    eq("1.5.round", "2");
    // A suffix letter that starts an identifier is NOT a suffix.
    eq("range = 7; range", "7");
    eq("[1.5].inject { |a, b| a }", "1.5");
}

/// `min(n)` / `max(n)` run MRI's own `nmin_run` selection, not a whole sort.
///
/// The two produce different permutations of the same elements whenever two of
/// them rank EQUAL but differ — `1`, `1.0` and `1r` all compare equal and all
/// `inspect` differently — and rubylang used to sort the array and take the
/// first `n`:
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p [1, 1r, 2.5].min(2), [1, 1.0, 1r].min(2)'
/// [(1/1), 1]
/// [1.0, 1]
/// ```
///
/// Exact while at most seven elements survive; past that the order among equals
/// is the host C library's, not Ruby's — see BUGS.md.
#[test]
fn min_n_and_max_n_use_mris_selection() {
    eq("[1, 1r, 2.5].min(2)", "[(1/1), 1]");
    eq("[1r, 1, 2.5].min(2)", "[1, (1/1)]");
    eq("[1, 1r, 2.5].max(2)", "[2.5, (1/1)]");
    eq("[1, 1.0, 1r].min(2)", "[1.0, 1]");
    eq("[1, 1r, 2.5, 2.5r].min(3)", "[(1/1), 1, (5/2)]");
    eq("[1, 1r, 1.0, 2.5, 2.5r].min(3)", "[1.0, 1, (1/1)]");
    // Every element tied: `num_pivots` grows past `right`, which MRI's `long`
    // indices take negative. On unsigned ones that underflowed and aborted.
    eq("[1, 1, 1].min(2)", "[1, 1]");
    eq("[1, 1, 1, 1, 1].min(3)", "[1, 1, 1]");
    // Asking for the whole array, and for more than there is.
    eq("[1, 1r, 2.5].min(3)", "[1, (1/1), 2.5]");
    eq("[1, 1r, 2.5].max(3)", "[2.5, (1/1), 1]");
    eq("[3, 1, 2].max(5)", "[3, 2, 1]");
    eq("[5].min(3)", "[5]");
    eq("[].min(2)", "[]");
    eq("[3, 1, 2].min(0)", "[]");
    // The ordinary cases, and the block comparator.
    eq("[3, 1, 2].min(2)", "[1, 2]");
    eq("[3, 1, 2].max(2)", "[3, 2]");
    eq(
        "[3, 1, 2, 4].min(3) { |a, b| (a % 2) <=> (b % 2) }",
        "[2, 4, 1]",
    );
    eq("[1, 2, 3].min(2) { |a, b| b <=> a }", "[3, 2]");
    raises("[1, 2, 3].min(-1)", "ArgumentError", "negative size (-1)");
    // A Range with a count or a comparator is the Enumerable form, not the
    // endpoint — both used to answer from the endpoint.
    eq("(1..10).min(3)", "[1, 2, 3]");
    eq("(1..10).max(3)", "[10, 9, 8]");
    eq("(1..10).min { |a, b| b <=> a }", "10");
    eq("(1..10).max { |a, b| b <=> a }", "1");
    eq("(1..10).min(3) { |a, b| b <=> a }", "[10, 9, 8]");
    eq("(1..10).min", "1");
    eq("(1..10).max", "10");
    eq("(1...10).max", "9");
    // An unrankable pair names its operands IN THE ORDER COMPARED, which is why
    // the message depends on the count: `min(1)` reaches the selection and
    // compares ("a", 1); `min(2)` skips it and the final sort compares (1, "a").
    raises(
        r#"[1, "a"].min(1)"#,
        "ArgumentError",
        "comparison of String with 1 failed",
    );
    raises(
        r#"[1, "a"].min(2)"#,
        "ArgumentError",
        "comparison of Integer with String failed",
    );
    raises(
        r#"["a", 1].min(1)"#,
        "ArgumentError",
        "comparison of Integer with String failed",
    );
    raises(
        r#"[1, 2, "a"].min(2)"#,
        "ArgumentError",
        "comparison of String with 2 failed",
    );
}

/// `Enumerable#sum` is COMPENSATED summation, and `Range#sum` honours its block.
///
/// `sum` is not `inject(:+)`: once a Float joins the total MRI runs
/// Kahan-Babuška balancing compensated summation, carrying the error each
/// addition drops and adding it back at the end. Naive left-to-right addition
/// answers a different number, and in the catastrophic case a wildly different
/// one:
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p [0.1, 0.2, 0.3].sum, [1e100, 1.0, -1e100].sum, (1..10).sum { |x| x * 0.5 }'
/// 0.6
/// 1.0
/// 27.5
/// ```
///
/// rubylang answered `0.6000000000000001`, `0.0`, and — because `Range#sum` took
/// the Gauss closed form unconditionally, ignoring the block AND the init — `55`.
#[test]
fn sum_compensates_and_range_sum_honours_its_block() {
    eq("[0.1, 0.2, 0.3].sum", "0.6");
    eq("([0.1] * 10).sum", "1.0");
    eq("[0.1, 0.2, 0.3].sum(0.0)", "0.6");
    eq("[0.1, 0.2, 0.3].sum(0)", "0.6");
    eq("[0.1, 0.2, 0.3].sum { |x| x }", "0.6");
    // Catastrophic cancellation: the compensation is the whole answer.
    eq("[1e100, 1.0, -1e100].sum", "1.0");
    eq("[1e100, 1.0, -1e100, -1.0].sum", "0.0");
    eq("[1, 1e100, 1, -1e100].sum", "2.0");
    // `inject(:+)` is NOT compensated, and must keep answering the naive total.
    eq("[0.1, 0.2, 0.3].inject(:+)", "0.6000000000000001");
    eq("[1, 2, 3].sum { |x| x * 0.1 }", "0.6000000000000001");
    // Accumulation stays exact until a Float arrives.
    eq("[1, 2].sum", "3");
    eq("[1, 2].sum(0.0)", "3.0");
    eq("[1r, 2r].sum", "(3/1)");
    eq("[1r, 0.5].sum", "1.5");
    eq("[1, 0.1].sum", "1.1");
    // Non-numeric sums still go through `+`.
    eq("[[1, 2], [3, 4]].sum([])", "[1, 2, 3, 4]");
    eq(r#"["a", "b"].sum("")"#, r#""ab""#);
    eq("[].sum", "0");
    eq("[].sum(0.0)", "0.0");
    // Infinities and NaN.
    eq("[Float::INFINITY, 1.0].sum", "Infinity");
    eq("[Float::INFINITY, -Float::INFINITY].sum.nan?", "true");
    eq("[Float::NAN].sum.nan?", "true");
    // Range#sum: the closed form only when it is actually the plain integer sum.
    eq("(1..10).sum { |x| x * 0.5 }", "27.5");
    eq("(1..10).sum { |x| x * 2 }", "110");
    eq("(1..4).sum", "10");
    eq("(1..4).sum(10)", "20");
    eq("(1..4).sum(10) { |x| x }", "20");
    eq("(1..0).sum", "0");
    eq("(1..3).sum(0.5)", "6.5");
}

/// A metaclass chain lists the modules the class was EXTENDED with.
///
/// `C.singleton_class.ancestors` stopped at the common root, so the modules
/// `extend` had mixed in were nowhere in it and `C.singleton_class.include?(M)`
/// was false — even though the extended methods themselves worked. MRI's chain
/// interleaves each `#<Class:X>` with X's extends and walks the SUPERCLASS
/// chain of metaclasses before closing:
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'module E; end; class A; extend E; end; p A.singleton_class.ancestors'
/// [#<Class:A>, E, #<Class:Object>, #<Class:BasicObject>, Class, Module, Object, Kernel, BasicObject]
/// ```
#[test]
fn a_metaclass_chain_lists_the_extended_modules() {
    let setup = "module McE1; end; module McE2; end; \
                 class McA; extend McE1; end; class McB < McA; extend McE2; end; \
                 class McPlain; end; module McM; extend McE1; end; ";
    eq(
        &format!("{setup} McA.singleton_class.ancestors"),
        "[#<Class:McA>, McE1, #<Class:Object>, #<Class:BasicObject>, Class, Module, Object, Kernel, BasicObject]",
    );
    // A subclass interleaves its own extends before its superclass's metaclass.
    eq(
        &format!("{setup} McB.singleton_class.ancestors"),
        "[#<Class:McB>, McE2, #<Class:McA>, McE1, #<Class:Object>, #<Class:BasicObject>, Class, Module, Object, Kernel, BasicObject]",
    );
    // No extends: the metaclass chain alone.
    eq(
        &format!("{setup} McPlain.singleton_class.ancestors"),
        "[#<Class:McPlain>, #<Class:Object>, #<Class:BasicObject>, Class, Module, Object, Kernel, BasicObject]",
    );
    // A MODULE has no superclass, so its metaclass closes straight into Module.
    eq(
        &format!("{setup} McM.singleton_class.ancestors"),
        "[#<Class:McM>, McE1, Module, Object, Kernel, BasicObject]",
    );
    eq(
        "Object.singleton_class.ancestors",
        "[#<Class:Object>, #<Class:BasicObject>, Class, Module, Object, Kernel, BasicObject]",
    );
    eq(
        "BasicObject.singleton_class.ancestors",
        "[#<Class:BasicObject>, Class, Module, Object, Kernel, BasicObject]",
    );
    // The predicate that was false.
    eq(
        &format!("{setup} McA.singleton_class.include?(McE1)"),
        "true",
    );
    eq(
        &format!("{setup} McB.singleton_class.include?(McE1)"),
        "true",
    );
    eq(
        &format!("{setup} McPlain.singleton_class.include?(McE1)"),
        "false",
    );
    // The extended methods themselves keep working.
    eq(
        "module McX; def hello; :hi; end; end; class McC; extend McX; end; McC.hello",
        ":hi",
    );
}

/// Reopening a class is seen by the built-in ancestor-chain memo.
///
/// `check_builtin_arity` runs on EVERY built-in method call and walks
/// `builtin_owner` -> `builtin_chain` -> `expanded_ancestry`, which allocates a
/// `Vec<String>` ancestry and de-duplicates it through a `HashSet<String>` — a
/// string allocated and hashed per ancestor, per call, for a chain that only
/// changes when a class does. That result is memoized, which is only correct if
/// every edit to the class table invalidates it.
///
/// What this pins is the ORDER a stale memo would get wrong: dispatch on a
/// receiver FIRST, so its chain is captured, THEN reopen the class, then depend
/// on the new chain. Each assertion below is one a memo that missed the
/// invalidation answers from the chain it captured before the reopen.
#[test]
fn reopening_a_class_invalidates_the_ancestry_memo() {
    // A user subclass of a builtin: dispatch, then gain a module.
    eq(
        "class MemoA < Array; end; a = MemoA.new; a.push(1); a.size",
        "1",
    );
    eq(
        "class MemoB < Array; end; b = MemoB.new; b.push(1); b.size; \
         module MemoM; def tag; :tagged; end; end; class MemoB; include MemoM; end; b.tag",
        ":tagged",
    );
    // The ARITY check is the path that reads the memo, so a stale chain shows up
    // as the wrong diagnostic (or none at all) for the newly mixed-in method.
    raises(
        "class MemoC < Array; end; c = MemoC.new; c.push(1); c.size; \
         module MemoM2; def tag; :tagged; end; end; class MemoC; include MemoM2; end; c.tag(1)",
        "ArgumentError",
        "wrong number of arguments (given 1, expected 0)",
    );
    // The same for a reopened BUILTIN class, dispatched on first.
    eq(
        concat!(
            r#""s".upcase; module MemoS; def shout3; upcase; end; end; "#,
            r#"class String; include MemoS; end; "t".shout3"#
        ),
        r#""T""#,
    );
    raises(
        concat!(
            r#""s".upcase; module MemoS2; def shout4; upcase; end; end; "#,
            r#"class String; include MemoS2; end; "t".shout4(1)"#
        ),
        "ArgumentError",
        "wrong number of arguments (given 1, expected 0)",
    );
    // A plain user class dispatched on before it has the method at all.
    eq(
        "class MemoD; end; d = MemoD.new; d.frozen?; \
         class MemoD; def only_now; :yes; end; end; d.only_now",
        ":yes",
    );
}

/// `Complex()` and `String#to_c` PARSE a Complex literal.
///
/// The string went through unparsed as the real part, so `Complex("1+2i")`
/// answered a Complex whose real component was the String `"1+2i"` —
/// `("1+2i"+0i)` — which then poisoned any arithmetic on it. MRI accepts a real
/// alone, a bare imaginary, and a signed pair, each component Integer / Float /
/// Rational:
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p Complex("1+2i"), Complex("1/2+3i"), Complex("i"), "abc".to_c'
/// (1+2i)
/// ((1/2)+3i)
/// (0+1i)
/// (0+0i)
/// ```
#[test]
fn complex_parses_its_string_form() {
    eq(r#"Complex("1+2i")"#, "(1+2i)");
    eq(r#"Complex("1-2i")"#, "(1-2i)");
    eq(r#"Complex("3")"#, "(3+0i)");
    eq(r#"Complex("-3")"#, "(-3+0i)");
    eq(r#"Complex("+5")"#, "(5+0i)");
    eq(r#"Complex("2i")"#, "(0+2i)");
    eq(r#"Complex("-2i")"#, "(0-2i)");
    eq(r#"Complex("i")"#, "(0+1i)");
    // `j` is accepted for `i`, underscores are ignored, and so is surrounding
    // whitespace.
    eq(r#"Complex("1+2j")"#, "(1+2i)");
    eq(r#"Complex("1_000+2i")"#, "(1000+2i)");
    eq(r#"Complex(" 1+2i ")"#, "(1+2i)");
    // Each component may be Rational or Float, exponent included.
    eq(r#"Complex("1/2+3i")"#, "((1/2)+3i)");
    eq(r#"Complex("1.5+2.5i")"#, "(1.5+2.5i)");
    eq(r#"Complex("1e2+1i")"#, "(100.0+1i)");
    // A second argument still contributes to the imaginary part.
    eq(r#"Complex("1+2i", 3)"#, "(1+5i)");
    eq(r#"Complex("3", "4")"#, "(3+4i)");
    // The non-string forms are untouched.
    eq("Complex(1, 2)", "(1+2i)");
    eq("Complex(3)", "(3+0i)");
    eq("5.to_c", "(5+0i)");
    eq("1.5.to_c", "(1.5+0i)");
    eq("Rational(1, 2).to_c", "((1/2)+0i)");
    // `Complex()` RAISES on junk; `String#to_c` is the lenient spelling.
    raises(
        r#"Complex("abc")"#,
        "ArgumentError",
        r#"invalid value for convert(): "abc""#,
    );
    raises(
        r#"Complex("")"#,
        "ArgumentError",
        r#"invalid value for convert(): """#,
    );
    eq(r#""abc".to_c"#, "(0+0i)");
    eq(r#""".to_c"#, "(0+0i)");
    eq(r#""1+2i".to_c"#, "(1+2i)");
    eq(r#""1/2".to_c"#, "((1/2)+0i)");
    eq(r#""5".to_c"#, "(5+0i)");
    eq(r#""-i".to_c"#, "(0-1i)");
}

/// Source that does not parse is a `SyntaxError`, not a `RuntimeError`.
///
/// Both were reported as the wrong thing, and in both cases the wrong thing sent
/// a reader somewhere useless. `eval("1+")` raised a `RuntimeError`, so
/// `rescue SyntaxError` — the clause code actually writes for bad input — never
/// fired, while a bare `rescue` swallowed it; `SyntaxError` is a `ScriptError`
/// and deliberately outside `StandardError`. And `42.m` on a top-level `def m`
/// said "undefined method", though the method exists on every object and `send`
/// reaches it:
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'def m; 1; end; 42.m'
/// -e:1:in '<main>': private method 'm' called for an instance of Integer (NoMethodError)
/// ```
#[test]
fn a_parse_failure_raises_a_syntax_error() {
    eq(
        r#"begin; eval("1+"); rescue SyntaxError; :caught; end"#,
        ":caught",
    );
    eq(
        r#"begin; Object.class_eval("1+"); rescue SyntaxError; :caught; end"#,
        ":caught",
    );
    eq(
        r#"begin; "".instance_eval("1+"); rescue SyntaxError; :caught; end"#,
        ":caught",
    );
    // It is a ScriptError, so it sits OUTSIDE StandardError — that is the whole
    // reason the class matters rather than just the message.
    eq("SyntaxError.superclass", "ScriptError");
    eq("SyntaxError.ancestors.include?(StandardError)", "false");
    // Valid source still evaluates.
    eq(r#"eval("1+1")"#, "2");
    // A name that is undefined still says so.
    raises(
        "42.zzz_undefined",
        "NoMethodError",
        "undefined method 'zzz_undefined' for an instance of Integer",
    );
}

/// `Enumerator.produce`, and the generated surface a Struct / Data instance
/// reports itself as responding to.
///
/// `produce` did not exist. Its block is not a yielder block — it computes the
/// NEXT value from the previous one — so it needs its own generator body, and it
/// is endless, which is the point: the consumer bounds it.
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p Enumerator.produce(1) { |x| x * 2 }.first(5)'
/// [1, 2, 4, 8, 16]
/// ```
///
/// Separately, a Struct answered `respond_to?(:each)` FALSE while `each` itself
/// worked — the wrong way round for duck typing, and what a `respond_to?` guard
/// in library code branches on.
#[test]
fn enumerator_produce_and_the_generated_struct_surface() {
    eq(
        "Enumerator.produce(1) { |x| x * 2 }.first(5)",
        "[1, 2, 4, 8, 16]",
    );
    eq("Enumerator.produce(1) { |x| x + 1 }.take(3)", "[1, 2, 3]");
    eq(
        "Enumerator.produce(1) { |x| x * 3 }.first(4)",
        "[1, 3, 9, 27]",
    );
    eq(
        r#"Enumerator.produce("a") { |s| s + "a" }.first(3)"#,
        r#"["a", "aa", "aaa"]"#,
    );
    // No seed: the block is called once with nil for the first value.
    eq("Enumerator.produce { |x| 3 }.first(2)", "[3, 3]");
    // `StopIteration` inside the block ENDS the sequence rather than raising.
    eq(
        "Enumerator.produce(5) { |x| raise StopIteration if x > 7; x + 1 }.to_a",
        "[5, 6, 7, 8]",
    );
    // It stays endless — every consumer below has to bound it itself.
    eq(
        "Enumerator.produce(1) { |x| x + 1 }.lazy.map { |v| v * 2 }.first(3)",
        "[2, 4, 6]",
    );
    eq(
        "Enumerator.produce(1) { |x| x + 1 }.lazy.select(&:even?).first(3)",
        "[2, 4, 6]",
    );
    eq(
        "Enumerator.produce(1) { |x| x + 1 }.each_slice(2).first(2)",
        "[[1, 2], [3, 4]]",
    );
    eq(
        "Enumerator.produce([0, 1]) { |a, b| [b, a + b] }.first(3)",
        "[[0, 1], [1, 1], [1, 2]]",
    );
    eq("Enumerator.produce(1) { |x| x + 1 }.class", "Enumerator");
    // External iteration.
    eq(
        "e = Enumerator.produce(1) { |x| x + 1 }; [e.next, e.next, e.next]",
        "[1, 2, 3]",
    );
    raises("Enumerator.produce", "ArgumentError", "no block given");
    // The generated Struct surface reports itself.
    let st = "SRt = Struct.new(:x, :y); s = SRt.new(1, 2); ";
    eq(&format!("{st} s.respond_to?(:each)"), "true");
    eq(&format!("{st} s.respond_to?(:each_pair)"), "true");
    eq(&format!("{st} s.respond_to?(:size)"), "true");
    eq(&format!("{st} s.respond_to?(:x)"), "true");
    eq(&format!("{st} s.respond_to?(:x=)"), "true");
    eq(&format!("{st} s.respond_to?(:nope)"), "false");
    // A Data instance is IMMUTABLE, so it has readers but no writers, and no
    // `each` — it does not mix in Enumerable the way Struct does.
    let dt = "DRt = Data.define(:a); d = DRt.new(a: 1); ";
    eq(&format!("{dt} d.respond_to?(:a)"), "true");
    eq(&format!("{dt} d.respond_to?(:to_h)"), "true");
    eq(&format!("{dt} d.respond_to?(:with)"), "true");
    eq(&format!("{dt} d.respond_to?(:a=)"), "false");
    eq(&format!("{dt} d.respond_to?(:each)"), "false");
    eq(&format!("{dt} d.respond_to?(:nope)"), "false");
}

/// `Thread#[]` storage belongs to THAT thread.
///
/// It was one process-global hash shared by every thread, so the values leaked
/// in both directions — a child saw the main thread's keys, and a key the child
/// set stayed visible from main afterwards. Isolation is the entire point of the
/// API, and code that uses it (per-request state, i18n locale) is broken in a
/// way that only shows under concurrency:
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'Thread.current[:v] = 1; p Thread.new { Thread.current[:v] }.value'
/// nil
/// ```
///
/// rubylang answered `1`.
#[test]
fn thread_local_storage_is_per_thread() {
    eq("Thread.current[:tv] = 1; Thread.current[:tv]", "1");
    // A child does not see the parent's keys...
    eq(
        "Thread.current[:tv2] = 1; Thread.new { Thread.current[:tv2] }.value.inspect",
        r#""nil""#,
    );
    // ...and what the child sets does not escape to the parent.
    eq(
        "Thread.new { Thread.current[:tw] = 9; Thread.current[:tw] }.value",
        "9",
    );
    eq(
        "Thread.new { Thread.current[:tw2] = 9 }.join; Thread.current[:tw2].inspect",
        r#""nil""#,
    );
    // `keys` and `key?` read the same per-thread store.
    eq("Thread.current[:tk] = 1; Thread.current.keys", "[:tk]");
    eq(
        "Thread.current[:tk2] = 1; Thread.new { Thread.current.keys }.value",
        "[]",
    );
    eq("Thread.current[:tq] = 1; Thread.current.key?(:tq)", "true");
    eq("Thread.current.key?(:never_set_anywhere)", "false");
    // Two children are isolated from each other.
    eq(
        "a = Thread.new { Thread.current[:x] = :a; Thread.current[:x] }; \
         b = Thread.new { Thread.current[:x] = :b; Thread.current[:x] }; [a.value, b.value]",
        "[:a, :b]",
    );
}

/// `String#=~` switches on the ARGUMENT's type, and only a Regexp matches.
///
/// MRI's `rb_str_match` (string.c:5081-5093) raises `TypeError` for a String,
/// matches a Regexp, and for anything else evaluates `other =~ self` — the
/// receiver and argument swap and the other object decides. rubylang answered
/// `nil` for everything that was not a Regexp, so `"a" =~ 1` and `"a" =~ "b"`
/// quietly succeeded where MRI raises. Both halves are pinned because the nil
/// answer satisfied neither.
///
/// `nil` still answers nil, but for MRI's reason rather than by accident: the
/// delegation reaches `NilClass#=~`, which is what returns it. `Symbol#=~` is
/// the same function in MRI (`string.c:12494` calls `rb_str_match` on the
/// symbol's string), and is checked here so it cannot drift from the String arm.
#[test]
fn string_match_operator_dispatches_on_the_argument() {
    // A Regexp matches and yields the character offset.
    eq(r#""a" =~ /a/"#, "0");
    eq(r#""abc" =~ /b/"#, "1");
    eq(r#""abc" =~ /z/"#, "nil");
    // A String is a type error, and the message names `String` literally.
    raises(r#""a" =~ "b""#, "TypeError", "type mismatch: String given");
    // Anything else delegates, so the ARGUMENT's class is what refuses.
    raises(
        r#""a" =~ 1"#,
        "NoMethodError",
        "undefined method '=~' for an instance of Integer",
    );
    raises(
        r#""a" =~ 1.5"#,
        "NoMethodError",
        "undefined method '=~' for an instance of Float",
    );
    // `nil` answers nil through `NilClass#=~`, not by falling through.
    eq(r#""a" =~ nil"#, "nil");
    // The match globals are still set by the Regexp arm.
    eq(r#"x = "hello" =~ /l(l)o/; [x, $1]"#, r#"[2, "l"]"#);
    // Symbol shares the rule.
    eq("(:abc =~ /b/)", "1");
    raises(":abc =~ \"b\"", "TypeError", "type mismatch: String given");
    raises(
        ":abc =~ 1",
        "NoMethodError",
        "undefined method '=~' for an instance of Integer",
    );
    eq("(:abc =~ nil)", "nil");
}

/// `sort_by` ranks `(key, value)` pairs with the float as the `<=>` receiver,
/// so it disagrees with `sort` about which operand a failure names — on exactly
/// one pair kind, an Integer key against a Float one. Every expectation below
/// is ruby 4.0.6's own message. The differential run that found this had
/// `sort_by` answering `comparison of Integer with NaN failed` where MRI says
/// `comparison of Float with 1 failed`.
#[test]
fn unrankable_sort_by_names_the_float_first_only_for_an_integer_pair() {
    // The one pair where `sort_by` and `sort` part company.
    raises(
        "[1, Float::NAN].sort_by { |x| x }",
        "ArgumentError",
        "comparison of Float with 1 failed",
    );
    raises(
        "[1, Float::NAN].sort",
        "ArgumentError",
        "comparison of Integer with NaN failed",
    );

    // Reversed operands: both agree, the float already leads in source order.
    raises(
        "[Float::NAN, 1].sort_by { |x| x }",
        "ArgumentError",
        "comparison of Float with 1 failed",
    );
    raises(
        "[Float::NAN, 1].sort",
        "ArgumentError",
        "comparison of Float with 1 failed",
    );

    // Every other kind keeps source order under `sort_by`, so the swap is not
    // a blanket "name the float first" rule.
    for (src, want) in [
        ("[1.5, Float::NAN]", "comparison of Float with NaN failed"),
        ("[1r, Float::NAN]", "comparison of Rational with NaN failed"),
        (
            "[\"a\", Float::NAN]",
            "comparison of String with NaN failed",
        ),
        ("[1, nil]", "comparison of Integer with nil failed"),
        ("[nil, 1]", "comparison of NilClass with 1 failed"),
        ("[true, 1]", "comparison of TrueClass with 1 failed"),
    ] {
        raises(&format!("{src}.sort_by {{ |x| x }}"), "ArgumentError", want);
    }

    // `min_by`/`max_by` were already right and must stay so.
    for m in ["min_by", "max_by"] {
        raises(
            &format!("[1, Float::NAN].{m} {{ |x| x }}"),
            "ArgumentError",
            "comparison of Float with 1 failed",
        );
    }
}

#[test]
fn partition_and_rpartition_accept_a_regexp() {
    // A Regexp separator is not a substring of its own source, so reading it
    // through the string path searched for the PATTERN TEXT -- which never
    // occurs -- and every regexp partition answered "no match", handing back the
    // whole receiver. This is the same defect `index`/`rindex` carried.
    eq(
        "\"hello world\".partition(/o./)",
        "[\"hell\", \"o \", \"world\"]",
    );
    eq(
        "\"hello world\".rpartition(/o./)",
        "[\"hello w\", \"or\", \"ld\"]",
    );
    // A zero-width pattern matches at the start, so the receiver moves ENTIRELY
    // into the middle slot -- the answer a `find`-based implementation cannot give.
    eq("\"aaa\".partition(/a*/)", "[\"\", \"aaa\", \"\"]");
    // `rpartition` takes the LAST position a match can BEGIN at, which a forward
    // scan never reports: the only forward match of /a+/ here begins at 0.
    eq("\"aaa\".rpartition(/a+/)", "[\"aa\", \"a\", \"\"]");
    // No match still puts the receiver on opposite sides for the two names.
    eq("\"hello\".partition(/z/)", "[\"hello\", \"\", \"\"]");
    eq("\"hello\".rpartition(/z/)", "[\"\", \"\", \"hello\"]");
    // A regexp partition sets the match globals, so `$~` and `$1` read back.
    eq(
        "\"hello world\".partition(/o(.)/); [$~[0], $1]",
        "[\"o \", \" \"]",
    );
    eq(
        "\"hello world\".rpartition(/o(.)/); [$~[0], $1]",
        "[\"or\", \"r\"]",
    );
    // A failed match CLEARS them rather than leaving the previous one standing.
    eq("\"abc\" =~ /b/; \"abc\".partition(/z/); $~", "nil");
    // The String separator path is unchanged.
    eq("\"a-b-c\".partition(\"-\")", "[\"a\", \"-\", \"b-c\"]");
    eq("\"a-b-c\".rpartition(\"-\")", "[\"a-b\", \"-\", \"c\"]");
    eq("\"abc\".partition(\"\")", "[\"\", \"\", \"abc\"]");
}

#[test]
fn casecmp_answers_nil_for_a_non_string() {
    // `casecmp`/`casecmp?` compare against a String or answer nil -- they are not
    // defined for anything else. Reading the argument through the generic
    // stringifier compared against its `to_s` instead, so `"abc".casecmp(1)`
    // ranked against "1" and `casecmp?(nil)` ranked against "".
    eq("\"abc\".casecmp(1)", "nil");
    eq("\"abc\".casecmp?(nil)", "nil");
    eq("\"abc\".casecmp(:sym)", "nil");
    eq("\"abc\".casecmp?(:abc)", "nil");
    eq("\"abc\".casecmp([1])", "nil");
    // A String argument still ranks, case-insensitively.
    eq("\"abc\".casecmp(\"ABC\")", "0");
    eq("\"abc\".casecmp(\"ABD\")", "-1");
    eq("\"abd\".casecmp(\"ABC\")", "1");
    eq("\"abc\".casecmp?(\"ABC\")", "true");
    // This mirrors `<=>`, which is nil for the same argument.
    eq("\"abc\" <=> 1", "nil");
}

#[test]
fn lines_and_each_line_honour_their_separator() {
    // The separator argument was dropped, so every form split on newlines.
    eq("\"a,b,c\".lines(\",\")", "[\"a,\", \"b,\", \"c\"]");
    eq("\"aXXbXXc\".lines(\"XX\")", "[\"aXX\", \"bXX\", \"c\"]");
    // A trailing separator does NOT leave a final empty line.
    eq("\"a,b,\".lines(\",\")", "[\"a,\", \"b,\"]");
    // `nil` means no separator at all: one line, whatever it contains.
    eq("\"a\\nb\\nc\".lines(nil)", "[\"a\\nb\\nc\"]");
    // ...including when the receiver is empty, the one case where `lines(nil)`
    // and bare `lines` part company.
    eq("\"\".lines(nil)", "[\"\"]");
    eq("\"\".lines", "[]");
    // `""` is PARAGRAPH mode, not "split on the empty string": a chunk runs to
    // the first "\n\n" inclusive and any further newlines in that run vanish.
    eq(
        "\"a\\n\\nb\\n\\nc\".lines(\"\")",
        "[\"a\\n\\n\", \"b\\n\\n\", \"c\"]",
    );
    eq("\"a\\n\\n\\n\\nb\".lines(\"\")", "[\"a\\n\\n\", \"b\"]");
    // A LEADING run still forms its own chunk, so the collapse above is not
    // "skip blank lines".
    eq(
        "\"\\n\\na\\n\\nb\".lines(\"\")",
        "[\"\\n\\n\", \"a\\n\\n\", \"b\"]",
    );
    // With no "\n\n" anywhere the receiver is one paragraph.
    eq("\"a\\nb\".lines(\"\")", "[\"a\\nb\"]");
    // `chomp:` strips the separator that ended the chunk -- in paragraph mode the
    // whole trailing run of newlines.
    eq(
        "\"a,b,c\".lines(\",\", chomp: true)",
        "[\"a\", \"b\", \"c\"]",
    );
    eq("\"a\\n\\n\\nb\".lines(\"\", chomp: true)", "[\"a\", \"b\"]");
    eq("\"\\n\\n\\na\".lines(\"\", chomp: true)", "[\"\", \"a\"]");
    eq("\"a\\r\\nb\\r\\n\".lines(chomp: true)", "[\"a\", \"b\"]");
    // `each_line` splits identically, block or Enumerator.
    eq("\"a,b,c\".each_line(\",\").to_a", "[\"a,\", \"b,\", \"c\"]");
    eq(
        "r = []; \"a,b,c\".each_line(\",\") { |l| r << l }; r",
        "[\"a,\", \"b,\", \"c\"]",
    );
}

#[test]
fn rindex_caps_where_a_match_may_begin_not_where_it_ends() {
    // `pos` bounds the position the match BEGINS at. Searching the prefix
    // `s[..=pos]` instead required the whole needle to fit inside that prefix, so
    // a match starting at `pos` and running past it was missed.
    eq("\"abcd\".rindex(\"cd\", 2)", "2");
    eq("\"abcabc\".rindex(\"abc\", 3)", "3");
    // A needle that begins after `pos` is still excluded.
    eq("\"abcd\".rindex(\"cd\", 1)", "nil");
    eq("\"abcd\".rindex(\"d\", 2)", "nil");
    // `pos` is measured in CHARACTERS, not bytes.
    eq("\"héllo\".rindex(\"llo\", 2)", "2");
    // A `pos` past the end CLAMPS for `rindex` -- this is where it parts company
    // with `index`, which answers nil.
    eq("\"abc\".rindex(\"b\", 8)", "1");
    eq("\"abc\".rindex(/b/, 8)", "1");
    eq("\"abc\".index(\"b\", 8)", "nil");
    eq("\"abc\".index(/b/, 8)", "nil");
    // An empty needle can begin at `pos` itself, including at the very end.
    eq("\"abc\".rindex(\"\", 8)", "3");
    eq("\"abc\".rindex(\"\", 2)", "2");
    // A negative `pos` counts back from the end; below that it is nil.
    eq("\"abc\".rindex(\"\", -1)", "2");
    eq("\"abc\".rindex(\"\", -9)", "nil");
    eq("\"abc\".rindex(\"b\", -9)", "nil");
}

#[test]
fn values_at_pads_a_range_with_nil_instead_of_truncating() {
    // A Range selects a FIXED number of slots -- `end - begin` of them -- and a
    // slot past the end is nil. Clamping the end to the receiver's length
    // silently dropped those trailing nils; this is `values_at` parting company
    // with `Array#[]`, which really does truncate.
    eq(
        "[1, 2, 3].values_at(1..7)",
        "[2, 3, nil, nil, nil, nil, nil]",
    );
    eq("[1, 2, 3].values_at(5..7)", "[nil, nil, nil]");
    eq("[1, 2, 3].values_at(3..3)", "[nil]");
    eq("[].values_at(0..2)", "[nil, nil, nil]");
    // An empty range selects nothing.
    eq("[1, 2, 3].values_at(4..3)", "[]");
    // An OPEN bound is the receiver's own edge, not a huge integer -- an
    // unresolved endless end makes the slot loop run away.
    eq("[1, 2, 3].values_at(2..)", "[3]");
    eq("[1, 2, 3].values_at(..1)", "[1, 2]");
    // A begin that stays negative after normalizing is a RangeError, not empty.
    eq(
        "begin; [1].values_at(-4..2); rescue => e; [e.class.to_s, e.message]; end",
        "[\"RangeError\", \"-4..2 out of range\"]",
    );
    eq(
        "begin; [].values_at(-1..3); rescue => e; [e.class.to_s, e.message]; end",
        "[\"RangeError\", \"-1..3 out of range\"]",
    );
    // An END that stays negative selects nothing; it does not clamp up to slot 0.
    eq("[1].values_at(..-2)", "[]");
    eq("[1, 2, 3].values_at(0..-9)", "[]");
    // Negative bounds inside the array still count back from the end.
    eq("[1, 2, 3].values_at(0..-1)", "[1, 2, 3]");
    eq("[1, 2, 3].values_at(0...-1)", "[1, 2]");
    eq("[1, 2, 3].values_at(-3..3)", "[1, 2, 3, nil]");
    // Integer arguments are unaffected.
    eq("[1, 2, 3].values_at(1, 5, -1)", "[2, nil, 3]");
}

#[test]
fn transpose_refuses_an_element_that_is_not_an_array() {
    // Every element must BE an Array. Reading a non-Array as an empty row made
    // `[1,2,3].transpose` answer [] where MRI refuses the conversion outright.
    eq(
        "begin; [1, 2, 3].transpose; rescue => e; [e.class.to_s, e.message]; end",
        "[\"TypeError\", \"no implicit conversion of Integer into Array\"]",
    );
    eq(
        "begin; [\"a\"].transpose; rescue => e; [e.class.to_s, e.message]; end",
        "[\"TypeError\", \"no implicit conversion of String into Array\"]",
    );
    eq(
        "begin; [1, nil, 2].transpose; rescue => e; [e.class.to_s, e.message]; end",
        "[\"TypeError\", \"no implicit conversion of Integer into Array\"]",
    );
    // A ragged nesting is a DIFFERENT error, so the two are not interchangeable.
    eq(
        "begin; [[1, 2], [3]].transpose; rescue => e; [e.class.to_s, e.message]; end",
        "[\"IndexError\", \"element size differs (1 should be 2)\"]",
    );
    // Well-formed input is unaffected, and an empty receiver has no rows to check.
    eq("[[1, 2], [3, 4]].transpose", "[[1, 3], [2, 4]]");
    eq("[].transpose", "[]");
}

#[test]
fn gcd_lcm_and_remainder_keep_arbitrary_precision() {
    // These had no arbitrary-precision arm, so a promoted receiver reached the
    // fixnum code, which TRUNCATES it to 64 bits before the arithmetic and
    // answers from the wrong number entirely.
    eq("(2**70).gcd(12)", "4");
    eq("(2**70).lcm(1)", "1180591620717411303424");
    eq("(2**70).gcd(2**35)", "34359738368");
    eq("(2**70).gcdlcm(12)", "[4, 3541774862152233910272]");
    // `remainder` instead reached the FLOAT arm, which changed the result TYPE:
    // an Integer remainder is an Integer, not a Float.
    eq("(2**70).remainder(18)", "16");
    eq("(2**70).remainder(2**35)", "0");
    // `remainder` truncates toward zero, so its sign follows the RECEIVER --
    // unlike `%`, which follows the divisor.
    eq("[(-(2**70)).remainder(18), (-(2**70)) % 18]", "[-16, 2]");
    eq("[(-10).remainder(3), (-10) % 3]", "[-1, 2]");
    // A zero divisor still raises, and a fixnum receiver is unchanged.
    eq(
        "begin; (2**70).remainder(0); rescue => e; e.class.to_s; end",
        "\"ZeroDivisionError\"",
    );
    eq(
        "[12.gcd(18), 12.lcm(18), 12.gcdlcm(18)]",
        "[6, 36, [6, 36]]",
    );
}

#[test]
fn string_sum_and_array_member() {
    // `String#sum` is the sum of the receiver's BYTES, masked to `bits` low bits
    // (default 16). It was missing entirely.
    eq("\"abc\".sum", "294");
    eq("\"abc\".sum(8)", "38");
    eq("\"abc\".sum(1)", "0");
    eq("\"\".sum", "0");
    // A non-positive width means NO mask, not a zero result.
    eq("\"abc\".sum(0)", "294");
    eq("\"abc\".sum(-1)", "294");
    // It reads bytes, so multi-byte text sums more than its character count.
    eq("\"héllo\".sum", "795");
    // `member?` is Enumerable's spelling of `include?`; Array answered only the
    // latter, though Hash and Range already accepted both.
    eq("[1, 2, 3].member?(2)", "true");
    eq("[1, 2, 3].member?(9)", "false");
    eq("[nil].member?(nil)", "true");
    eq("[].member?(nil)", "false");
    // It compares with `==`, so an Integer finds an equal Float.
    eq("[1.0].member?(1)", "true");
}

#[test]
fn bignum_keeps_its_low_bits_through_pow_and_the_rational_conversions() {
    // `pow(e, mod)` only recognised modular exponentiation when ALL THREE
    // operands were fixnums. A bignum base missed the branch entirely and fell
    // through to plain `**`, discarding the modulus and answering a number the
    // size of base**exp.
    eq("[(2**70).pow(2, 1000003), (2**70).pow(3, 7), (2**70).pow(3, -7), (2**70).pow(2**70, 13), (2**70).pow(3, 1)]", "[394460, 1, -6, 3, 0]");
    eq(
        "[(3**50).pow(2, 100), (10**30).pow(2, 97), 5.pow(3, 7), (-3).pow(3, 7), 3.pow(3, -7)]",
        "[1, 47, 6, 1, -1]",
    );

    // Ruby's modulus is floored, so the result takes the sign of the modulus,
    // and the zero/negative-exponent rejections apply at any width.
    raises("(2**70).pow(3, 0)", "ZeroDivisionError", "divided by 0");
    raises(
        "(2**70).pow(-3, 7)",
        "RangeError",
        "Integer#pow() 1st argument cannot be negative when 2nd argument specified",
    );

    // `bit_length` counts the complement for a NEGATIVE receiver (~n == -n-1),
    // which the magnitude-only bignum arm did not; `size` counts the bytes of
    // the MAGNITUDE, with a one-word floor, and was pinned at 8 for every
    // bignum.
    eq("[(2**70).bit_length, (2**70+5).bit_length, (-(2**70)).bit_length, (-(2**70)-5).bit_length, (-(2**64)).bit_length]", "[71, 71, 70, 71, 64]");
    eq("[(2**64).size, (-(2**64)).size, (2**70).size, (-(2**128)).size, (10**30).size, 5.size, 0.size]", "[9, 9, 9, 17, 13, 8, 8]");

    // `to_r`, `rationalize` and `abs2` had no arbitrary-precision arm: the
    // first two rounded through an f64 and the third computed in i128, which
    // silently answered the receiver unchanged.
    eq("[(2**70).to_r, (2**70).rationalize, (2**70).abs2, (2**70).numerator, (2**70).denominator]", "[(1180591620717411303424/1), (1180591620717411303424/1), 1393796574908163946345982392040522594123776, 1180591620717411303424, 1]");

    // `numerator`/`denominator` existed on Rational alone. A Float goes through
    // the EXACT rational its bits represent, so `2.5.numerator` is 5, not 2, and
    // a Complex reduces both parts onto their common denominator.
    eq("[5.numerator, 5.denominator, 2.5.numerator, 2.5.denominator, (-2.5).numerator, (-2.5).denominator]", "[5, 1, 5, 2, -5, 2]");
    eq(
        "[0.1.numerator, 0.1.denominator, Rational(3, 4).numerator, Rational(3, 4).denominator]",
        "[3602879701896397, 36028797018963968, 3, 4]",
    );
    eq("[Complex(1, 2).numerator, Complex(1, 2).denominator, Complex(0.5, 0.25).numerator, Complex(0.5, 0.25).denominator]", "[(1+2i), 1, (2+1i), 4]");
    eq("[Complex(Rational(1, 3), Rational(1, 4)).numerator, Complex(Rational(1, 3), Rational(1, 4)).denominator]", "[(4+3i), 12]");
}

#[test]
fn the_in_place_string_and_hash_mutators_answer_what_mri_answers() {
    // `succ!`/`next!`/`clear` did not exist. Unlike the other bang mutators they
    // always answer SELF -- there is no "nothing changed" nil.
    eq("s = \"abc\".dup; [s.succ!, s]", "[\"abd\", \"abd\"]");
    eq("s = \"\".dup; [s.succ!, s]", "[\"\", \"\"]");
    eq("s = \"az\".dup; [s.next!, s]", "[\"ba\", \"ba\"]");
    eq(
        "s = \"abc\".dup; [s.clear, s, s.frozen?]",
        "[\"\", \"\", false]",
    );

    // `Hash#key` (the reverse lookup), `compact!` and `to_proc` were all
    // missing. `compact!` follows the mutator convention `compact` does not:
    // nil when there was nothing to drop.
    eq(
        "h = {a: 1, b: 1}; [h.key(1), h.key(9), h.invert]",
        "[:a, nil, {1 => :b}]",
    );
    eq("h = {a: nil, b: 1}; [h.compact!, h]", "[{b: 1}, {b: 1}]");
    eq("h = {a: 1}; [h.compact!, h]", "[nil, {a: 1}]");

    // `to_proc` is what puts a Hash in block position, so `&hash` had to reach
    // it; anything else in that position is a TypeError, not a bare failure.
    eq("[:a, :b].map(&{a: 1, b: 2})", "[1, 2]");
    eq(
        "h = {a: 1}; [h.to_proc.call(:a), h.to_proc.lambda?, h.to_proc.call(:z)]",
        "[1, true, nil]",
    );
    raises(
        "[1].map(&5)",
        "TypeError",
        "no implicit conversion of Integer into Proc",
    );
    raises(
        "[1].map(&\"x\")",
        "TypeError",
        "no implicit conversion of String into Proc",
    );

    // Blockless, `each_key`/`each_value` answered the RECEIVER, so `to_a` on the
    // result walked the Hash and yielded `[k, v]` pairs instead of keys.
    eq(
        "h = {a: 1, b: 2}; [h.each_key.to_a, h.each_value.to_a]",
        "[[:a, :b], [1, 2]]",
    );
    eq(
        "h = {a: 1, b: 2}; r = []; h.each_key { |k| r << k }; h.each_value { |v| r << v }; r",
        "[:a, :b, 1, 2]",
    );

    // `entries` is Enumerable's spelling of `to_a`; Range and lazy had it, the
    // three most-used receivers did not.
    eq(
        "[[1, 2].entries, {a: 1}.entries, \"ab\".each_char.entries, [1, 2].each_slice(1).entries]",
        "[[1, 2], [[:a, 1]], [\"a\", \"b\"], [[1], [2]]]",
    );
}

#[test]
fn matchdata_answers_the_pattern_matching_protocol() {
    // `deconstruct_keys` did not exist, and `respond_to?` hard-coded Hash as the
    // only builtin answering it -- so `case m; in {x:}` fell through to the next
    // clause instead of matching the named captures.
    eq("m = \"ab\".match(/(?<x>a)(?<y>b)/); [m.deconstruct_keys([:y, :x]), m.deconstruct_keys(nil), m.deconstruct_keys([:z]), m.deconstruct_keys([])]", "[{y: \"b\", x: \"a\"}, {x: \"a\", y: \"b\"}, {}, {}]");
    eq("m = \"ab\".match(/(a)/); m.deconstruct_keys(nil)", "{}");
    eq(
        "m = \"ab\".match(/(?<x>a)(?<y>b)/); case m; in {x:, y:}; [x, y]; end",
        "[\"a\", \"b\"]",
    );
    eq("[\"ab\".match(/a/).respond_to?(:deconstruct_keys), \"ab\".match(/a/).respond_to?(:deconstruct), 5.respond_to?(:deconstruct_keys)]", "[true, true, false]");
}

#[test]
fn every_object_that_can_carry_a_singleton_answers_singleton_class() {
    // `singleton_class` existed on classes alone. That was not only a reflection
    // gap: `class << obj; attr_accessor :q; end` compiles to
    // `obj.singleton_class.class_eval`, so the idiom raised NoMethodError for
    // EVERY receiver.
    eq(
        "[nil.singleton_class, true.singleton_class, false.singleton_class]",
        "[NilClass, TrueClass, FalseClass]",
    );
    eq("class C0; end; [C0.new.singleton_class.superclass, \"s\".singleton_class.superclass, [1].singleton_class.superclass, ({a: 1}).singleton_class.superclass]", "[C0, String, Array, Hash]");
    eq(
        "class C1; end; C1.singleton_class.superclass",
        "#<Class:Object>",
    );
    eq(
        "class C2; end; o = C2.new; class << o; attr_accessor :q; end; o.q = 5; o.q",
        "5",
    );
    eq(
        "s = \"x\".dup; class << s; attr_accessor :q; end; s.q = 1; [s.q, s]",
        "[1, \"x\"]",
    );
    eq(
        "class C3; end; o = C3.new; o.singleton_class.define_method(:w) { 9 }; o.w",
        "9",
    );
    eq("class C4; end; o1 = C4.new; o2 = C4.new; class << o1; def z; 1; end; end; [o1.respond_to?(:z), o2.respond_to?(:z), o1.singleton_methods]", "[true, false, [:z]]");
    eq("[\"s\".singleton_class.to_s.start_with?(\"#<Class:#<String:0x\"), \"s\".singleton_class.class]", "[true, Class]");

    // Immediates have nowhere to hang a singleton and MRI refuses them. A Symbol
    // and a promoted bignum are heap objects here but immediates in MRI, so they
    // refuse too.
    raises("5.singleton_class", "TypeError", "can't define singleton");
    raises(
        "(2**70).singleton_class",
        "TypeError",
        "can't define singleton",
    );
    raises("1.5.singleton_class", "TypeError", "can't define singleton");
    raises(":s.singleton_class", "TypeError", "can't define singleton");
}

/// A singleton `to_s`/`inspect` — `def obj.m`, `class << obj`, `extend`,
/// `define_singleton_method` — is what interpolation, `puts` and `p` render
/// with, exactly as a class-level one is. The renderers asked only the object's
/// CLASS, so every singleton override printed the default `#<Object>`.
#[test]
fn a_singleton_to_s_or_inspect_is_what_renders_the_object() {
    eq(
        "o = Object.new; def o.to_s = \"sv\"; \"<#{o}>\"",
        "\"<sv>\"",
    );
    eq(
        "o = Object.new; class << o; def to_s = \"cs\"; end; \"#{o}\"",
        "\"cs\"",
    );
    eq(
        "module M; def to_s = \"m\"; end; o = Object.new.extend(M); \"#{o}\"",
        "\"m\"",
    );
    eq(
        "o = Object.new; o.define_singleton_method(:to_s) { \"d\" }; \"#{o}\"",
        "\"d\"",
    );
    eq(
        "o = Object.new; def o.inspect = \"I\"; [o.inspect, [o].inspect]",
        "[\"I\", \"[I]\"]",
    );
    // A singleton beats the class's own definition, and leaves siblings alone.
    eq(
        "class SA; def to_s = \"cls\"; end; a = SA.new; def a.to_s = \"one\"; \"#{a} #{SA.new}\"",
        "\"one cls\"",
    );
}

/// `Array#inspect`, `Array#to_s`, `Hash#inspect` and `Hash#to_s` render an
/// element with its own `inspect`, as `p` already did — they went straight to
/// the host's default and printed `[#<A>]`.
#[test]
fn container_inspect_and_to_s_use_each_elements_own_inspect() {
    eq(
        "class IA; def inspect = \"I\"; end; [IA.new].inspect",
        "\"[I]\"",
    );
    eq(
        "class IB; def inspect = \"I\"; end; [1, [IB.new]].to_s",
        "\"[1, [I]]\"",
    );
    eq(
        "class IC; def inspect = \"I\"; end; {a: IC.new}.inspect",
        "\"{a: I}\"",
    );
    eq(
        "class ID; def inspect = \"I\"; end; \"#{[ID.new]}\"",
        "\"[I]\"",
    );
    // A key renders through its own `inspect` too, bare or inside an Array key.
    eq(
        "class IE; def inspect = \"K\"; end; {IE.new => 1}.to_s",
        "\"{K => 1}\"",
    );
    eq(
        "class IF; def inspect = \"K\"; end; {[IF.new] => 1}.inspect",
        "\"{[K] => 1}\"",
    );
}

/// A plain object used as a Hash key is that object: it comes back out of
/// `keys`/`each`/`key`, and it hashes by identity. It was keyed as its debug
/// spelling, so `keys.first` was the String `"Obj(93)"`.
#[test]
fn an_object_hash_key_is_the_object_itself() {
    eq(
        "class HK; end; a = HK.new; h = {a => 1}; [h.keys.first.class, h.keys.first.equal?(a), h[a]]",
        "[HK, true, 1]",
    );
    eq(
        "class HL; end; a = HL.new; b = HL.new; h = {a => 1, b => 2}; [h.size, h.key(2).equal?(b), h[HL.new]]",
        "[2, true, nil]",
    );
    eq(
        "class HM; end; a = HM.new; h = {a => 1}; h.each { |k, _| break k.equal?(a) }",
        "true",
    );
    eq(
        "pr = proc { 7 }; h = {pr => :x}; [h[pr], h.keys.first.call]",
        "[:x, 7]",
    );
    eq(
        "class HN; end; x = HN.new; [[x, x, HN.new].uniq.size, [x, x].tally.values]",
        "[2, [2]]",
    );
}

/// A nested `(b, c)` group in a parallel-assignment LHS, a leading group, a
/// lone group, and a destructuring `def` parameter — all rejected by the
/// parser before (`expected '=', found ')'`, `expected identifier`).
#[test]
fn nested_destructuring_targets_and_def_params() {
    eq(
        "(a, (b, c)), d = [1, [2, 3]], 4; [a, b, c, d]",
        "[1, 2, 3, 4]",
    );
    eq(
        "a, (b, *c), d = 1, [2, 3, 4], 5; [a, b, c, d]",
        "[1, 2, [3, 4], 5]",
    );
    eq("(a, b) = [3, 4]; [a, b]", "[3, 4]");
    // A scalar in a group's position binds its first name; the rest are nil.
    eq("a, (b, c) = 1, 5; [a, b, c]", "[1, 5, nil]");
    eq(
        "def dp1((a, b), c) = [a, b, c]; dp1([1, 2], 3)",
        "[1, 2, 3]",
    );
    eq(
        "def dp2(x, (y, (z, w))); [x, y, z, w]; end; dp2(1, [2, [3, 4]])",
        "[1, 2, 3, 4]",
    );
    // A statement that merely starts with `(` is still an expression.
    eq("x = 2; (x + 1) * 3", "9");
    eq("(y = 4); y", "4");
}

/// A single right-hand value is destructured through `to_ary` alone, which a
/// Hash, a Range and a Struct do not have: MRI binds the whole value to the
/// first target. Going through `Array()` split a Hash into `[:x, 1]` — in a
/// parallel assignment and in a block's `|(k, v)|` group alike.
#[test]
fn a_single_value_is_destructured_only_through_to_ary() {
    eq("a, b = {x: 1}; [a, b]", "[{x: 1}, nil]");
    eq("a, b = 1..3; [a, b]", "[1..3, nil]");
    eq(
        "S9 = Struct.new(:m, :n); a, b = S9.new(1, 2); [a.class, b]",
        "[S9, nil]",
    );
    eq(
        "r = []; [[1, {y: 2}]].each { |q, (s, t)| r = [s, t] }; r",
        "[{y: 2}, nil]",
    );
    eq(
        "class TA; def to_ary = [7, 8]; end; a, b = TA.new; [a, b]",
        "[7, 8]",
    );
    eq(
        "class TB; def to_a = [7, 8]; end; a, b = TB.new; [a.class, b]",
        "[TB, nil]",
    );
    // A splat still means `to_a`.
    eq("a, b = *(1..3); [a, b]", "[1, 2]");
    raises(
        "class TC; def to_ary = 5; end; a, b = TC.new",
        "TypeError",
        "can't convert TC to Array (TC#to_ary gives Integer)",
    );
}

/// A quoted label — `"key": v`, `'key': v`, `"k#{i}": v` — is a Symbol key in
/// a hash literal and a keyword in a call. It was a parse error in both
/// (`expected '=>', found ':'`).
#[test]
fn a_quoted_label_is_a_symbol_key() {
    eq("{\"b\": 1, \"c d\": 2, 'e': 3}", "{b: 1, \"c d\": 2, e: 3}");
    eq("i = 3; {\"k#{i}\": 1}", "{k3: 1}");
    eq("{\"a\" => 1, \"b\": 2}", "{\"a\" => 1, b: 2}");
    eq("def ql(**o) = o; ql(a: 1, \"b\": 2)", "{a: 1, b: 2}");
    eq("def qm(x:) = x; qm(\"x\": 5)", "5");
    // A ternary's string branch is not a label.
    eq("true ? \"a\" : \"b\"", "\"a\"");
}

/// `*x` is `x.to_a`: `*nil` contributes nothing, a Hash its `[k, v]` pairs, a
/// Struct its members, an object with its own `to_a` that answer. Each of
/// these was spread as ONE element (`[*nil]` was `[nil]`).
#[test]
fn a_splat_expands_through_to_a() {
    eq("[*nil, 1, *nil]", "[1]");
    eq("[*{k: 1, j: 2}]", "[[:k, 1], [:j, 2]]");
    eq("def sp(*a) = a; [sp(*nil), sp(*{k: 1})]", "[[], [[:k, 1]]]");
    eq("SP = Struct.new(:a, :b); [*SP.new(1, 2)]", "[1, 2]");
    eq("class SPT; def to_a = [:t]; end; [*SPT.new, 1]", "[:t, 1]");
    // No `to_a` at all: the object itself, once.
    eq("class SPU; end; [*SPU.new].size", "1");
    eq("[*\"str\", *5]", "[\"str\", 5]");
}

/// Several values, or a splat, assigned to ONE target pack into an Array:
/// `a = 1, 2`, `a = *x`, `a = *x, y`. Both forms were parse errors.
#[test]
fn several_values_or_a_splat_assigned_to_one_target_pack_an_array() {
    eq("a = 1, 2; a", "[1, 2]");
    eq("x = [5]; c = 1, *x; c", "[1, 5]");
    eq("a = *1..3; a", "[1, 2, 3]");
    eq("a = *[1, 2], 3; a", "[1, 2, 3]");
    eq("a = *nil; a", "[]");
    eq("e = *{k: 1}; e", "[[:k, 1]]");
    eq("h = {}; h[:k] = 3, 4; h", "{k: [3, 4]}");
    eq("@pv = 1, 2; @pv", "[1, 2]");
}

/// `pack("U")`/`unpack("U")`: code points to and from UTF-8, pack.c's own
/// one-to-six-byte form and its three decode refusals. Both directions raised
/// `unknown pack directive 'U'`.
#[test]
fn pack_and_unpack_u_convert_code_points_and_utf8() {
    eq("\"a\u{e9}\u{1F600}\".unpack(\"U*\")", "[97, 233, 128512]");
    eq("[233, 97].pack(\"U*\")", "\"\u{e9}a\"");
    eq("[233].pack(\"U\").encoding", "#<Encoding:UTF-8>");
    eq("[0x7fffffff].pack(\"U\").bytesize", "6");
    eq("[0xD800].pack(\"U\").bytes", "[237, 160, 128]");
    eq("\"a\u{e9}\u{1F600}\".unpack(\"U2\")", "[97, 233]");
    // Running out of input ends the directive: no trailing nil.
    eq("\"ab\".unpack(\"U*U\")", "[97, 98]");
    raises(
        "[-1].pack(\"U\")",
        "RangeError",
        "pack(U): value out of range",
    );
    raises(
        "[0xff].pack(\"C\").unpack(\"U\")",
        "ArgumentError",
        "malformed UTF-8 character",
    );
    raises(
        "[0xc3].pack(\"C\").unpack(\"U\")",
        "ArgumentError",
        "malformed UTF-8 character (expected 2 bytes, given 1 bytes)",
    );
    raises(
        "[0xC0, 0x80].pack(\"C*\").unpack(\"U\")",
        "ArgumentError",
        "redundant UTF-8 sequence",
    );
}

/// `Integer#chr(enc)` is a character OF that encoding. With UTF-8 it reaches
/// every scalar value — `0x1F600.chr("UTF-8")` raised `out of char range`,
/// and `233.chr(Encoding::UTF_8)` answered the byte `"\xE9"`.
#[test]
fn integer_chr_with_an_encoding_answers_a_character_of_it() {
    eq("0x1F600.chr(\"UTF-8\")", "\"\u{1F600}\"");
    eq(
        "[233.chr(Encoding::UTF_8), 233.chr(\"utf-8\").bytes]",
        "[\"\u{e9}\", [195, 169]]",
    );
    eq("65.chr(Encoding::UTF_8).encoding", "#<Encoding:UTF-8>");
    eq(
        "[65.chr(\"BINARY\").encoding, 65.chr(\"US-ASCII\").encoding]",
        "[#<Encoding:BINARY (ASCII-8BIT)>, #<Encoding:US-ASCII>]",
    );
    raises(
        "0xD800.chr(\"UTF-8\")",
        "RangeError",
        "invalid codepoint 0xD800 in UTF-8",
    );
    raises(
        "0x110000.chr(\"UTF-8\")",
        "RangeError",
        "1114112 out of char range",
    );
    raises(
        "233.chr(\"US-ASCII\")",
        "RangeError",
        "invalid codepoint 0xE9 in US-ASCII",
    );
}

/// `Array#join` converts a non-Array element through the object's own
/// `to_str`, then `to_ary` (joined recursively), then `to_s`. A user-defined
/// `to_s` used to be ignored in favour of the default `#<Y>` spelling.
#[test]
fn join_converts_elements_through_user_conversions() {
    eq(
        "class Y; def to_s; \"ys\"; end; end; [Y.new, 1, [Y.new]].join(\",\")",
        "\"ys,1,ys\"",
    );
    eq(
        "class S; def to_str; \"st\"; end; def to_s; \"no\"; end; end; \
         class A; def to_ary; [1, [2, 3]]; end; end; [S.new, A.new].join(\"-\")",
        "\"st-1-2-3\"",
    );
}

/// `rescue => target` assigns the exception to a variable of the ENCLOSING
/// scope, so a local survives the `begin` — it used to be a block-local param
/// of the clause and read as an undefined name afterwards — and an `@ivar`
/// target parses. Expected values from ruby 4.0.7.
#[test]
fn a_rescue_binding_is_a_variable_of_the_enclosing_scope() {
    eq("begin; raise \"x\"; rescue => e; end; e.message", "\"x\"");
    eq(
        "def m; begin; raise \"q\"; rescue => e; end; e.message; end; m",
        "\"q\"",
    );
    eq(
        "e = 1; begin; raise \"x\"; rescue => e; end; e.class",
        "RuntimeError",
    );
    eq(
        "begin; raise \"x\"; rescue => @err; end; @err.class",
        "RuntimeError",
    );
    eq(
        "e = nil; [1].each { begin; raise \"q\"; rescue => e; end }; e.message",
        "\"q\"",
    );
    eq(
        "[1].each { begin; raise \"q\"; rescue => zz; end }; defined?(zz)",
        "nil",
    );
}

/// `Exception#full_message(highlight:, order:)` and `#detailed_message` render
/// the report MRI prints for an uncaught exception from the exception's own
/// backtrace; `#backtrace` is nil until one is raised or set, and a nil
/// message defaults to the class name. `full_message(highlight: false)` was
/// refused as one argument too many. Expected values from ruby 4.0.7.
#[test]
fn full_message_renders_the_uncaught_report() {
    let set = "e = ArgumentError.new(\"\"); e.set_backtrace([\"a:1\", \"b:2\", \"c:3\"]); ";
    eq(
        &format!("{set}e.full_message(highlight: false)"),
        "\"a:1: ArgumentError\\n\\tfrom b:2\\n\\tfrom c:3\\n\"",
    );
    eq(
        &format!("{set}e.full_message(highlight: false, order: :bottom)"),
        "\"Traceback (most recent call last):\\n\\t2: from c:3\\n\\t1: from b:2\\na:1: ArgumentError\\n\"",
    );
    eq(
        &format!("{set}e.full_message(highlight: true)"),
        "\"a:1: \\e[1;4mArgumentError\\e[m\\n\\tfrom b:2\\n\\tfrom c:3\\n\"",
    );
    eq(
        "e = RuntimeError.new(\"l1\\nl2\"); e.set_backtrace([\"a:1\"]); e.full_message(highlight: false)",
        "\"a:1: l1 (RuntimeError)\\nl2\\n\"",
    );
    eq(
        "RuntimeError.new(\"l1\\nl2\").detailed_message(highlight: true)",
        "\"\\e[1ml1 (\\e[1;4mRuntimeError\\e[m\\e[1m)\\e[m\\n\\e[1ml2\\e[m\"",
    );
    eq(
        "[RuntimeError.new(nil).message, RuntimeError.new(\"\").detailed_message, RuntimeError.new(\"m\").backtrace]",
        "[\"RuntimeError\", \"unhandled exception\", nil]",
    );
    eq(
        "e = RuntimeError.new(\"q\"); [e.set_backtrace(\"one\"), e.backtrace, e.set_backtrace(nil), e.backtrace]",
        "[[\"one\"], [\"one\"], nil, nil]",
    );
    raises(
        "RuntimeError.new(\"m\").full_message(order: :x)",
        "ArgumentError",
        "expected :top or :bottom as order: :x",
    );
    raises(
        "RuntimeError.new(\"m\").full_message(highlight: 1)",
        "ArgumentError",
        "expected true or false as highlight: 1",
    );
}

/// `obj.extend(M)` makes the object an `M` — `is_a?`, `kind_of?` and `M ===`
/// answer true — and a builtin mixin reaches it: `extend(Enumerable)` gives
/// an object with `each` the whole `map`/`sort` surface (and `respond_to?`
/// agrees), `extend(Comparable)` the `<=>`-derived operators. It used to copy
/// only a user module's own methods. Expected values from ruby 4.0.7.
#[test]
fn extend_makes_the_object_an_instance_of_the_module() {
    eq(
        "module M; def hi = 1; end; module N; include M; end; o = Object.new.extend(N); \
         [o.hi, o.is_a?(N), o.kind_of?(M), N === o, Object.new.is_a?(N)]",
        "[1, true, true, true, false]",
    );
    eq(
        "class K; def each; yield 2; yield 1; end; end; o = K.new.extend(Enumerable); \
         [o.map { _1 * 3 }, o.sort, o.respond_to?(:map), K.new.respond_to?(:map)]",
        "[[6, 3], [1, 2], true, false]",
    );
    eq(
        "class V; attr_reader :v; def initialize(v) = @v = v; def <=>(o) = v <=> o.v; end; \
         a = V.new(1).extend(Comparable); [a < V.new(2), a.clamp(V.new(3), V.new(4)).v]",
        "[true, 3]",
    );
}

/// Composition goes through `#call`, so either half may be a `Method` or any
/// object with `call`, and `Method#>>`/`#<<` compose into a lambda. `Method`
/// had neither operator, and a non-Proc half raised a TypeError. Expected
/// values from ruby 4.0.7.
#[test]
fn composition_accepts_any_callable() {
    eq(
        "sq = ->(x) { x * x }; c = Object.new; def c.call(x) = x + 100; [(sq >> c).(2), (sq << c).(2)]",
        "[104, 10404]",
    );
    eq(
        "def dbl(x) = x * 2; m = method(:dbl); f = m >> ->(x) { x + 1 }; \
         [f.(5), f.lambda?, (m << ->(x) { x + 1 }).(5), [1, 2].map(&(m >> m))]",
        "[11, true, 12, [4, 8]]",
    );
}

/// Equality is `rb_equal`: a user `==` — or the one `Comparable` derives from
/// `<=>`, which answers true for the object itself without asking `<=>` —
/// decides for an element inside an Array or a Hash value, for `include?`,
/// `index`, `count` and `delete`, and `!=` negates the receiver's own `==`.
/// A class that only defines `<=>` without `Comparable` keeps identity. All of
/// these compared structurally or by identity. Expected values from ruby 4.0.7.
#[test]
fn equality_runs_the_elements_own_eq() {
    eq(
        "class T; include Comparable; attr_reader :d; def initialize(d) = @d = d; \
         def <=>(o) = d <=> o.d; end; x = T.new(1); y = T.new(1); \
         [[x].include?(y), [x].index(y), [x] == [y], [x].count(y), {k: x} == {k: y}, \
         [x].delete(y).equal?(x), [[x]] != [[y]], x.==(y), x.send(:!=, y)]",
        "[true, 0, true, 1, true, true, false, true, false]",
    );
    eq(
        "class U; attr_reader :d; def initialize(d) = @d = d; \
         def ==(o) = o.is_a?(U) && d == o.d; end; \
         [[U.new(1)] == [U.new(1)], U.new(1) != U.new(1), [1, U.new(2)].include?(U.new(2)), [U.new(1)] == [1]]",
        "[true, false, true, false]",
    );
    eq(
        "class Z; def <=>(o) = 0; end; [Z.new == Z.new, Z.new != Z.new]",
        "[false, true]",
    );
    eq(
        "class W; include Comparable; def <=>(o) = raise(\"no\"); end; w = W.new; [w == w, w.==(w)]",
        "[true, true]",
    );
}

/// Enumerable derives `to_set`, `each_entry`, `compact`, `minmax_by`,
/// `slice_after`, `slice_before`, `cycle` and `chain` from a class's `each`
/// too — all eight raised NoMethodError. Expected values from ruby 4.0.7.
#[test]
fn enumerable_derives_the_remaining_each_methods() {
    let n = "class N; include Enumerable; def each; yield 3; yield nil; yield 1; yield 2; end; end; n = N.new; ";
    eq(
        &format!("{n}[n.to_set, n.each_entry.to_a, n.compact, n.compact.minmax_by {{ -_1 }}]"),
        "[Set[3, nil, 1, 2], [3, nil, 1, 2], [3, 1, 2], [3, 1]]",
    );
    eq(
        &format!("{n}[n.chain([9]).to_a, n.cycle.first(5), n.cycle(2).to_a.size, n.respond_to?(:to_set)]"),
        "[[3, nil, 1, 2, 9], [3, nil, 1, 2, 3], 8, true]",
    );
    let m =
        "class M; include Enumerable; def each; yield 3; yield 1; yield 2; end; end; m = M.new; ";
    eq(
        &format!("{m}[m.slice_after(&:odd?).to_a, m.slice_before(&:even?).to_a]"),
        "[[[3], [1], [2]], [[3, 1], [2]]]",
    );
}

/// An anonymous class (`Class.new(StandardError)`) is named `#<Class:N>`,
/// which the ancestry walk read as the METACLASS of a class called `N`, so
/// its real superclass chain was lost: `rescue StandardError` (and a bare
/// `rescue`) missed an instance of it. Expected values from ruby 4.0.7.
#[test]
fn an_anonymous_class_keeps_its_superclass_chain() {
    eq(
        "k = Class.new(StandardError) { def message = \"custom\" }; \
         begin; raise k; rescue StandardError => e; [e.message, e.class.superclass]; end",
        "[\"custom\", StandardError]",
    );
    eq(
        "k = Class.new(StandardError); r = begin; raise k, \"m\"; rescue => e; e.message; end; \
         [r, k.ancestors.include?(StandardError), k.singleton_class?, k.singleton_class.singleton_class?]",
        "[\"m\", true, false, true]",
    );
}

/// An object's singleton class reflects what `extend` and `def obj.m` did to
/// it: ancestry is the singleton class, the extended modules (most recent
/// first, each followed by its includes, skipping any already in the chain),
/// then the object's class chain. A later extend wins over an earlier one and
/// a method the object defined itself wins over every extend. Expected values
/// captured from ruby 4.0.7.
#[test]
fn an_object_singleton_class_reflects_extend_and_own_defs() {
    let pre = "module N; def n = :n; end; module M; include N; def hi = :m; end; \
               module P; include N; def hi = :p; end; class A; include Comparable; end; ";
    eq(
        &format!("{pre}a = A.new; a.extend(M); a.extend(P); a.singleton_class.ancestors.drop(1).first(4)"),
        "[P, M, N, A]",
    );
    eq(
        &format!("{pre}a = A.new; a.extend(M); a.extend(P); [a.hi, a.method(:hi).owner, a.method(:n).owner]"),
        "[:p, P, N]",
    );
    eq(
        &format!("{pre}a = A.new; a.extend(M); [a.singleton_class.include?(M), A.new.singleton_class.include?(M)]"),
        "[true, false]",
    );
    eq(
        &format!(
            "{pre}b = A.new; b.extend(Comparable); b.singleton_class.ancestors.drop(1).first(3)"
        ),
        "[A, Comparable, Object]",
    );
    eq(
        &format!("{pre}c = A.new; c.extend(M); c.extend(P); c.extend(M); [c.singleton_class.ancestors.drop(1).first(4), c.hi]"),
        "[[P, M, N, A], :p]",
    );
    eq(
        &format!("{pre}d = A.new; def d.hi = :own; d.extend(M); [d.hi, d.method(:hi).owner == d.singleton_class]"),
        "[:own, true]",
    );
    eq(
        &format!(
            "{pre}e = A.new; e.extend(M); def e.hi(x, y = 1) = :own2; \
             [e.hi(1), e.singleton_class.instance_methods(false), e.singleton_methods.sort, e.method(:hi).arity]"
        ),
        "[:own2, [:hi], [:hi, :n], -2]",
    );
    eq(
        &format!("{pre}f = A.new; f.define_singleton_method(:hi) {{ :blk }}; f.extend(M); f.hi"),
        ":blk",
    );
}

/// `Object#public_method`, `Object#singleton_method` and
/// `Module#included_modules`, with MRI's NameError messages. Expected values
/// captured from ruby 4.0.7.
#[test]
fn public_method_singleton_method_and_included_modules() {
    let k = "class K; def pub = 1; private def priv; end; protected def prot; end; \
             def inspect = \"KI\"; def self.c = 3; end; ";
    eq(&format!("{k}K.new.public_method(:pub).call"), "1");
    raises(
        &format!("{k}K.new.public_method(:priv)"),
        "NameError",
        "method 'priv' for class 'K' is private",
    );
    raises(
        &format!("{k}K.new.public_method(:prot)"),
        "NameError",
        "method 'prot' for class 'K' is protected",
    );
    raises(
        &format!("{k}K.new.public_method(:nope)"),
        "NameError",
        "undefined method 'nope' for class 'K'",
    );
    raises(
        &format!("{k}K.new.singleton_method(:pub)"),
        "NameError",
        "undefined singleton method 'pub' for 'KI'",
    );
    eq(
        &format!("{k}k = K.new; def k.s(a, b=1) = a; [k.singleton_method(:s).arity, k.singleton_method(:s).call(4)]"),
        "[-2, 4]",
    );
    eq(
        &format!("{k}module M; def mm = :mm; end; k = K.new; k.extend(M); [k.singleton_method(:mm).call, k.singleton_method(:mm).owner]"),
        "[:mm, M]",
    );
    eq(
        "o = Object.new; o.define_singleton_method(:q) { 2 }; o.singleton_method(:q).call",
        "2",
    );
    eq(&format!("{k}K.singleton_method(:c).call"), "3");
    raises(
        &format!("{k}K.singleton_method(:new)"),
        "NameError",
        "undefined singleton method 'new' for 'K'",
    );
    raises(
        "class A; def self.x = 1; end; class B < A; end; B.singleton_method(:x)",
        "NameError",
        "undefined singleton method 'x' for 'B'",
    );
    eq(
        "module E; def e = 1; end; class A; extend E; end; A.singleton_method(:e).call",
        "1",
    );
    eq(
        "module M; end; class Z; include M; include Comparable; end; \
         [Z.included_modules, Comparable.included_modules, Integer.included_modules]",
        "[[Comparable, M, Kernel], [], [Comparable, Kernel]]",
    );
}

// Reference answers below were read from MRI 4.0.7 and are stable back to 2.6.

#[test]
fn mixed_integer_float_range_keeps_its_integer_endpoint() {
    eq("Range.new(0, 2.5, true)", "0...2.5");
    eq(
        "r = (1..2.5); [r.begin, r.end, r.to_a, r.size, r.min, r.max]",
        "[1, 2.5, [1, 2], 2, 1, 2.5]",
    );
    eq("(1..2.5).step(0.5).to_a", "[1.0, 1.5, 2.0, 2.5]");
    eq("(1..2.5) == (1.0..2.5)", "true");
    eq(
        "[(1..2.5).eql?(1..2.5), (1..2.5).eql?(1.0..2.5)]",
        "[true, false]",
    );
    eq("(1..2.5).hash == (1..2.5).hash", "true");
    eq("{(1..2.5) => :v}[1..2.5]", ":v");
    raises("(1.5..3).to_a", "TypeError", "can't iterate from Float");
    raises(
        "(1...2.5).max",
        "TypeError",
        "cannot exclude non Integer end value",
    );
}

#[test]
fn immediate_to_s_and_inspect_are_us_ascii() {
    eq(
        "[nil, true, 1, 2**70, 1.5, :a, 3r, Object].map { |v| [v.to_s.encoding.to_s, v.inspect.encoding.to_s] }.flatten.uniq",
        "[\"US-ASCII\"]",
    );
    eq(
        "[[1, :a, nil].inspect.encoding.to_s, [1, \"a\"].inspect.encoding.to_s]",
        "[\"US-ASCII\", \"UTF-8\"]",
    );
    eq("(1..2.5).inspect.encoding.to_s", "\"US-ASCII\"");
    eq(":\"\u{e9}\".to_s.encoding.to_s", "\"UTF-8\"");
    eq("(1.to_s + \"\u{e9}\").encoding.to_s", "\"UTF-8\"");
}

#[test]
fn runtime_raised_error_carries_the_handled_exception_as_cause() {
    eq(
        "begin; raise 'in'; rescue; begin; Integer('z'); rescue => e; e.cause.message; end; end",
        "\"in\"",
    );
    eq(
        "begin; raise 'a'; rescue; end; begin; Integer('z'); rescue => e; e.cause; end",
        "nil",
    );
}

#[test]
fn range_overlap_and_minmax() {
    eq(
        "[(1..5).overlap?(5..7), (1...5).overlap?(5..7), (1.0..2.0).overlap?(1.5..3), \
         (\"a\"..\"c\").overlap?(\"c\"..\"d\"), (1..).overlap?(..1), (1...1).overlap?(1..2), (3..1).overlap?(1..5)]",
        "[true, false, true, true, true, false, false]",
    );
    raises(
        "(1..2).overlap?(1)",
        "TypeError",
        "wrong argument type Integer (expected Range)",
    );
    eq(
        "[(1..5).minmax, (1.0..2.0).minmax, (1..2.5).minmax, (5..1).minmax, (\"a\"..\"c\").minmax]",
        "[[1, 5], [1.0, 2.0], [1, 2.5], [nil, nil], [\"a\", \"c\"]]",
    );
    eq(
        "[(1.0..5.0).cover?(2..3), (1.0..5.0).cover?(1.0...5.0), (1.0...5.0).cover?(1.0..5.0), (1.0..5.0).cover?(3..2)]",
        "[true, true, false, false]",
    );
}

#[test]
fn array_slice_fill_and_float_ended_range_indexes() {
    eq("[1, 2, 3, 4].slice(1, 2)", "[2, 3]");
    eq("[1, 2, 3, 4].slice(1..2)", "[2, 3]");
    eq(
        "a = [1, 2, 3, 4]; [a[1..2.5], a[0...2.5], \"hello\"[1..2.5], a.values_at(1..2.5)]",
        "[[2, 3], [1, 2], \"el\", [2, 3]]",
    );
    eq("[1, 2, 3, 4].fill(0, 1..2)", "[1, 0, 0, 4]");
    eq("[1, 2, 3, 4].fill(7, -2..)", "[1, 2, 7, 7]");
    eq("[1, 2, 3, 4].fill(1..2) { 9 }", "[1, 9, 9, 4]");
    eq("[1, 2, 3].fill(0, 5..6)", "[1, 2, 3, nil, nil, 0, 0]");
    raises(
        "[1, 2, 3].fill(0, -5..1)",
        "RangeError",
        "-5..1 out of range",
    );
}

#[test]
fn ensure_sees_the_propagating_exception_in_dollar_bang() {
    eq(
        "def g; yield; ensure; $saw = $!&.message; end; begin; g { raise 'k' }; rescue; end; [$saw, $!]",
        "[\"k\", nil]",
    );
    eq("def h; yield; ensure; $saw = $!; end; h { 1 }; $saw", "nil");
}

// Expected values below were captured from MRI 4.0.9 (`p(begin; SRC; end)`).
#[test]
fn regex_literal_match_assigns_named_groups_to_locals() {
    eq(
        r#"/(?<yr>\d{4})-(?<mo>\d\d)/ =~ "date: 2024-05"; [yr, mo]"#,
        r#"["2024", "05"]"#,
    );
    // An unmatched optional group binds nil; the expression keeps its value.
    eq(
        r#"r = /(?<a>x)(?<b>y)?/ =~ "zx"; [r, a, b]"#,
        r#"[1, "x", nil]"#,
    );
    // A failed match still declares and nils the local.
    eq(r#"/(?<a>q)/ =~ "zz"; a"#, "nil");
    eq(
        r#"[1, 2].map { |i| /(?<got>\d)/ =~ i.to_s; got }"#,
        r#"["1", "2"]"#,
    );
    eq(r#"/(?<n>a)|(?<n>b)/ =~ "b"; n"#, r#""b""#);
    // Only a static literal on the LEFT assigns, and only names that spell a
    // local variable (not a constant, not a keyword).
    eq(r#"x = "k"; /(?<v>#{x})/ =~ "k"; defined?(v)"#, "nil");
    eq(r#""ab" =~ /(?<z>a)/; defined?(z)"#, "nil");
    eq(
        r#"/(?<Up>a)(?<if>b)/ =~ "ab"; [defined?(Up), $~[:if]]"#,
        r#"[nil, "b"]"#,
    );
    eq(r#"/(?<q>a)/ !~ "a""#, "false");
    eq(r#"/(?<é>b)/ =~ "b"; é"#, r#""b""#);
}

#[test]
fn non_ascii_identifiers_lex_as_names() {
    eq(
        "café = 1; π = 2; [café + π, :Ωmega, {clé: 1}]",
        "[3, :Ωmega, {clé: 1}]",
    );
    eq("Ä = 3; [Ä, defined?(Ä)]", r#"[3, "constant"]"#);
    eq("@ñ = 4; $ü = 5; [@ñ, $ü]", "[4, 5]");
}

#[test]
fn class_singleton_methods_include_extended_and_inherited() {
    eq(
        "module M; def mm; end; end; class C; extend M; def self.cm; end; end; \
         class D < C; def self.dm; end; end; \
         [C.singleton_methods.sort, C.singleton_methods(false), \
          D.singleton_methods.sort, D.singleton_methods(false)]",
        "[[:cm, :mm], [:cm], [:cm, :dm, :mm], [:dm]]",
    );
    eq(
        "class E; private_class_method def self.pv; end; def self.x; end; end; E.singleton_methods",
        "[:x]",
    );
}

#[test]
fn float_rationalize_ports_rb_flt_rationalize() {
    // No eps: half an ulp either side of the exact value, searched exactly
    // (it used to search in f64 with i128 convergents and overflow).
    eq(
        "[0.75.rationalize, -0.3.rationalize, 1e-300.rationalize.denominator.to_s.size, \
          (2.0**60).rationalize, 1e20.rationalize, 0.0.rationalize]",
        "[(3/4), (-3/10), 300, (1152921504606846976/1), (100000000000000000000/1), (0/1)]",
    );
    // With eps: `flt - |eps|` and `flt + |eps|` are Float bounds; an eps too
    // small to move them gives the exact `to_r`.
    eq(
        "[1.333.rationalize(0.01), 0.1.rationalize(1e-20), \
          3.14159.rationalize(Rational(1, 100)), -1.5.rationalize(0.1), 1e20.rationalize(0.5)]",
        "[(4/3), (3602879701896397/36028797018963968), (22/7), (-3/2), (100000000000000000000/1)]",
    );
    raises(
        "Float::INFINITY.rationalize",
        "FloatDomainError",
        "Infinity",
    );
    raises("Float::NAN.rationalize(0.1)", "FloatDomainError", "NaN");
}

#[test]
fn casecmp_folds_ascii_and_casecmp_p_folds_unicode() {
    eq(
        r#"["straße".casecmp?("STRASSE"), "ﬃ".casecmp?("FFI"), "Σ".casecmp?("ς"),
            "ss".b.casecmp?("ß"), "\xC9".b.casecmp?("\xE9".b), "\xC9".b.casecmp?("é")]"#,
        "[true, true, true, true, false, nil]",
    );
    eq(
        r#"["É".casecmp("é"), "aÉ".casecmp("AÉ"), "[".casecmp("a"), "abc".casecmp("AB"),
            "\xC9".b.casecmp("\xE9".b)]"#,
        "[-1, 0, -1, 1, -1]",
    );
}

#[test]
fn case_mapping_options_follow_check_case_options() {
    eq(
        r#"["ΣΑΣ ß ﬃ".downcase(:fold), "ÉaB".swapcase(:ascii), "éaB".capitalize(:ascii),
            "IB".downcase(:lithuanian, :turkic)]"#,
        r#"["σασ ss ffi", "ÉAb", "éab", "ıb"]"#,
    );
    raises(
        r#""AB".upcase(:fold)"#,
        "ArgumentError",
        "option :fold only allowed for downcasing",
    );
    raises(
        r#""AB".downcase(:fold, :ascii)"#,
        "ArgumentError",
        "too many options",
    );
    raises(
        r#""AB".downcase(:turkic, :ascii)"#,
        "ArgumentError",
        "invalid second option",
    );
    raises(
        r#""AB".downcase("ascii")"#,
        "ArgumentError",
        "invalid option",
    );
}

#[test]
fn float_to_s_breaks_shortest_digit_ties_to_even() {
    eq(
        "[1e15 + 0.25, 1e15 + 0.75, 1e15 + 1.25, (1e15 + 0.25).to_s, 2.5e-323, 0.1 + 0.2]",
        r#"[1000000000000000.2, 1000000000000000.8, 1000000000000001.2, "1000000000000000.2", 2.5e-323, 0.30000000000000004]"#,
    );
}
