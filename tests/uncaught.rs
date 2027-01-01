//! Uncaught-exception stderr formatting, driven through the `ruby` binary.
//!
//! An uncaught Ruby exception must print in MRI's shape
//! (`<src>:<line>:in '<ctx>': <msg> (<Class>)` followed by tab-indented
//! `from <src>:<line>:in '<ctx>'` backtrace lines) and exit non-zero — not the
//! old terse `ruby: <msg>`. The exact strings below were produced by MRI 4.0.6
//! (`ruby -e …` / `ruby file.rb`) and frozen here; a regression in the printer,
//! the per-op line tagging, or the frame-context labels fails this test.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

fn fresh_file(tag: &str, body: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let p = std::env::temp_dir().join(format!(
        "rubylang_uncaught_{}_{}_{}.rb",
        tag,
        std::process::id(),
        n
    ));
    std::fs::write(&p, body).unwrap();
    p
}

/// Run `ruby -e <src>` and return (stderr, success).
fn run_e(src: &str) -> (String, bool) {
    let out = Command::new(env!("CARGO_BIN_EXE_ruby"))
        .arg("-e")
        .arg(src)
        .output()
        .expect("spawn ruby");
    (
        String::from_utf8_lossy(&out.stderr).to_string(),
        out.status.success(),
    )
}

/// Run `ruby <path>` and return (stderr, success).
fn run_file(path: &Path) -> (String, bool) {
    let out = Command::new(env!("CARGO_BIN_EXE_ruby"))
        .arg(path)
        .output()
        .expect("spawn ruby");
    (
        String::from_utf8_lossy(&out.stderr).to_string(),
        out.status.success(),
    )
}

#[test]
fn top_level_raise_prints_mri_shape() {
    // The task's canonical verification case.
    let (stderr, ok) = run_e(r#"raise "x""#);
    assert!(!ok, "an uncaught raise must exit non-zero");
    assert_eq!(stderr, "-e:1:in '<main>': x (RuntimeError)\n");
}

#[test]
fn raise_with_explicit_class_shows_that_class() {
    let (stderr, ok) = run_e(r#"raise ArgumentError, "nope""#);
    assert!(!ok);
    assert_eq!(stderr, "-e:1:in '<main>': nope (ArgumentError)\n");
}

#[test]
fn raise_inside_method_has_backtrace_from_line() {
    // Innermost frame first (`Object#f`), then a `from` line for `<main>`.
    let (stderr, ok) = run_e("def f; raise \"z\"; end; f");
    assert!(!ok);
    assert_eq!(
        stderr,
        "-e:1:in 'Object#f': z (RuntimeError)\n\tfrom -e:1:in '<main>'\n"
    );
}

#[test]
fn multi_frame_backtrace_reports_each_call_line() {
    // A three-deep chain across real source lines: the message line is where the
    // raise fires, each `from` line is where that frame made its call.
    let src = "def outer\n  inner\nend\ndef inner\n  raise \"deep\"\nend\nouter\n";
    let path = fresh_file("chain", src);
    let (stderr, ok) = run_file(&path);
    assert!(!ok);
    let base = path.to_string_lossy();
    assert_eq!(
        stderr,
        format!(
            "{base}:5:in 'Object#inner': deep (RuntimeError)\n\
             \tfrom {base}:2:in 'Object#outer'\n\
             \tfrom {base}:7:in '<main>'\n"
        )
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn no_ruby_prefix_on_uncaught_exception() {
    // The old printer emitted `ruby: <msg>`; MRI never prefixes a program
    // exception, so the stderr must not start with `ruby:`.
    let (stderr, ok) = run_e(r#"raise "boom""#);
    assert!(!ok);
    assert!(
        !stderr.starts_with("ruby:"),
        "unexpected ruby: prefix: {stderr:?}"
    );
    // The absence check alone cannot fail for the right reason: EMPTY stderr,
    // or any wrong diagnostic, also fails to start with `ruby:`. Pin what the
    // line must be, so removing the prefix by removing the printer is caught.
    assert_eq!(stderr, "-e:1:in '<main>': boom (RuntimeError)\n");
}

/// A frame inside a BLOCK is named `block in X`, and one inside nested blocks
/// `block (N levels) in X`, where N counts the block literals the code is
/// written inside and X is the method the outermost of them was written in.
///
/// This is MRI's own naming and it is lexical: `pr` written at the top level and
/// called from inside a method is still `block in <main>`. A method CALLED from
/// inside a block is named for the method, not the block, which is why the label
/// is pushed with the frame depth it was entered at.
///
/// Every expectation is the reference `ruby`'s, taken from `e.backtrace.first`
/// on the same shapes (`ruby 4.0.6`); the uncaught printer puts the same label
/// in its first line.
#[test]
fn a_block_frame_is_named_block_in_its_enclosing_context() {
    for (src, want) in [
        // No block at all.
        (r#"raise "x""#, "'<main>'"),
        // One, two, three deep.
        (r#"[1].each { raise "x" }"#, "'block in <main>'"),
        (
            r#"[1].each { [2].each { raise "x" } }"#,
            "'block (2 levels) in <main>'",
        ),
        (
            r#"[1].each { [2].each { [3].each { raise "x" } } }"#,
            "'block (3 levels) in <main>'",
        ),
        // The enclosing context is the method the block was written in — `#` for
        // an instance method, `.` for a singleton one.
        (
            "class K\n  def m = [1].each { raise \"x\" }\nend\nK.new.m",
            "'block in K#m'",
        ),
        (
            "class K\n  def self.s = [1].each { raise \"x\" }\nend\nK.s",
            "'block in K.s'",
        ),
        (
            "class K\n  def d = [1].each { [2].each { raise \"x\" } }\nend\nK.new.d",
            "'block (2 levels) in K#d'",
        ),
        // A method called FROM a block is named for the method: the block's
        // label is not the innermost frame any more.
        (
            "def where = raise(\"x\")\n[1].each { where }",
            "'Object#where'",
        ),
        // A lambda body is a block body too.
        (r#"l = lambda { raise "x" }; l.call"#, "'block in <main>'"),
    ] {
        let (stderr, ok) = run_e(src);
        assert!(!ok, "an uncaught raise must exit non-zero: {src}");
        let got = stderr
            .split_once(":in ")
            .and_then(|(_, rest)| rest.split_once(':'))
            .map(|(label, _)| label.to_string())
            .unwrap_or_else(|| format!("(no label in {stderr:?})"));
        assert_eq!(got, want, "for {src}");
    }
}

/// An operator that raises reports the line it is written on.
///
/// `**`, `/`, `%`, `<<`, `>>`, `<=>`, `===`, `=~`, `&`, `|` and `^` are Ruby
/// METHODS, so the compiler routes them through method dispatch rather than
/// fusevm's native op — and that one dispatch site emitted its op with line `0`
/// where every other call site passes the line being compiled. `p 1/0` reported
/// `-e:0:in '<main>'` where MRI 4.0.6 reports line 1, and so did every other
/// operator in that list. Nothing else about the message changed, which is why
/// these pin the whole string: the line is what regressed and the rest is what
/// must not move with it.
///
/// The innermost frame is the built-in that raised, at the operator's line,
/// with the caller as a `from` line (tab-indented) — MRI 4.0.8's report:
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p 1/0'
/// -e:1:in 'Integer#/': divided by 0 (ZeroDivisionError)
///     from -e:1:in '<main>'
/// ```
///
/// A USER method's frame is named too, which
/// `raise_inside_method_has_backtrace_from_line` pins and the last case here
/// re-checks for the operator path.
#[test]
fn an_operator_that_raises_reports_its_own_line() {
    let (stderr, ok) = run_e("p 1/0");
    assert!(!ok);
    assert_eq!(
        stderr,
        "-e:1:in 'Integer#/': divided by 0 (ZeroDivisionError)\n\tfrom -e:1:in '<main>'\n"
    );

    let (stderr, ok) = run_e("# a\n# b\np 1/0");
    assert!(!ok);
    assert_eq!(
        stderr,
        "-e:3:in 'Integer#/': divided by 0 (ZeroDivisionError)\n\tfrom -e:3:in '<main>'\n"
    );

    let (stderr, ok) = run_e("# a\np 1 % 0");
    assert!(!ok);
    assert_eq!(
        stderr,
        "-e:2:in 'Integer#%': divided by 0 (ZeroDivisionError)\n\tfrom -e:2:in '<main>'\n"
    );

    let (stderr, ok) = run_e("# a\np 10 ** 10 ** 10");
    assert!(!ok);
    assert_eq!(
        stderr,
        "-e:2:in 'Integer#**': exponent is too large (ArgumentError)\n\tfrom -e:2:in '<main>'\n"
    );

    // Inside a method the operator's line is the body's, and the `from` line is
    // the call — the same shape a `raise` there produces.
    let (stderr, ok) = run_e("# a\ndef f(x)\n  x/0\nend\nf(1)");
    assert!(!ok);
    assert_eq!(
        stderr,
        "-e:3:in 'Integer#/': divided by 0 (ZeroDivisionError)\n\tfrom -e:3:in 'Object#f'\n\tfrom -e:5:in '<main>'\n"
    );
}

/// Run `ruby -e <src>` and return (stdout, stderr, exit code).
fn run_e_full(src: &str) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_ruby"))
        .arg("-e")
        .arg(src)
        .output()
        .expect("spawn ruby");
    (
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
        out.status.code().unwrap_or(-1),
    )
}

/// `at_exit` handlers run last-registered first as the program ends — after a
/// normal end, an `exit`, or an uncaught exception (whose report still
/// prints) — a handler may register another, a handler's `exit` decides the
/// status, and `exit!` skips them. Expected output captured from ruby 4.0.7.
#[test]
fn at_exit_handlers_run_lifo_as_the_program_ends() {
    let (out, err, rc) = run_e_full(
        "at_exit { puts \"h1\" }; at_exit { at_exit { puts \"nested\" }; puts \"h2\" }; puts \"main\"",
    );
    assert_eq!(
        (out.as_str(), err.as_str(), rc),
        ("main\nh2\nnested\nh1\n", "", 0)
    );

    let (out, _, rc) = run_e_full("at_exit { puts \"h1\" }; exit 5");
    assert_eq!((out.as_str(), rc), ("h1\n", 5));

    let (out, err, rc) = run_e_full("at_exit { puts \"h1\"; exit 3 }; raise \"x\"");
    assert_eq!(
        (out.as_str(), err.as_str(), rc),
        ("h1\n", "-e:1:in '<main>': x (RuntimeError)\n", 3)
    );

    let (out, err, rc) = run_e_full("at_exit { raise \"boom\" }; at_exit { puts \"first\" }");
    assert_eq!(
        (out.as_str(), err.as_str(), rc),
        (
            "first\n",
            "-e:1:in 'block in <main>': boom (RuntimeError)\n",
            1
        )
    );

    let (out, _, rc) = run_e_full("at_exit { puts \"no\" }; exit! 4");
    assert_eq!((out.as_str(), rc), ("", 4));
}

/// `abort` raises `SystemExit` (status 1, message the text or "exit") after
/// writing its message, so `ensure` runs, `rescue SystemExit` stops it and
/// `at_exit` handlers run. It used to end the process on the spot.
#[test]
fn abort_raises_system_exit() {
    let (out, err, rc) = run_e_full(
        "begin; abort \"x\"; rescue SystemExit => e; p e.message, e.status; end; \
         at_exit { puts \"ae\" }; begin; abort; ensure; puts \"ens\"; end",
    );
    assert_eq!(
        (out.as_str(), err.as_str(), rc),
        ("\"x\"\n1\nens\nae\n", "x\n", 1)
    );
}

/// `Exception#backtrace` is the frames the raise unwound through, and raising
/// a rescued (or `set_backtrace`) exception again keeps them rather than
/// appending the second unwind. Captured from ruby 4.0.7.
#[test]
fn a_reraised_exception_keeps_its_first_backtrace() {
    let (out, err, rc) = run_e_full(
        "def f; raise \"in f\"; end\n\
         begin; f; rescue => e; end\n\
         p e.backtrace\n\
         def g(x); raise x; end\n\
         begin; g(e); rescue => e3; p e3.backtrace; end\n\
         x = RuntimeError.new(\"s\"); x.set_backtrace([\"z:9\"]); begin; raise x; rescue => y; p y.backtrace; end",
    );
    assert_eq!(
        (out.as_str(), err.as_str(), rc),
        (
            "[\"-e:1:in 'Object#f'\", \"-e:2:in '<main>'\"]\n\
             [\"-e:1:in 'Object#f'\", \"-e:2:in '<main>'\"]\n\
             [\"z:9\"]\n",
            "",
            0
        )
    );
}

/// A `begin`/`rescue`/`ensure` body is not a block literal, so a block written
/// inside one is still `block in <main>` — the begin body used to count as a
/// level and name it `block (2 levels) in <main>`. Captured from ruby 4.0.7.
#[test]
fn a_begin_body_does_not_count_as_a_block_level() {
    let (out, err, rc) = run_e_full(
        "begin; [1].each { raise \"a\" }; rescue => e; puts e.backtrace.first; end\n\
         [1].each { begin; [2].each { raise \"b\" }; rescue => e; puts e.backtrace.first; end }\n\
         begin; x = 1; ensure; [3].each { begin; raise \"c\"; rescue => e; puts e.backtrace.first; end }; end",
    );
    assert_eq!(
        (out.as_str(), err.as_str(), rc),
        (
            "-e:1:in 'block in <main>'\n-e:2:in 'block (2 levels) in <main>'\n-e:3:in 'block in <main>'\n",
            "",
            0
        )
    );
}

/// `Exception#backtrace_locations` answers a `Thread::Backtrace::Location` per
/// recorded frame — the same Array on each read — with MRI's `label`,
/// `base_label` and `absolute_path` (nil for `-e`); nil for an exception never
/// raised or given String frames; `set_backtrace` keeps the raise-time
/// locations and accepts an Array of Locations. Expected output captured from
/// ruby 4.0.7.
#[test]
fn backtrace_locations_answers_a_location_per_frame() {
    let src = r#"class Foo; def bar; baz; end; def baz = raise("x"); def self.k = raise("k"); end
begin; Foo.new.bar; rescue => e
  e.backtrace_locations.each { |l| p [l.path, l.absolute_path, l.lineno, l.label, l.base_label]; p l }
  p e.backtrace_locations.equal?(e.backtrace_locations), e.backtrace_locations[0].class
  e.set_backtrace(["q:1"]); p e.backtrace, e.backtrace_locations.size
end
begin; Foo.k; rescue => e; p e.backtrace_locations.map(&:base_label); end
p RuntimeError.new("y").backtrace_locations
e = RuntimeError.new("z"); e.set_backtrace(["a:1"]); p e.backtrace_locations
begin; raise e; rescue => f; p f.backtrace_locations; end
begin; raise "a"; rescue => e; e2 = RuntimeError.new; e2.set_backtrace(e.backtrace_locations); p e2.backtrace; end"#;
    let (stdout, stderr, code) = run_e_full(src);
    assert_eq!((stderr.as_str(), code), ("", 0));
    assert_eq!(
        stdout,
        r#"["-e", nil, 1, "Foo#baz", "baz"]
"-e:1:in 'Foo#baz'"
["-e", nil, 1, "Foo#bar", "bar"]
"-e:1:in 'Foo#bar'"
["-e", nil, 2, "<main>", "<main>"]
"-e:2:in '<main>'"
true
Thread::Backtrace::Location
["q:1"]
3
["k", "<main>"]
nil
nil
nil
["-e:11:in '<main>'"]
"#
    );
}

/// A class or module body's frame is `<class:C>` / `<module:M>` by the short
/// name, and a block inside one is `block in <class:C>` — not the synthetic
/// method the body runs as. Expected output captured from ruby 4.0.7.
#[test]
fn a_class_body_frame_is_named_class_or_module() {
    let src = r#"module M; class N; begin; raise "n"; rescue => e; p e.backtrace[0]; end; [1].each { begin; raise "b"; rescue => e; p e.backtrace[0]; end }; end
begin; raise "m"; rescue => e; p e.backtrace_locations[0].label; end; end"#;
    let (stdout, stderr, code) = run_e_full(src);
    assert_eq!((stderr.as_str(), code), ("", 0));
    assert_eq!(
        stdout,
        "\"-e:1:in '<class:N>'\"\n\"-e:1:in 'block in <class:N>'\"\n\"<module:M>\"\n"
    );
}

/// An uncaught exception's causes print after it, each with its own backtrace;
/// one never raised is placed at the script. `abort` with no message reports
/// the exception being handled. Expected output captured from ruby 4.0.10.
#[test]
fn causes_are_reported_after_the_exception() {
    let report = |src: &str| {
        let (_, stderr, code) = run_e_full(src);
        (stderr, code)
    };
    assert_eq!(
        report("def f; raise 'deep'; end\nbegin; f; rescue; raise KeyError, 'top'; end"),
        (
            "-e:2:in '<main>': top (KeyError)\n\
             -e:1:in 'Object#f': deep (RuntimeError)\n\
             \tfrom -e:2:in '<main>'\n"
                .to_string(),
            1
        )
    );
    assert_eq!(
        report("raise 'b', cause: RuntimeError.new('a')"),
        (
            "-e:1:in '<main>': b (RuntimeError)\n-e: a (RuntimeError)\n".to_string(),
            1
        )
    );
    assert_eq!(
        report("begin; raise 'a'; rescue; abort; end"),
        ("-e:1:in '<main>': a (RuntimeError)\n".to_string(), 1)
    );
}

/// An uncaught SignalException ends the process by its signal, silently unless
/// it is an Interrupt; `at_exit` handlers still run. Expected output captured
/// from ruby 4.0.10.
#[cfg(unix)]
#[test]
fn a_raised_signal_exception_ends_the_process_by_that_signal() {
    use std::os::unix::process::ExitStatusExt;
    for (src, signal, stdout, stderr) in [
        (
            "raise Interrupt",
            2,
            "",
            "-e:1:in '<main>': Interrupt (Interrupt)\n",
        ),
        ("raise SignalException, 'INT'", 2, "", ""),
        (
            "at_exit { puts 'z' }; raise SignalException, 'TERM'",
            15,
            "z\n",
            "",
        ),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_ruby"))
            .args(["-e", src])
            .output()
            .expect("spawn ruby");
        assert_eq!(out.status.signal(), Some(signal), "{src}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), stdout, "{src}");
        assert_eq!(String::from_utf8_lossy(&out.stderr), stderr, "{src}");
    }
}
