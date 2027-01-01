//! The Ruby object heap and runtime, reached from fusevm through registered
//! builtins (`register_builtin`) and the strict numeric hook.
//!
//! rubylang owns no VM and no JIT: the compiler lowers Ruby to `fusevm::Chunk`,
//! and every Ruby-specific operation the VM can't do natively is a builtin call
//! that lands here. Local variables live in `Rc<RefCell>` environments chained
//! parent-to-child, so a block/lambda captures its defining scope by reference —
//! keeping those variables alive and shared after the method returns (real Ruby
//! closure semantics), while block params stay block-local.
//!
//! Value representation:
//!   - immediate: `Value::Int` (Integer), `Value::Float` (Float),
//!     `Value::Bool` (true/false), `Value::Undef` (nil);
//!   - heap `Value::Obj(u32)` handles: String, Array, Hash, Symbol, Range, Proc
//!     — the reference types, so `a.push(x)` mutates in place like real Ruby.

use fusevm::{Chunk, NumOp, VMResult, Value, VM};
use indexmap::IndexMap;
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

pub use crate::rstr::{RStr, BROKEN_UTF8};

use crate::intercepts::{self, Advice};

/// A local-variable environment, shared (by `Rc`) between a frame and any block
/// or lambda that captures it — so a closure keeps its variables alive after the
/// defining method returns, and closure/enclosing mutations are mutually visible.
/// A block gets its own env whose `parent` is the captured one, so block params
/// are block-local while enclosing variables remain read/writable (Ruby's scope
/// chain). Method frames have no parent (a fresh scope).
pub struct EnvData {
    vars: IndexMap<String, Value>,
    parent: Option<Env>,
}
/// `Arc<Mutex>` (not `Rc<RefCell>`) so the whole object heap is `Send` and can be
/// shared across `Thread`s. Under the GVL only the running thread touches any
/// env, so the mutex is always uncontended (a cheap fast-path lock).
pub type Env = Arc<Mutex<EnvData>>;

fn new_env() -> Env {
    Arc::new(Mutex::new(EnvData {
        vars: IndexMap::new(),
        parent: None,
    }))
}
fn env_with(vars: IndexMap<String, Value>) -> Env {
    Arc::new(Mutex::new(EnvData { vars, parent: None }))
}
fn child_env(parent: Env) -> Env {
    Arc::new(Mutex::new(EnvData {
        vars: IndexMap::new(),
        parent: Some(parent),
    }))
}

/// The lexical + dynamic context a block/lambda captures: its variable
/// environment plus the `self`, block, and method identity in effect where it
/// was written.
#[derive(Clone)]
pub struct Scope {
    locals: Env,
    self_obj: Value,
    block: Option<Value>,
    method_name: Option<String>,
    def_class: Option<String>,
    /// A unique id for the method activation this scope belongs to. A block
    /// captures its defining scope's `frame_id` as its "home"; a non-local
    /// `return` from that block unwinds to the method frame with this id (MRI
    /// block-return semantics), passing through any intermediate yielder frames.
    frame_id: u64,
}

thread_local! {
    static NEXT_FRAME_ID: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
}
/// Allocate a fresh, process-unique method-activation id (for `Scope::frame_id`).
fn next_frame_id() -> u64 {
    NEXT_FRAME_ID.with(|c| {
        let v = c.get();
        c.set(v.wrapping_add(1));
        v
    })
}

impl std::fmt::Debug for Scope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "<scope>")
    }
}

/// `Op::Extended` ids that are NOT builtin dispatches — the DAP debug
/// line-marker. Its id namespace is `Op::Extended(id, _)`, independent of the
/// `ops` builtin ids below (which are dispatched via the extension handler
/// registered by `install`); the marker is a no-op unless the DAP debug hook is
/// installed, so normal runs ignore it.
pub mod ext {
    /// Per-statement source-line marker emitted only in `--dap` compile mode.
    pub const DBG_LINE: u16 = 1;
}

/// Builtin ids emitted by the compiler and registered on every VM.
pub mod ops {
    pub const GETLOCAL: u16 = 1; // [name] -> value
    pub const SETLOCAL: u16 = 2; // [name, value] -> value
    pub const GETIVAR: u16 = 3;
    pub const SETIVAR: u16 = 4;
    pub const GETGVAR: u16 = 5;
    pub const SETGVAR: u16 = 6;
    pub const GETCONST: u16 = 7;
    pub const SETCONST: u16 = 8;
    pub const CALL: u16 = 9; // [name, args...] argc=1+n     -> self/top-level
    pub const CALL_BLK: u16 = 10; // [name, args..., proc] argc=2+n
    pub const CALL_METHOD: u16 = 11; // [recv, name, args...] argc=2+n
    pub const CALL_METHOD_BLK: u16 = 12; // [recv, name, args..., proc] argc=3+n
    pub const MKSTR: u16 = 13; // [parts...] argc=n -> heap String
    pub const MKSYM: u16 = 14; // [name] -> Symbol
    pub const MKARRAY: u16 = 15; // [items...] argc=n -> heap Array
    pub const MKHASH: u16 = 16; // [k,v,...] argc=2n -> heap Hash
    pub const MKRANGE: u16 = 17; // [lo, hi, exclusive] -> Range
    pub const MKPROC: u16 = 18; // [proc_id] -> Proc
    pub const YIELD: u16 = 19; // [args...] argc=n -> block result
    pub const TRUTHY: u16 = 20; // [v] -> Bool (Ruby: only nil/false are falsy)
    pub const INDEX_GET: u16 = 21; // [recv, idx...] argc=1+n
    pub const INDEX_SET: u16 = 22; // [recv, idx..., val] argc=2+n
    pub const TOSTR: u16 = 23; // [v] -> heap String (to_s, for interpolation)
    pub const DEFINED: u16 = 24; // [name] -> Bool (local defined?)
    pub const SIG_BREAK: u16 = 25; // [v] -> halt block, propagate break
    pub const SIG_NEXT: u16 = 26; // [v] -> halt block, block value = v
    pub const SIG_RETURN: u16 = 27; // [v] -> halt method, return v
    pub const GETSELF: u16 = 28; // [] -> current self
    pub const BEGIN: u16 = 29; // [begin_id] -> run begin/rescue/ensure
    pub const SUPER: u16 = 30; // [args...] argc=n -> super with explicit args
    pub const SUPER_FWD: u16 = 31; // [] -> super forwarding the current args
    pub const MKARGS: u16 = 32; // [arrays...] argc=n -> concatenated array (splat)
    pub const CALL_ARR: u16 = 33; // [name, args_array] -> self call, args spread
    pub const CALL_METHOD_ARR: u16 = 34; // [recv, name, args_array] -> method call
    pub const MKREGEX: u16 = 35; // [source, flags, site] -> Regexp
    pub const MKLAMBDA: u16 = 36; // [proc_id] -> Proc (lambda? == true)
    pub const SIG_RETRY: u16 = 37; // [v] -> restart the enclosing begin body
    pub const NO_MATCH: u16 = 38; // [subj] -> raise NoMatchingPatternError
    pub const CALL_ARR_BLK: u16 = 39; // [name, args_array, proc] -> self call + block
    pub const CALL_METHOD_ARR_BLK: u16 = 40; // [recv, name, args_array, proc] -> method + block
    pub const GETCVAR: u16 = 41; // [name] -> class variable of self's class
    pub const SETCVAR: u16 = 42; // [name, value] -> set class variable
    pub const DEFINED_DESC: u16 = 43; // [kind, name] -> `defined?` description or nil
                                      // A non-interpolated literal in a file with no `frozen_string_literal`
                                      // comment (Ruby 3.4+): a chilled String, which warns on its first change.
    pub const MKSTRC: u16 = 64; // [parts...] argc=n -> chilled heap String
    pub const DEFINE_SINGLETON: u16 = 44; // [recv, name, synth] -> :name; def obj.m / def Klass.m
    pub const DEFINE_METHOD_DYN: u16 = 45; // [name, synth] -> :name; def under active eval target
    pub const FIRE_HOOK: u16 = 46; // [module, hook, target] -> nil; inherited/included/extended/prepended
    pub const SUPER_BLK: u16 = 47; // [args..., proc] argc=n+1 -> super with explicit args + a new block
    pub const SUPER_FWD_BLK: u16 = 48; // [proc] -> super forwarding args, with a new block
    pub const MKSTRF: u16 = 49; // [parts...] argc=n -> frozen heap String (frozen_string_literal)
    pub const MKHASH_MERGE: u16 = 50; // [hashes...] argc=n -> one merged Hash (later wins)
                                      // A `break`/`next` inside a construct that compiles to its own chunk (a
                                      // `begin`/`rescue`) can only leave a *signal* behind — it cannot jump to a
                                      // native loop's exit, because that label lives in a different chunk. These
                                      // three let the enclosing native loop pick the signal back up right after
                                      // the nested chunk returns, so the jump happens in the chunk that owns it.
    pub const TAKE_LOOP_NEXT: u16 = 51; // [] -> Bool; consume a pending `next`
    pub const PEEK_LOOP_BREAK: u16 = 52; // [] -> Bool; is a `break` pending?
    pub const TAKE_LOOP_BREAK: u16 = 53; // [] -> the pending `break` value
                                         // `BEGIN` for a `begin` that sits directly in a native loop: identical, except
                                         // a `break`/`next` signal does NOT halt the chunk, so the handoff ops the
                                         // compiler emits right after it get to run and turn the signal into a jump.
    pub const BEGIN_IN_LOOP: u16 = 54; // [begin_id] -> run begin/rescue/ensure
    pub const SIG_REDO: u16 = 55; // [v] -> re-run the current block iteration
    pub const TAKE_LOOP_REDO: u16 = 56; // [] -> Bool; consume a pending `redo`
                                        // A bare-name read the COMPILER proved is a local: the scope has an
                                        // assignment to it at or before this point. Ruby hoists such a name to nil
                                        // from that parse position, so an unset one reads nil and is never retried
                                        // as a zero-arg method call — which is what separates it from `GETLOCAL`,
                                        // whose name might still turn out to be a method.
    pub const GETLOCAL_DECLARED: u16 = 57; // [name] -> value or nil
                                           // Tag the Hash on top of the stack as a call's KEYWORD arguments and leave
                                           // it there. See `Expr::KwArgs`: it is what tells `bind_params` this hash may
                                           // bind to keyword parameters, which a positionally-written Hash may not.
    pub const MARK_KWARGS: u16 = 58; // [hash] -> the same hash
                                     // The argument run a keyword splat contributes when no literal `key: v`
                                     // pair is written beside it (`f(**h)`, `f(...)`): an EMPTY hash passes no
                                     // argument at all, as in MRI, rather than a positional `{}`.
    pub const KWSPLAT_ARGS: u16 = 59; // [kwargs hash] -> [] or [hash]
    pub const BITNOT: u16 = 60; // [v] -> ~v (native Int, else the `~` method)
                                // `method_added` / `singleton_method_added` for methods a class body
                                // defines at compile time, fired at the definition's position.
    pub const METHOD_HOOK: u16 = 61; // [hook, *names] -> nil
                                     // A string literal holding bytes that are not UTF-8 (`"a\xff"`): the first
                                     // operand spells each part's kind (`L` text, `B` bytes in one-char-per-
                                     // byte storage, `I` an interpolated value), led by `F` when it is frozen.
    pub const MKBSTR: u16 = 62; // [kinds, parts...] -> heap String
                                // The Regexp a `/…#{…}/o` literal site built on its first run, or nil.
    pub const REGEX_ONCE: u16 = 63; // [site] -> Regexp | nil
    pub const YIELD_ARR: u16 = 65; // [args array] -> block result (`yield(*a)`)
    pub const SUPER_ARR: u16 = 66; // [args array] -> super with those args
    pub const SUPER_ARR_BLK: u16 = 67; // [args array, proc] -> super with those args + a new block
    pub const DEFINED_CALL: u16 = 68; // [recv, name] -> "method" or nil
}

/// Sentinel bounds for beginless (`..hi`) and endless (`lo..`) ranges, carried
/// through the integer-`Range` representation. The compiler substitutes these
/// for an absent bound; index/iteration code treats them as "start"/"end".
pub const RANGE_BEGINLESS: i64 = i64::MIN;
pub const RANGE_ENDLESS: i64 = i64::MAX;

/// One deferred stage in a lazy-enumerator pipeline.
#[derive(Debug, Clone)]
pub enum LazyOp {
    Map(Value),
    Select(Value),
    Reject(Value),
    FilterMap(Value),
    FlatMap(Value),
    TakeWhile(Value),
    DropWhile(Value),
    Take(i64),
    Drop(i64),
    /// `zip(a, b, …)` — pairs each element with the same-index element of every
    /// argument array (nil past the end), producing an array per element.
    Zip(Vec<Vec<Value>>),
    /// `uniq` / `uniq { |x| key }` — passes an element through only the first
    /// time its key is seen. The optional block supplies the key; without one
    /// the element is its own key.
    ///
    /// Unlike every other stage this one is STATEFUL across elements, so its
    /// seen-set lives in `LazyState::Uniq` for the duration of one pull rather
    /// than in the op itself: the op is shared by every pull of the pipeline and
    /// must not accumulate between them.
    Uniq(Option<Value>),
    /// `compact` — drops nil elements.
    Compact,
    /// `grep(pat)` / `grep_v(pat)` — keeps (or drops) the elements `pat === x`
    /// selects. The `bool` is true for `grep_v`.
    Grep(Value, bool),
    /// `with_index(offset)` / `each_with_index` — `[element, index]` pairs.
    /// `None` is the `each_with_index` spelling, which takes no offset and
    /// inspects without one. The running index lives in `LazyState::Counter`,
    /// not in the op, since one op is shared by every pull of the pipeline.
    WithIndex(Option<i64>),
    /// `with_object(obj)` / `each_with_object(obj)` — `[element, obj]` pairs.
    /// The `bool` is the `each_with_object` spelling, which inspects under that
    /// name.
    WithObject(Value, bool),
    /// `each_slice(n)` — consecutive groups of `n`, the last one short.
    /// `each_cons(n)` — every sliding window of `n`. Both buffer, so both live
    /// in `LazyState::Buffer` and the slice's short final group is emitted by
    /// `lazy_flush` once the source runs out.
    EachSlice(usize),
    EachCons(usize),
    /// `chunk_while { |a, b| }` / `slice_when { |a, b| }` — accumulate while the
    /// block agrees, emitting a group at each boundary and a final one at the
    /// end. The two are exact opposites: `slice_when` cuts where `chunk_while`
    /// would keep going, which the `bool` selects.
    ChunkWhile(Value, bool),
}

/// How a derived generator reshapes the values its source yields. This is what
/// keeps a block-less enumerator method on an INFINITE source lazy: instead of
/// materializing the source and delegating to Array, the result is another
/// generator that applies `Derive` to the source's values on demand.
#[derive(Debug, Clone)]
pub enum Derive {
    /// Pass values through (block-less `each`/`map`/`select`/… all re-yield the
    /// element sequence unchanged).
    Each,
    /// `each_slice(n)` — consecutive groups of `n` (a short final group only
    /// once the source runs out).
    Slice(usize),
    /// `each_cons(n)` — every sliding window of `n`.
    Cons(usize),
    /// `each_with_index`/`with_index(offset)` — `[value, index]` pairs.
    WithIndex(i64),
    /// `each_with_object(obj)` — `[value, obj]` pairs.
    WithObject(Value),
}

/// What a `Generator`'s `Enumerator#size` answers. MRI keeps the size apart
/// from the values: `Enumerator.new(3) { }` is size 3 whatever it yields, an
/// endless `cycle`/`loop`/`produce` is `Infinity`, and a derived enumerator
/// (`e.each_slice(2)`) asks its source each time (`enumerator.c`'s size fn).
#[derive(Debug, Clone)]
pub enum GenSize {
    /// A fixed answer; `Value::Undef` is nil (unknown).
    Fixed(Value),
    /// A callable (`Enumerator.new(-> { n })`, a `to_enum` size block), called
    /// with these arguments on every `size`.
    Call(Value, Vec<Value>),
    /// The source enumerator's size, reshaped by the derivation.
    Of(Value, Derive),
}

/// A heap object — the Ruby reference types.
/// A `Generator`'s external-iteration state — MRI's `enumerator.c` fiber model.
///
/// The generator block runs inside `fiber`, suspending at every `y << v`, so
/// `Enumerator#next` advances it by exactly one element. `peeked` holds a value
/// that `peek` pulled off the fiber but `next` has not consumed yet (`peek` must
/// not advance). Created on the first `next`/`peek`, dropped by `rewind`.
#[derive(Debug, Clone)]
pub struct GenExt {
    pub fiber: Value,
    pub peeked: Option<Value>,
    /// What the generator block returned once it finished: the `result` of
    /// every `StopIteration` that `next` raises from then on.
    pub result: Value,
}

/// The payload of an [`RObj::ArithSeq`].
///
/// `begin`/`end`/`step` are the values MRI's readers of the same names answer —
/// `end` is `nil` for an endless sequence, `begin` is `nil` for a beginless one,
/// and `step` defaults to 1 for a bare `Range#step`.
#[derive(Debug, Clone)]
pub struct ArithSeq {
    /// What `#inspect` prints. MRI reproduces the CALL, not the values —
    /// `((1..10).step(3))` for `Range#step`, `((1..10).%(3))` for `Range#%`,
    /// `(1.step(10, 3))` for `Numeric#step` — so the three spellings are
    /// distinguishable in output even though they compare `==`. Rendered once at
    /// construction, where the receiver and the argument form are still known.
    pub desc: String,
    pub begin: Value,
    pub end: Value,
    pub step: Value,
    pub exclude_end: bool,
    /// The Enumerator (finite) or Generator (endless) that actually holds the
    /// elements. Every method not answered here is forwarded to it.
    pub inner: Value,
}

/// The generation the memo was filled at, and the chains themselves — see
/// [`RubyHost::ancestry_cache`]. Cleared wholesale when the generation moves,
/// which is cheaper and far easier to get right than tracking which classes an
/// edit could have affected.
#[derive(Default)]
struct AncestryCache {
    gen: u64,
    chains: std::collections::HashMap<(String, bool), Arc<Vec<String>>>,
}

/// Which text around a match `RubyHost::matchdata_text` answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchPart {
    /// `#pre_match` and its global.
    Pre,
    /// `#post_match` and its global.
    Post,
    /// `#string`: the whole subject.
    Subject,
}

#[derive(Debug, Clone)]
pub enum RObj {
    Str(RStr),
    Array(Vec<Value>),
    /// A Hash: its ordered entries, the value returned for a missing key
    /// (`Hash.new(0)` stores `Int(0)`; a plain `{}` stores `Undef`/nil), and an
    /// optional default block (`Hash.new { |h,k| ... }`) called on a miss.
    Hash {
        map: IndexMap<RKey, Value>,
        default: Value,
        default_proc: Option<Value>,
        /// `compare_by_identity` mode: keys hash/compare by object identity.
        by_identity: bool,
    },
    Symbol(String),
    /// A `Set`: insertion-ordered, deduplicated by `RKey` (the value form of a
    /// hash key). Stores the original `Value` for iteration/`to_a`.
    Set(IndexMap<RKey, Value>),
    /// An integer that outgrew `i64` (Ruby auto-promotes; `Integer` has no
    /// fixed width). Kept normalized: never holds a value that fits in `i64`.
    BigInt(num_bigint::BigInt),
    /// An exact rational number, always stored in lowest terms.
    Rational(num_rational::BigRational),
    /// A complex number; the real and imaginary parts keep their own numeric type
    /// (Integer/Float/Rational), matching Ruby.
    Complex {
        re: Value,
        im: Value,
    },
    /// A lazy enumerator: a source (array or range value) plus a pipeline of
    /// deferred operations, pulled on demand by `first`/`take`/`force`/`to_a`.
    Lazy {
        source: Value,
        ops: Vec<LazyOp>,
        /// The object `.lazy` was called on, which `inspect` shows. It differs
        /// from `source` whenever the receiver had to be materialized to feed
        /// the pipeline (a Hash, a Set, an Enumerator).
        origin: Value,
    },
    Range {
        lo: i64,
        hi: i64,
        exclusive: bool,
    },
    /// A Range with Float endpoints, e.g. `1.0..2.0`. Ruby forbids iterating a
    /// Float range directly (`each`/`to_a` raise `TypeError`); it supports
    /// `step`, `min`/`max`/`begin`/`end`, and the containment predicates
    /// (`include?`/`cover?`/`===`).
    FloatRange {
        lo: f64,
        hi: f64,
        exclusive: bool,
    },
    /// A Range with String endpoints, e.g. `'a'..'e'`. Iterated with
    /// `String#succ` succession semantics.
    StrRange {
        lo: String,
        hi: String,
        exclusive: bool,
    },
    /// A Range over arbitrary `<=>`-comparable objects (`IPAddr#to_range`, custom
    /// Comparable). Membership uses `<=>`; iteration uses `succ` (raising if the
    /// endpoints don't provide one, like MRI).
    ObjRange {
        lo: Value,
        hi: Value,
        exclusive: bool,
    },
    /// A block/proc/lambda: its compiled template plus the captured lexical
    /// scope (Ruby blocks read and write the variables of the scope where they
    /// appear, even after that method has returned). `is_lambda` distinguishes a
    /// `->`/`lambda` proc (strict arity, `return` is local) from a plain block.
    /// `kind` carries the derived-proc state produced by `curry`/`>>`/`<<`.
    Proc {
        template: usize,
        scope: Scope,
        is_lambda: bool,
        kind: ProcKind,
        /// The invocation this block was passed to, which is what its `break`
        /// targets — see `enter_block_home`. `None` means "not adopted by any
        /// call", which is deliberately NOT the same as "dead": only an id that
        /// was minted and has since gone off the stack makes a `break` an
        /// orphan, so a proc nothing stamped keeps behaving as it always did.
        home: Option<u64>,
    },
    /// A native proc produced by `Symbol#to_proc` (`&:upcase`): calling it sends
    /// the named method to its first argument (`:upcase.to_proc.call(s)` == `s.upcase`).
    SymProc(String),
    /// A native generator body for a block-less endless `Enumerable#cycle`: driven
    /// with a yielder, it repeats the captured elements forever. The yielder's
    /// limit bounds it for `first(n)`/`take(n)` exactly like a `loop {}` generator.
    CycleProc(Vec<Value>),
    /// A native generator body that raises `class` with `message` the moment it
    /// is driven: the Enumerator a block-less iterator answers on a receiver
    /// that cannot be iterated (`(1.0..2.0).each_slice(2)` is an Enumerator;
    /// iterating it is `TypeError: can't iterate from Float`).
    RaiseProc {
        class: String,
        message: String,
    },
    /// A native generator body yielding `lo, lo+1, lo+2, …` forever: the driving
    /// block of the Enumerator an endless Range (`(1..)`) answers a block-less
    /// enumerator method with. Bounded by the consumer, like `CycleProc`.
    SeqProc(i64),
    /// A native generator body yielding `from`, `from + by`, `from + 2·by`, …
    /// forever: the driving block of the Enumerator a limitless `Numeric#step`
    /// (`1.step(by: 3)`) answers with. Bounded by the consumer, like `SeqProc`.
    /// Integer successors come from `+`, so the sequence keeps its receiver's
    /// numeric class and promotes on overflow exactly as MRI's does. `float`
    /// selects MRI's `ruby_float_step` formula instead — the i-th value is
    /// `i·by + from`, NOT the running sum, and the two disagree on accumulated
    /// error (`0.0.step(by: 0.1).first(7).last` is `0.6000000000000001`).
    /// `Enumerator.produce(init) { |prev| … }` — the successor function of an
    /// endless sequence. Not a yielder block: the user's block computes the NEXT
    /// value from the previous one, so the generator body below is what turns it
    /// into a stream. `init` absent is MRI's no-seed form, where the block is
    /// called once with nil to produce the first value.
    ProduceProc {
        init: Option<Value>,
        block: Value,
    },
    StepProc {
        from: Value,
        by: Value,
        float: bool,
    },
    /// A native generator body that reshapes another generator's values. `src` is
    /// that source generator's own driving block (re-run from the start on each
    /// batch, as generator blocks are pure); `kind` is the transform.
    DeriveProc {
        src: Box<Value>,
        kind: Derive,
    },
    /// A bound `Method` object (`obj.method(:name)`): the captured receiver plus
    /// the method name. `#call(*args)` routes back through dispatch on the stored
    /// receiver; `#to_proc` yields a callable that closes over both.
    Method {
        recv: Value,
        name: String,
        /// An UnboundMethod (`Module#instance_method`, `Method#unbind`), whose
        /// `recv` is the class the method was looked up on rather than an
        /// object. Both forms store a class, so only this flag says whether a
        /// class receiver means "its class method" or "its instance method".
        unbound: bool,
        /// The class whose definition a call runs, set by `UnboundMethod#bind`
        /// and `Method#super_method`: `Base.instance_method(:m).bind(sub)` runs
        /// Base's `m` even though `sub`'s class overrides it.
        via: Option<String>,
    },
    /// A user-defined object: its class name and its instance variables.
    Object {
        class: String,
        ivars: IndexMap<String, Value>,
    },
    /// A reference to a class/module (the value of a constant like `Foo`), used
    /// as the receiver of `Foo.new`, `Foo.name`, etc.
    ClassRef(String),
    /// A compiled regular expression: its Ruby source plus the compiled matcher.
    Regexp {
        source: String,
        /// Shared with every other Regexp built from the same source+flags —
        /// see `compiled_regex`. A Regexp VALUE is still its own object; only
        /// the compiled engine, which is immutable and holds no match state, is
        /// shared.
        re: std::sync::Arc<fancy_regex::Regex>,
        /// The literal Ruby flag letters present at construction (`i`, `m`, `x`),
        /// kept so `Regexp#options`/`#casefold?`/`#to_s` can report them (the
        /// compiled `re` bakes them in and can't be read back).
        flags: String,
    },
    /// The result of a successful `String#match` / `Regexp#match`: the group
    /// captures (index 0 is the whole match; `None` = an unmatched optional
    /// group) plus the text before and after the whole match.
    MatchData {
        groups: Vec<Option<String>>,
        /// `(name, group_index)` for each named capture `(?<name>…)`, so
        /// `MatchData#[:name]` / `#["name"]` resolves to the right group.
        names: Vec<(String, usize)>,
        /// The `[start, end)` BYTE span of each group in the subject, parallel
        /// to `groups` (`None` for a group that did not match). Only the
        /// captured TEXT used to be kept, which is not enough to answer
        /// `#begin`/`#end`/`#offset`: two identical substrings have the same
        /// text and different positions, so the offset cannot be recovered by
        /// searching for the text afterwards.
        ///
        /// Byte offsets are what the engine reports, and the byte-named methods
        /// (`#bytebegin`/`#byteend`/`#byteoffset`) want them unchanged; the
        /// character-named ones convert against the subject, since a Ruby index
        /// counts characters and any multi-byte text makes the two disagree.
        offsets: Vec<Option<(usize, usize)>>,
        pre: String,
        post: String,
        /// The Regexp this match came from, for `#regexp`. `nil` when the match
        /// was produced by an internally-built pattern with no Ruby-level
        /// Regexp object behind it.
        regexp: Value,
        /// The subject's bytes when they are not valid UTF-8 (a String-pattern
        /// `sub`/`gsub` on a broken receiver). `pre`/`post` cannot hold them, so
        /// the text around the match and the character offsets are read from
        /// here, as MRI reads them from the MatchData's own `str`.
        subject: Option<Vec<u8>>,
    },
    /// A concrete `Enumerator`: the yielded values already materialized into a
    /// buffer, plus an external-iteration cursor. Returned by block-less
    /// `each`/`map`/`each_with_index`/… so the result answers both the
    /// Enumerable surface (delegated to `buf`) and external iteration
    /// (`next`/`peek`/`rewind`/`size`). MRI produces these lazily; we eagerly
    /// materialize finite sources, which is faithful for everything except
    /// endless generators.
    Enumerator {
        buf: Vec<Value>,
        cursor: usize,
        /// The method that produced this Enumerator (`each`, `map`, `select`,
        /// …). It selects the re-attach strategy for `with_index`/`with_object`:
        /// `map` collects block results, `select`/`reject` filter, `each`
        /// returns the receiver.
        method: String,
        /// The object this Enumerator iterates, when it is known. `each` answers
        /// it (`[1, 2, 3, 4].each_slice(2).each { }` is `[1, 2, 3, 4]`, not the
        /// slices) and `inspect` shows it, both of which the buffer alone cannot
        /// reconstruct — `each_cons` windows overlap.
        source: Option<Value>,
    },
    /// An `Enumerator::ArithmeticSequence` — what `Range#step`, `Range#%` and
    /// `Numeric#step` answer with, and NOT a plain Enumerator: MRI gives it its
    /// own class with `begin`/`end`/`step`/`exclude_end?` readers and an
    /// `inspect` that reproduces the call that built it (`((1..10).step(3))`),
    /// while a bare Enumerator has none of those.
    ///
    /// The whole Enumerable/external-iteration surface is delegated to the
    /// `inner` Enumerator (or, for an endless sequence, Generator) holding the
    /// elements, so `map`/`select`/`next`/`lazy`/… behave exactly as they
    /// already did and only the sequence-specific methods are answered here.
    ArithSeq(Box<ArithSeq>),
    /// An `Enumerator::Chain` (`e + other`, `Enumerable#chain`): the enumerables
    /// it walks in order, kept as given so `inspect` and `size` read each one.
    /// Iteration goes through a generator over those parts, built per call, so
    /// an endless part is pulled one element at a time.
    EnumChain(Vec<Value>),
    /// A block-based generator (`Enumerator.new { |y| ... }`): the user block
    /// that drives it by sending `<<`/`yield` to a yielder. Bulk operations
    /// (`to_a`/`first`/`take`/`lazy`) re-run the block from the start each time
    /// (blocks are pure/re-runnable).
    ///
    /// External iteration (`next`/`peek`) instead runs the block on a `Fiber`,
    /// as MRI's `enumerator.c` does, so it advances exactly one `y << v` per
    /// `next` — see [`GenExt`]. `materialized` is the older buffer+cursor path,
    /// still used for an endless `cycle` generator, whose fiber would never end.
    Generator {
        block: Value,
        materialized: Option<(Vec<Value>, usize)>,
        ext: Option<GenExt>,
        /// What `Enumerator#size` answers (see [`GenSize`]).
        size: GenSize,
        /// The `inspect` form when it is not the default
        /// `#<Enumerator: #<Enumerator::Generator:0x…>:each>`.
        label: Option<String>,
    },
    /// The native `Enumerator::Yielder` passed to a generator block as `|y|`.
    /// `<<`/`yield` push into the collector `enum_sinks[sink]`; once the buffer
    /// reaches `limit`, `<<`/`yield` raise a break signal to unwind the block,
    /// bounding infinite `loop {}`/`while` generators for `first(n)`/`take(n)`.
    Yielder {
        sink: usize,
        limit: usize,
    },
    /// The `Enumerator::Yielder` handed to a generator block that is running on
    /// an external-iteration `Fiber`: `<<`/`yield` suspend the fiber with the
    /// value instead of buffering it, so the block advances one element per
    /// `Enumerator#next`. No state of its own — `Fiber.yield` finds the running
    /// fiber through `CUR_FIBER`.
    FiberYielder,
    /// A `Fiber` (`Fiber.new { ... }`). Holds only an index into
    /// `RubyHost.fibers`; the corosensei `Coroutine` (neither Clone nor Debug)
    /// cannot live inline in this `#[derive(Clone)]` enum, so it sits in the
    /// side table exactly like `procs`/`enum_sinks`/`around_stack`.
    Fiber {
        id: u32,
    },
    /// A `Binding` (`Kernel#binding`): an index into `RubyHost.bindings`, the
    /// captured `Scope` — which is not `Debug`, so it lives in a side table.
    Binding {
        id: u32,
    },
    /// A `Thread`. Holds an index into `RubyHost.threads` (the `JoinHandle` +
    /// shared result/done flags); the real OS thread lives in that side table.
    Thread {
        id: u32,
    },
    /// An `IO`/`File` object. Holds only an index into `RubyHost.io_handles`;
    /// the underlying `std::fs::File` is neither `Clone` nor storable inline in
    /// this `#[derive(Clone)]` enum, so it lives in the side table exactly like
    /// `fibers`. The cell's discriminant decides whether `class` is `IO` (the
    /// standard streams) or `File` (a `File.open` handle).
    IoHandle {
        id: u32,
    },
    /// A `Time`: exact epoch seconds and the zone it is viewed in (UTC, the
    /// process's local zone, or a fixed offset). See `crate::rtime`.
    Time(crate::rtime::RTime),
    /// A `Date`, stored as whole days since the Unix epoch (1970-01-01 = 0).
    /// Uses the same proleptic-Gregorian calendar as `Time`.
    Date {
        days: i64,
    },
    /// A `DateTime`: an exact instant plus the offset it is viewed at.
    DateTime(crate::date_core::DateTime),
    /// A `SQLite3::Database` handle. Holds only an index into
    /// `RubyHost.db_handles`; the underlying `rusqlite::Connection` is neither
    /// `Clone` nor storable inline in this `#[derive(Clone)]` enum, so it lives
    /// in the side table exactly like `File`/`TCPServer` in `io_handles`.
    Db {
        id: u32,
    },
    /// A `Fiddle::Handle` — a `dlopen`ed shared library. Holds only an index
    /// into `RubyHost.fiddle_libs`; the underlying `libloading::os::unix::Library`
    /// is not `Clone` (it owns the OS `dlopen` handle), so it lives in the side
    /// table exactly like `Db`/`File`.
    FiddleHandle {
        id: u32,
    },
    /// A `Fiddle::Function` — a callable bound to a C function address plus its
    /// runtime signature. All fields are `Clone`, so it rides inline (no side
    /// table): `addr` is the resolved code pointer, `args` the argument
    /// Fiddle type codes, `ret` the return type code (MRI's small integer codes).
    FiddleFunc {
        addr: u64,
        args: Vec<i32>,
        ret: i32,
    },
    /// A `Fiddle::Pointer` — a raw memory address with an optional known byte
    /// `size`. When `owned` is `Some(id)` the pointer owns a heap buffer stored
    /// in `RubyHost.fiddle_mem` (from `Pointer.malloc`/`Pointer[str]`); `#free`
    /// releases it. A pointer returned from a C call (`TYPE_VOIDP` result) has
    /// `owned == None` and borrows memory the callee owns.
    FiddlePtr {
        addr: u64,
        size: i64,
        owned: Option<u32>,
    },
}

/// A heap value as `Marshal.dump` sees it ([`RubyHost::marshal_view`]).
#[derive(Debug, Clone)]
pub enum MarshalView {
    /// A String's bytes and its encoding label (`None` is UTF-8).
    Str {
        bytes: Vec<u8>,
        enc: Option<&'static str>,
    },
    Sym(String),
    Big(num_bigint::BigInt),
    Array(Vec<Value>),
    Hash {
        pairs: Vec<(Value, Value)>,
        default: Value,
        has_proc: bool,
        by_identity: bool,
    },
    Set(Vec<Value>),
    /// Any Range; an endless/beginless end is nil.
    Range {
        lo: Value,
        hi: Value,
        excl: bool,
    },
    Rational(num_rational::BigRational),
    Complex(Value, Value),
    /// The source and MRI's option bits (`i`=1, `x`=2, `m`=4).
    Regexp {
        source: String,
        options: u8,
    },
    Class {
        name: String,
        module: bool,
    },
    Struct {
        class: String,
        members: Vec<String>,
        values: Vec<Value>,
    },
    Object {
        class: String,
        exception: bool,
        ivars: Vec<(String, Value)>,
    },
    /// A `Date`, by its Julian Day Number.
    Date(i64),
    DateTime(crate::date_core::DateTime),
    /// A value Marshal has no representation for here, by class name.
    Other(String),
}

/// Julian Day Number of the Unix epoch (1970-01-01), so `jd = days + this`.
pub const UNIX_EPOCH_JDN: i64 = 2_440_588;

/// Days in month `m` (1..=12) of year `y`, accounting for leap years.
pub fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(y) => 29,
        2 => 28,
        _ => 30,
    }
}

/// Whether `y` is a Gregorian leap year.
pub fn is_leap_year(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

/// Days from the civil calendar date `(y, m, d)` to the Unix epoch
/// (1970-01-01). Howard Hinnant's public-domain algorithm; valid for the full
/// proleptic Gregorian range. `m` is 1..=12, `d` is 1..=31.
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400; // [0, 399]
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    era * 146097 + doe - 719468
}

/// The civil date `(year, month, day)` for a count of days since the Unix
/// epoch. Inverse of [`days_from_civil`] (Hinnant, public domain).
pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// How a `Proc` value behaves when called. `Normal` runs its own template;
/// `Curried`/`Composed` are the derived procs built by `Proc#curry`, `#>>` and
/// `#<<`. Ruby keeps these as ordinary `Proc` instances, so they still route to
/// the Proc dispatcher and report `class == Proc`.
#[derive(Debug, Clone)]
pub enum ProcKind {
    /// Runs the proc's own `template` in its captured `scope`.
    Normal,
    /// A partially-applied proc: it needs `arity` total args and has already
    /// gathered `collected`; when full it runs the base `template`/`scope`.
    Curried { arity: usize, collected: Vec<Value> },
    /// `Method#curry` — the same gathering, but the full call invokes the bound
    /// `target` Method rather than a proc template.
    MethodCurried {
        target: Box<Value>,
        arity: usize,
        collected: Vec<Value>,
    },
    /// Function composition: call `first`, feed its result to `second`.
    /// `f >> g` builds `{ first: f, second: g }`; `f << g` builds `{ first: g,
    /// second: f }`.
    Composed {
        first: Box<Value>,
        second: Box<Value>,
    },
    /// A native collector block (no template) used to materialize a user
    /// `Enumerable`'s elements: calling it appends its argument to
    /// `enum_sinks[usize]` and returns nil. Never escapes to user code.
    Collect(usize),
    /// The native block an Enumerable method hands the receiver's own `each`:
    /// each value yielded goes to the walk of this number
    /// (`crate::builtins::walk_step`). Never escapes to user code.
    Walk(u64),
    /// A native around-advice block (no template): calling it (via `yield` in an
    /// around handler) runs the intercepted method's original body once,
    /// un-advised. `usize` indexes the host's `around_stack`. Never escapes to
    /// user code as a normal proc.
    Around(usize),

    /// The block a block-less `gsub` Enumerator's iteration receives: the
    /// `next`-th call sets `$~` to the `next`-th match, then runs the user's
    /// block (`"a1b2".gsub(/\d/).map { $~.pre_match }`).
    SetsMatch {
        inner: Box<Value>,
        matches: Vec<Value>,
        next: usize,
    },
}

/// A user-defined class: its optional superclass, its instance methods, the
/// modules it `include`s (searched after own methods, before the superclass),
/// the modules it `prepend`s (searched BEFORE own methods), the modules it
/// `extend`s (their instance methods become class methods), and its class
/// methods (`def self.m`).
#[derive(Clone, Default)]
pub struct ClassDef {
    pub superclass: Option<String>,
    pub methods: IndexMap<String, MethodDef>,
    pub includes: Vec<String>,
    pub prepends: Vec<String>,
    pub extends: Vec<String>,
    pub class_methods: IndexMap<String, MethodDef>,
    /// Per-method visibility for the entries this class owns. Public is the
    /// default and is NOT stored, so an absent name means public — which keeps
    /// the map empty for the overwhelmingly common class and makes a reopening
    /// merge a plain extend. Keyed by method name, exactly like MRI's per-entry
    /// visibility (it belongs to the class the method is defined in, not to the
    /// method body, so an inherited method can be made private in a subclass).
    pub visibility: IndexMap<String, Visibility>,
    /// Per-CLASS-method visibility — what `private_class_method :m` records.
    ///
    /// A separate map from [`ClassDef::visibility`] because the two namespaces
    /// are separate in MRI too: the instance entry lives on the class, the class
    /// entry lives on its singleton class, and `private :m` / `private_class_method :m`
    /// on the same name are independent facts. Storing both in one map would let
    /// `private :run` silently hide `self.run`.
    ///
    /// Public is the default and is not stored, so an absent name is public and
    /// the map stays empty for a class that never restricts a class method.
    pub class_visibility: IndexMap<String, Visibility>,
    /// True when this was opened with `module`, not `class` (or created by
    /// `Module.new`). A module is an instance of `Module`, not of `Class`, so
    /// `M.class` is `Module`, `M.is_a?(Class)` is false, and `M` has no
    /// `superclass` — none of which is derivable from the rest of the def, since
    /// a module and a superclass-less class look identical otherwise.
    pub is_module: bool,
}

/// MRI method visibility. Only the two non-default values are ever stored; see
/// [`ClassDef::visibility`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Visibility {
    #[default]
    Public,
    Private,
    Protected,
}

impl Visibility {
    /// The compact form stored in the bytecode cache tuple.
    pub fn as_u8(self) -> u8 {
        match self {
            Visibility::Public => 0,
            Visibility::Private => 1,
            Visibility::Protected => 2,
        }
    }
    /// Inverse of [`Visibility::as_u8`]; an unknown byte reads as public, so a
    /// cache entry from a future writer degrades instead of panicking.
    pub fn from_u8(b: u8) -> Self {
        match b {
            1 => Visibility::Private,
            2 => Visibility::Protected,
            _ => Visibility::Public,
        }
    }
    /// The word MRI puts in `NoMethodError`: `private method 'm' called for …`.
    pub fn word(self) -> &'static str {
        match self {
            Visibility::Public => "public",
            Visibility::Private => "private",
            Visibility::Protected => "protected",
        }
    }
}

/// A `begin`/`rescue`/`ensure` block, compiled to proc templates.
#[derive(Clone)]
pub struct BeginDef {
    pub body: usize,
    pub rescues: Vec<RescueDef>,
    pub ensure: Option<usize>,
}

/// One compiled `rescue` clause.
#[derive(Clone)]
pub struct RescueDef {
    pub classes: Vec<String>,
    /// Proc id of a `rescue *expr` splat body (evaluates to a class or array of
    /// classes), matched at runtime in addition to `classes`. `None` when absent.
    pub splat: Option<usize>,
    pub body: usize,
}

/// The compiled engine for a Ruby pattern, built once per distinct
/// `(source, flags)` and shared by every Regexp value made from it.
///
/// An interpolated regex literal is compiled at every evaluation — `Expr::Regex`
/// lowers to `MKREGEX`, an ordinary op inside whatever loop encloses it — and
/// before literal sites kept their Regexp, so was a static one: so
/// `s =~ /\A[\w.]+@[\w.]+\z/` inside a 50 000-iteration loop parsed and
/// compiled that pattern 50 000 times. A `sample` profile of exactly that loop
/// was almost entirely `regex_syntax::ast::parse`, `regex_automata` NFA
/// construction and `aho_corasick` table building — pattern COMPILATION, with
/// matching nowhere near the top.
///
/// Two things the cache must not break:
///
/// * **The Regexp value stays per object.** Only the engine is shared, and it is
///   immutable and holds no per-match state (`$~` and friends live on the host).
///   Whether an evaluation allocates a new `RObj::Regexp` is decided by its
///   literal site (`RubyHost::regex_sites`), never by this cache, so `#source`,
///   `#options`, identity and freezing are unaffected.
/// * **An invalid pattern raises EVERY time.** The compile ERROR is cached
///   beside the engine, so the second evaluation of a bad pattern raises exactly
///   as the first did rather than silently succeeding on a cache miss-shaped
///   hole.
///
/// Keyed on the pattern TEXT, so `/#{x}/` re-compiles only when the
/// interpolation actually produces a different pattern.
fn compiled_regex(
    source: &str,
    flags: &str,
    inline: &str,
) -> Result<std::sync::Arc<fancy_regex::Regex>, String> {
    /// Cap on distinct patterns held. Interpolated literals can mint a new
    /// pattern per iteration, and an unbounded map would then be a leak; a
    /// program with more live patterns than this simply recompiles as before.
    const MAX_CACHED: usize = 1024;
    type Entry = Result<std::sync::Arc<fancy_regex::Regex>, String>;
    thread_local! {
        /// Keyed by a HASH of (source, flags), with the pattern text kept in the
        /// value and re-checked on every hit.
        ///
        /// Keying on `(String, String)` instead means two String allocations per
        /// lookup, on a path that runs once per regex evaluation — the profile
        /// of a 200 K-iteration match loop showed those allocations plus SipHash
        /// over them. The hash here is FxHash, and a hit compares the stored
        /// text: a collision between two different patterns is caught by that
        /// comparison and simply recompiles, so the shortcut costs nothing in
        /// correctness.
        static CACHE: std::cell::RefCell<rustc_hash::FxHashMap<u64, (String, String, Entry)>> =
            std::cell::RefCell::new(rustc_hash::FxHashMap::default());
    }
    // The FLAGS are part of the key, not just the source: `/a/` and `/a/i` are
    // different engines built from the same text.
    let key = {
        use std::hash::{Hash, Hasher};
        let mut h = rustc_hash::FxHasher::default();
        source.hash(&mut h);
        flags.hash(&mut h);
        h.finish()
    };
    if let Some(hit) = CACHE.with(|c| {
        c.borrow()
            .get(&key)
            .filter(|(s, f, _)| s == source && f == flags)
            .map(|(_, _, e)| e.clone())
    }) {
        return hit;
    }
    let body = ruby_regex_to_fancy(source, flags.contains('x'));
    let full = format!("(?{inline}){body}");
    let entry: Entry = fancy_regex::Regex::new(&full)
        .map(std::sync::Arc::new)
        .map_err(|e| format!("invalid regex /{source}/: {e}"));
    CACHE.with(|c| {
        let mut m = c.borrow_mut();
        if m.len() >= MAX_CACHED {
            m.clear();
        }
        m.insert(key, (source.to_string(), flags.to_string(), entry.clone()));
    });
    entry
}

/// Onigmo's `ONIG_SYN_CAPTURE_ONLY_NAMED_GROUP` rewrite: in a pattern that
/// contains at least one NAMED group, every plain `(…)` group stops capturing.
///
/// Ruby's own documentation states the rule outright — "When a regexp contains a
/// named capture, there are no unnamed captures" (doc/_regexp.rdoc, "Named
/// Captures") — and MRI implements it by AST surgery, not by nulling a slot.
/// `regcomp.c`'s `noname_disable_map` splices an unnamed `ENCLOSE_MEMORY` node
/// out of the tree (`*plink = en->target; onig_node_free(node)`) and renumbers
/// the surviving named groups densely from 1, then hard-sets
/// `reg->num_mem = env->num_named`. So the unnamed group does not become a nil
/// capture — it ceases to exist, and the group COUNT shrinks with it.
///
/// That distinction is the whole reason this is a source rewrite rather than a
/// filter applied to the captures afterwards. `/(?<a>b)(c)/.match("bc")` must
/// report `size` 2 and `to_a` `["bc", "b"]`; a post-filter that merely blanked
/// group 2 would still report 3. Rewriting `(` to `(?:` before compiling makes
/// fancy-regex's own numbering agree with Onigmo's for free, so `to_a`,
/// `captures`, `size`, `[]`, `values_at`, `$1`..`$9` and `$+` all follow without
/// a special case each.
///
/// There is no escape hatch to re-enable numbered capture: `ONIG_OPTION_CAPTURE_GROUP`
/// exists in the C API but MRI never sets it and never exposes it — `re.c`
/// references only `IGNORECASE`, `EXTEND` and `MULTILINE` — so the behavior is
/// unconditional for a Ruby `Regexp`, whether built from a literal or from
/// `Regexp.new`.
///
/// Only unnamed `(` is rewritten. `(?<n>…)`/`(?'n'…)` stay capturing, and every
/// other `(?…)` form — `(?:`, `(?=`, `(?!`, `(?<=`, `(?<!`, `(?>`, `(?i:`,
/// `(?#…)` — is already non-capturing and is passed through untouched. A `(`
/// that is escaped (`\(`), inside a character class (`[(]`), inside a `(?#…)`
/// comment, or inside an `/x`-mode `#` comment is not a group at all, so the
/// scan tracks each of those states rather than matching on the byte alone.
///
/// # The second rewrite: Ruby's inline `m` is fancy-regex's `s`
///
/// Ruby's only regexp options are `i`, `m` and `x`, and its `m` means DOT
/// MATCHES NEWLINE — `/(?s)a/` is a `SyntaxError` ("undefined group option").
/// fancy-regex uses the Perl spelling, where `s` is dot-matches-newline and `m`
/// is *line anchors*. An inline `(?m)` therefore does not fail to compile; it
/// silently means something else, and `"a\nb" =~ /(?m)a.b/` answered `nil`
/// where MRI answers `0`. Every inline flag group is rewritten, so `(?m)`,
/// `(?im:…)` and the `(?-mix:…)` that `Regexp#to_s` emits all keep their Ruby
/// meaning.
/// The named groups of a Ruby pattern, in pattern order (duplicates kept).
/// Empty when the pattern does not compile.
pub fn regex_group_names(source: &str, flags: &str) -> Vec<String> {
    fancy_regex::Regex::new(&ruby_regex_to_fancy(source, flags.contains('x')))
        .map(|re| re.capture_names().flatten().map(str::to_string).collect())
        .unwrap_or_default()
}

fn ruby_regex_to_fancy(source: &str, extended: bool) -> String {
    let decoded = decode_regex_byte_escapes(source);
    let source = decoded.as_ref();
    // The unnamed-group rule is keyed on the pattern containing a named group
    // ANYWHERE — the trigger in regcomp.c is `scan_env.num_named > 0` over the
    // whole regex, with no locality — so the first pass reports it for the
    // second. An inline flag group is enough on its own to require a rewrite.
    let scan = scan_regex_groups(source, extended, None, false);
    if !scan.named && !scan.inline_flags {
        return source.to_string();
    }
    let mut out = String::with_capacity(source.len() + 16);
    scan_regex_groups(source, extended, Some(&mut out), scan.named);
    out
}

/// Onigmo reads `\xHH` in a pattern as a BYTE, so a run of them spelling UTF-8
/// (`/\xC3\xA9/`) matches that character, and a quantifier after it repeats
/// the whole character. fancy-regex reads `\xHH` as a codepoint, so each such
/// run is rewritten to the character it spells. An ASCII byte, and a byte that
/// does not complete a character, keep their escape. The pattern's `source`
/// is untouched; only what is compiled changes.
fn decode_regex_byte_escapes(source: &str) -> std::borrow::Cow<'_, str> {
    if !source.contains("\\x") && !source.contains("\\0") {
        return std::borrow::Cow::Borrowed(source);
    }
    let b = source.as_bytes();
    let hex = |c: u8| (c as char).to_digit(16);
    // One `\xH` / `\xHH` escape at `i`: its byte and its length.
    let escape_at = |i: usize| -> Option<(u8, usize)> {
        if b.get(i) != Some(&b'\\') || b.get(i + 1) != Some(&b'x') {
            return None;
        }
        let d1 = hex(*b.get(i + 2)?)?;
        match b.get(i + 3).and_then(|&c| hex(c)) {
            Some(d2) => Some(((d1 * 16 + d2) as u8, 4)),
            None => Some((d1 as u8, 3)),
        }
    };
    let mut out = String::with_capacity(source.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' {
            // `\0`, `\012`: an octal byte.
            if b.get(i + 1) == Some(&b'0') {
                let digits = b[i + 2..]
                    .iter()
                    .take(2)
                    .take_while(|c| matches!(c, b'0'..=b'7'));
                let (len, byte) = digits.fold((2, 0), |(n, v), c| (n + 1, v * 8 + (c - b'0')));
                out.push_str(&format!("\\x{byte:02x}"));
                i += len;
                continue;
            }
            if escape_at(i).is_none() {
                // Any other escape, `\\` included, passes through whole.
                let len = 1 + source[i + 1..].chars().next().map_or(0, char::len_utf8);
                out.push_str(&source[i..i + len]);
                i += len;
                continue;
            }
            let start = i;
            let mut run = Vec::new();
            let mut ends = Vec::new();
            while let Some((byte, len)) = escape_at(i) {
                run.push(byte);
                i += len;
                ends.push(i);
            }
            // Re-emit the run: valid multibyte characters as themselves, every
            // other byte as the escape that spelled it.
            let mut at = start;
            let mut k = 0;
            for chunk in run.utf8_chunks() {
                for c in chunk.valid().chars() {
                    let n = c.len_utf8();
                    if c.is_ascii() {
                        out.push_str(&source[at..ends[k]]);
                    } else {
                        out.push(c);
                    }
                    at = ends[k + n - 1];
                    k += n;
                }
                for _ in chunk.invalid() {
                    out.push_str(&source[at..ends[k]]);
                    at = ends[k];
                    k += 1;
                }
            }
            continue;
        }
        let len = source[i..].chars().next().map_or(1, char::len_utf8);
        out.push_str(&source[i..i + len]);
        i += len;
    }
    std::borrow::Cow::Owned(out)
}

/// What the detection pass of [`scan_regex_groups`] found.
#[derive(Default)]
struct RegexScan {
    /// The pattern has a named group, so every unnamed `(` stops capturing.
    named: bool,
    /// The pattern has an inline flag group, so its `m` needs translating.
    inline_flags: bool,
}

/// The end of an inline flag group starting at `i` (just past the `(?`), if
/// that is what this is: `[imx-]*` terminated by `)` or `:`.
///
/// The terminator is what separates `(?i)` from `(?i…` — and, more to the
/// point, what keeps `(?<name>…)`, `(?=…)` and `(?>…)` out of this path, since
/// none of their bodies are flag characters.
fn inline_flag_group_end(c: &[char], i: usize) -> Option<usize> {
    let mut j = i;
    while matches!(c.get(j), Some('i') | Some('m') | Some('x') | Some('-')) {
        j += 1;
    }
    match c.get(j) {
        Some(')') | Some(':') if j > i => Some(j),
        _ => None,
    }
}

/// One shared scanner for both passes over a regex source.
///
/// With `out` as `None` it only reports whether a named group is present; with
/// `Some(buf)` it copies the source into `buf`, expanding each unnamed
/// capturing `(` to `(?:`. Sharing the walk keeps the two passes from drifting
/// into disagreeing about what counts as a group.
fn scan_regex_groups(
    source: &str,
    extended: bool,
    mut out: Option<&mut String>,
    suppress_unnamed: bool,
) -> RegexScan {
    let c: Vec<char> = source.chars().collect();
    let mut i = 0;
    let mut scan = RegexScan::default();
    let mut in_class = false;
    // `push` mirrors the source into `out` when rewriting, and is a no-op on the
    // detection pass.
    macro_rules! push {
        ($ch:expr) => {
            if let Some(o) = out.as_deref_mut() {
                o.push($ch);
            }
        };
    }
    while i < c.len() {
        let ch = c[i];
        // A backslash escapes whatever follows, so `\(` and `\[` never open
        // anything. This is checked first, and inside classes too, because an
        // escape is the one construct that outranks every other state.
        if ch == '\\' {
            push!(ch);
            i += 1;
            if i < c.len() {
                push!(c[i]);
                i += 1;
            }
            continue;
        }
        if in_class {
            // `[[:alpha:]]` — the `]` closing a POSIX bracket expression belongs
            // to that expression, not to the enclosing class, so consume the
            // whole `[:…:]` token rather than letting its `]` end the class.
            if ch == '[' && c.get(i + 1) == Some(&':') {
                if let Some(end) =
                    (i + 2..c.len()).find(|&j| c[j] == ':' && c.get(j + 1) == Some(&']'))
                {
                    for &x in &c[i..=end + 1] {
                        push!(x);
                    }
                    i = end + 2;
                    continue;
                }
            }
            if ch == ']' {
                in_class = false;
            }
            push!(ch);
            i += 1;
            continue;
        }
        // `/x` mode: an unescaped `#` outside a class comments out the rest of
        // the line, so neither a `(` nor a `(?<` in it is a group.
        if extended && ch == '#' {
            while i < c.len() && c[i] != '\n' {
                push!(c[i]);
                i += 1;
            }
            continue;
        }
        if ch == '[' {
            // A `]` always closes the class, even immediately: Ruby rejects
            // `/[]]/` with "empty char-class", which is only possible if the
            // first `]` closed an empty `[]`. POSIX's "leading `]` is literal"
            // rule does NOT apply here, so no leading-position special case.
            in_class = true;
            push!(ch);
            i += 1;
            continue;
        }
        if ch == '(' {
            if c.get(i + 1) == Some(&'?') {
                // `(?#…)` is a comment; its body is not pattern text and may
                // hold anything, including an unbalanced `(`.
                if c.get(i + 2) == Some(&'#') {
                    while i < c.len() && c[i] != ')' {
                        push!(c[i]);
                        i += 1;
                    }
                    continue;
                }
                // An inline flag group. Ruby's `m` is dot-matches-newline, which
                // fancy-regex spells `s`; passing it through unchanged turns it
                // into a line-anchor switch instead.
                if let Some(end) = inline_flag_group_end(&c, i + 2) {
                    scan.inline_flags = true;
                    push!('(');
                    push!('?');
                    for &f in &c[i + 2..end] {
                        push!(if f == 'm' { 's' } else { f });
                    }
                    push!(c[end]);
                    i = end + 1;
                    continue;
                }
                // `(?<n>…)` is a named group, but `(?<=…)`/`(?<!…)` are
                // lookbehind — same three-character prefix, opposite meaning.
                let named_here = match c.get(i + 2) {
                    Some('<') => !matches!(c.get(i + 3), Some('=') | Some('!')),
                    Some('\'') => true,
                    _ => false,
                };
                scan.named |= named_here;
                // Every `(?…)` form is either already non-capturing or a named
                // group that keeps capturing, so none of them are rewritten.
                push!('(');
                push!('?');
                i += 2;
                continue;
            }
            // A bare `(` is the only capturing form, and the only thing this
            // rewrite touches.
            if suppress_unnamed {
                push!('(');
                push!('?');
                push!(':');
            } else {
                push!('(');
            }
            i += 1;
            continue;
        }
        push!(ch);
        i += 1;
    }
    scan
}

/// re.c `rb_reg_expr_str`: a pattern as `inspect` and `to_s` write it, between
/// slashes — an unescaped `/` is escaped and a control character spelled out.
pub fn regex_expr_str(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut chars = source.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                out.push(c);
                out.extend(chars.next());
            }
            '/' => out.push_str("\\/"),
            '\t'..='\r' => out.push(c),
            c if c.is_ascii_control() => out.push_str(&format!("\\x{:02X}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Ruby's `Regexp#options` bitmask for a regexp's flag text: `IGNORECASE` 1,
/// `EXTENDED` 2, `MULTILINE` 4.
///
/// This is what decides whether two Regexps are the same value, so it must be
/// computed from the bits and never from the flag TEXT: a literal records the
/// letters in the order they were written, so `/a/im` and `/a/mi` carry
/// different text and identical options, and Ruby calls them equal.
pub fn regex_option_bits(flags: &str) -> u8 {
    let mut bits = 0u8;
    if flags.contains('i') {
        bits |= 1;
    }
    if flags.contains('x') {
        bits |= 2;
    }
    if flags.contains('m') {
        bits |= 4;
    }
    bits
}

thread_local! {
    /// Container heap-id pairs whose structural `==` is currently being decided.
    /// A cycle re-enters the same pair, and MRI answers true for it rather than
    /// recursing; without this the native stack overflows and the process
    /// aborts, which no `rescue` can catch. Thread-local because each Ruby
    /// `Thread` runs its own comparisons.
    static EQ_PAIRS: std::cell::RefCell<Vec<(u32, u32)>> =
        const { std::cell::RefCell::new(Vec::new()) };
    /// The same, for `eql?`. Deliberately a SEPARATE stack: `eql?` falls through
    /// to `==` for anything that is neither a number nor a container, so one
    /// shared stack would let an in-flight `eql?` answer the `==` it delegates
    /// to — which made `class Z; def ==(o); true; end; end; Z.new.eql?(Z.new)`
    /// report true where MRI reports false.
    static EQL_PAIRS: std::cell::RefCell<Vec<(u32, u32)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The heap index of the object an [`RKey::Heap`] was made from. It takes no
/// part in comparing or hashing the key.
#[derive(Debug, Clone, Copy)]
pub struct KeyObj(u32);

impl PartialEq for KeyObj {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl Eq for KeyObj {}
impl std::hash::Hash for KeyObj {
    fn hash<H: std::hash::Hasher>(&self, _: &mut H) {}
}
impl PartialOrd for KeyObj {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for KeyObj {
    fn cmp(&self, _: &Self) -> std::cmp::Ordering {
        std::cmp::Ordering::Equal
    }
}

/// The Numeric and Comparable methods `Complex` undefines (`Init_Complex`).
const COMPLEX_UNDEFINED: &[&str] = &[
    "%",
    "<",
    "<=",
    ">",
    ">=",
    "between?",
    "clamp",
    "div",
    "divmod",
    "floor",
    "ceil",
    "modulo",
    "remainder",
    "round",
    "step",
    "truncate",
    "i",
    "positive?",
    "negative?",
];

/// A hashable Ruby value used as a Hash key. `Ord` is derived purely to give
/// the order-independent containers (`Hash`, `Set`) a canonical element order
/// to sort into; it is not a Ruby-visible ordering.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RKey {
    Int(i64),
    Str(String),
    /// A byte String (tagged, so one character per byte) holding non-ASCII:
    /// its storage with its label, since the same storage under another label
    /// — or as text — denotes different bytes (`255.chr` vs `"ÿ"`) or bytes MRI
    /// does not compare (`"\xff"` vs `"\xff".b`). ASCII content keys as `Str`,
    /// where every label agrees.
    ByteStr(String, &'static str),
    Sym(String),
    Bool(bool),
    Nil,
    FloatBits(u64),
    /// A class/module reference used as a Hash key (`group_by(&:class)`), keyed
    /// by class name so it compares by value and round-trips to a class ref.
    Class(String),
    /// An Array used as a Hash key (`{[1, 2] => v}`), keyed structurally by its
    /// elements (recursively) so equal arrays hash together and round-trip.
    Array(Vec<RKey>),
    /// A Hash used as a Hash key (`{{a: 1} => v}`), keyed by its entries. Ruby's
    /// `Hash#hash` is order-independent (`{a: 1, b: 2}.hash == {b: 2, a: 1}.hash`),
    /// so the pairs are sorted into a canonical order before keying.
    Hash(Vec<(RKey, RKey)>),
    /// A Set used as a Hash key, keyed by its members — likewise sorted, since
    /// a Set is unordered for equality and hashing.
    Set(Vec<RKey>),
    /// An Integer too large for `i64`. A promoted BigInt never holds an
    /// in-range value, so it can never collide with `Int`.
    Big(num_bigint::BigInt),
    /// A Rational, keyed by its lowest-terms value.
    Rational(num_rational::BigRational),
    /// A Complex, keyed by both parts (each of which keeps its own numeric
    /// class, so `Complex(1, 0)` and `Complex(1.0, 0)` are distinct keys).
    Complex(Box<RKey>, Box<RKey>),
    /// A Range used as a Hash key: `(lo, hi, exclusive)` for an Integer range,
    /// or the String/Float endpoint variants.
    Range(i64, i64, bool),
    StrRange(String, String, bool),
    FloatRange(u64, u64, bool),
    /// A Range with arbitrary endpoints (`1..2.5`), keyed by its two endpoint keys.
    ObjRange(Box<RKey>, Box<RKey>, bool),
    /// A Regexp, keyed by `(source, options)` — the same pair `==` compares —
    /// so `/a/` and `/a/` are one Hash key and collapse under `uniq`.
    Regexp(String, u8),
    /// An `Enumerator::ArithmeticSequence`, keyed by the same four readers its
    /// `==` compares (`begin`/`end`/`step`/`exclude_end?`), so `hash` and `eql?`
    /// stay consistent. Its own variant rather than an [`RKey::Array`] of the
    /// four, so a sequence never collides with the plain Array of its parts.
    ArithSeq(Vec<RKey>),
    /// An identity key: the heap-object index of a `Value::Obj`, used when a Hash
    /// is in `compare_by_identity` mode so distinct-but-equal objects (two `[1]`
    /// arrays, two `"ab"` strings) hash as separate keys.
    Identity(u32),
    /// A heap object used as a key: the key it compares and hashes by, and the
    /// object itself, which is what the Hash hands back (`h.keys.first.equal?(k)`).
    /// Strings are not wrapped: a String key is a frozen copy in Ruby too.
    Heap(Box<RKey>, KeyObj),
    /// The stand-in for a container that reaches itself. `[1, a].hash` where
    /// `a` is that very array cannot key its own elements, and MRI still answers
    /// a finite Integer; keying the re-entry as this constant terminates the
    /// walk. Distinct from every other variant, so a recursive container never
    /// collides with a non-recursive one.
    Recursive,
}

/// A compiled method: positional parameter names, the index of a splat
/// (`*rest`) parameter if any, the keyword parameter names (`name:`), and the
/// body chunk. Keyword params are bound from a trailing keyword Hash argument.
#[derive(Clone)]
pub struct MethodDef {
    pub params: Vec<String>,
    pub splat: Option<usize>,
    pub kwparams: Vec<String>,
    /// `**opts` collector parameter name, if any.
    pub kwsplat: Option<String>,
    /// `&blk` block-capture parameter name, if any.
    pub blockparam: Option<String>,
    /// Arity, for the `ArgumentError` MRI raises before the body ever runs.
    /// `req` counts positional params with no default (on both sides of a splat);
    /// `opt` counts the ones with a default; `kwreq` names the keyword params
    /// with no default, in declaration order. A method built by the compiler for
    /// an `attr_*` accessor fills these in the same way a `def` does.
    pub req: u16,
    pub opt: u16,
    /// How many of the `req` params come AFTER the optional ones / the `*rest`
    /// (`d` in `def m(a, b = 1, d)`), which bind from the END of the argument
    /// list. Ruby fixes the order — required, optional, `*rest`, required — so
    /// this and `opt` place every positional parameter.
    pub post: u16,
    pub kwreq: Vec<String>,
    /// The compiled body, SHARED. Every method lookup (`find_method_owner` and
    /// the six resolvers around it) hands back an owned `MethodDef`, so a bare
    /// `Chunk` here made each lookup copy the whole body — a cost proportional to
    /// the method's SIZE, paid on every call whether or not the body ran. An
    /// `Arc` makes that clone a refcount bump; the body is immutable once
    /// compiled, and the two places that do rewrite it (`rebase_program` and the
    /// AOT `native_id` tagging) hold the only reference and go through
    /// `Arc::make_mut`.
    pub chunk: Arc<Chunk>,
    /// Identifies this definition's chunk for VM reuse — see `ChunkId`. Minted
    /// at construction, never serialized: a `MethodDef` read back from the
    /// bytecode cache mints a fresh one, so an id from a previous process can
    /// never collide with one from this one.
    pub chunk_id: u64,
    /// Number of leading positional params bound directly into the body's fusevm
    /// frame slots `0..slot_params` (native-lowerable) instead of the host env.
    /// Non-zero only for a simple signature (all required positional, no defaults/
    /// splat/keyword/block, none captured by a closure) whose body slot-lowers;
    /// the dispatcher seeds those slots with the call's positional args before
    /// running the chunk. 0 = every param is host-bound as usual.
    pub slot_params: u16,
    /// The line the definition starts on — `Method#source_location`'s.
    pub line: u32,
    /// The file the definition was loaded from, set when its program is
    /// merged onto the host (see [`RubyHost::load_program`]). While the body
    /// runs this file is the current one, so `__FILE__`, `require_relative`
    /// and every backtrace frame inside it name where the method was WRITTEN,
    /// not the file that called it. `None` for a method no program carried.
    pub file: Option<Arc<SourceFile>>,
}

/// Where a signature's positional parameters sit. Ruby fixes their order —
/// leading required, optional, `*rest`, trailing required — so the splat's
/// index, the optional count and the trailing-required count place them all.
#[derive(Clone, Copy)]
pub struct PositionalShape {
    pub splat: Option<usize>,
    pub opt: usize,
    pub post: usize,
}

impl MethodDef {
    pub fn positional_shape(&self) -> PositionalShape {
        PositionalShape {
            splat: self.splat,
            opt: self.opt as usize,
            post: self.post as usize,
        }
    }
}

/// What a `Method`/`UnboundMethod` name resolved to, and the module that owns
/// it — the one answer `#arity`, `#owner` and `#parameters` all read.
pub enum MethodShape {
    /// A written `def` (or `attr_*`), and the class/module it was defined in.
    /// Boxed: a `MethodDef` carries a whole compiled chunk, and the other two
    /// variants are a handful of words.
    Def { def: Box<MethodDef>, owner: String },
    /// A `define_method` body (a proc template), and its owner.
    Block { template: usize, owner: String },
    /// A built-in, described by its row in the generated MRI shape table.
    Builtin {
        owner: &'static str,
        arity: i16,
        params: &'static str,
    },
}

/// A proc template's calling shape, without its compiled body — see
/// [`RubyHost::proc_sig`].
#[derive(Clone)]
pub struct ProcSig {
    pub params: Vec<String>,
    /// Index of a `*rest` splat parameter, if any.
    pub splat: Option<usize>,
    pub arity: crate::ast::BlockArity,
}

/// A compiled block template.
#[derive(Clone)]
pub struct ProcDef {
    pub params: Vec<String>,
    /// Index of a `*rest` splat parameter, if any.
    pub splat: Option<usize>,
    pub chunk: Chunk,
    /// The parameter shape as written. A plain block ignores it (blocks bind
    /// leniently), but a lambda — `->`, `lambda { }`, `Method#to_proc`, a
    /// `define_method` body — is arity-checked against it exactly like a `def`,
    /// and `Proc#arity` is computed from it for both.
    pub arity: crate::ast::BlockArity,
    /// How many block literals this one is written inside, counting itself: 1
    /// for `[1].each { … }`, 2 for the inner block of `a.each { b.each { … } }`.
    /// MRI names the frame `block in X`, `block (2 levels) in X`, … from exactly
    /// this LEXICAL count — it is where the block was written, not how deep the
    /// call got.
    pub block_depth: u32,
    /// The line the block literal opens on, for `Proc#source_location` (0 for
    /// a body no literal wrote: a `begin` clause, a synthesized block).
    pub line: u32,
    /// The file the block was written in — see [`MethodDef::file`].
    pub file: Option<Arc<SourceFile>>,
}

/// One method activation (or the top level): its captured scope plus the args it
/// was called with (for a bare `super`).
struct Frame {
    scope: Scope,
    args: Vec<Value>,
    /// The source line currently executing in this frame (updated by the DAP
    /// debug hook at each statement marker; 0 outside `--dap`).
    line: u32,
}

/// A non-local control signal raised by `break`/`next`/`return`/`retry`.
#[derive(Clone)]
enum Signal {
    Break(Value),
    /// A `break` that has left its block for the method that yielded to it, bound
    /// for the call the block was written at: the one that adopted it as this
    /// home (`enter_block_home`). Calls in between must not take it for theirs.
    BreakOut(Value, u64),
    Next(Value),
    /// `return` value plus an optional target frame id. `None` is a local
    /// method-body return (consumed by the enclosing `run_method`); `Some(id)` is
    /// a block's non-local return targeting the method activation with that
    /// `frame_id` — intermediate frames re-propagate it until they match.
    Return(Value, Option<u64>),
    /// `retry` inside a `rescue` clause — restarts the enclosing `begin` body.
    Retry,
    /// `redo` — re-runs the current block iteration (or native loop body) from
    /// the top. Unlike `next`, the iterator does not advance and the loop
    /// condition is not re-tested; unlike `retry`, block-locals keep their
    /// values across the re-run (MRI: `[10].each { y = (y||0)+1; redo if … }`
    /// counts 1, 2, 3).
    Redo,
    /// `throw(tag, value)` — unwinds to the matching `catch(tag)`. The first
    /// field is the tag (matched by object identity, like Ruby), the second the
    /// thrown value (`nil` for a bare `throw tag`).
    Throw(Value, Value),
}

/// A pending around-advice weave: the intercepted call captured so a native
/// `ProcKind::Around` block can re-run it once, plus the around handlers still
/// to be applied (outermost first). Nested arounds each carry the remainder.
#[derive(Clone)]
struct AroundCall {
    handlers: Vec<String>,
    def: MethodDef,
    self_obj: Value,
    args: Vec<Value>,
    block: Option<Value>,
    method_name: Option<String>,
    def_class: Option<String>,
}

/// Brackets the index of a value [`RubyHost::inspect_deferring`] left to user
/// code. No rendering contains it otherwise: `inspect` escapes a NUL.
pub(crate) const DEFERRED: char = '\0';

/// The private hook naming the instance variables `Kernel#inspect` shows.
pub(crate) const INSPECTED_IVARS: &str = "instance_variables_to_inspect";

/// The Ruby runtime.
pub struct RubyHost {
    heap: Vec<RObj>,
    frames: Vec<Frame>,
    globals: IndexMap<String, Value>,
    /// `(class, method)` pairs removed with `undef` / `undef_method`.
    undefined_methods: HashSet<(String, String)>,
    /// `alias $new $old`: the variable each aliased global name stands for.
    global_aliases: HashMap<String, String>,
    /// `$~` of the frame `match_owner` (MRI's per-frame backref svar). Each
    /// method activation has its own; a block shares the one of the frame it
    /// was written in, which is the `frame_id` of the scope it runs in. Other
    /// frames' values wait in `parked_matches` while they are not running, and
    /// the slot follows the running scope on every access (`sync_match_owner`).
    /// The other match globals (`$&`, `` $` ``, `$'`, `$+`, `$1`..) are read off it.
    last_match: Value,
    match_owner: u64,
    parked_matches: HashMap<u64, Value>,
    /// The methods compiled class bodies define, by `(body, singleton, name)`
    /// where `body` is the `__class_body__N` of the opening. A program is loaded
    /// whole, but each method exists only once its line has run.
    body_defs: HashMap<(String, bool, String), MethodDef>,
    /// The definition each UnboundMethod (and the Methods bound from it)
    /// captured when it was made, by heap id.
    method_snapshots: HashMap<u32, (MethodDef, String)>,
    /// Whether any `/…/n` Regexp exists — the cheap test that lets a UTF-8
    /// String's methods skip the binary-Regexp compatibility check.
    binary_regexps: bool,
    /// The encoding each `/…/n` Regexp was last matched under, by heap id —
    /// MRI's `rb_reg_prepare_re` recompiles such a Regexp for the String it
    /// meets, and warns only when that changes it (see
    /// [`RubyHost::prepare_binary_regexp`]).
    binary_regexp_encodings: HashMap<u32, &'static str>,
    /// The one Regexp of each literal site that has run, by the site id
    /// `compiler::assign_regex_sites` gave it: a static literal is one object,
    /// as MRI makes it once at compile time (so a `/…/n` literal in a loop
    /// warns once, and `equal?` holds across evaluations), and so is a
    /// `/…#{…}/o` literal after its first run.
    regex_sites: HashMap<i64, Value>,
    /// The `frame_id` of each required/loaded file's top level. MRI labels
    /// that frame `<top (required)>`, and a block written there
    /// `block in <top (required)>`, for as long as the block lives.
    required_tops: HashSet<u64>,
    /// `Enumerator#feed` state by Enumerator heap id: the value waiting for
    /// the next resume, and (for a buffered Enumerator) what each element got.
    enum_feeds: HashMap<u32, (Option<Value>, Vec<Value>)>,
    /// The matches behind a block-less `gsub` Enumerator's elements, by its heap id.
    enum_matches: HashMap<u32, Vec<Value>>,
    consts: IndexMap<String, Value>,
    // `autoload :Const, "path"`: a constant registered to lazily `require "path"`
    // on first reference. Keyed by the constant's fully-qualified name
    // (`I18n::Backend`). Consumed on the triggering read so the require runs once.
    autoloads: IndexMap<String, String>,
    methods: IndexMap<String, MethodDef>,
    classes: IndexMap<String, ClassDef>,
    begins: Vec<BeginDef>,
    procs: Vec<ProcDef>,
    symbols: IndexMap<String, u32>,
    pub error: Option<String>,
    /// The exception object of the in-flight `raise`, if any (for `rescue`).
    pending_exc: Option<Value>,
    /// Procs registered by `Kernel#at_exit`, in registration order; run LIFO
    /// by [`run_at_exit_handlers`] as the program ends.
    at_exit_procs: Vec<Value>,
    /// MRI-format backtrace frames per exception heap id, accumulated by `abort`
    /// as an exception unwinds (innermost first). Kept off the object itself so
    /// `e.instance_variables` / inspect are unchanged; the exception's heap id is
    /// stable, so a `rescue`/re-raise still finds its trace. Cleared per run
    /// (`reset_host` rebuilds the host).
    exc_backtraces: IndexMap<u32, Vec<String>>,
    /// Exceptions whose backtrace is final: rescued once, or given one by
    /// `set_backtrace`. Raising one again keeps its frames, as MRI does,
    /// instead of appending the re-raise's unwind to them.
    sealed_backtraces: HashSet<u32>,
    /// `Exception#backtrace_locations`, built once the backtrace is sealed so
    /// every read answers the same Array, and kept across `set_backtrace`
    /// (MRI keeps the raise-time locations when the Strings are replaced).
    exc_backtrace_locations: HashMap<u32, Value>,
    /// Exceptions whose backtrace was given as Strings by `set_backtrace`; they
    /// carry no locations, so `backtrace_locations` answers nil.
    string_backtraces: HashSet<u32>,
    /// Whether any byte String (one carrying an encoding — see [`RStr`]) has
    /// been made: the cheap test that lets an all-text program skip asking
    /// each argument about its encoding.
    byte_strings: bool,
    /// The one `Encoding` object per encoding, by canonical name, so
    /// `Encoding::UTF_8.equal?("a".encoding)` holds as in MRI.
    encoding_objects: HashMap<&'static str, Value>,
    /// Encodings loaded since boot that were not loaded AT boot (see
    /// `encoding_table::EncodingInfo::preloaded`).
    loaded_encodings: HashSet<&'static str>,
    signal: Option<Signal>,
    /// The tags of the `catch` blocks currently on the stack, innermost last.
    ///
    /// `throw` needs to know whether a matching `catch` exists BEFORE it
    /// unwinds: Ruby raises `UncaughtThrowError` at the throw site when none
    /// does, which is why `rescue` sees it and an `ensure` above it still runs.
    /// Without this the throw could only be reported after unwinding past every
    /// handler that should have caught it.
    catch_tags: Vec<Value>,
    /// The scope local/`self`/block access targets. `None` = the top frame (a
    /// method body / top level); `Some(scope)` = a captured scope while a block
    /// or lambda that captured it is running.
    active_scope: Option<Scope>,
    /// Heap ids of objects that have been `freeze`d. Ruby's `freeze` records an
    /// object as frozen (and `frozen?` reports it); immutability itself is not
    /// enforced here, but the recorded flag is faithful to `Object#frozen?`.
    frozen: HashSet<u32>,
    /// A LIFO stack of buffers that materialize a user `Enumerable`'s elements:
    /// `new_enum_sink` pushes an empty buffer and hands back a native collector
    /// `Proc`; driving the object's `each` with that block appends every yielded
    /// value here, and `take_enum_sink` reclaims the buffer. A stack (not a single
    /// buffer) so a nested enumerable call inside `each` can't clobber the outer one.
    enum_sinks: Vec<Vec<Value>>,
    /// Arrays that are the PACKED form of a multi-value `y.yield a, b`, by object
    /// id. The pack is an ordinary Array everywhere else; this only records that
    /// the iteration yielded two values, which decides how a block binds them
    /// (see `multi_yield_consume`). Object ids are never reused, so an id here
    /// always names the same pack.
    multi_yield_packs: HashSet<u32>,
    /// Bumped by [`RubyHost::classes_mut`] whenever the class table is opened for
    /// writing, which is what makes [`RubyHost::ancestry_cache`] safe to trust.
    /// Over-invalidating (a method-only edit bumps it too) costs one rebuild;
    /// MISSING a bump would serve a stale ancestor chain, so every mutable path
    /// goes through the one accessor rather than being enumerated by hand.
    class_gen: u64,
    /// Memo for [`RubyHost::builtin_chain`], keyed by the receiver's dispatch
    /// class and whether the lookup is unbound.
    ///
    /// `check_builtin_arity` runs on EVERY builtin method call and walks
    /// `builtin_owner` -> `builtin_chain` -> `expanded_ancestry`, which builds a
    /// fresh `Vec<String>` ancestry and then de-duplicates it through a
    /// `HashSet<String>` — allocating and hashing a string per ancestor, per
    /// call, for a chain that only changes when a class does. A `sample` of a
    /// 6M-iteration `"x".upcase` loop put 2276 of 2410 `dispatch` samples inside
    /// `check_builtin_arity`, over half of them in that dedup alone.
    ///
    /// `RefCell` because the lookups are `&self`; the host is owned by one
    /// thread at a time (the GVL), so there is no contention to lose.
    ancestry_cache: std::cell::RefCell<AncestryCache>,
    /// Hashes that were written as a call's KEYWORD arguments, by object id.
    ///
    /// Ruby 3 separated keywords from positionals, and after parsing the two are
    /// the same Hash — so which one was written has to be recorded. Only a hash
    /// listed here may bind to a callee's keyword parameters; a Hash passed
    /// positionally stays the last positional argument, and the callee's arity
    /// judges it as one. See `Expr::KwArgs` and `bind_params`.
    kwargs_hashes: HashSet<u32>,
    /// Exceptions built by a built-in `initialize` (`KeyError.new(...)`), by
    /// object id. On these an unset `key`/`receiver`/`matchee` raises `no …
    /// is available` as in MRI; an exception raised by rubylang itself answers
    /// nil instead, since not every raise site records those fields.
    initialized_exceptions: HashSet<u32>,
    /// How many block iterations are running over each Hash, by object id —
    /// MRI's `hash_iter_lev`. While it is non-zero the Hash refuses a NEW key.
    hash_iter_lev: HashMap<u32, u32>,
    /// User objects whose class defines its own `hash`, mapped (by heap id) to
    /// the first object seen that is `eql?` to them — see
    /// `crate::builtins::canon_user_keys`. Hash/Set/`uniq` key such an object as
    /// its representative's identity, so two value objects with equal
    /// `hash`/`eql?` are one key, as in MRI. Heap ids are never reused, so an
    /// entry never goes stale by aliasing a newer object.
    user_key_canon: HashMap<u32, u32>,
    /// The representatives registered under each user `hash` value.
    user_key_reps: HashMap<i64, Vec<u32>>,
    /// A LIFO stack of pending around-advice weaves (see `AroundCall`). A native
    /// `ProcKind::Around(idx)` block references `around_stack[idx]`; entries are
    /// valid only for the duration of the top-level around weave that pushed them.
    around_stack: Vec<AroundCall>,
    /// `Struct.new(:a, :b)` definitions: class name → (member names, keyword_init).
    /// Anonymous structs start as `Struct:N` and are renamed when first assigned
    /// to a constant (`Point = Struct.new(...)`).
    struct_defs: IndexMap<String, (Vec<String>, Option<bool>)>,
    /// Struct-def names that are actually `Data.define` value classes.
    data_classes: std::collections::HashSet<String>,
    /// `require` names of the stdlib bundled into the binary (`uri`, `csv`,
    /// `rubygems/version`, …) that have already been compiled and run on this
    /// host. They have no path on disk, so they dedup here instead of through
    /// `$LOADED_FEATURES` — that Array holds the paths the *program* required.
    embedded_stdlib_loaded: std::collections::HashSet<String>,
    /// Native library names `require` has already answered true for (see
    /// [`RubyHost::require_builtin_lib`]).
    builtin_libs_loaded: std::collections::HashSet<String>,
    /// `to_enum`/`enum_for` Enumerators by heap id: the size block and the
    /// method arguments it is called with (no block: `size` is nil).
    enum_size_fns: std::collections::HashMap<u32, (Option<Value>, Vec<Value>)>,
    /// The `inspect` of an Enumerator MRI builds over an `Enumerator::Generator`
    /// (`chunk_while`, `slice_when`, …), which rubylang materializes.
    enum_labels: std::collections::HashMap<u32, String>,
    /// `IO#lineno` per `io_handles` index.
    io_linenos: std::collections::HashMap<u32, i64>,
    /// `IO#sync=` overrides per `io_handles` index; absent means the stream's
    /// default (see [`io_sync`]).
    io_syncs: std::collections::HashMap<u32, bool>,
    struct_counter: u32,
    /// `refine Target do … end` definitions: the refining module → its
    /// `(target class, refinement class)` pairs. A refinement's methods live in
    /// an anonymous class named `#<refinement:Target@Module>`.
    refinement_defs: IndexMap<String, Vec<(String, String)>>,
    /// The `(target, refinement class)` pairs `using` has activated, oldest
    /// first. Activation is process-wide from the `using` call onward.
    active_refinements: Vec<(String, String)>,
    /// The modules `using` has activated, oldest first (`Module.used_modules`).
    used_modules: Vec<String>,
    /// A method name whose refined lookup is skipped once: a refined method's
    /// `super` reaches the class's own definition through this.
    skip_refined: Option<String>,
    /// Class variables (`@@x`): class name → variable name → value. Shared across
    /// the class hierarchy (looked up by walking the superclass chain).
    class_vars: IndexMap<String, IndexMap<String, Value>>,
    /// Class-level instance variables (`@x` where `self` is a class/module, e.g.
    /// inside `def self.m` or `class << self`): class name → variable name →
    /// value. Unlike `@@` class variables these are NOT inherited.
    class_ivars: IndexMap<String, IndexMap<String, Value>>,
    /// Class names in first-`object_id` order; the position is the class's id.
    class_object_ids: IndexMap<String, ()>,
    /// Native attribute accessors declared at runtime (`class_eval { attr_accessor
    /// :x }`, `C.send(:attr_reader, :y)`): class → field → (has_reader, has_writer).
    /// Checked in dispatch as an `@field` get/set, so no bytecode method is
    /// synthesized. Compile-time `attr_*` still builds real methods.
    attr_accessors: IndexMap<String, IndexMap<String, (bool, bool)>>,
    /// `alias_method`s whose target is a native attr accessor, mapping the alias
    /// method name (with any trailing `=`) to the underlying `(field, is_writer)`.
    /// ActiveSupport's `attr_internal` builds `view_runtime`/`view_runtime=` this
    /// way: `attr_writer :_view_runtime; alias_method :view_runtime=, :_view_runtime=`.
    attr_aliases: IndexMap<String, IndexMap<String, (String, bool)>>,

    /// `define_method`-created instance methods: class → name → block Proc.
    define_methods: IndexMap<String, IndexMap<String, Value>>,
    /// Per-object singleton methods (`def obj.m`, `class << obj`, and bare `def`
    /// inside `obj.instance_eval`), keyed by the object's heap id → name → method.
    singleton_methods: IndexMap<u32, IndexMap<String, MethodDef>>,
    /// The modules each object was `extend`ed with (and the modules those
    /// include), per heap id — what makes `obj.is_a?(M)` true after
    /// `obj.extend(M)`, and a builtin mixin (`Enumerable`, `Comparable`) reach
    /// the object.
    /// Stored in MRI's ancestry order: the most recent `extend` first, each
    /// module followed by the modules it includes.
    object_extends: HashMap<u32, Vec<String>>,
    /// The singleton-table entries each object received from an `extend`
    /// rather than from `def obj.m` / `define_singleton_method` — the entries
    /// its singleton class does not own (`instance_methods(false)`,
    /// `Method#owner`), and which a later `extend` may replace.
    extended_singletons: HashMap<u32, HashSet<String>>,
    /// `define_singleton_method`-created singletons: object heap id → name → block
    /// Proc. Proc-based (closes over its defining scope), parallel to
    /// `define_methods` but per-object rather than per-class.
    singleton_define_methods: IndexMap<u32, IndexMap<String, Value>>,
    /// `Klass.define_singleton_method`-created class methods: class name → name →
    /// block Proc. A singleton method on a *class* object is a class method, so it
    /// is inherited by subclasses (looked up through the superclass chain) — unlike
    /// per-object singletons which are keyed by a heap id (recreated per classref).
    class_define_methods: IndexMap<String, IndexMap<String, Value>>,
    /// Instance variables for heap objects that aren't plain `RObj::Object`
    /// (Thread, Fiber, IO, and other native-handle values), keyed by heap id.
    /// ActiveSupport reopens `Thread`/`Fiber` with `attr_accessor
    /// :active_support_execution_state`; without somewhere to store the ivar the
    /// accessor silently drops the value and every request loses its execution
    /// state. `RObj::Object` keeps its own inline `ivars`; this covers the rest.
    obj_ivars: IndexMap<u32, IndexMap<String, Value>>,
    /// The Strings a `pack("p")`/`("P")` result points at, by the result's heap
    /// id — MRI's hidden `__associated__` ivar, which `unpack("p")` reads back
    /// and `dup`/`clone` copy with the other instance variables.
    pack_associates: HashMap<u32, Vec<Value>>,
    /// The chilled Strings (Ruby 3.4+ literals), one bit per heap id: not
    /// frozen, but the first change warns `literal string will be frozen in the
    /// future` under `Warning[:deprecated]` and leaves an ordinary String.
    chilled: Vec<u64>,
    /// The chilled Strings `Symbol#to_s` made, by heap id, with the Symbol's
    /// name: their warning reads `string returned by :sym.to_s will be frozen
    /// in the future`.
    chilled_symbol_strings: HashMap<u32, String>,
    /// `Symbol#name`: one frozen String per Symbol, as MRI's fstring is.
    symbol_names: HashMap<String, Value>,
    /// `alias_method`/`alias` mappings: class → alias name → target method name.
    method_aliases: IndexMap<String, IndexMap<String, String>>,
    /// For an alias whose target is a USER method (the body is copied under the
    /// alias name): class → alias name → original method name. `super` from the
    /// alias must resolve as the original (Ruby aliases preserve the super
    /// binding): `alias raw_request_method request_method`, whose copied body does
    /// `check_method(super)`, must find `request_method`'s super, not the
    /// non-existent `raw_request_method` super.
    alias_originals: IndexMap<String, IndexMap<String, String>>,
    /// Modules that ran a bare `module_function` at runtime: their instance
    /// methods are also callable as module (class) methods. The compile-time path
    /// promotes direct class-body `def`s, but a `def` nested in an `if`/`else`
    /// (rack's `Rack::Utils.escape_html`) is defined at runtime — this set lets
    /// class-method dispatch fall back to such an instance method.
    /// Class override for a native-backed instance of a *user subclass of a
    /// builtin collection* (`class Params < Hash`): heap id → user class name.
    /// The value stays a native `RObj::Hash`/`Array`/`Str` so builtin ops work
    /// unchanged, while `class_of`/`is_a?`/method resolution report the subclass
    /// so its own methods and `#class` behave like MRI.
    class_overrides: IndexMap<u32, String>,
    /// The scopes `Kernel#binding` captured, indexed by `RObj::Binding.id`.
    bindings: Vec<Scope>,
    /// Live `Thread`s, indexed by `RObj::Thread.id`: the OS-thread `JoinHandle`
    /// plus the shared result/done cells the thread body publishes into. Shared
    /// (not thread-local) — a `Thread` object is visible from any thread.
    threads: Vec<ThreadCell>,
    /// The control id of the program's main thread, and its Thread object.
    main_thread: Option<(u64, Value)>,
    /// Spawned threads that have not finished.
    pub live_threads: usize,
    /// Threads waiting for another thread with no time limit (see
    /// [`crate::thread`]'s deadlock check).
    pub parked_forever: usize,
    /// `Queue`/`SizedQueue` contents, indexed by the object's `__qid` ivar.
    pub queues: Vec<crate::thread::QueueData>,
    /// `trap` handlers by signal number; 0 is `EXIT`.
    pub traps: IndexMap<i32, Value>,
    /// Live `IO`/`File` objects, indexed by `RObj::IoHandle.id`. Slots 0/1/2 are
    /// pre-seeded with the standard streams (`STDOUT`/`STDERR`/`STDIN`).
    pub io_handles: Vec<IoCell>,
    /// Standard input read ahead of the program.
    pub stdin_buf: crate::io::ReadBuf,
    /// Live `SQLite3::Database` handles, indexed by `RObj::Db.id`. `None` once
    /// closed. The `rusqlite::Connection` is not `Clone` (and holds a raw
    /// sqlite3 pointer), so — like `io_handles` — it lives here, never inline in
    /// the `RObj` value enum.
    db_handles: Vec<Option<DbCell>>,
    /// Live `Fiddle::Handle` libraries, indexed by `RObj::FiddleHandle.id`.
    /// `None` once closed. The `libloading` library owns the OS `dlopen` handle
    /// and is not `Clone`, so — like `db_handles` — it lives here.
    fiddle_libs: Vec<Option<FiddleLib>>,
    /// Owned heap buffers behind `Fiddle::Pointer`s created by
    /// `Pointer.malloc`/`Pointer[str]`/`Pointer.to_ptr`, indexed by
    /// `RObj::FiddlePtr.owned`. `None` once `#free`d. The buffer's heap address
    /// is stable across pushes into this outer `Vec` (only the `Box` header
    /// moves, never the bytes it points at), so a `FiddlePtr.addr` computed from
    /// `.as_ptr()` stays valid until `#free`.
    fiddle_mem: Vec<Option<Box<[u8]>>>,
    /// In-process output sink. When `Some`, everything the program writes to the
    /// native stdout/stderr streams is appended here instead of reaching the
    /// process — what an embedder that owns the terminal (a TUI) needs so a
    /// `puts` cannot corrupt its display. `None` (the default) is the ordinary
    /// standalone `ruby` behaviour.
    capture: Option<String>,
    /// The program's standard input; see [`StdinSource`].
    pub stdin: StdinSource,
    /// The status an `exit`/`exit!`/`abort` ended the program with while output
    /// was captured. An embedded run must not end the process, so `run_main`
    /// records the status here and returns instead of calling `process::exit`.
    pub exit_status: Option<i32>,
    /// Heap ids of the containers whose `to_s`/`inspect` rendering is currently
    /// on the stack. A container that (directly or through a cycle) holds
    /// itself would otherwise recurse until the native stack overflows and the
    /// process aborts — an abort no `rescue` can catch. MRI instead elides the
    /// re-entry (`[1, [...]]`, `{a: {...}}`, `Set[Set[...]]`,
    /// `#<struct S a=#<struct S:...>>`), which is what `cycle_marker` renders.
    /// A stack, not a set: `[x, x]` renders `x` twice because the first render
    /// pops before the second begins; only genuine re-entry elides.
    rendering: Vec<u32>,
    /// While [`RubyHost::inspect_deferring`] renders: the values user code has
    /// to render, each with the `rendering` stack it was met under.
    deferred: Option<Vec<(Value, Vec<u32>)>>,
}

/// One live `SQLite3::Database`, indexed by `RObj::Db.id`. Wraps the owned
/// `rusqlite::Connection` plus the `results_as_hash` flag (`db.results_as_hash =
/// true` makes `execute` return each row as a Hash keyed by column name instead
/// of an Array).
pub struct DbCell {
    conn: rusqlite::Connection,
    pub results_as_hash: bool,
}

/// One live `Fiddle::Handle`, indexed by `RObj::FiddleHandle.id`. Wraps the
/// owned `libloading` library (the OS `dlopen` handle). Kept in a side table
/// because the library is not `Clone` and must stay loaded for as long as any
/// resolved symbol address is in use. Unix-only (`os::unix`), matching the
/// crate's target set — `os::unix::Library::this()` backs `Fiddle.dlopen(nil)`,
/// which the cross-platform `libloading::Library` does not expose.
pub struct FiddleLib(libloading::os::unix::Library);

/// A column value carried between the `rusqlite` layer and the Ruby object heap.
/// Re-exports `rusqlite::types::Value` (Null/Integer/Real/Text/Blob) so the SQL
/// execution in `RubyHost::db_execute` never touches `Value`/the heap (which
/// would require a second `&mut self` borrow while the connection is borrowed).
pub type SqlVal = rusqlite::types::Value;

/// Where the program's standard input comes from. Every `$stdin`/`STDIN` read,
/// and `Kernel#gets`, goes through the host's one `StdinSource`: the process
/// stdin for the `ruby` binary, or a fixed buffer an embedder feeds in.
pub enum StdinSource {
    Process,
    Fed(std::io::Cursor<Vec<u8>>),
}

impl StdinSource {
    pub fn is_fed(&self) -> bool {
        matches!(self, StdinSource::Fed(_))
    }

    /// The rest of a fed buffer (empty once it has been taken).
    pub fn take_fed(&mut self) -> Vec<u8> {
        let mut rest = Vec::new();
        if let StdinSource::Fed(c) = self {
            // Reading from memory cannot fail.
            let _ = std::io::Read::read_to_end(c, &mut rest);
        }
        rest
    }
}

/// One live `IO`/`File` object, indexed by `RObj::IoHandle.id`. The three
/// standard streams are represented structurally (they route to the process
/// stdio); every other stream is a [`Stream`](crate::io::Stream) that owns its
/// descriptor and buffers, so it sits here rather than in the `RObj` value enum.
pub enum IoCell {
    Stdout,
    Stderr,
    Stdin,
    Stream(crate::io::Stream),
}

impl IoCell {
    /// The Ruby class name for this handle: `File` for a file handle, `IO` for a
    /// standard stream (matching MRI, where `File < IO` but the streams are `IO`),
    fn class_name(&self) -> &'static str {
        match self {
            IoCell::Stream(s) => s.class,
            _ => "IO",
        }
    }

    /// The descriptor behind this handle, or -1 once closed.
    pub fn raw_fd(&self) -> std::os::unix::io::RawFd {
        match self {
            IoCell::Stdin => 0,
            IoCell::Stdout => 1,
            IoCell::Stderr => 2,
            IoCell::Stream(s) => s.fd,
        }
    }
}

/// One `Thread`: what its body published when it finished, and the control
/// block other threads reach it through.
struct ThreadCell {
    /// The block's value or the error it raised, once done.
    result: Option<Result<Value, String>>,
    /// The raised exception object, so `join`/`value` re-raise the real one.
    exc: Option<Value>,
    done: bool,
    /// Set once the thread is running.
    control: Option<Arc<crate::thread::Control>>,
    /// Where `Thread.new` was called (`file:line`), empty for the main thread.
    origin: String,
    /// The Thread object itself.
    object: Value,
}

/// One suspended fiber. `coro` is `None` only while this fiber is actively
/// running (taken out across `Coroutine::resume`). `ctx` holds the fiber's
/// volatile execution context while it is suspended.
struct FiberCell {
    coro: Option<corosensei::Coroutine<Value, Value, Result<Value, String>>>,
    /// Raw pointer to the fiber body's `Yielder`, published by the coroutine
    /// closure on entry (same thread → valid for the body's lifetime). Read by
    /// `Fiber.yield` to suspend the currently running fiber.
    yielder: *const (),
    ctx: FiberContext,
    /// `STACK_FLOOR` while this fiber runs.
    floor: usize,
    /// `PROC_DEPTH` where this fiber last stopped.
    depth: usize,
    done: bool,
}

/// The mutable "execution registers" of `RubyHost` that represent *where
/// control currently is*, as opposed to the shared object heap. Swapped at
/// every fiber resume/suspend boundary so a suspended fiber's half-finished
/// scope/signal state never leaks into the resuming caller (and vice-versa).
#[derive(Default)]
struct FiberContext {
    active_scope: Option<Scope>,
    signal: Option<Signal>,
    catch_tags: Vec<Value>,
    pending_exc: Option<Value>,
    error: Option<String>,
    frames: Vec<Frame>,
    enum_sinks: Vec<Vec<Value>>,
    around_stack: Vec<AroundCall>,
    /// The live call sites (`CALL_SITES`): a fiber's backtrace begins at its own
    /// block, as in MRI, and never sees the resumer's calls.
    call_sites: Vec<CallSite>,
}

/// One object heap per running program, protected by that program's GVL mutex.
/// A top-level run (`eval_str`/`eval_file`, or a test's `eval_to_string`) installs
/// its own VM; a Ruby `Thread` spawned inside a program installs a *clone* of its
/// spawner's handle, so threads within one program share the heap and the GVL
/// serializes them (MRI semantics) — while independent programs on other OS
/// threads are fully isolated (no shared global).
type Vm = Arc<Mutex<RubyHost>>;

thread_local! {
    /// The VM this thread is currently bound to. Unlike `GVL_GUARD`, it persists
    /// across a `gvl_leave`/`gvl_enter` safepoint cycle, and it retains an `Arc`
    /// to the `Mutex` so the host stays at a fixed address for the whole slice.
    static CURRENT_VM: RefCell<Option<Vm>> = const { RefCell::new(None) };
    /// A raw pointer into the GVL-locked host, published while THIS thread holds
    /// the GVL. Null when the thread is not running Ruby. `with_host` uses it to
    /// reach the host without re-locking (the GVL already guarantees exclusivity).
    static HOST_PTR: std::cell::Cell<*mut RubyHost> =
        const { std::cell::Cell::new(std::ptr::null_mut()) };
    /// The GVL guard held for this thread's whole execution slice (so a safepoint
    /// deep in the call stack can drop + reacquire it to let another thread run).
    static GVL_GUARD: RefCell<Option<GvlHold>> = const { RefCell::new(None) };
}

/// A held GVL: the lock guard plus a clone of the `Arc` it was taken from. Fields
/// drop in declaration order, so `guard` (unlock) runs while `_vm` still keeps the
/// `Mutex` alive — the guard can never outlive its `Mutex`, even at `process::exit`
/// where `CURRENT_VM`'s own `Arc` may be torn down first in unspecified order.
struct GvlHold {
    // Both fields are held only for their `Drop` (RAII): `_guard` unlocks the
    // `Mutex`, then `_vm` releases the `Arc`. Declaration order is the drop order.
    _guard: std::sync::MutexGuard<'static, RubyHost>,
    _vm: Vm,
}

/// Clone of this thread's current VM handle, lazily creating a private one the
/// first time (the fallback for standalone tool/aot/lsp `with_host` calls that
/// never ran `reset_host`). The clone keeps the `Mutex` alive for the caller.
fn current_vm() -> Vm {
    CURRENT_VM.with(|c| {
        c.borrow_mut()
            .get_or_insert_with(|| Arc::new(Mutex::new(RubyHost::new())))
            .clone()
    })
}

/// Bind the calling thread to `vm` (used by a spawned `Thread` to join its
/// parent's heap). Must run with the GVL released — see the invariant on
/// `gvl_enter`.
fn install_current_vm(vm: Vm) {
    CURRENT_VM.with(|c| *c.borrow_mut() = Some(vm));
}

/// Acquire the GVL: lock the current VM, publish the pointer, stash the guard.
fn gvl_enter() {
    let vm = current_vm();
    crate::thread::GVL_WAITERS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let mut guard = vm.lock().unwrap_or_else(|p| p.into_inner());
    crate::thread::GVL_WAITERS.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    crate::thread::GVL_TAKEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let ptr: *mut RubyHost = &mut *guard;
    // SAFETY: the guard is stored in `GvlHold` next to a clone of `vm`, whose
    // `Arc` keeps this `Mutex` alive (at a fixed address) for the guard's whole
    // life and drops only after it. `CURRENT_VM` is additionally only swapped
    // while the GVL is released. So the `'static` extension is sound.
    let guard: std::sync::MutexGuard<'static, RubyHost> = unsafe { std::mem::transmute(guard) };
    HOST_PTR.with(|p| p.set(ptr));
    GVL_GUARD.with(|g| {
        *g.borrow_mut() = Some(GvlHold {
            _guard: guard,
            _vm: vm,
        })
    });
}

/// Release the GVL: clear the pointer and drop the guard (unlocking the host).
fn gvl_leave() {
    HOST_PTR.with(|p| p.set(std::ptr::null_mut()));
    GVL_GUARD.with(|g| *g.borrow_mut() = None);
}

/// Run `f` while holding the GVL. Re-entrant: a nested call (the thread already
/// holds it) just runs `f`. The outermost caller owns the acquire/release, so the
/// whole Ruby execution slice runs under one continuous lock — preserving the
/// atomicity MRI's GVL provides.
pub fn with_gvl<R>(f: impl FnOnce() -> R) -> R {
    if HOST_PTR.with(|p| !p.get().is_null()) {
        return f();
    }
    gvl_enter();
    let r = f();
    gvl_leave();
    r
}

/// The special variables each thread has its own of: `$!`, `$?` and `$_`.
const THREAD_GLOBALS: [&str; 3] = ["!", "?", "_"];

/// Temporarily release the GVL around a blocking operation (`Thread#join`,
/// `Queue#pop` on empty, `sleep`), letting another thread run, then reacquire.
/// A no-op when the GVL is not held (single-threaded tool/test contexts).
pub fn gvl_blocking<R>(blocking: impl FnOnce() -> R) -> R {
    if HOST_PTR.with(|p| p.get().is_null()) {
        return blocking();
    }
    // The host's execution registers are this thread's: it takes them along, so
    // whichever thread runs meanwhile neither sees nor disturbs them.
    let (ctx, specials) = with_host(|h| {
        let ctx = h.install_fiber_ctx(FiberContext::default());
        (ctx, THREAD_GLOBALS.map(|g| h.get_global(g)))
    });
    gvl_leave();
    let r = blocking();
    gvl_enter();
    with_host(|h| {
        h.install_fiber_ctx(ctx);
        for (g, v) in THREAD_GLOBALS.iter().zip(specials) {
            h.set_global(g, v);
        }
    });
    r
}

/// Run `f` with mutable access to the shared host. When the GVL is held (normal
/// execution), it reaches the host through the published pointer — no re-lock,
/// since the GVL already guarantees this thread exclusive access. Outside a GVL
/// slice (standalone tool/test calls) it locks the host just for this call.
pub fn with_host<R>(f: impl FnOnce(&mut RubyHost) -> R) -> R {
    let ptr = HOST_PTR.with(|p| p.get());
    if !ptr.is_null() {
        // SAFETY: this thread holds the GVL for the whole slice, so `ptr` points
        // at the locked host and no other thread can touch it concurrently.
        return f(unsafe { &mut *ptr });
    }
    let vm = current_vm();
    let mut guard = vm.lock().unwrap_or_else(|p| p.into_inner());
    f(&mut guard)
}

/// Begin a fresh program: install a brand-new VM on this thread, so an
/// independent run never shares state with (or corrupts) a program running
/// concurrently on another OS thread. Must run with the GVL released — the
/// `'static` guard extension in `gvl_enter` depends on the current VM not being
/// swapped out while a guard into it is live.
pub fn reset_host() {
    debug_assert!(
        GVL_GUARD.with(|g| g.borrow().is_none()),
        "reset_host must run with the GVL released"
    );
    CURRENT_VM.with(|c| *c.borrow_mut() = Some(Arc::new(Mutex::new(RubyHost::new()))));
    crate::intercepts::clear();
    FILE_DIR_STACK.with(|s| s.borrow_mut().clear());
    FILE_PATH_STACK.with(|s| s.borrow_mut().clear());
    DEF_TARGET.with(|t| t.borrow_mut().clear());
    // The VM pool is keyed by `ChunkId`, and `ChunkId::Proc(i)` is an index
    // into THIS host's proc table. A fresh host restarts that table at 0, so a
    // pooled VM left over from the previous run would answer `Proc(i)` with the
    // PREVIOUS program's block body — the new program's block silently runs the
    // old one's code. Clearing the pool is what makes `eval_str` twice in one
    // process independent.
    VM_POOL.with(|p| p.borrow_mut().clear());
    BLOCK_HOMES.with(|s| s.borrow_mut().clear());
    BLOCK_CTX.with(|s| s.borrow_mut().clear());
    CALL_SITES.with(|s| s.borrow_mut().clear());
    LEXICAL_BREAK.with(|c| c.set(false));
    // Fibers moved off the host into a thread-local, so clear them explicitly.
    FIBERS.with(|f| f.borrow_mut().clear());
    CUR_FIBER.with(|c| c.set(None));
    CURRENT_THREAD.with(|c| *c.borrow_mut() = None);
}

thread_local! {
    /// The directory of the file currently being run, as a stack: pushed before a
    /// `require`/`require_relative`/`load`d file runs and popped after, plus the
    /// top-level script's dir at the bottom. `require_relative` resolves against
    /// the top entry (the requiring file's dir).
    static FILE_DIR_STACK: RefCell<Vec<std::path::PathBuf>> = const { RefCell::new(Vec::new()) };
    /// The path of the file currently being run, pushed/popped in lockstep with
    /// `FILE_DIR_STACK`; the top entry is what `__FILE__` reports.
    static FILE_PATH_STACK: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Push the directory of the file about to run (see `FILE_DIR_STACK`).
pub fn push_file_dir(dir: std::path::PathBuf) {
    FILE_DIR_STACK.with(|s| s.borrow_mut().push(dir));
}

/// Push the path of the file about to run (see `FILE_PATH_STACK`), the value
/// `__FILE__` reports while it runs. Pushed in lockstep with `push_file_dir`.
pub fn push_file_path(path: String) {
    FILE_PATH_STACK.with(|s| s.borrow_mut().push(path));
}

/// Pop after a required/loaded file finishes running.
pub fn pop_file_dir() {
    FILE_DIR_STACK.with(|s| {
        s.borrow_mut().pop();
    });
    FILE_PATH_STACK.with(|s| {
        s.borrow_mut().pop();
    });
}

/// The directory of the file currently running (top of the stack), for
/// `require_relative` resolution.
pub fn current_file_dir() -> Option<std::path::PathBuf> {
    FILE_DIR_STACK.with(|s| s.borrow().last().cloned())
}

/// The path of the file currently running (top of the stack), for `__FILE__`.
pub fn current_file_path() -> Option<String> {
    FILE_PATH_STACK.with(|s| s.borrow().last().cloned())
}

/// A source file a method or block body was written in: the path `__FILE__`
/// reports there and the directory `require_relative` resolves against.
pub struct SourceFile {
    pub path: String,
    pub dir: std::path::PathBuf,
}

/// Record the file now running as the one a program's definitions and blocks
/// were written in.
fn stamp_source(
    methods: &mut [(String, MethodDef)],
    classes: &mut [(String, ClassDef)],
    procs: &mut [ProcDef],
) {
    let file = Some(Arc::new(SourceFile {
        path: current_file_path().unwrap_or_else(|| "-e".into()),
        dir: current_file_dir().unwrap_or_default(),
    }));
    let defs = methods.iter_mut().map(|(_, d)| d).chain(
        classes
            .iter_mut()
            .flat_map(|(_, c)| c.methods.values_mut().chain(c.class_methods.values_mut())),
    );
    for def in defs {
        def.file = file.clone();
    }
    for p in procs {
        p.file = file.clone();
    }
}

/// Run `run` on `src` as code of the file `file` starting at `line`, the way
/// `eval(src, binding, file, line)` names it; without a file it is
/// `(eval at FILE:LINE)`, for the call it is in. `label` is the built-in
/// evaluating it, a frame of its own in a backtrace.
pub fn in_eval_source<R>(
    src: &str,
    file: Option<String>,
    line: i64,
    label: &'static str,
    run: impl FnOnce(&str) -> R,
) -> R {
    // `__dir__` and `require_relative` go by the name given.
    let dir = match &file {
        Some(f) => std::path::Path::new(f).parent().map(Into::into),
        None => current_file_dir(),
    }
    .unwrap_or_default();
    let file = file.unwrap_or_else(|| {
        let (path, line) = live_backtrace()
            .into_iter()
            .next()
            .map_or(("-e".into(), 0), |f| (f.path, f.line));
        format!("(eval at {path}:{line})")
    });
    // The lines before the first are what makes the parser count from it.
    let text = "\n".repeat(usize::try_from(line - 1).unwrap_or(0)) + src;
    mark_native_frame(label);
    push_file_dir(dir);
    push_file_path(file);
    let r = run(&text);
    pop_file_dir();
    clear_native_frame();
    r
}

/// Make `file` the current file while a body written there runs, as MRI's
/// iseq carries its own path: a method defined in `lib.rb` and called from
/// `main.rb` runs IN `lib.rb`. Pushes only when the body comes from a file
/// other than the current one, so a same-file call (nearly every call) costs
/// one comparison; answers whether it pushed, for [`leave_code_file`].
fn enter_code_file(file: Option<&SourceFile>) -> bool {
    let Some(f) = file else {
        return false;
    };
    if FILE_PATH_STACK.with(|s| s.borrow().last().is_some_and(|top| *top == f.path)) {
        return false;
    }
    push_file_dir(f.dir.clone());
    push_file_path(f.path.clone());
    true
}

/// Undo an [`enter_code_file`] that pushed.
fn leave_code_file(pushed: bool) {
    if pushed {
        pop_file_dir();
    }
}

/// Where a bare `def` should register while a `class_eval`/`instance_eval`
/// target is active. `Instance` = an instance method on the class (class_eval),
/// `ClassMethod` = a class/singleton method (`Klass.instance_eval`), `Singleton`
/// = a per-object singleton (`obj.instance_eval`), `None` = an ordinary method
/// body inside an eval (defs there hoist as usual, not onto the eval target).
#[derive(Clone)]
pub enum DefTarget {
    Instance(String),
    ClassMethod(String),
    Singleton(u32),
    None,
}

/// What a bare `private`, `protected`, `public` or `module_function` makes of
/// the methods a class body goes on to define.
#[derive(Clone, Copy)]
pub enum DefMode {
    Visible(Visibility),
    ModuleFunction,
}

thread_local! {
    /// A dynamically-scoped stack of the active `def` target(s). Empty during
    /// normal execution; a `class_eval`/`instance_eval` pushes its target for the
    /// duration of the body, and every method call nested underneath pushes a
    /// `None` so defs inside called methods hoist normally.
    static DEF_TARGET: RefCell<Vec<(DefTarget, DefMode)>> = const { RefCell::new(Vec::new()) };
}

/// Switch the mode of the class body now running.
pub fn set_def_mode(mode: DefMode) {
    DEF_TARGET.with(|t| {
        if let Some((DefTarget::Instance(_), m)) = t.borrow_mut().last_mut() {
            *m = mode;
        }
    });
}

/// Apply the mode of the class body now running to the method `name` it has
/// just defined on `class`.
pub fn apply_def_mode(class: &str, name: &str) {
    let mode = DEF_TARGET.with(|t| match t.borrow().last() {
        Some((DefTarget::Instance(c), m)) if c == class => Some(*m),
        _ => None,
    });
    let Some(mode) = mode else { return };
    with_host(|h| {
        let vis = match mode {
            DefMode::Visible(vis) => vis,
            DefMode::ModuleFunction => {
                if let Some((def, _)) = h.find_method_owner(class, name) {
                    h.add_class_method(class, name, def);
                }
                Visibility::Private
            }
        };
        h.set_method_visibility(class, name, vis);
    });
}

/// Register a runtime `def` (identified by its real name and the synthetic name
/// its body was stashed under) onto the active eval target, if any. Answers the
/// target it registered on.
pub fn apply_def_target(real: &str, synth: &str) -> Option<DefTarget> {
    let target = DEF_TARGET
        .with(|t| t.borrow().last().map(|(t, _)| t.clone()))
        .filter(|t| !matches!(t, DefTarget::None))?;
    let def = with_host(|h| h.method_def(synth))?;
    with_host(|h| match &target {
        DefTarget::Instance(c) => h.add_instance_method(c, real, def),
        DefTarget::ClassMethod(c) => h.add_class_method(c, real, def),
        DefTarget::Singleton(id) => h.add_singleton_method(*id, real, def),
        DefTarget::None => {}
    });
    if let DefTarget::Instance(c) = &target {
        apply_def_mode(c, real);
    }
    Some(target)
}

/// Run a block with `self` rebound to `self_val` and `target` as the active
/// `def` target for its duration (`class_eval`/`instance_eval`/`instance_exec`
/// block forms). `args` are the block's arguments.
pub fn eval_block_scoped(
    block: &Value,
    self_val: &Value,
    target: DefTarget,
    args: &[Value],
) -> Result<Value, String> {
    DEF_TARGET.with(|t| {
        t.borrow_mut()
            .push((target, DefMode::Visible(Visibility::Public)))
    });
    let r = call_proc_self(block, args, Some(self_val));
    DEF_TARGET.with(|t| t.borrow_mut().pop());
    r
}

/// Compile and run `src` with `self` rebound to `self_val` and `target` as the
/// active `def` target (string `class_eval`/`instance_eval`). Methods, classes,
/// and constants it defines persist on the host.
pub fn eval_string_scoped(src: &str, self_val: &Value, target: DefTarget) -> Result<Value, String> {
    DEF_TARGET.with(|t| {
        t.borrow_mut()
            .push((target, DefMode::Visible(Visibility::Public)))
    });
    with_host(|h| {
        h.frames.push(Frame {
            scope: Scope {
                locals: new_env(),
                block: None,
                self_obj: self_val.clone(),
                method_name: None,
                def_class: None,
                frame_id: next_frame_id(),
            },
            args: Vec::new(),
            line: 0,
        });
    });
    let saved_active = with_host(|h| h.active_scope.take());
    let r = eval_in_place(src);
    with_host(|h| {
        h.frames.pop();
        h.active_scope = saved_active;
    });
    DEF_TARGET.with(|t| t.borrow_mut().pop());
    r
}

/// Evaluate ERB-compiled `src` in a fresh, isolated top-level scope with
/// `locals` pre-bound. Used by `ERB#result_with_hash`, whose hash keys become
/// template locals in a binding that does not see (or pollute) the caller's
/// variables. `self` is a blank `Object`, so the template's instance-variable
/// reads start empty — matching MRI's `result_with_hash` (a new binding).
pub fn eval_erb_with_locals(src: &str, locals: Vec<(String, Value)>) -> Result<Value, String> {
    let self_obj = with_host(|h| h.new_object("Object"));
    let env = new_env();
    {
        let mut e = env.lock().unwrap();
        for (k, v) in locals {
            e.vars.insert(k, v);
        }
    }
    with_host(|h| {
        h.frames.push(Frame {
            scope: Scope {
                locals: env,
                block: None,
                self_obj,
                method_name: None,
                def_class: None,
                frame_id: next_frame_id(),
            },
            args: Vec::new(),
            line: 0,
        });
    });
    let saved_active = with_host(|h| h.active_scope.take());
    let r = eval_in_place(src);
    with_host(|h| {
        h.frames.pop();
        h.active_scope = saved_active;
    });
    r
}

/// `eval("code")` at top level / current self: compile `src` into the running
/// host (its proc/begin templates appended at the right offset) and run its main
/// chunk in the current frame. Definitions persist; returns the last value.
/// Whether the error now unwinding is a `StopIteration`, CONSUMING it when it
/// is.
///
/// `Enumerator.produce` treats one raised inside its block as the end of the
/// sequence rather than a failure, which is how a producer written against MRI
/// terminates:
///
/// ```console
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p Enumerator.produce(5) { |x| raise StopIteration if x > 7; x + 1 }.to_a'
/// [5, 6, 7, 8]
/// ```
///
/// The error channel is a plain `String`, so the CLASS has to come off the
/// pending exception object rather than the message text.
fn is_stop_iteration(_e: &str) -> bool {
    with_host(|h| {
        let Some(exc) = h.pending_exc.clone() else {
            return false;
        };
        if !h.is_a(&exc, "StopIteration") {
            return false;
        }
        h.pending_exc = None;
        true
    })
}

/// Run `f` with local access retargeted at the scope a `Binding` captured —
/// how `Binding#eval`, `#local_variable_get`/`set` and `eval(str, binding)`
/// see that scope's variables and `self`.
pub fn in_binding<R>(binding: &Value, f: impl FnOnce() -> R) -> R {
    let scope = with_host(|h| h.binding_scope(binding));
    let saved = with_host(|h| std::mem::replace(&mut h.active_scope, scope));
    let r = f();
    with_host(|h| h.active_scope = saved);
    r
}

pub fn eval_in_place(src: &str) -> Result<Value, String> {
    // Source that does not PARSE is a `SyntaxError`, not a `RuntimeError`. The
    // distinction is not cosmetic: `SyntaxError` is a `ScriptError`, so it is
    // deliberately outside `StandardError` and a bare `rescue` does NOT catch
    // it — code that means to handle bad input writes `rescue SyntaxError`, and
    // against a RuntimeError that clause never fired while a bare `rescue`
    // swallowed it instead. `require`'s compile path already raised the right
    // class; the `eval` family did not.
    let syntax = |e: String| crate::builtins::raise_exc("SyntaxError", &e);
    let stmts = crate::parser::parse(src).map_err(syntax)?;
    let (proc_base, begin_base) = with_host(|h| (h.procs.len(), h.begins.len()));
    let mut prog = crate::compiler::compile_at(&stmts, proc_base, begin_base).map_err(syntax)?;
    crate::compiler::assign_regex_sites(&mut prog);
    stamp_source(&mut prog.methods, &mut prog.classes, &mut prog.procs);
    let main = prog.main;
    // A `def` at the top level of the eval'd source belongs to the active eval
    // target — `C.class_eval("def m; … end")` defines `m` on C, not as a global
    // top-level (Object) method. Without this, activesupport's `class_eval
    // ("def warn …")` registered `warn` globally and shadowed `Kernel#warn`,
    // which then routed every bare `warn` into a deprecation path.
    let target = DEF_TARGET.with(|t| t.borrow().last().map(|(t, _)| t.clone()));
    with_host(|h| {
        for (name, def) in prog.methods {
            // Synthetic bodies (`__def123__` stashes for a runtime `def obj.m` /
            // `class << self; def m`, `__class_body__N`) are looked up by name in
            // the top-level table by their DEFINE op — they must stay there. Only
            // real method names follow the eval target.
            let synthetic = name.starts_with("__");
            match &target {
                Some(DefTarget::Instance(c)) if !synthetic => h.add_instance_method(c, &name, def),
                Some(DefTarget::ClassMethod(c)) if !synthetic => h.add_class_method(c, &name, def),
                Some(DefTarget::Singleton(id)) if !synthetic => {
                    h.add_singleton_method(*id, &name, def)
                }
                _ => {
                    h.methods.insert(name, def);
                }
            }
        }
        for (name, mut def) in prog.classes {
            h.set_aside_body_defs(&mut def);
            merge_class(&mut h.classes, name, def);
        }
        h.begins.extend(prog.begins);
        h.procs.extend(prog.procs);
    });
    run_chunk_on(main)
}

/// Invoke a per-object singleton method (`def obj.m`): push a frame bound to the
/// object and run the body, resolving `super` against the object's own class.
pub fn call_singleton(
    recv: Value,
    def: &MethodDef,
    name: &str,
    args: &[Value],
    block: Option<Value>,
) -> Result<Value, String> {
    let def_class = with_host(|h| h.class_of(&recv));
    run_method(def, recv, args, block, Some(name.into()), Some(def_class))
}

/// Merge a class/module definition into the store, implementing Ruby's
/// "reopening adds to the class" semantics. A second `class A … end` (or
/// `module M … end`) does NOT replace the first: its methods and class methods
/// are added (a redefined name replaces the earlier body, as in MRI), and its
/// `include`/`prepend`/`extend` mixins accumulate. Synthetic `__class_body__N`
/// entries are already uniquely named per opening, so they coexist. If no class
/// of this name exists yet, the definition is installed as-is.
fn merge_class(classes: &mut IndexMap<String, ClassDef>, name: String, def: ClassDef) {
    let Some(existing) = classes.get_mut(&name) else {
        classes.insert(name, def);
        return;
    };
    // A reopening usually omits the superclass; adopt a new one only if given.
    if def.superclass.is_some() {
        existing.superclass = def.superclass;
    }
    // Module-ness is a property of the first opening: a `class Foo` that later
    // sees a stray `module Foo` is a TypeError in MRI, not a demotion, and the
    // common case here is a reopening that agrees. Only ever set the flag, so a
    // `module M` opened before a merge of an unrelated (default) def keeps it.
    existing.is_module |= def.is_module;
    // A redefinition starts from the visibility its own body gives it.
    for k in def.methods.keys() {
        existing.visibility.shift_remove(k);
    }
    for (k, v) in def.visibility {
        existing.visibility.insert(k, v);
    }
    for (k, v) in def.class_visibility {
        existing.class_visibility.insert(k, v);
    }
    for (k, v) in def.methods {
        existing.methods.insert(k, v);
    }
    for (k, v) in def.class_methods {
        existing.class_methods.insert(k, v);
    }
    for m in def.includes {
        if !existing.includes.contains(&m) {
            existing.includes.push(m);
        }
    }
    for m in def.prepends {
        if !existing.prepends.contains(&m) {
            existing.prepends.push(m);
        }
    }
    for m in def.extends {
        if !existing.extends.contains(&m) {
            existing.extends.push(m);
        }
    }
}

impl Default for RubyHost {
    fn default() -> Self {
        Self::new()
    }
}

/// The heap slot `main` — the top-level `self` — always occupies. It is the
/// first thing `RubyHost::new` puts on the heap and nothing ever displaces it.
pub const MAIN_OBJ_ID: u32 = 0;

/// Is this the top-level `main` object?
///
/// `main` is an ordinary `Object` (so `self.class` is `Object`), but MRI gives
/// it a singleton `to_s`/`inspect` answering `"main"`, and names it `main` in a
/// `NoMethodError` rather than `an instance of Object`:
///
/// ```text
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p self'      # main
/// $ /opt/homebrew/opt/ruby/bin/ruby -e 'self.nope'
/// -e:1:in '<main>': undefined method 'nope' for main (NoMethodError)
/// ```
pub fn is_main(v: &Value) -> bool {
    matches!(v, Value::Obj(id) if *id == MAIN_OBJ_ID)
}

impl RubyHost {
    pub fn new() -> Self {
        // MRI's top-level `self` is `main`, an ordinary Object — so
        // `self.class.name == "Object"`. It occupies heap slot 0.
        let main = RObj::Object {
            class: "Object".to_string(),
            ivars: IndexMap::new(),
        };
        let mut h = RubyHost {
            heap: vec![main],
            frames: vec![Frame {
                scope: Scope {
                    locals: new_env(),
                    block: None,
                    self_obj: Value::Obj(0),
                    method_name: None,
                    def_class: None,
                    frame_id: next_frame_id(),
                },
                args: Vec::new(),
                line: 0,
            }],
            globals: IndexMap::new(),
            undefined_methods: HashSet::new(),
            global_aliases: HashMap::new(),
            last_match: Value::Undef,
            match_owner: u64::MAX,
            parked_matches: HashMap::new(),
            enum_matches: HashMap::new(),
            body_defs: HashMap::new(),
            method_snapshots: HashMap::new(),
            enum_feeds: HashMap::new(),
            binary_regexps: false,
            binary_regexp_encodings: HashMap::new(),
            regex_sites: HashMap::new(),
            required_tops: HashSet::new(),
            consts: IndexMap::new(),
            autoloads: IndexMap::new(),
            methods: IndexMap::new(),
            classes: IndexMap::new(),
            begins: Vec::new(),
            procs: Vec::new(),
            symbols: IndexMap::new(),
            error: None,
            pending_exc: None,
            at_exit_procs: Vec::new(),
            exc_backtraces: IndexMap::new(),
            sealed_backtraces: HashSet::new(),
            exc_backtrace_locations: HashMap::new(),
            string_backtraces: HashSet::new(),
            byte_strings: false,
            encoding_objects: HashMap::new(),
            loaded_encodings: HashSet::new(),
            signal: None,
            catch_tags: Vec::new(),
            active_scope: None,
            frozen: HashSet::new(),
            enum_sinks: Vec::new(),
            rendering: Vec::new(),
            deferred: None,
            multi_yield_packs: HashSet::new(),
            class_gen: 0,
            ancestry_cache: std::cell::RefCell::new(AncestryCache::default()),
            kwargs_hashes: HashSet::new(),
            initialized_exceptions: HashSet::new(),
            hash_iter_lev: HashMap::new(),
            user_key_canon: HashMap::new(),
            user_key_reps: HashMap::new(),
            around_stack: Vec::new(),
            bindings: Vec::new(),
            threads: Vec::new(),
            main_thread: None,
            live_threads: 0,
            parked_forever: 0,
            queues: Vec::new(),
            traps: IndexMap::new(),
            stdin_buf: Default::default(),
            io_handles: vec![IoCell::Stdout, IoCell::Stderr, IoCell::Stdin],
            db_handles: Vec::new(),
            fiddle_libs: Vec::new(),
            fiddle_mem: Vec::new(),
            capture: None,
            stdin: StdinSource::Process,
            exit_status: None,
            struct_defs: IndexMap::new(),
            data_classes: std::collections::HashSet::new(),
            embedded_stdlib_loaded: std::collections::HashSet::new(),
            builtin_libs_loaded: std::collections::HashSet::new(),
            enum_size_fns: std::collections::HashMap::new(),
            enum_labels: std::collections::HashMap::new(),
            io_linenos: std::collections::HashMap::new(),
            io_syncs: std::collections::HashMap::new(),
            struct_counter: 0,
            refinement_defs: IndexMap::new(),
            active_refinements: Vec::new(),
            used_modules: Vec::new(),
            skip_refined: None,
            class_vars: IndexMap::new(),
            class_ivars: IndexMap::new(),
            class_object_ids: IndexMap::new(),
            attr_accessors: IndexMap::new(),
            attr_aliases: IndexMap::new(),

            define_methods: IndexMap::new(),
            singleton_methods: IndexMap::new(),
            object_extends: HashMap::new(),
            extended_singletons: HashMap::new(),
            singleton_define_methods: IndexMap::new(),
            class_define_methods: IndexMap::new(),
            obj_ivars: IndexMap::new(),
            pack_associates: HashMap::new(),
            chilled: Vec::new(),
            chilled_symbol_strings: HashMap::new(),
            symbol_names: HashMap::new(),
            method_aliases: IndexMap::new(),
            alias_originals: IndexMap::new(),
            class_overrides: IndexMap::new(),
        };
        // Seed the standard streams as `STDOUT`/`STDERR`/`STDIN` constants and
        // the `$stdout`/`$stderr`/`$stdin` globals. Slots 0/1/2 in `io_handles`
        // hold the corresponding `IoCell`s (see the field initializer above).
        let stdout = h.alloc(RObj::IoHandle { id: 0 });
        let stderr = h.alloc(RObj::IoHandle { id: 1 });
        let stdin = h.alloc(RObj::IoHandle { id: 2 });
        h.set_const("STDOUT", stdout.clone());
        h.set_const("STDERR", stderr.clone());
        h.set_const("STDIN", stdin.clone());
        h.set_global("stdout", stdout);
        h.set_global("stderr", stderr);
        h.set_global("stdin", stdin);
        // Ruby identity constants. `RUBY_ENGINE` names rubylang honestly (engine
        // split, like JRuby/TruffleRuby); `RUBY_VERSION` is the MRI language level
        // targeted so gems' `required_ruby_version` checks pass.
        let ver = h.new_string(crate::RUBY_COMPAT_VERSION.to_string());
        h.set_const("RUBY_VERSION", ver);
        let engine = h.new_string(crate::RUBY_ENGINE.to_string());
        h.set_const("RUBY_ENGINE", engine);
        let engine_ver = h.new_string(crate::RUBY_ENGINE_VERSION.to_string());
        h.set_const("RUBY_ENGINE_VERSION", engine_ver);
        let platform = h.new_string(crate::ruby_platform());
        h.set_const("RUBY_PLATFORM", platform);
        let desc = h.new_string(crate::version_banner());
        h.set_const("RUBY_DESCRIPTION", desc);
        h.set_const("RUBY_PATCHLEVEL", Value::Int(-1));
        h
    }

    /// Record `v` as frozen (`Object#freeze`). Immediates and symbols are
    /// already frozen, so only heap objects need tracking.
    pub fn freeze_value(&mut self, v: &Value) {
        if let Value::Obj(id) = v {
            self.frozen.insert(*id);
        }
    }

    /// Whether `v` is frozen (`Object#frozen?`). Immediates (Integer, Float,
    /// true, false, nil) and interned Symbols are always frozen; a heap object
    /// is frozen only once `freeze` has recorded it.
    pub fn is_frozen(&self, v: &Value) -> bool {
        match v {
            // Ranges are immutable and always frozen (MRI 3.0+), as are Symbols;
            // any other heap object is frozen only once explicitly `freeze`d.
            Value::Obj(id) => {
                self.as_symbol(v).is_some()
                    || matches!(
                        self.obj(v),
                        Some(
                            RObj::Range { .. }
                                | RObj::FloatRange { .. }
                                | RObj::StrRange { .. }
                                | RObj::ObjRange { .. }
                                | RObj::Rational(_)
                                | RObj::Complex { .. }
                                | RObj::BigInt(_)
                        )
                    )
                    || self.frozen.contains(id)
            }
            _ => true,
        }
    }

    /// Keep the methods of a compiled class opening out of the class until its
    /// body reaches them ([`Self::install_body_defs`]).
    fn set_aside_body_defs(&mut self, def: &mut ClassDef) {
        let is_body = |name: &String| name.starts_with("__class_body__");
        let Some(body) = def.class_methods.keys().find(|k| is_body(k)).cloned() else {
            return;
        };
        for (singleton, table) in [(false, &mut def.methods), (true, &mut def.class_methods)] {
            for (name, method) in std::mem::take(table) {
                if is_body(&name) {
                    table.insert(name, method);
                } else {
                    self.body_defs
                        .insert((body.clone(), singleton, name), method);
                }
            }
        }
    }
    /// The running class body of `class` has reached the statement defining
    /// `names`.
    pub fn install_body_defs(&mut self, class: &str, singleton: bool, names: &[String]) {
        let Some(body) = self.cur_scope().method_name.clone() else {
            return;
        };
        for name in names {
            let key = (body.clone(), singleton, name.clone());
            let Some(def) = self.body_defs.get(&key).cloned() else {
                continue;
            };
            if singleton {
                self.add_class_method(class, name, def);
            } else {
                self.add_instance_method(class, name, def);
            }
        }
    }
    /// The class a plain `def` inside the running method body adds to: the one
    /// that method belongs to.
    pub fn def_owner(&mut self) -> Option<String> {
        self.cur_scope().def_class.clone()
    }
    /// Define the stashed method `synth` as `name`: on `class`, or as a method
    /// of Object.
    pub fn define_stashed(&mut self, class: Option<&str>, name: &str, synth: &str) {
        let Some(def) = self.methods.get(synth).cloned() else {
            return;
        };
        match class {
            Some(c) => self.add_instance_method(c, name, def),
            None => {
                self.lift_undef("Object", name);
                self.methods.insert(name.to_string(), def);
            }
        }
    }
    /// Install compiled methods, classes, begin-blocks, and block templates
    /// before running main.
    pub fn load_program(
        &mut self,
        mut methods: Vec<(String, MethodDef)>,
        mut classes: Vec<(String, ClassDef)>,
        begins: Vec<BeginDef>,
        mut procs: Vec<ProcDef>,
    ) {
        stamp_source(&mut methods, &mut classes, &mut procs);
        for (name, def) in methods {
            self.methods.insert(name, def);
        }
        for (name, mut def) in classes {
            self.set_aside_body_defs(&mut def);
            merge_class(&mut self.classes, name, def);
        }
        // Append, never replace: a `require`/`load` (or each REPL line) merges a
        // second program onto the live host. Its ids were already rebased above
        // the current lengths by `compiler::rebase_program`, so appending keeps
        // every already-loaded proc/begin id valid.
        self.begins.extend(begins);
        self.procs.extend(procs);
    }

    /// The base a freshly compiled program must be rebased by before it is merged
    /// so its proc/begin ids don't collide with what is already loaded:
    /// (`procs.len()`, `begins.len()`). See `compiler::rebase_program`.
    pub fn program_offsets(&self) -> (usize, usize) {
        (self.procs.len(), self.begins.len())
    }

    /// Seed `$LOAD_PATH`/`$:` (an Array holding `dir`) and `$LOADED_FEATURES`/`$"`
    /// (an empty Array). Each alias pair points at the *same* heap Array object so
    /// a push through either name is visible through the other, matching Ruby's
    /// `$LOAD_PATH.equal?($:)`.
    pub fn init_load_path(&mut self, dir: &str) {
        // The script dir first, then every installed gem's `lib/` dir — modern
        // Ruby auto-activates RubyGems, putting gem libs on $LOAD_PATH, so
        // `require "some_gem"` resolves. rubylang mirrors that (drop-in intent).
        let mut entries = vec![self.new_string(dir.to_string())];
        for gd in gem_lib_dirs() {
            entries.push(self.new_string(gd));
        }
        let load_path = self.new_array(entries);
        self.set_global("LOAD_PATH", load_path.clone());
        self.set_global(":", load_path);
        let features = self.new_array(Vec::new());
        self.set_global("LOADED_FEATURES", features.clone());
        self.set_global("\"", features);
    }

    /// Seed the program arguments the way `ruby(1)` does: `ARGV`/`$*` is an Array
    /// of the post-script command-line arguments, and `$0`/`$PROGRAM_NAME` is the
    /// script name (the file path, `-e` for a one-liner, or `-` for stdin).
    pub fn set_program_args(&mut self, argv: &[String], script_name: &str) {
        let items: Vec<Value> = argv.iter().map(|a| self.new_string(a.clone())).collect();
        let arr = self.new_array(items);
        self.set_const("ARGV", arr.clone());
        self.set_global("*", arr);
        let name = self.new_string(script_name.to_string());
        self.set_global("0", name.clone());
        self.set_global("PROGRAM_NAME", name);
    }

    /// Prepend `-I` directories to the front of `$LOAD_PATH` (MRI resolves `-I`
    /// dirs before the script dir and gem libs). Must run after `init_load_path`.
    pub fn prepend_load_path(&mut self, dirs: &[String]) {
        if dirs.is_empty() {
            return;
        }
        let lp = self.get_global("LOAD_PATH");
        let news: Vec<Value> = dirs.iter().map(|d| self.new_string(d.clone())).collect();
        if let Some(RObj::Array(items)) = self.obj_mut(&lp) {
            for (i, v) in news.into_iter().enumerate() {
                items.insert(i, v);
            }
        }
    }

    pub fn take_error(&mut self) -> Option<String> {
        self.error.take()
    }

    // ---- heap helpers -----------------------------------------------------

    fn alloc(&mut self, obj: RObj) -> Value {
        let id = self.heap.len() as u32;
        self.heap.push(obj);
        Value::Obj(id)
    }
    fn obj(&self, v: &Value) -> Option<&RObj> {
        match v {
            Value::Obj(i) => self.heap.get(*i as usize),
            _ => None,
        }
    }
    fn obj_mut(&mut self, v: &Value) -> Option<&mut RObj> {
        match v {
            Value::Obj(i) => self.heap.get_mut(*i as usize),
            _ => None,
        }
    }
    /// Shallow copy of `v` for `Object#dup`/`clone`: reference types get a fresh
    /// heap object whose contents alias the original (like Ruby's shallow dup);
    /// immediates (Int/Float/Bool/nil/Symbol) return unchanged.
    /// Give `to` a copy of `from`'s singleton class — its own singleton methods
    /// and the modules it was extended with — as MRI `rb_obj_clone` does
    /// (`rb_singleton_class_clone`). `dup` does not call this.
    pub fn copy_singleton(&mut self, from: &Value, to: &Value) {
        let (Value::Obj(src), Value::Obj(dst)) = (from, to) else {
            return;
        };
        let (src, dst) = (*src, *dst);
        if let Some(m) = self.singleton_methods.get(&src).cloned() {
            self.singleton_methods.insert(dst, m);
        }
        if let Some(m) = self.singleton_define_methods.get(&src).cloned() {
            self.singleton_define_methods.insert(dst, m);
        }
        if let Some(e) = self.object_extends.get(&src).cloned() {
            self.object_extends.insert(dst, e);
        }
        if let Some(e) = self.extended_singletons.get(&src).cloned() {
            self.extended_singletons.insert(dst, e);
        }
    }
    pub fn dup_value(&mut self, v: &Value) -> Value {
        match self.obj(v) {
            // Interned symbols and class references dup to themselves in Ruby;
            // copying them would break identity/interning.
            Some(RObj::Symbol(_)) | Some(RObj::ClassRef(_)) => v.clone(),
            Some(obj) => {
                let copy = obj.clone();
                let new = self.alloc(copy);
                // `init_copy` copies the instance variables a built-in object
                // keeps outside itself (`rb_copy_generic_ivar`), the hidden
                // `pack("p")` associates among them.
                if let (Value::Obj(src), Value::Obj(dst)) = (v, &new) {
                    if let Some(iv) = self.obj_ivars.get(src).cloned() {
                        self.obj_ivars.insert(*dst, iv);
                    }
                    if let Some(a) = self.pack_associates.get(src).cloned() {
                        self.pack_associates.insert(*dst, a);
                    }
                }
                // Preserve a native-backed builtin-subclass override (`class
                // Params < Hash`): the copy must report the same class, or a
                // `dup`/`merge` on a `Sinatra::IndifferentHash` degrades to a
                // plain Hash and loses its indifferent (symbol/string) access.
                if let Value::Obj(oid) = v {
                    if let Some(cls) = self.class_overrides.get(oid).cloned() {
                        self.set_class_override(&new, &cls);
                    }
                }
                new
            }
            None => v.clone(),
        }
    }
    pub fn new_string(&mut self, s: String) -> Value {
        self.alloc(RObj::Str(RStr::Text(s)))
    }
    pub fn new_array(&mut self, items: Vec<Value>) -> Value {
        self.alloc(RObj::Array(items))
    }
    pub fn new_hash(&mut self, map: IndexMap<RKey, Value>) -> Value {
        self.alloc(RObj::Hash {
            map,
            default: Value::Undef,
            default_proc: None,
            by_identity: false,
        })
    }
    /// `Hash.new(default)` — a hash whose `[]` returns `default` for absent keys.
    pub fn new_hash_with_default(&mut self, map: IndexMap<RKey, Value>, default: Value) -> Value {
        self.alloc(RObj::Hash {
            map,
            default,
            default_proc: None,
            by_identity: false,
        })
    }
    /// `Hash#replace`'s copy (hash.c `hash_copy` + `COPY_DEFAULT`): `dst` takes
    /// `src`'s pairs, default value, default proc and identity mode.
    pub fn hash_replace(&mut self, dst: &Value, src: &Value) {
        let Some(RObj::Hash {
            map,
            default,
            default_proc,
            by_identity,
        }) = self.obj(src).cloned()
        else {
            return;
        };
        if let Some(RObj::Hash {
            map: m,
            default: d,
            default_proc: p,
            by_identity: b,
        }) = self.obj_mut(dst)
        {
            (*m, *d, *p, *b) = (map, default, default_proc, by_identity);
        }
    }
    /// A new Hash holding `map` that inherits `src`'s identity mode, and, when
    /// `defaults` is set, its default value and default proc too — the two
    /// shapes MRI's copying methods take (`hash_dup` keeps both; the filters
    /// keep only `compare_by_identity`).
    pub fn new_hash_like(
        &mut self,
        src: &Value,
        map: IndexMap<RKey, Value>,
        defaults: bool,
    ) -> Value {
        let Some(RObj::Hash {
            default,
            default_proc,
            by_identity,
            ..
        }) = self.obj(src).cloned()
        else {
            return self.new_hash(map);
        };
        self.alloc(RObj::Hash {
            map,
            default: if defaults { default } else { Value::Undef },
            default_proc: if defaults { default_proc } else { None },
            by_identity,
        })
    }
    /// Set the value returned for missing keys (`Hash#default=`), in place.
    /// A default value replaces any default proc (and vice versa).
    pub fn set_hash_default(&mut self, v: &Value, default: Value) {
        if let Some(RObj::Hash {
            default: d,
            default_proc: p,
            ..
        }) = self.obj_mut(v)
        {
            *d = default;
            *p = None;
        }
    }
    /// `Hash#default_proc=` — set (or clear, with nil) the miss block.
    pub fn set_hash_default_proc(&mut self, v: &Value, proc: Value) {
        if let Some(RObj::Hash {
            default: d,
            default_proc: p,
            ..
        }) = self.obj_mut(v)
        {
            // A default proc replaces the default value (and nil clears both).
            *d = Value::Undef;
            *p = if matches!(proc, Value::Undef) {
                None
            } else {
                Some(proc)
            };
        }
    }
    /// `Hash.new { |h,k| ... }` — a hash whose `[]` calls the block on a miss.
    pub fn new_hash_with_proc(&mut self, map: IndexMap<RKey, Value>, proc: Value) -> Value {
        self.alloc(RObj::Hash {
            map,
            default: Value::Undef,
            default_proc: Some(proc),
            by_identity: false,
        })
    }
    /// Enable `compare_by_identity` on a hash (in place). MRI also re-keys any
    /// existing entries, but the idiom (and the only caller that matters — the
    /// Journey GTG builder) sets it on a fresh empty hash, so subsequent inserts
    /// pick up identity keying via `hash_key`.
    /// `compare_by_identity`: the hash is rehashed, so every entry already in
    /// it is keyed by its key object's identity from now on, as MRI's
    /// `rb_hash_compare_by_id` rebuilds the table.
    pub fn set_hash_by_identity(&mut self, v: &Value) {
        let Some(RObj::Hash { map, .. }) = self.obj(v).cloned() else {
            return;
        };
        let mut rekeyed = IndexMap::new();
        for (k, val) in map {
            let key_obj = self.key_to_value(&k);
            rekeyed.insert(self.identity_key(&key_obj), val);
        }
        if let Some(RObj::Hash {
            map, by_identity, ..
        }) = self.obj_mut(v)
        {
            *map = rekeyed;
            *by_identity = true;
        }
    }
    /// `Hash#rehash`: file every entry under the key its object has now.
    pub fn rehash(&mut self, v: &Value) {
        let Some(RObj::Hash { map, .. }) = self.obj(v) else {
            return;
        };
        let entries: Vec<(RKey, Value)> = map.iter().map(|(k, x)| (k.clone(), x.clone())).collect();
        let mut fresh = IndexMap::default();
        for (k, x) in entries {
            let key = match &k {
                RKey::Heap(_, KeyObj(i)) => self.hash_key(v, &Value::Obj(*i)),
                _ => k,
            };
            // Two keys that became equal keep the first key and the last value,
            // as `st_insert` does.
            fresh.insert(key, x);
        }
        if let Some(RObj::Hash { map, .. }) = self.obj_mut(v) {
            *map = fresh;
        }
    }
    /// The key a `compare_by_identity` hash files `v` under: the heap object
    /// itself, except for values that are unique by value anyway (immediates
    /// and Symbols), which keep their ordinary key.
    fn identity_key(&self, v: &Value) -> RKey {
        match (v, self.obj(v)) {
            (_, Some(RObj::Symbol(_))) => self.to_key(v),
            (Value::Obj(i), _) => RKey::Identity(*i),
            _ => self.to_key(v),
        }
    }
    /// Whether a hash is in `compare_by_identity` mode.
    pub fn hash_is_by_identity(&self, v: &Value) -> bool {
        matches!(
            self.obj(v),
            Some(RObj::Hash {
                by_identity: true,
                ..
            })
        )
    }
    /// Whether `v` is a plain user object whose class defines its own `hash`,
    /// so keying it must consult that `hash` and `eql?` rather than identity.
    pub fn user_hash_candidate(&self, v: &Value) -> bool {
        match self.obj(v) {
            // A Time keys by its instant (`Time#hash`/`#eql?`), not identity.
            Some(RObj::Time(_)) => true,
            // A Date keys by its day (`Date#hash`/`#eql?`), a Method by what it
            // is bound to.
            Some(RObj::Date { .. } | RObj::DateTime(_) | RObj::Method { .. }) => true,
            Some(RObj::Object { class, .. }) if !self.is_struct_class(class) => {
                self.find_method_owner(class, "hash").is_some()
                    || self.find_define_method(class, "hash").is_some()
            }
            _ => false,
        }
    }
    /// The operands of `recv.name(*args)` that a Hash/Set/Array operation keys
    /// by `hash`/`eql?` and that need `canon_user_keys` first: the arguments of
    /// a Hash/Set lookup or insert, and the elements of the Array receiver and
    /// Array arguments of the set-like Array operations. Empty (and cheap) for
    /// every other call.
    pub fn user_keyed_operands(&self, recv: &Value, name: &str, args: &[Value]) -> Vec<Value> {
        let elems = |v: &Value| -> Vec<Value> {
            match self.obj(v) {
                Some(RObj::Array(xs)) => xs.clone(),
                _ => Vec::new(),
            }
        };
        let mut out: Vec<Value> = match self.obj(recv) {
            Some(RObj::Hash {
                by_identity: false, ..
            }) => match name {
                "[]" | "[]=" | "store" | "key?" | "has_key?" | "include?" | "member?" | "fetch"
                | "delete" | "dig" | "assoc" | "fetch_values" | "values_at" => args.to_vec(),
                _ => return Vec::new(),
            },
            Some(RObj::Set(_)) => match name {
                "add" | "<<" | "add?" | "include?" | "member?" | "===" | "delete" | "delete?"
                | "contain?" => args.to_vec(),
                "merge" | "|" | "union" | "+" | "&" | "intersection" | "-" | "difference"
                | "subtract" | "^" => args.iter().flat_map(elems).collect(),
                _ => return Vec::new(),
            },
            Some(RObj::Array(xs)) => match name {
                "uniq" | "uniq!" | "tally" | "to_set" => xs.clone(),
                "-" | "&" | "|" | "difference" | "union" | "intersection" | "intersect?" => {
                    let mut all = xs.clone();
                    all.extend(args.iter().flat_map(elems));
                    all
                }
                _ => return Vec::new(),
            },
            Some(RObj::ClassRef(c)) if c == "Set" && matches!(name, "new" | "[]") => {
                if name == "new" {
                    args.iter().flat_map(elems).collect()
                } else {
                    args.to_vec()
                }
            }
            _ => return Vec::new(),
        };
        out.retain(|v| self.user_hash_candidate(v));
        out
    }
    /// The representatives registered under user `hash` value `h`.
    pub fn user_key_reps(&self, h: i64) -> Vec<u32> {
        self.user_key_reps.get(&h).cloned().unwrap_or_default()
    }
    /// Key object `id` as representative `rep`; a new representative (`id ==
    /// rep`) is also registered under its `hash` value `h`.
    pub fn set_user_key_canon(&mut self, id: u32, rep: u32, h: i64) {
        if id == rep {
            let reps = self.user_key_reps.entry(h).or_default();
            if !reps.contains(&id) {
                reps.push(id);
            }
        }
        self.user_key_canon.insert(id, rep);
    }
    /// Build a Hash key for `v` against the receiver hash's identity mode.
    pub fn hash_key(&self, recv: &Value, v: &Value) -> RKey {
        if self.hash_is_by_identity(recv) {
            return self.identity_key(v);
        }
        self.to_key(v)
    }
    /// The value `Hash#[]` yields for a missing key (nil unless `Hash.new(d)`).
    pub fn hash_default(&self, v: &Value) -> Value {
        match self.obj(v) {
            Some(RObj::Hash { default, .. }) => default.clone(),
            _ => Value::Undef,
        }
    }
    /// The default block of a hash (`Hash.new { |h,k| ... }`), if any.
    pub fn hash_default_proc(&self, v: &Value) -> Option<Value> {
        match self.obj(v) {
            Some(RObj::Hash { default_proc, .. }) => default_proc.clone(),
            _ => None,
        }
    }
    /// Build a `Set` from a sequence of values, deduplicating by key.
    pub fn new_set(&mut self, items: Vec<Value>) -> Value {
        let mut map = IndexMap::new();
        for v in items {
            let k = self.value_to_key(&v);
            map.entry(k).or_insert(v);
        }
        self.alloc(RObj::Set(map))
    }
    /// The elements of a `Set` (in insertion order), if `v` is one.
    pub fn as_set(&self, v: &Value) -> Option<Vec<Value>> {
        match self.obj(v) {
            Some(RObj::Set(map)) => Some(map.values().cloned().collect()),
            _ => None,
        }
    }
    /// Whether the set contains `item`.
    pub fn set_contains(&self, set: &Value, item: &Value) -> bool {
        let k = self.value_to_key(item);
        matches!(self.obj(set), Some(RObj::Set(map)) if map.contains_key(&k))
    }
    /// Insert `item` into the set in place; returns `true` if it was new.
    pub fn set_add(&mut self, set: &Value, item: Value) -> bool {
        let k = self.value_to_key(&item);
        if let Some(RObj::Set(map)) = self.obj_mut(set) {
            if map.contains_key(&k) {
                false
            } else {
                map.insert(k, item);
                true
            }
        } else {
            false
        }
    }
    /// Replace the set's elements in place (deduplicated, in order).
    pub fn set_replace(&mut self, set: &Value, items: Vec<Value>) {
        let mut fresh = IndexMap::new();
        for v in items {
            let k = self.value_to_key(&v);
            fresh.entry(k).or_insert(v);
        }
        if let Some(RObj::Set(map)) = self.obj_mut(set) {
            *map = fresh;
        }
    }
    /// Remove `item` from the set in place; returns `true` if it was present.
    pub fn set_remove(&mut self, set: &Value, item: &Value) -> bool {
        let k = self.value_to_key(item);
        if let Some(RObj::Set(map)) = self.obj_mut(set) {
            map.shift_remove(&k).is_some()
        } else {
            false
        }
    }
    /// Wrap a `BigInt` as a Ruby Integer, demoting to an immediate `Value::Int`
    /// when it fits in `i64` (so ordinary-sized results never allocate).
    pub fn new_bigint(&mut self, b: num_bigint::BigInt) -> Value {
        use num_traits::ToPrimitive;
        match b.to_i64() {
            Some(n) => Value::Int(n),
            None => self.alloc(RObj::BigInt(b)),
        }
    }
    /// The stored `BigInt` if `v` is a *promoted* Integer (not an `i64`
    /// immediate). Used to route BigInt receivers to arbitrary-precision code.
    pub fn as_promoted_bigint(&self, v: &Value) -> Option<num_bigint::BigInt> {
        match self.obj(v) {
            Some(RObj::BigInt(b)) => Some(b.clone()),
            _ => None,
        }
    }
    /// Wrap a rational as a Ruby value (always kept in lowest terms by
    /// `num-rational`; an integer-valued rational stays a `Rational`, matching
    /// Ruby — `Rational(4, 2)` is `(2/1)`, not `2`).
    pub fn new_rational(&mut self, r: num_rational::BigRational) -> Value {
        self.alloc(RObj::Rational(r))
    }
    /// Build a complex number from its parts.
    pub fn new_complex(&mut self, re: Value, im: Value) -> Value {
        self.alloc(RObj::Complex { re, im })
    }
    /// Build a lazy enumerator from a source value and an operation pipeline.
    pub fn new_lazy(&mut self, source: Value, ops: Vec<LazyOp>) -> Value {
        let origin = source.clone();
        self.alloc(RObj::Lazy {
            source,
            ops,
            origin,
        })
    }
    /// As [`Self::new_lazy`], for a receiver that had to be materialized: `origin` is
    /// what `.lazy` was called on, `source` what the pipeline pulls from.
    pub fn new_lazy_of(&mut self, source: Value, ops: Vec<LazyOp>, origin: Value) -> Value {
        self.alloc(RObj::Lazy {
            source,
            ops,
            origin,
        })
    }
    /// The object a lazy enumerator was built from (`Enumerator::Lazy#inspect`).
    pub fn lazy_origin(&self, v: &Value) -> Option<Value> {
        match self.obj(v) {
            Some(RObj::Lazy { origin, .. }) => Some(origin.clone()),
            _ => None,
        }
    }
    /// How `inspect` names a pipeline stage. The argument-taking ones show their
    /// argument (`take(2)`, `zip([3, 4])`), matching MRI.
    fn lazy_op_tag(&mut self, op: &LazyOp) -> String {
        match op {
            LazyOp::Map(_) => "map".to_string(),
            LazyOp::Select(_) => "select".to_string(),
            LazyOp::Reject(_) => "reject".to_string(),
            LazyOp::FilterMap(_) => "filter_map".to_string(),
            LazyOp::FlatMap(_) => "flat_map".to_string(),
            LazyOp::TakeWhile(_) => "take_while".to_string(),
            LazyOp::DropWhile(_) => "drop_while".to_string(),
            LazyOp::Take(n) => format!("take({n})"),
            LazyOp::Drop(n) => format!("drop({n})"),
            LazyOp::Zip(others) => {
                let args: Vec<String> = others.iter().map(|xs| self.inspect_array(xs)).collect();
                format!("zip({})", args.join(", "))
            }
            // MRI tags it `uniq` whether or not a key block was given — the
            // block is not shown, so both forms inspect identically.
            LazyOp::Uniq(_) => "uniq".to_string(),
            LazyOp::Compact => "compact".to_string(),
            LazyOp::Grep(pat, inverted) => {
                let pat = self.inspect(&pat.clone());
                format!("{}({pat})", if *inverted { "grep_v" } else { "grep" })
            }
            // Both spellings show their offset, even the default 0 (MRI 4.0
            // builds a lazy `each_with_index` as `with_index(0)` under its own
            // name); the name still tells them apart.
            LazyOp::WithIndex(n) => match n {
                None => "each_with_index(0)".to_string(),
                Some(n) => format!("with_index({n})"),
            },
            LazyOp::WithObject(obj, spelled_each) => {
                let obj = self.inspect(&obj.clone());
                format!(
                    "{}({obj})",
                    if *spelled_each {
                        "each_with_object"
                    } else {
                        "with_object"
                    }
                )
            }
            LazyOp::EachSlice(n) => format!("each_slice({n})"),
            LazyOp::EachCons(n) => format!("each_cons({n})"),
            // MRI implements both by wrapping the source in a Generator, so the
            // stage carries no tag of its own and the origin it shows is that
            // generator. Reproducing that renaming is not worth a fake origin;
            // the honest tag is the method's own name.
            LazyOp::ChunkWhile(_, sliced) => {
                if *sliced { "slice_when" } else { "chunk_while" }.to_string()
            }
        }
    }
    /// The `(source, ops)` of a lazy enumerator, if `v` is one.
    pub fn lazy_parts(&self, v: &Value) -> Option<(Value, Vec<LazyOp>)> {
        match self.obj(v) {
            Some(RObj::Lazy { source, ops, .. }) => Some((source.clone(), ops.clone())),
            _ => None,
        }
    }
    /// Build a concrete `Enumerator` from an already-materialized value buffer.
    /// The cursor starts at 0 (rewound). Used for the block-less form of
    /// `each`/`map`/`each_with_index`/… so the result supports both the
    /// Enumerable surface and external iteration (`next`/`peek`).
    pub fn new_enumerator(&mut self, buf: Vec<Value>, method: &str) -> Value {
        self.alloc(RObj::Enumerator {
            buf,
            cursor: 0,
            method: method.to_string(),
            source: None,
        })
    }
    /// Build an `Enumerator::ArithmeticSequence` over `inner`.
    pub fn new_arith_seq(&mut self, seq: ArithSeq) -> Value {
        self.alloc(RObj::ArithSeq(Box::new(seq)))
    }
    /// Rebuild an `Enumerator::ArithmeticSequence` from the four values that
    /// define it — what a Hash key round-trips through, since a Hash stores the
    /// [`RKey`] rather than the object. The elements are re-derived and the
    /// description is written in the canonical `Range#step` spelling.
    pub fn arith_seq_from_parts(
        &mut self,
        begin: Value,
        end: Value,
        step: Value,
        exclude_end: bool,
    ) -> Value {
        let dots = if exclude_end { "..." } else { ".." };
        let e_txt = match end {
            Value::Undef => String::new(),
            ref v => self.inspect(&v.clone()),
        };
        let desc = format!(
            "(({}{dots}{e_txt}).step({}))",
            self.inspect(&begin.clone()),
            self.inspect(&step.clone())
        );
        let vals = Self::arith_seq_values(&begin, &end, &step, exclude_end);
        let inner = self.new_enumerator(vals, "each");
        self.new_arith_seq(ArithSeq {
            desc,
            begin,
            end,
            step,
            exclude_end,
            inner,
        })
    }
    /// The elements of an arithmetic sequence over Integers or Floats. An open
    /// or non-numeric end has no finite element list, so it yields none.
    fn arith_seq_values(begin: &Value, end: &Value, step: &Value, exclude_end: bool) -> Vec<Value> {
        let float = matches!(begin, Value::Float(_))
            || matches!(end, Value::Float(_))
            || matches!(step, Value::Float(_));
        let num = |v: &Value| match v {
            Value::Int(n) => Some(*n as f64),
            Value::Float(f) => Some(*f),
            _ => None,
        };
        let (Some(b), Some(e), Some(st)) = (num(begin), num(end), num(step)) else {
            return Vec::new();
        };
        if st <= 0.0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut i = 0.0f64;
        loop {
            let v = b + i * st;
            if v > e || (exclude_end && v == e) {
                break;
            }
            out.push(if float {
                Value::Float(v)
            } else {
                Value::Int(v as i64)
            });
            i += 1.0;
        }
        out
    }
    /// The sequence description, if `v` is an `Enumerator::ArithmeticSequence`.
    pub fn arith_seq(&self, v: &Value) -> Option<ArithSeq> {
        match self.obj(v) {
            Some(RObj::ArithSeq(s)) => Some((**s).clone()),
            _ => None,
        }
    }
    /// Build an `Enumerator::Chain` over `parts`.
    pub fn new_enum_chain(&mut self, parts: Vec<Value>) -> Value {
        self.alloc(RObj::EnumChain(parts))
    }
    /// The enumerables an `Enumerator::Chain` walks.
    pub fn enum_chain_parts(&self, v: &Value) -> Option<Vec<Value>> {
        match self.obj(v) {
            Some(RObj::EnumChain(p)) => Some(p.clone()),
            _ => None,
        }
    }
    /// As [`Self::new_enumerator`], recording the object being iterated.
    pub fn new_enumerator_of(&mut self, buf: Vec<Value>, method: &str, source: Value) -> Value {
        self.alloc(RObj::Enumerator {
            buf,
            cursor: 0,
            method: method.to_string(),
            source: Some(source),
        })
    }
    /// Re-point an Enumerator at the object it really iterates. A non-Array
    /// enumerable is materialized to an Array before the Array dispatcher builds
    /// the Enumerator, so the source it recorded is that temporary.
    pub fn set_enum_source(&mut self, v: &Value, src: Value) {
        if let Some(RObj::Enumerator { source, .. }) = self.obj_mut(v) {
            *source = Some(src);
        }
    }
    /// Replace a buffered Enumerator's elements.
    pub fn set_enum_buf(&mut self, v: &Value, elems: Vec<Value>) {
        if let Some(RObj::Enumerator { buf, .. }) = self.obj_mut(v) {
            *buf = elems;
        }
    }
    /// The object an Enumerator iterates, when it recorded one.
    pub fn enum_source(&self, v: &Value) -> Option<Value> {
        match self.obj(v) {
            Some(RObj::Enumerator { source, .. }) => source.clone(),
            _ => None,
        }
    }
    /// Build a block-based generator (`Enumerator.new { |y| ... }`).
    pub fn new_generator(&mut self, block: Value) -> Value {
        self.alloc(RObj::Generator {
            block,
            materialized: None,
            ext: None,
            size: GenSize::Fixed(Value::Undef),
            label: None,
        })
    }
    /// Set what a generator's `Enumerator#size` answers.
    pub fn set_generator_size(&mut self, v: &Value, s: GenSize) {
        if let Some(RObj::Generator { size, .. }) = self.obj_mut(v) {
            *size = s;
        }
    }
    pub fn generator_size(&self, v: &Value) -> Option<GenSize> {
        match self.obj(v) {
            Some(RObj::Generator { size, .. }) => Some(size.clone()),
            _ => None,
        }
    }
    /// Set a generator's `inspect` form (`#<Enumerator: [1, 2]:cycle>`).
    pub fn set_generator_label(&mut self, v: &Value, s: String) {
        if let Some(RObj::Generator { label, .. }) = self.obj_mut(v) {
            *label = Some(s);
        }
    }
    /// The `Enumerator::Yielder` for a generator running on an external-iteration
    /// fiber (its `<<` suspends the fiber instead of buffering).
    pub fn new_fiber_yielder(&mut self) -> Value {
        self.alloc(RObj::FiberYielder)
    }
    /// Whether `v` is that fiber-backed yielder, so `<<` should suspend.
    pub fn is_fiber_yielder(&self, v: &Value) -> bool {
        matches!(self.obj(v), Some(RObj::FiberYielder))
    }
    /// The external-iteration fiber of a `Generator`, if one has been started.
    pub fn generator_ext_fiber(&self, v: &Value) -> Option<Value> {
        match self.obj(v) {
            Some(RObj::Generator { ext: Some(e), .. }) => Some(e.fiber.clone()),
            _ => None,
        }
    }
    /// Start external iteration on `fiber` (the first `next`/`peek`).
    pub fn generator_ext_start(&mut self, v: &Value, fiber: Value) {
        if let Some(RObj::Generator { ext, .. }) = self.obj_mut(v) {
            *ext = Some(GenExt {
                fiber,
                peeked: None,
                result: Value::Undef,
            });
        }
    }
    /// The value a previous `peek` pulled but no `next` has consumed yet.
    pub fn generator_peeked(&self, v: &Value) -> Option<Value> {
        match self.obj(v) {
            Some(RObj::Generator { ext: Some(e), .. }) => e.peeked.clone(),
            _ => None,
        }
    }
    pub fn generator_set_peeked(&mut self, v: &Value, val: Option<Value>) {
        if let Some(RObj::Generator { ext: Some(e), .. }) = self.obj_mut(v) {
            e.peeked = val;
        }
    }
    /// Record / read the finished generator block's return value.
    pub fn generator_set_result(&mut self, v: &Value, result: Value) {
        if let Some(RObj::Generator { ext: Some(e), .. }) = self.obj_mut(v) {
            e.result = result;
        }
    }
    pub fn generator_result(&self, v: &Value) -> Value {
        match self.obj(v) {
            Some(RObj::Generator { ext: Some(e), .. }) => e.result.clone(),
            _ => Value::Undef,
        }
    }
    /// A block-less endless `cycle` Enumerator: a `Generator` whose body is a
    /// native `CycleProc` repeating `buf` forever (bounded by the consumer via
    /// `first(n)`/`take(n)`).
    /// A generator whose driving raises `class`: see `RObj::RaiseProc`.
    pub fn new_raising_enumerator(&mut self, class: &str, message: &str) -> Value {
        let block = self.alloc(RObj::RaiseProc {
            class: class.to_string(),
            message: message.to_string(),
        });
        self.new_generator(block)
    }
    pub fn new_cycle_enumerator(&mut self, buf: Vec<Value>) -> Value {
        let block = self.alloc(RObj::CycleProc(buf));
        self.new_generator(block)
    }
    /// The Enumerator a block-less enumerator method on a generator answers
    /// with: the source's own driving block, reshaped by `kind`. Nothing is
    /// pulled here, so an infinite source stays infinite.
    pub fn new_derived_enumerator(&mut self, src_block: Value, kind: Derive) -> Value {
        let block = match kind {
            Derive::Each => src_block,
            kind => self.alloc(RObj::DeriveProc {
                src: Box::new(src_block),
                kind,
            }),
        };
        self.new_generator(block)
    }
    /// The source and shape of a derived enumerator's block, if it is one.
    pub fn derive_parts(&self, block: &Value) -> Option<(Value, Derive)> {
        match self.obj(block) {
            Some(RObj::DeriveProc { src, kind }) => Some(((**src).clone(), kind.clone())),
            _ => None,
        }
    }
    /// The same, for an endless Range: its element sequence is `lo, lo+1, …`.
    pub fn new_endless_range_enumerator(&mut self, lo: i64, kind: Derive) -> Value {
        let seq = self.alloc(RObj::SeqProc(lo));
        self.new_derived_enumerator(seq, kind)
    }
    /// The Enumerator `Enumerator.produce` answers with: `init`, then the block
    /// applied to each previous value, forever.
    pub fn new_produce_enumerator(&mut self, init: Option<Value>, block: Value) -> Value {
        let seq = self.alloc(RObj::ProduceProc { init, block });
        self.new_generator(seq)
    }
    /// The Enumerator a limitless `Numeric#step` answers with: `from`,
    /// `from + by`, … forever, materialized only as far as a consumer pulls.
    pub fn new_step_enumerator(&mut self, from: Value, by: Value, float: bool) -> Value {
        let seq = self.alloc(RObj::StepProc { from, by, float });
        self.new_generator(seq)
    }
    /// The driving block of a `Generator`, if `v` is one.
    pub fn generator_block(&self, v: &Value) -> Option<Value> {
        match self.obj(v) {
            Some(RObj::Generator { block, .. }) => Some(block.clone()),
            _ => None,
        }
    }
    /// Whether `v` is a generator that has not yet been materialized.
    pub fn generator_unmaterialized(&self, v: &Value) -> bool {
        matches!(
            self.obj(v),
            Some(RObj::Generator {
                materialized: None,
                ..
            })
        )
    }
    /// Open a fresh sink and return a `Yielder` bound to it that stops the
    /// generator after `limit` values (`usize::MAX` = run to completion). Pair
    /// with `take_enum_sink` once the drive returns.
    pub fn new_yielder(&mut self, limit: usize) -> Value {
        let sink = self.enum_sinks.len();
        self.enum_sinks.push(Vec::new());
        self.alloc(RObj::Yielder { sink, limit })
    }
    /// Push a value produced by a `Yielder`'s `<<`/`yield`. Returns `true` when
    /// the sink has reached its limit (the caller raises a break signal).
    pub fn yielder_push(&mut self, v: &Value, val: Value) -> bool {
        if let Some(RObj::Yielder { sink, limit }) = self.obj(v).cloned() {
            let len = self.enum_sinks.get(sink).map(|s| s.len()).unwrap_or(0);
            if len >= limit {
                return true;
            }
            if let Some(s) = self.enum_sinks.get_mut(sink) {
                s.push(val);
            }
            return len + 1 >= limit;
        }
        false
    }
    /// Cache a `Generator`'s fully-materialized buffer for external iteration.
    pub fn set_generator_materialized(&mut self, v: &Value, buf: Vec<Value>) {
        if let Some(RObj::Generator { materialized, .. }) = self.obj_mut(v) {
            *materialized = Some((buf, 0));
        }
    }
    /// The element count of a `CycleProc` generator body, or `None` if `block` is
    /// not one. Lets the `next`/`peek` path materialize a single cycle instead of
    /// hanging on the endless drive.
    pub fn cycle_proc_len(&self, block: &Value) -> Option<usize> {
        match self.obj(block) {
            Some(RObj::CycleProc(buf)) => Some(buf.len()),
            _ => None,
        }
    }
    /// External iteration over a materialized generator; `None` past the end. A
    /// `cycle` generator (its body is a `CycleProc`) wraps its cursor forever
    /// rather than ending, so `e.next` round-robins the buffer.
    pub fn generator_next(&mut self, v: &Value, advance: bool) -> Option<Value> {
        let is_cycle = match self.generator_block(v) {
            Some(b) => matches!(self.obj(&b), Some(RObj::CycleProc(_))),
            None => false,
        };
        if let Some(RObj::Generator {
            materialized: Some((buf, cursor)),
            ..
        }) = self.obj_mut(v)
        {
            if buf.is_empty() {
                return None;
            }
            if *cursor >= buf.len() {
                if is_cycle {
                    *cursor = 0;
                } else {
                    return None;
                }
            }
            let out = buf[*cursor].clone();
            if advance {
                *cursor += 1;
            }
            Some(out)
        } else {
            None
        }
    }
    /// Reset a materialized generator's external-iteration cursor.
    pub fn generator_rewind(&mut self, v: &Value) {
        if let Value::Obj(id) = v {
            self.enum_feeds.remove(id);
        }
        if let Some(RObj::Generator {
            materialized, ext, ..
        }) = self.obj_mut(v)
        {
            if let Some((_, cursor)) = materialized {
                *cursor = 0;
            }
            // Drop the external-iteration fiber: the next `next`/`peek` starts a
            // fresh one, re-running the block from the top (MRI `rewind`).
            *ext = None;
        }
    }
    /// The buffered values of an `Enumerator`, if `v` is one.
    pub fn enum_buf(&self, v: &Value) -> Option<Vec<Value>> {
        match self.obj(v) {
            Some(RObj::Enumerator { buf, .. }) => Some(buf.clone()),
            _ => None,
        }
    }
    /// The source method that produced this `Enumerator`, if `v` is one.
    pub fn enum_method(&self, v: &Value) -> Option<String> {
        match self.obj(v) {
            Some(RObj::Enumerator { method, .. }) => Some(method.clone()),
            _ => None,
        }
    }
    /// External iteration: return the element at the cursor and advance it,
    /// or `None` at the end (the caller raises `StopIteration`). `peek` reads
    /// without advancing.
    pub fn enum_next(&mut self, v: &Value, advance: bool) -> Option<Value> {
        if let Some(RObj::Enumerator { buf, cursor, .. }) = self.obj_mut(v) {
            if *cursor >= buf.len() {
                return None;
            }
            let out = buf[*cursor].clone();
            if advance {
                *cursor += 1;
            }
            Some(out)
        } else {
            None
        }
    }
    /// How many elements `next` has handed out of a buffered Enumerator.
    pub fn enum_cursor(&self, v: &Value) -> usize {
        match self.obj(v) {
            Some(RObj::Enumerator { cursor, .. }) => *cursor,
            _ => 0,
        }
    }
    /// `Enumerator#feed`: the value the element `next` last handed out answers
    /// to the iteration underneath. False when one is already waiting.
    pub fn enum_feed(&mut self, v: &Value, value: Value) -> bool {
        let Value::Obj(id) = v else { return false };
        let slot = &mut self.enum_feeds.entry(*id).or_default().0;
        if slot.is_some() {
            return false;
        }
        *slot = Some(value);
        true
    }
    /// Take the waiting `feed` value, if any.
    pub fn enum_take_feed(&mut self, v: &Value) -> Option<Value> {
        match v {
            Value::Obj(id) if !self.enum_feeds.is_empty() => {
                self.enum_feeds.get_mut(id).and_then(|f| f.0.take())
            }
            _ => None,
        }
    }
    /// Record what element `idx` of a buffered Enumerator was fed.
    pub fn enum_record_feed(&mut self, v: &Value, idx: usize, value: Value) {
        if let Value::Obj(id) = v {
            let fed = &mut self.enum_feeds.entry(*id).or_default().1;
            if fed.len() <= idx {
                fed.resize(idx + 1, Value::Undef);
            }
            fed[idx] = value;
        }
    }
    /// The values a buffered Enumerator's elements were fed, by position.
    pub fn enum_fed_values(&self, v: &Value) -> Vec<Value> {
        match v {
            Value::Obj(id) => self
                .enum_feeds
                .get(id)
                .map(|f| f.1.clone())
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }
    /// Reset an `Enumerator`'s external-iteration cursor to the start.
    pub fn enum_rewind(&mut self, v: &Value) {
        if let Some(RObj::Enumerator { cursor, .. }) = self.obj_mut(v) {
            *cursor = 0;
        }
        if let Value::Obj(id) = v {
            self.enum_feeds.remove(id);
        }
    }
    pub fn new_rtime(&mut self, t: crate::rtime::RTime) -> Value {
        self.alloc(RObj::Time(t))
    }
    /// The `Time` value of `v`, if it is one.
    pub fn as_time(&self, v: &Value) -> Option<crate::rtime::RTime> {
        match self.obj(v) {
            Some(RObj::Time(t)) => Some(t.clone()),
            _ => None,
        }
    }
    /// Re-view a `Time` in place in another zone (`#utc`, `#localtime`).
    pub fn set_time_zone(&mut self, v: &Value, zone: crate::rtime::Zone) {
        if let Some(RObj::Time(t)) = self.obj_mut(v) {
            t.zone = zone;
        }
    }
    /// The epoch seconds of a `Time` as a Float, if `v` is one.
    pub fn time_secs(&self, v: &Value) -> Option<f64> {
        use num_traits::ToPrimitive as _;
        match self.obj(v) {
            Some(RObj::Time(t)) => t.secs.to_f64(),
            _ => None,
        }
    }
    /// An exact view of a real number: Integer, Rational, or a Float's exact
    /// binary value (MRI's `num_exact`, minus its error reporting).
    pub fn exact_num(&self, v: &Value) -> Option<num_rational::BigRational> {
        match v {
            Value::Float(f) => num_rational::BigRational::from_float(*f),
            _ => self.as_rational(v),
        }
    }
    /// The broken-down UTC fields of an epoch: `(year, month, day, hour, minute,
    /// second, weekday, yearday, subsecond)`. `weekday` is 0=Sunday..6=Saturday;
    /// `yearday` is 1..=366.
    pub fn time_fields(&self, secs: f64) -> (i64, i64, i64, i64, i64, i64, i64, i64, f64) {
        let whole = secs.floor() as i64;
        let subsec = secs - whole as f64;
        // Floor-divide so negative epochs land on the correct earlier day.
        let days = whole.div_euclid(86_400);
        let rem = whole.rem_euclid(86_400);
        let (y, m, d) = civil_from_days(days);
        let (hh, mm, ss) = (rem / 3600, (rem % 3600) / 60, rem % 60);
        // 1970-01-01 was a Thursday (=4 counting from Sunday=0).
        let wday = (days.rem_euclid(7) + 4) % 7;
        let yday = days - days_from_civil(y, 1, 1) + 1;
        (y, m, d, hh, mm, ss, wday, yday, subsec)
    }
    /// Build a `Date` from a day count since the Unix epoch.
    pub fn new_date(&mut self, days: i64) -> Value {
        self.alloc(RObj::Date { days })
    }
    /// The epoch day count of a `Date`, if `v` is one.
    pub fn date_days(&self, v: &Value) -> Option<i64> {
        match self.obj(v) {
            Some(RObj::Date { days }) => Some(*days),
            _ => None,
        }
    }
    /// `Date#to_s` / `#iso8601`: `YYYY-MM-DD`.
    pub fn date_to_s(&self, days: i64) -> String {
        let (y, m, d) =
            crate::date_core::jd_to_civil(days + UNIX_EPOCH_JDN, crate::date_core::ITALY);
        format!("{}-{m:02}-{d:02}", crate::date_core::fmt_year(y))
    }
    /// `Date#inspect`: `#<Date: YYYY-MM-DD ((JDNj,0s,0n),+0s,2299161j)>` — the
    /// Julian Day Number plus the fixed Gregorian-reform day, matching MRI.
    pub fn date_inspect(&self, days: i64) -> String {
        format!(
            "#<Date: {} (({}j,0s,0n),+0s,2299161j)>",
            self.date_to_s(days),
            days + UNIX_EPOCH_JDN
        )
    }
    /// What `Marshal.dump` needs to know about a heap value: its shape and
    /// parts, read without running any Ruby (the dumper calls back into Ruby
    /// for `marshal_dump`/`_dump` itself).
    pub fn marshal_view(&mut self, v: &Value) -> MarshalView {
        let Some(o) = self.obj(v).cloned() else {
            return MarshalView::Other(self.class_of(v));
        };
        let int_end = |n: i64, sentinel: i64| {
            if n == sentinel {
                Value::Undef
            } else {
                Value::Int(n)
            }
        };
        match o {
            RObj::Str(s) => MarshalView::Str {
                bytes: s.bytes().to_vec(),
                enc: s.encoding(),
            },
            RObj::Symbol(s) => MarshalView::Sym(s),
            RObj::BigInt(b) => MarshalView::Big(b),
            RObj::Array(items) => MarshalView::Array(items),
            RObj::Hash {
                map,
                default,
                default_proc,
                by_identity,
            } => MarshalView::Hash {
                pairs: map
                    .iter()
                    .map(|(k, val)| (self.key_value(k), val.clone()))
                    .collect(),
                default,
                has_proc: default_proc.is_some(),
                by_identity,
            },
            RObj::Set(map) => MarshalView::Set(map.values().cloned().collect()),
            RObj::Range { lo, hi, exclusive } => MarshalView::Range {
                lo: int_end(lo, RANGE_BEGINLESS),
                hi: int_end(hi, RANGE_ENDLESS),
                excl: exclusive,
            },
            RObj::FloatRange { lo, hi, exclusive } => MarshalView::Range {
                lo: Value::Float(lo),
                hi: Value::Float(hi),
                excl: exclusive,
            },
            RObj::StrRange { lo, hi, exclusive } => MarshalView::Range {
                lo: self.new_string(lo),
                hi: self.new_string(hi),
                excl: exclusive,
            },
            RObj::ObjRange { lo, hi, exclusive } => MarshalView::Range {
                lo,
                hi,
                excl: exclusive,
            },
            RObj::Date { days } => MarshalView::Date(days + UNIX_EPOCH_JDN),
            RObj::DateTime(dt) => MarshalView::DateTime(dt),
            RObj::Rational(r) => MarshalView::Rational(r),
            RObj::Complex { re, im } => MarshalView::Complex(re, im),
            RObj::Regexp { source, flags, .. } => MarshalView::Regexp {
                source,
                options: regex_option_bits(&flags),
            },
            RObj::ClassRef(name) => MarshalView::Class {
                module: self.is_module_name(&name),
                name,
            },
            RObj::Object { class, ivars } => match self.struct_def(&class) {
                Some((members, _)) => MarshalView::Struct {
                    values: members.iter().map(|m| self.ivar_of(v, m)).collect(),
                    class,
                    members,
                },
                None => MarshalView::Object {
                    exception: self.is_a(v, "Exception"),
                    class,
                    ivars: ivars.into_iter().collect(),
                },
            },
            _ => MarshalView::Other(self.class_of(v)),
        }
    }
    pub fn new_datetime(&mut self, dt: crate::date_core::DateTime) -> Value {
        self.alloc(RObj::DateTime(dt))
    }
    pub fn as_datetime(&self, v: &Value) -> Option<crate::date_core::DateTime> {
        match self.obj(v) {
            Some(RObj::DateTime(dt)) => Some(dt.clone()),
            _ => None,
        }
    }
    /// The instant a `Date` (its midnight, UTC) or a `DateTime` names, in epoch
    /// seconds: what the two compare and subtract by.
    pub fn date_instant(&self, v: &Value) -> Option<num_rational::BigRational> {
        match self.obj(v)? {
            RObj::Date { days } => Some(num_rational::BigRational::from_integer(
                (days * 86_400).into(),
            )),
            RObj::DateTime(dt) => Some(dt.secs.clone()),
            _ => None,
        }
    }
    /// The `(real, imaginary)` parts of a complex number, if `v` is one.
    pub fn complex_parts(&self, v: &Value) -> Option<(Value, Value)> {
        match self.obj(v) {
            Some(RObj::Complex { re, im }) => Some((re.clone(), im.clone())),
            _ => None,
        }
    }
    /// Format `re±imi` (the body of `to_s`; `inspect` wraps it in parens).
    pub fn complex_to_s(&mut self, re: &Value, im: &Value) -> String {
        let re_s = self.to_s(re);
        let im_s = self.to_s(im);
        let sign = if im_s.starts_with('-') { "-" } else { "+" };
        format!("{re_s}{sign}{}i", im_s.trim_start_matches('-'))
    }
    /// Any real number (Integer, Float, BigInt, Rational) as `f64`, or `None`
    /// for a non-numeric value.
    pub fn as_f64(&self, v: &Value) -> Option<f64> {
        use num_traits::ToPrimitive as _;
        match v {
            Value::Int(n) => Some(*n as f64),
            Value::Float(f) => Some(*f),
            Value::Obj(_) => match self.obj(v) {
                Some(RObj::BigInt(b)) => b.to_f64(),
                Some(RObj::Rational(r)) => r.to_f64(),
                _ => None,
            },
            _ => None,
        }
    }
    /// View an integer or rational as a `BigRational`.
    pub fn as_rational(&self, v: &Value) -> Option<num_rational::BigRational> {
        match self.obj(v) {
            Some(RObj::Rational(r)) => Some(r.clone()),
            _ => self.as_bigint(v).map(num_rational::BigRational::from),
        }
    }
    /// View any Integer (`i64` immediate or promoted `BigInt`) as a `BigInt`.
    pub fn as_bigint(&self, v: &Value) -> Option<num_bigint::BigInt> {
        match v {
            Value::Int(n) => Some(num_bigint::BigInt::from(*n)),
            Value::Obj(_) => match self.obj(v) {
                Some(RObj::BigInt(b)) => Some(b.clone()),
                _ => None,
            },
            _ => None,
        }
    }
    pub fn new_range(&mut self, lo: i64, hi: i64, exclusive: bool) -> Value {
        self.alloc(RObj::Range { lo, hi, exclusive })
    }
    pub fn new_str_range(&mut self, lo: String, hi: String, exclusive: bool) -> Value {
        self.alloc(RObj::StrRange { lo, hi, exclusive })
    }
    pub fn new_obj_range(&mut self, lo: Value, hi: Value, exclusive: bool) -> Value {
        self.alloc(RObj::ObjRange { lo, hi, exclusive })
    }
    pub fn new_float_range(&mut self, lo: f64, hi: f64, exclusive: bool) -> Value {
        self.alloc(RObj::FloatRange { lo, hi, exclusive })
    }
    pub fn as_float_range(&self, v: &Value) -> Option<(f64, f64, bool)> {
        match self.obj(v) {
            Some(RObj::FloatRange { lo, hi, exclusive }) => Some((*lo, *hi, *exclusive)),
            _ => None,
        }
    }
    pub fn as_str_range(&self, v: &Value) -> Option<(String, String, bool)> {
        match self.obj(v) {
            Some(RObj::StrRange { lo, hi, exclusive }) => {
                Some((lo.clone(), hi.clone(), *exclusive))
            }
            _ => None,
        }
    }
    pub fn as_obj_range(&self, v: &Value) -> Option<(Value, Value, bool)> {
        match self.obj(v) {
            Some(RObj::ObjRange { lo, hi, exclusive }) => {
                Some((lo.clone(), hi.clone(), *exclusive))
            }
            _ => None,
        }
    }
    /// Compile a regex literal (Ruby `flags` → inline flags: `i`
    /// case-insensitive, `m` dot-matches-newline, `x` extended). Returns an error
    /// string if the pattern is not valid for the fancy-regex engine.
    ///
    /// The `flags` text is stored as written, so use [`regex_option_bits`] —
    /// never the string itself — to compare two Regexps' options.
    ///
    /// fancy-regex is a backtracking engine, so Ruby/Onigmo features the `regex`
    /// crate rejects — backreferences (`\1`, `\k<name>`) and look-around
    /// (`(?=…)`, `(?<=…)`) — compile and match here. Ruby anchors (`\A`/`\z`/
    /// `\Z`/`\G`), `\h`/`\H`, named groups, and POSIX classes are all supported
    /// by its parser, so patterns pass through unrewritten.
    pub fn new_regex(&mut self, source: &str, flags: &str) -> Result<Value, String> {
        if flags.contains('n') {
            self.binary_regexps = true;
        }
        // Ruby's `^` and `$` are LINE anchors always — there is no flag that
        // turns that off, and `\A`/`\z` are the string anchors. fancy-regex
        // follows Perl, where `^`/`$` bind to the whole haystack unless `m` is
        // set, so `m` is unconditional here rather than derived from the Ruby
        // flags. Without it `"a\nb" =~ /^b/` answered `nil` where MRI answers
        // `2`, and every `^`/`$` in a multi-line subject was silently wrong:
        // `"a\nb".gsub(/^/, ">")` anchored once instead of per line.
        let mut inline = String::from("m");
        if flags.contains('i') {
            inline.push('i');
        }
        if flags.contains('m') {
            inline.push('s'); // Ruby /m/ = dot matches newline = Rust (?s)
        }
        if flags.contains('x') {
            inline.push('x');
        }
        match compiled_regex(source, flags, &inline) {
            Ok(re) => Ok(self.alloc(RObj::Regexp {
                source: source.to_string(),
                re,
                flags: flags.chars().filter(|c| "imxun".contains(*c)).collect(),
            })),
            Err(e) => Err(e),
        }
    }
    /// The `(groups, names, pre, post)` of a `MatchData` value, if `v` is one.
    #[allow(clippy::type_complexity)]
    pub fn as_matchdata(
        &self,
        v: &Value,
    ) -> Option<(Vec<Option<String>>, Vec<(String, usize)>, String, String)> {
        match self.obj(v) {
            Some(RObj::MatchData {
                groups,
                names,
                pre,
                post,
                ..
            }) => Some((groups.clone(), names.clone(), pre.clone(), post.clone())),
            _ => None,
        }
    }
    /// The per-group `[start, end)` BYTE spans of a `MatchData`, parallel to its
    /// groups (`None` where the group did not match).
    pub fn matchdata_offsets(&self, v: &Value) -> Option<Vec<Option<(usize, usize)>>> {
        match self.obj(v) {
            Some(RObj::MatchData { offsets, .. }) => Some(offsets.clone()),
            _ => None,
        }
    }
    /// The Regexp a `MatchData` was produced by, for `#regexp`.
    pub fn matchdata_regexp(&self, v: &Value) -> Option<Value> {
        match self.obj(v) {
            Some(RObj::MatchData { regexp, .. }) => Some(regexp.clone()),
            _ => None,
        }
    }
    /// Replace the pattern a MatchData records — `MatchData#regexp` builds the
    /// Regexp of a String-pattern match on first use and keeps it.
    pub fn set_matchdata_regexp(&mut self, v: &Value, re: Value) {
        if let Some(RObj::MatchData { regexp, .. }) = self.obj_mut(v) {
            *regexp = re;
        }
    }
    /// The compiled matcher + source of a regex value, if `v` is one.
    pub fn as_regex(&self, v: &Value) -> Option<(std::sync::Arc<fancy_regex::Regex>, String)> {
        match self.obj(v) {
            Some(RObj::Regexp { re, source, .. }) => Some((re.clone(), source.clone())),
            _ => None,
        }
    }
    /// The Ruby flag letters (`imx`) a Regexp was built with, for `#options` etc.
    pub fn regex_flags(&self, v: &Value) -> Option<String> {
        match self.obj(v) {
            Some(RObj::Regexp { flags, .. }) => Some(flags.clone()),
            _ => None,
        }
    }
    /// Build a `MatchData` for `re.captures(subject)` at the point where the whole
    /// match spans `[start, end)`.
    #[allow(clippy::too_many_arguments)]
    pub fn new_matchdata(
        &mut self,
        groups: Vec<Option<String>>,
        names: Vec<(String, usize)>,
        offsets: Vec<Option<(usize, usize)>>,
        pre: String,
        post: String,
        regexp: Value,
    ) -> Value {
        self.alloc(RObj::MatchData {
            groups,
            names,
            offsets,
            pre,
            post,
            regexp,
            subject: None,
        })
    }
    /// The MatchData `rb_backref_set_string` leaves for a String pattern found
    /// at `[beg, end)` in a subject whose bytes are not valid UTF-8: its one
    /// group is the pattern's text, and the subject is kept as bytes.
    pub fn new_string_matchdata_bytes(
        &mut self,
        subject: &[u8],
        (beg, end): (usize, usize),
        pattern: Value,
    ) -> Value {
        let lossy = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        self.alloc(RObj::MatchData {
            groups: vec![Some(lossy(&subject[beg..end]))],
            names: Vec::new(),
            offsets: vec![Some((beg, end))],
            pre: lossy(&subject[..beg]),
            post: lossy(&subject[end..]),
            regexp: pattern,
            subject: Some(subject.to_vec()),
        })
    }
    /// The text before or after the whole match of a MatchData, or its whole
    /// subject, as a String value: from the subject's bytes when they are not
    /// valid UTF-8, else from the text kept at the match.
    pub fn matchdata_text(&mut self, v: &Value, part: MatchPart) -> Option<Value> {
        let Some(RObj::MatchData {
            groups,
            offsets,
            pre,
            post,
            subject,
            ..
        }) = self.obj(v)
        else {
            return None;
        };
        let bytes = match subject {
            Some(b) => {
                let (beg, end) = offsets.first().copied().flatten().unwrap_or((0, 0));
                match part {
                    MatchPart::Pre => b[..beg].to_vec(),
                    MatchPart::Post => b[end..].to_vec(),
                    MatchPart::Subject => b.clone(),
                }
            }
            None => match part {
                MatchPart::Pre => pre.clone().into_bytes(),
                MatchPart::Post => post.clone().into_bytes(),
                MatchPart::Subject => {
                    let whole = groups.first().cloned().flatten().unwrap_or_default();
                    format!("{pre}{whole}{post}").into_bytes()
                }
            },
        };
        Some(self.new_utf8_from_bytes(bytes))
    }
    /// The Regexp literal site `site` built, if it has run (see `regex_sites`).
    pub fn regex_site(&self, site: i64) -> Option<Value> {
        self.regex_sites.get(&site).cloned()
    }
    /// Keep `re` as the one Regexp of literal site `site`.
    pub fn set_regex_site(&mut self, site: i64, re: Value) {
        self.regex_sites.insert(site, re);
    }
    /// The bytes of a MatchData's subject when they are not valid UTF-8.
    pub fn matchdata_subject(&self, v: &Value) -> Option<Vec<u8>> {
        match self.obj(v) {
            Some(RObj::MatchData { subject, .. }) => subject.clone(),
            _ => None,
        }
    }

    /// Create a proc capturing the currently-active scope (shared by `Rc`).
    pub fn new_proc(&mut self, template: usize) -> Value {
        let scope = self.cur_scope().clone();
        self.alloc(RObj::Proc {
            template,
            scope,
            is_lambda: false,
            kind: ProcKind::Normal,
            home: None,
        })
    }
    /// Create a lambda (same as `new_proc` but `lambda?` is `true`).
    pub fn new_lambda(&mut self, template: usize) -> Value {
        let scope = self.cur_scope().clone();
        self.alloc(RObj::Proc {
            template,
            scope,
            is_lambda: true,
            kind: ProcKind::Normal,
            home: None,
        })
    }
    /// `true` if this proc was made by `->`/`lambda` (not a plain block).
    pub fn proc_is_lambda(&self, v: &Value) -> bool {
        matches!(
            self.obj(v),
            Some(RObj::Proc {
                is_lambda: true,
                ..
            })
        )
    }
    /// Mark an existing proc as a lambda (used by the `lambda` Kernel method).
    pub fn set_proc_lambda(&mut self, v: &Value) {
        if let Some(RObj::Proc { is_lambda, .. }) = self.obj_mut(v) {
            *is_lambda = true;
        }
    }
    /// Ruby `Proc#arity`. A curried proc reports `-1`; a normal proc reports the
    /// count MRI's `rb_proc_arity` derives from its written parameter shape,
    /// which is stricter for a lambda than for a plain block.
    pub fn proc_arity(&self, v: &Value) -> Option<i64> {
        match self.obj(v) {
            Some(RObj::Proc {
                kind,
                template,
                is_lambda,
                ..
            }) => match kind {
                ProcKind::Curried { .. }
                | ProcKind::MethodCurried { .. }
                | ProcKind::Composed { .. } => Some(-1),
                ProcKind::Collect(_) | ProcKind::Walk(_) | ProcKind::Around(_) => Some(1),

                ProcKind::SetsMatch { inner, .. } => self.proc_arity(inner),
                ProcKind::Normal => Some(
                    ArityFacts::of_block(
                        &self.procs[*template].arity,
                        self.procs[*template].splat.is_some(),
                    )
                    .arity_value(*is_lambda),
                ),
            },
            // A `Symbol#to_proc` proc takes the receiver plus the method's own
            // arguments (MRI reports `-2`); a bound `Method` used as a proc
            // reports the method's arity.
            Some(RObj::SymProc(_)) => Some(-2),
            Some(RObj::Method {
                recv,
                name,
                unbound,
                ..
            }) => Some(self.method_arity(recv, name, *unbound)),
            _ => None,
        }
    }
    /// A normal proc's minimum and maximum (`None` = unbounded) argument
    /// counts — MRI's `rb_proc_min_max_arity`. `None` for any other kind.
    pub fn proc_min_max(&self, v: &Value) -> Option<(i64, Option<i64>)> {
        match self.obj(v) {
            Some(RObj::Proc {
                kind: ProcKind::Normal,
                template,
                ..
            }) => {
                let def = &self.procs[*template];
                Some(ArityFacts::of_block(&def.arity, def.splat.is_some()).min_max())
            }
            _ => None,
        }
    }
    /// Build the curried view of a proc: shares the base template/scope but only
    /// runs once `arity` args are gathered across successive calls. The count is
    /// `requested` (`curry(n)`) or else the proc's MINIMUM arity, as MRI's
    /// `proc_curry` does: optional and `*rest` parameters are not waited for.
    pub fn proc_curry(&mut self, v: &Value, requested: Option<usize>) -> Option<Value> {
        match self.obj(v).cloned() {
            Some(RObj::Proc {
                template,
                scope,
                is_lambda,
                kind,
                home,
            }) => {
                let arity = match kind {
                    ProcKind::Curried { arity, .. } => arity,
                    ProcKind::MethodCurried { .. }
                    | ProcKind::Composed { .. }
                    | ProcKind::Collect(_)
                    | ProcKind::Walk(_)
                    | ProcKind::Around(_)
                    | ProcKind::SetsMatch { .. } => return Some(v.clone()),
                    ProcKind::Normal => match requested {
                        Some(n) => n,
                        None => self.proc_min_max(v).map_or(0, |(min, _)| min as usize),
                    },
                };
                Some(self.alloc(RObj::Proc {
                    template,
                    scope,
                    is_lambda,
                    kind: ProcKind::Curried {
                        arity,
                        collected: Vec::new(),
                    },
                    // A curried view of a block is the same block: it breaks
                    // out of whatever the original was passed to.
                    home,
                }))
            }
            _ => None,
        }
    }
    /// Build the curried view of a bound `Method`: gathers `arity` args across
    /// successive calls, then invokes the method.
    pub fn new_method_curry(&mut self, target: Value, arity: usize) -> Value {
        let scope = self.cur_scope().clone();
        self.alloc(RObj::Proc {
            template: 0,
            scope,
            is_lambda: true,
            kind: ProcKind::MethodCurried {
                target: Box::new(target),
                arity,
                collected: Vec::new(),
            },
            home: None,
        })
    }
    /// Build a composed proc `first` then `second` (both are `Proc` values).
    pub fn new_composed(&mut self, first: Value, second: Value, is_lambda: bool) -> Value {
        let scope = self.cur_scope().clone();
        self.alloc(RObj::Proc {
            template: 0,
            scope,
            is_lambda,
            kind: ProcKind::Composed {
                first: Box::new(first),
                second: Box::new(second),
            },
            home: None,
        })
    }
    pub fn new_symbol(&mut self, name: &str) -> Value {
        self.intern(name)
    }
    /// Record that `v` is the packed form of a multi-value yield (`y.yield a, b`).
    /// It stays an ordinary Array; only the fact that the iteration produced TWO
    /// values is remembered, which is what decides how a block binds them.
    pub fn mark_multi_yield(&mut self, v: &Value) {
        if let Value::Obj(id) = v {
            self.multi_yield_packs.insert(*id);
        }
    }
    /// Whether `v` is such a pack.
    pub fn is_multi_yield(&self, v: &Value) -> bool {
        matches!(v, Value::Obj(id) if self.multi_yield_packs.contains(id))
    }
    /// Record that `v` is a call's keyword-argument hash — see `kwargs_hashes`.
    pub fn mark_kwargs(&mut self, v: &Value) {
        if let Value::Obj(id) = v {
            self.kwargs_hashes.insert(*id);
        }
    }
    /// Record that `v` was built by a built-in exception `initialize` — see
    /// `initialized_exceptions`.
    pub fn mark_initialized_exception(&mut self, v: &Value) {
        if let Value::Obj(id) = v {
            self.initialized_exceptions.insert(*id);
        }
    }
    /// Whether `v` is one.
    pub fn is_initialized_exception(&self, v: &Value) -> bool {
        matches!(v, Value::Obj(id) if self.initialized_exceptions.contains(id))
    }
    /// Enter (`delta = 1`) or leave (`delta = -1`) a block iteration over the
    /// Hash `v` — see `hash_iter_lev`.
    pub fn hash_iter_step(&mut self, v: &Value, delta: i32) {
        let Value::Obj(id) = v else {
            return;
        };
        let lev = self.hash_iter_lev.entry(*id).or_insert(0);
        *lev = lev.saturating_add_signed(delta);
        if *lev == 0 {
            self.hash_iter_lev.remove(id);
        }
    }
    /// Whether a block iteration over the Hash `v` is running.
    pub fn hash_iterating(&self, v: &Value) -> bool {
        matches!(v, Value::Obj(id) if self.hash_iter_lev.contains_key(id))
    }
    /// Whether `v` is one, i.e. whether it may bind to keyword parameters.
    pub fn is_kwargs(&self, v: &Value) -> bool {
        matches!(v, Value::Obj(id) if self.kwargs_hashes.contains(id))
    }
    /// Open a fresh element buffer and return a native collector `Proc` bound to
    /// it. Passing this block to a user `Enumerable`'s `each` appends every
    /// yielded element to the buffer; pair with `take_enum_sink`.
    pub fn new_enum_sink(&mut self) -> Value {
        let idx = self.enum_sinks.len();
        self.enum_sinks.push(Vec::new());
        let scope = self.cur_scope().clone();
        self.alloc(RObj::Proc {
            template: 0,
            scope,
            is_lambda: false,
            kind: ProcKind::Collect(idx),
            home: None,
        })
    }
    /// The native block of walk `id` (see [`ProcKind::Walk`]).
    pub fn new_walk_block(&mut self, id: u64) -> Value {
        let scope = self.cur_scope().clone();
        self.alloc(RObj::Proc {
            template: 0,
            scope,
            is_lambda: false,
            kind: ProcKind::Walk(id),
            home: None,
        })
    }
    /// Wrap `block` so each call first sets `$~` to the next of `matches` (see
    /// [`ProcKind::SetsMatch`]).
    pub fn new_match_setting_block(&mut self, block: Value, matches: Vec<Value>) -> Value {
        let is_lambda = matches!(
            self.obj(&block),
            Some(RObj::Proc {
                is_lambda: true,
                ..
            })
        );
        let scope = self.cur_scope().clone();
        self.alloc(RObj::Proc {
            template: 0,
            scope,
            is_lambda,
            kind: ProcKind::SetsMatch {
                inner: Box::new(block),
                matches,
                next: 0,
            },
            home: None,
        })
    }
    /// Record the per-element matches of a block-less `gsub` Enumerator.
    pub fn set_enum_matches(&mut self, e: &Value, matches: Vec<Value>) {
        if let Value::Obj(id) = e {
            self.enum_matches.insert(*id, matches);
        }
    }
    /// The per-element matches of a block-less `gsub` Enumerator.
    pub fn enum_matches(&self, e: &Value) -> Option<Vec<Value>> {
        match e {
            Value::Obj(id) if !self.enum_matches.is_empty() => self.enum_matches.get(id).cloned(),
            _ => None,
        }
    }

    /// Reclaim the most recently opened collector buffer (LIFO with `new_enum_sink`).
    pub fn take_enum_sink(&mut self) -> Vec<Value> {
        self.enum_sinks.pop().unwrap_or_default()
    }
    /// Push a pending around weave and return its index (for a `ProcKind::Around` block).
    #[allow(clippy::too_many_arguments)]
    fn push_around(
        &mut self,
        handlers: Vec<String>,
        def: MethodDef,
        self_obj: Value,
        args: Vec<Value>,
        block: Option<Value>,
        method_name: Option<String>,
        def_class: Option<String>,
    ) -> usize {
        let idx = self.around_stack.len();
        self.around_stack.push(AroundCall {
            handlers,
            def,
            self_obj,
            args,
            block,
            method_name,
            def_class,
        });
        idx
    }
    /// Clone the around weave at `idx` (a native `ProcKind::Around` block target).
    fn around_call(&self, idx: usize) -> AroundCall {
        self.around_stack[idx].clone()
    }
    /// Current around-stack depth (checkpoint for `truncate_around`).
    fn around_len(&self) -> usize {
        self.around_stack.len()
    }
    /// Drop around weaves pushed since a checkpoint (bounds the stack per call).
    fn truncate_around(&mut self, n: usize) {
        self.around_stack.truncate(n);
    }
    /// Allocate a native around-advice block bound to `around_stack[idx]`.
    fn new_around_block(&mut self, idx: usize) -> Value {
        let scope = self.cur_scope().clone();
        self.alloc(RObj::Proc {
            template: 0,
            scope,
            is_lambda: false,
            kind: ProcKind::Around(idx),
            home: None,
        })
    }
    /// Allocate the native proc backing `Symbol#to_proc`.
    pub fn new_sym_proc(&mut self, sym: &str) -> Value {
        self.alloc(RObj::SymProc(sym.to_string()))
    }
    /// The method name a `Symbol#to_proc` proc dispatches (`None` for a normal proc).
    pub fn as_sym_proc(&self, v: &Value) -> Option<String> {
        match self.obj(v) {
            Some(RObj::SymProc(s)) => Some(s.clone()),
            _ => None,
        }
    }
    /// Allocate a bound `Method` object (`obj.method(:name)`).
    pub fn new_method(&mut self, recv: Value, name: &str) -> Value {
        self.alloc(RObj::Method {
            recv,
            name: name.to_string(),
            unbound: false,
            via: None,
        })
    }
    /// A bound `Method` that runs the definition found on `via` (and above)
    /// rather than re-resolving `name` on the receiver's own class.
    pub fn new_method_via(&mut self, recv: Value, name: &str, via: Option<String>) -> Value {
        self.alloc(RObj::Method {
            recv,
            name: name.to_string(),
            unbound: false,
            via,
        })
    }
    /// The class a `Method`'s call is pinned to, if it has one.
    pub fn method_via(&self, v: &Value) -> Option<String> {
        match self.obj(v) {
            Some(RObj::Method { via, .. }) => via.clone(),
            _ => None,
        }
    }
    /// Allocate an `UnboundMethod` (`Module#instance_method`, `Method#unbind`):
    /// `owner` is the class the method is looked up on, not a receiver.
    pub fn new_unbound_method(&mut self, owner: Value, name: &str) -> Value {
        // The definition is captured now, as MRI's method entry is: a later
        // `define_method` of the name does not change what this one runs.
        let snapshot = self
            .classref_name(&owner)
            .and_then(|c| self.find_method_owner(&c, name));
        let m = self.alloc(RObj::Method {
            recv: owner,
            name: name.to_string(),
            unbound: true,
            via: None,
        });
        if let (Some(s), Value::Obj(id)) = (snapshot, &m) {
            self.method_snapshots.insert(*id, s);
        }
        m
    }
    /// The `(definition, owner)` a Method captured when it was made.
    pub fn method_snapshot(&self, m: &Value) -> Option<(MethodDef, String)> {
        match m {
            Value::Obj(id) if !self.method_snapshots.is_empty() => {
                self.method_snapshots.get(id).cloned()
            }
            _ => None,
        }
    }
    /// Give the Method `to` the definition `from` captured.
    pub fn copy_method_snapshot(&mut self, from: &Value, to: &Value) {
        if let (Some(s), Value::Obj(id)) = (self.method_snapshot(from), to) {
            self.method_snapshots.insert(*id, s);
        }
    }
    /// The (receiver, method-name) of a bound `Method` value (`None` otherwise).
    pub fn as_method(&self, v: &Value) -> Option<(Value, String)> {
        match self.obj(v) {
            Some(RObj::Method { recv, name, .. }) => Some((recv.clone(), name.clone())),
            _ => None,
        }
    }
    /// Whether a `Method` value is an UnboundMethod — its stored receiver names
    /// the class to look the method up on as an INSTANCE method.
    pub fn is_unbound_method(&self, v: &Value) -> bool {
        matches!(self.obj(v), Some(RObj::Method { unbound: true, .. }))
    }
    /// The class a `Method`/`UnboundMethod` lookup of `name` resolves against —
    /// the name MRI reports in `undefined method 'x' for class '…'`. An instance
    /// receiver answers its own class; a class receiver answers itself for an
    /// UnboundMethod (`Foo.instance_method` names an INSTANCE method) and its
    /// singleton otherwise (`Foo.method` names a class method).
    /// The word MRI uses for `name` in an error message — `module` for a
    /// `module M`, `class` for everything else (`undefined method 'x' for
    /// module M` vs `… for class C`).
    pub fn class_or_module_word(&self, name: &str) -> &'static str {
        if self.is_module_name(name) {
            "module"
        } else {
            "class"
        }
    }
    pub fn method_lookup_class(&self, recv: &Value, unbound: bool) -> String {
        match self.classref_name(recv) {
            Some(cls) if unbound => cls,
            // A MODULE's singleton class is created lazily: until something
            // needs it, `M` is just an instance of `Module` and that is the
            // class MRI names. A CLASS is different — its singleton class
            // always exists, because `new`/`allocate` live there — so only the
            // module case is conditional. See [`Self::has_singleton_class`].
            Some(cls) if self.is_module_name(&cls) && !self.has_singleton_class(recv, &cls) => {
                "Module".to_string()
            }
            Some(cls) => format!("#<Class:{cls}>"),
            // `class_of`, not `dispatch_class`: the latter is the native-op
            // router and answers the RAW type for a builtin subclass, so a
            // `class Params < Hash` instance would name `Hash` here.
            None => self.class_of(recv),
        }
    }
    /// Whether a module's singleton class has been MATERIALISED.
    ///
    /// MRI does not create `#<Class:M>` when `module M; end` is evaluated; the
    /// module object is simply an instance of `Module`. The singleton class is
    /// created the first time something has to live in it, and until then MRI
    /// names `Module` as the lookup class:
    ///
    /// ```text
    /// module Plain; end
    /// Plain.method(:nope)   # NameError: … for class 'Module'
    ///
    /// module Owner; def self.x = 1; end
    /// Owner.method(:nope)   # NameError: … for class '#<Class:Owner>'
    /// ```
    ///
    /// Anything that puts an entry in the singleton class materialises it: a
    /// `def self.…`, an `extend` (the extended module joins the singleton
    /// ancestry), a `define_singleton_method`, or a singleton `def M.x`. A
    /// class is never lazy this way — `#<Class:C>` holds `new` and `allocate`
    /// from the start — so callers gate this on the receiver being a module.
    pub fn has_singleton_class(&self, recv: &Value, cls: &str) -> bool {
        if let Some(def) = self.classes.get(cls) {
            if !def.class_methods.is_empty() || !def.extends.is_empty() {
                return true;
            }
        }
        if self
            .class_define_methods
            .get(cls)
            .is_some_and(|m| !m.is_empty())
        {
            return true;
        }
        // A per-object singleton (`def M.x`, `M.define_singleton_method`) is
        // keyed by the module object's own id, not by its name.
        if let Value::Obj(id) = recv {
            if self
                .singleton_methods
                .get(id)
                .is_some_and(|m| !m.is_empty())
                || self
                    .singleton_define_methods
                    .get(id)
                    .is_some_and(|m| !m.is_empty())
            {
                return true;
            }
        }
        // An explicit `class << M` body opens the singleton class by name.
        self.classes.contains_key(&format!("#<Class:{cls}>"))
    }

    /// Whether the receiver actually HAS a method called `name` — the check
    /// `Object#method` and `Module#instance_method` gate on before handing back a
    /// `Method` object, so a name nothing defines raises `NameError` instead of
    /// yielding a `Method` that fails only when called.
    ///
    /// `resolve_method_shape` answers for written `def`s, `define_method` bodies
    /// and MRI's built-in table. It is not the whole surface: several kinds of
    /// definition live in tables of their own, and each is checked here so that a
    /// name dispatch WOULD resolve is never reported undefined —
    /// per-object singletons, an `alias` whose target is a built-in (which
    /// `find_method_owner` cannot resolve, as it only walks written defs),
    /// runtime `attr_*` accessors, and `Struct` members. Callers add
    /// `respond_to_missing?`, which has to run Ruby code and so cannot be
    /// answered from the host state alone.
    pub fn method_defined_on(&self, recv: &Value, name: &str, unbound: bool) -> bool {
        // A per-object singleton method belongs to the OBJECT, so only a bound
        // lookup sees it: an UnboundMethod names an instance method of a class.
        if !unbound
            && (self.find_singleton_method(recv, name).is_some()
                || self.find_singleton_define_method(recv, name).is_some())
        {
            return true;
        }
        if match self.classref_name(recv) {
            Some(cls) if unbound => self.method_undefined(&cls, name),
            _ => self.receiver_undefines(recv, name),
        } {
            return false;
        }
        match self.resolve_method_shape(recv, name, unbound) {
            // A bound lookup on a CLASS names a class method, but
            // `resolve_method_shape` deliberately falls back to the instance side
            // for one — rubylang stores the same class value for `Foo.method` and
            // `Foo.instance_method`, so the fallback keeps a mis-tagged lookup
            // answerable. Existence cannot inherit that leniency or
            // `String.method(:upcase)` reports defined where MRI raises, so
            // re-check against the singleton chain alone.
            Some(_) if !unbound && self.classref_name(recv).is_some() => {
                let cls = self.classref_name(recv).unwrap_or_default();
                if self.find_class_method_owner(&cls, name).is_some()
                    // A class IS an object, so the Object/Kernel instance side of
                    // its chain still counts — a top-level `def` (private on
                    // Object) is callable as `Foo.method(:helper)` in MRI.
                    || self.methods.contains_key(name)
                    || self.find_method_owner("Object", name).is_some()
                    || self
                        .singleton_lookup_chain(&cls)
                        .iter()
                        .any(|o| crate::arity_table::lookup(o, name).is_some())
                {
                    return true;
                }
            }
            Some(_) => return true,
            None => {}
        }
        // The classes whose own tables still have to be consulted. A class
        // receiver carries two: its singleton (where `def self.x` and
        // `singleton_class.attr_accessor` register) for a bound lookup, and the
        // class itself, whose instance-side tables an UnboundMethod names.
        // The singleton methods a `Struct.new` / `Data.define` class carries
        // itself. They are defined on the GENERATED class rather than on
        // `Struct`/`Data`, so dumping `Struct.methods` never sees them and no
        // table row describes them.
        if !unbound {
            if let Some(cls) = self.classref_name(recv) {
                let generated: &[&str] = if self.is_data_class(&cls) {
                    &["[]", "new", "members"]
                } else {
                    &["[]", "members", "keyword_init?"]
                };
                if self.struct_def(&cls).is_some() && generated.contains(&name) {
                    return true;
                }
            }
        }
        let mut chain: Vec<String> = Vec::new();
        if let Some(cls) = self.classref_name(recv) {
            // A bound lookup on a class sees only the SINGLETON side (`def self.x`,
            // `singleton_class.attr_accessor`); the class's instance methods are
            // not its class methods. An UnboundMethod names exactly the reverse.
            chain.push(if unbound {
                cls
            } else {
                format!("#<Class:{cls}>")
            });
        } else {
            // `class_of` rather than `object_class`, so a builtin subclass
            // (`class Params < Hash`) contributes its OWN name and its
            // `alias_method`/`attr_*` tables are consulted.
            chain.push(self.class_of(recv));
        }
        chain.iter().any(|cls| {
            // `resolve_method_shape` reaches the written-method table only via
            // `object_class`, which is None for a native-backed builtin subclass
            // (`class Aliased < Hash`) — so consult it here under `class_of`.
            self.find_method_owner(cls, name).is_some()
                || self.find_define_method(cls, name).is_some()
                || self.attr_access(cls, name).is_some()
                || self.find_alias(cls, name).is_some()
                || self.native_kernel_alias(cls, name).is_some()
                || self.struct_def(cls).is_some_and(|(members, _)| {
                    let member = name.strip_suffix('=').unwrap_or(name);
                    members.iter().any(|m| m == member)
                        || matches!(name, "deconstruct" | "deconstruct_keys")
                })
        })
    }
    /// Where a `Method`/`UnboundMethod` name resolved, and the module that owns
    /// it. `arity`/`owner`/`parameters` all read the same resolution, so they can
    /// never describe different methods.
    pub fn resolve_method_shape(
        &self,
        recv: &Value,
        name: &str,
        unbound: bool,
    ) -> Option<MethodShape> {
        // A per-object singleton method is owned by the object's singleton
        // class, or by the module an `extend` copied it from.
        if let (false, Value::Obj(id), Some(def)) =
            (unbound, recv, self.find_singleton_method(recv, name))
        {
            let owner = if self.is_extended_singleton(*id, name) {
                self.object_extends
                    .get(id)
                    .and_then(|mods| {
                        mods.iter().find(|m| {
                            self.classes
                                .get(*m)
                                .is_some_and(|d| d.methods.contains_key(name))
                        })
                    })
                    .cloned()
            } else {
                self.singleton_class_name(recv)
            };
            if let Some(owner) = owner {
                return Some(MethodShape::Def {
                    def: Box::new(def),
                    owner,
                });
            }
        }
        // A `define_singleton_method` body, owned by the object's singleton class.
        if let (false, Some(p)) = (unbound, self.find_singleton_define_method(recv, name)) {
            if let (
                Some(RObj::Proc {
                    template,
                    kind: ProcKind::Normal,
                    ..
                }),
                Some(owner),
            ) = (self.obj(&p), self.singleton_class_name(recv))
            {
                return Some(MethodShape::Block {
                    template: *template,
                    owner,
                });
            }
        }
        if let Some(cls) = self.object_class(recv) {
            if let Some((def, owner)) = self.find_method_owner(&cls, name) {
                return Some(MethodShape::Def {
                    def: Box::new(def),
                    owner,
                });
            }
        } else if let Some(cls) = self.classref_name(recv) {
            // An UnboundMethod's class receiver names an INSTANCE method; a bound
            // one is a class method first, with the instance method as a fallback
            // (a plain `Foo.method(:bar)` and `Foo.instance_method(:bar)` store the
            // class identically).
            if unbound {
                if let Some((def, owner)) = self.find_method_owner(&cls, name) {
                    return Some(MethodShape::Def {
                        def: Box::new(def),
                        owner,
                    });
                }
            } else if let Some((def, owner)) = self.find_class_method_owner(&cls, name) {
                // A `def self.m` is owned by the defining class's SINGLETON class;
                // one reached through `extend M` is owned by `M` itself.
                let owner = if self
                    .classes
                    .get(&owner)
                    .is_some_and(|d| d.class_methods.contains_key(name))
                {
                    format!("#<Class:{owner}>")
                } else {
                    owner
                };
                return Some(MethodShape::Def {
                    def: Box::new(def),
                    owner,
                });
            }
            if let Some((def, owner)) = self.find_method_owner(&cls, name) {
                return Some(MethodShape::Def {
                    def: Box::new(def),
                    owner,
                });
            }
        }
        // A top-level `def` lives in the flat method table, not on `Object`, so
        // fall back to it before reporting "builtin". MRI owns those by `Object`.
        if let Some(def) = self.methods.get(name) {
            return Some(MethodShape::Def {
                def: Box::new(def.clone()),
                owner: "Object".to_string(),
            });
        }
        // A `define_method` body describes the method it defined: its block is
        // arity-checked with method (strict) semantics.
        if let Some(cls) = self.object_class(recv).or_else(|| self.classref_name(recv)) {
            if let Some(owner) = self.class_ancestry(&cls).into_iter().find(|c| {
                self.define_methods
                    .get(c)
                    .is_some_and(|m| m.contains_key(name))
            }) {
                let p = self.define_methods[&owner][name].clone();
                if let Some(RObj::Proc {
                    template,
                    kind: ProcKind::Normal,
                    ..
                }) = self.obj(&p)
                {
                    return Some(MethodShape::Block {
                        template: *template,
                        owner,
                    });
                }
                // `define_method(:m, method_object)` takes on that method's
                // shape, owned where it was defined.
                if let Some(RObj::Method {
                    recv: target,
                    name: target_name,
                    unbound: target_unbound,
                    ..
                }) = self.obj(&p)
                {
                    let shape = self.resolve_method_shape(target, target_name, *target_unbound);
                    return match shape {
                        Some(MethodShape::Def { def, .. }) => Some(MethodShape::Def { def, owner }),
                        Some(MethodShape::Block { template, .. }) => {
                            Some(MethodShape::Block { template, owner })
                        }
                        other => other,
                    };
                }
            }
        }
        self.builtin_shape(recv, name, unbound)
    }
    /// The module the reference interpreter defines `name` on for `recv` — the
    /// first one in the receiver's ancestor chain with a table row. This is the
    /// key both `src/arity_table.rs` argument-shape tables are looked up by, so a
    /// call-time arity check resolves the method exactly as reflection does.
    pub fn builtin_owner(&self, recv: &Value, name: &str) -> Option<&'static str> {
        if COMPLEX_UNDEFINED.contains(&name) && self.complex_parts(recv).is_some() {
            return None;
        }
        self.builtin_chain_cached(recv, false)
            .iter()
            .find_map(|owner| crate::arity_table::lookup(owner, name).map(|(owner, _, _)| owner))
    }
    /// The built-in row describing `name` for `recv`: the first module in the
    /// receiver's ancestor chain that the reference interpreter defines it on.
    fn builtin_shape(&self, recv: &Value, name: &str, unbound: bool) -> Option<MethodShape> {
        let chain = self.builtin_chain_cached(recv, unbound);
        chain.iter().find_map(|owner| {
            crate::arity_table::lookup(owner, name).map(|(owner, arity, params)| {
                MethodShape::Builtin {
                    owner,
                    arity,
                    params,
                }
            })
        })
    }
    /// The class table, opened for WRITING. Every mutable path goes through
    /// here so [`RubyHost::class_gen`] cannot be left behind by one that was
    /// overlooked — see the field's note.
    fn classes_mut(&mut self) -> &mut IndexMap<String, ClassDef> {
        self.class_gen += 1;
        &mut self.classes
    }

    /// [`RubyHost::builtin_chain`], memoized — see [`RubyHost::ancestry_cache`].
    /// The chain depends only on the receiver's dispatch class (and whether the
    /// lookup is unbound), so it is recomputed only when a class changes.
    fn builtin_chain_cached(&self, recv: &Value, unbound: bool) -> Arc<Vec<String>> {
        // An object's own `extend`s sit ahead of its class in the chain, so an
        // extended object cannot share its class's cached chain.
        if let (false, Value::Obj(id)) = (unbound, recv) {
            if self.object_extends.get(id).is_some_and(|e| !e.is_empty()) {
                return Arc::new(self.builtin_chain(recv, unbound));
            }
        }
        let key = match self.classref_name(recv) {
            Some(cls) => (format!("c\u{1}{cls}"), unbound),
            None => (self.dispatch_class(recv), unbound),
        };
        {
            let cache = self.ancestry_cache.borrow();
            if cache.gen == self.class_gen {
                if let Some(hit) = cache.chains.get(&key) {
                    return hit.clone();
                }
            }
        }
        let chain = Arc::new(self.builtin_chain(recv, unbound));
        let mut cache = self.ancestry_cache.borrow_mut();
        if cache.gen != self.class_gen {
            cache.chains.clear();
            cache.gen = self.class_gen;
        }
        cache.chains.insert(key, chain.clone());
        chain
    }

    /// The ancestor chain a built-in lookup for `recv` walks.
    fn builtin_chain(&self, recv: &Value, unbound: bool) -> Vec<String> {
        match self.classref_name(recv) {
            // An UnboundMethod on a class looks its name up as an INSTANCE method.
            Some(cls) if unbound => self.expanded_ancestry(&cls),
            // A bound class receiver is a class-method call (`Integer.sqrt`) first;
            // the instance chain behind it keeps a mis-tagged lookup answerable.
            Some(cls) => {
                let mut c = self.singleton_lookup_chain(&cls);
                c.extend(self.expanded_ancestry(&cls));
                c
            }
            None => {
                // An object's singleton ancestry: the modules it was extended
                // with (most recent first), then its class chain. `o.extend(Enumerable)`
                // makes `o.select` Enumerable's, not Kernel's `IO.select`.
                let mut out = Vec::new();
                if let Value::Obj(id) = recv {
                    for m in self.object_extends.get(id).into_iter().flatten() {
                        match crate::arity_table::ancestry(m) {
                            Some(chain) => out.extend(chain.iter().map(|s| s.to_string())),
                            None => out.push(m.clone()),
                        }
                    }
                }
                out.extend(self.expanded_ancestry(&self.dispatch_class(recv)));
                dedup_keep_first(out)
            }
        }
    }
    /// The ancestor chain to resolve a built-in method against: the runtime's own
    /// ancestry (which knows the user's classes, includes and prepends), with
    /// every built-in class in it expanded to the chain the reference interpreter
    /// reports — `class Foo < Array` must reach `Enumerable`, and `File` `IO`.
    pub fn expanded_ancestry(&self, class: &str) -> Vec<String> {
        let mut out = Vec::new();
        for a in self.class_ancestry(class) {
            match crate::arity_table::ancestry(&a) {
                Some(chain) => out.extend(chain.iter().map(|s| s.to_string())),
                None => out.push(a),
            }
        }
        dedup_keep_first(out)
    }
    /// The chain a method call on a CLASS resolves against: each class ancestor's
    /// singleton class (`#<Class:Integer>`, `#<Class:Numeric>`, …), then `Class`
    /// (a module has none), `Module`, and the common root — MRI's
    /// `Integer.singleton_class.ancestors`.
    fn singleton_lookup_chain(&self, class: &str) -> Vec<String> {
        let mut out = vec![format!("#<Class:{class}>")];
        // A module's singleton class inherits from `Module` directly — it has no
        // superclass singletons ahead of it, and no `Class`.
        if !self.is_module_name(class) {
            out.extend(
                self.expanded_ancestry(class)
                    .into_iter()
                    .skip(1)
                    .filter(|a| !self.is_module_name(a))
                    .map(|a| format!("#<Class:{a}>")),
            );
            out.push("Class".to_string());
        }
        out.extend(["Module", "Object", "Kernel", "BasicObject"].map(String::from));
        out
    }
    /// `Method#owner` — the class or module that DEFINES the method, which is
    /// rarely the receiver's own class (`3.method(:between?).owner` is
    /// `Comparable`). Falls back to the receiver's class for a method no table
    /// row and no definition describes.
    pub fn method_owner(&self, recv: &Value, name: &str, unbound: bool) -> String {
        match self.resolve_method_shape(recv, name, unbound) {
            Some(MethodShape::Def { owner, .. }) | Some(MethodShape::Block { owner, .. }) => owner,
            Some(MethodShape::Builtin { owner, .. }) => owner.to_string(),
            // A `respond_to_missing?`-backed Method is owned by `CLASS_OF(recv)`
            // (proc.c `mnew_missing`): the singleton class once the object has
            // singleton methods, its class otherwise.
            None if !unbound && !self.singleton_method_names(recv, true).is_empty() => self
                .singleton_class_name(recv)
                .unwrap_or_else(|| self.dispatch_class(recv)),
            // A runtime `attr_*` (via `send`/`class_eval`, or on an anonymous
            // class) lives in the attribute registry, not the method table; the
            // class that registered it owns it.
            None => self
                .runtime_attr_owner(recv, name, unbound)
                .unwrap_or_else(|| {
                    self.classref_name(recv)
                        .map(|c| format!("#<Class:{c}>"))
                        .unwrap_or_else(|| self.dispatch_class(recv))
                }),
        }
    }
    /// The class in `recv`'s ancestry whose runtime attribute registry defines
    /// `name` (a reader, or a `name=` writer), mirroring [`Self::attr_access`].
    fn runtime_attr_owner(&self, recv: &Value, name: &str, unbound: bool) -> Option<String> {
        let class = match self.object_class(recv) {
            Some(c) => c,
            None if unbound => self.classref_name(recv)?,
            None => return None,
        };
        let (field, writer) = match name.strip_suffix('=') {
            Some(f) => (f, true),
            None => (name, false),
        };
        self.class_ancestry(&class).into_iter().find(|c| {
            self.attr_accessors
                .get(c)
                .and_then(|m| m.get(field))
                .is_some_and(|(r, w)| if writer { *w } else { *r })
        })
    }
    /// `Method#parameters` descriptors: `(kind, name)` pairs, with the name absent
    /// for a built-in (native code has no written parameter names, and MRI reports
    /// those as one-element `[:req]` / `[:rest]` entries).
    pub fn method_parameters(
        &self,
        recv: &Value,
        name: &str,
        unbound: bool,
    ) -> Vec<(&'static str, Option<String>)> {
        match self.resolve_method_shape(recv, name, unbound) {
            Some(MethodShape::Def { def, .. }) => written_params(
                &def.params,
                def.positional_shape(),
                &def.kwparams,
                &def.kwreq,
                def.kwsplat.as_deref(),
                def.blockparam.as_deref(),
            ),
            Some(MethodShape::Block { template, .. }) => {
                let p = &self.procs[template];
                // The parser desugars a block's keyword params into one synthetic
                // trailing capture param, which is not a parameter of the method.
                let positional = match p.params.last().map(String::as_str) {
                    Some("__blockkw") => &p.params[..p.params.len() - 1],
                    _ => &p.params[..],
                };
                written_params(
                    positional,
                    // A block template does not record trailing required
                    // params; its optionals are taken to end at the last one.
                    PositionalShape {
                        splat: p.splat,
                        opt: p.arity.opt as usize,
                        post: 0,
                    },
                    &p.arity.kwnames,
                    &p.arity.kwreq,
                    p.arity.kwsplat.as_deref(),
                    p.arity.blockparam.as_deref(),
                )
            }
            Some(MethodShape::Builtin { arity, params, .. }) => {
                crate::arity_table::params_for(arity, params)
            }
            None => Vec::new(),
        }
    }
    /// `Method#original_name`: the name the method was DEFINED under — an
    /// `alias`/`alias_method` name resolves to the method it copied.
    pub fn method_original_name(&self, recv: &Value, name: &str, unbound: bool) -> String {
        let owner = self.method_owner(recv, name, unbound);
        let mut current = name.to_string();
        // Bounded: an alias of an alias resolves step by step.
        for _ in 0..64 {
            match self.alias_original(&owner, &current) {
                Some(orig) if orig != current => current = orig,
                _ => break,
            }
        }
        current
    }
    /// Port of proc.c `method_inspect`: `#<Method: Recv(Owner)#name(orig)(params)
    /// file:line>`, with a singleton method's receiver and a `.`.
    pub fn method_inspect(&mut self, recv: &Value, name: &str, unbound: bool) -> String {
        let tag = if unbound { "UnboundMethod" } else { "Method" };
        let owner = self.method_owner(recv, name, unbound);
        let mut out = format!("#<{tag}: ");
        let mut sharp = "#";
        if unbound {
            out.push_str(&owner);
        } else if let Some(cls) = self.classref_name(recv) {
            // A class receiver: its own `def self.m` is `C.m`; anything else is
            // found through its singleton class (`#<Class:C>(Class)#new`).
            let singleton = format!("#<Class:{cls}>");
            if owner == singleton {
                out.push_str(&cls);
                sharp = ".";
            } else if let Some(attached) = RubyHost::metaclass_attached(&owner) {
                // Inherited from a superclass's `def self.m`: `D(C).m`.
                out.push_str(&format!("{cls}({attached})"));
                sharp = ".";
            } else {
                out.push_str(&singleton);
                out.push_str(&format!("({owner})"));
            }
        } else if self.singleton_class_name(recv).as_deref() == Some(owner.as_str()) {
            let shown = self.inspect(recv);
            out.push_str(&shown);
            sharp = ".";
        } else {
            let mklass = self.class_of(recv).to_string();
            out.push_str(&mklass);
            if owner != mklass {
                out.push_str(&format!("({owner})"));
            }
        }
        out.push_str(sharp);
        out.push_str(name);
        let original = self.method_original_name(recv, name, unbound);
        if original != name {
            out.push_str(&format!("({original})"));
        }
        out.push('(');
        out.push_str(&method_params_signature(
            &self.method_parameters(recv, name, unbound),
        ));
        out.push(')');
        if let Some((file, line)) = self.method_source_location(recv, name, unbound) {
            out.push_str(&format!(" {file}:{line}"));
        }
        out.push('>');
        out
    }
    /// `Method#source_location`: the file and line a Ruby definition starts
    /// at, `None` for a built-in (or a definition whose file was not recorded).
    pub fn method_source_location(
        &self,
        recv: &Value,
        name: &str,
        unbound: bool,
    ) -> Option<(String, u32)> {
        match self.resolve_method_shape(recv, name, unbound)? {
            MethodShape::Def { def, .. } => {
                let file = def.file.as_ref()?;
                Some((file.path.clone(), def.line))
            }
            // A `define_method` body is where its block literal was written.
            MethodShape::Block { template, .. } => self.template_source_location(template),
            _ => None,
        }
    }
    /// `Proc#source_location`: where the block literal was written. A proc no
    /// literal wrote (`Symbol#to_proc`, a curried or composed proc) has none.
    pub fn proc_source_location(&self, v: &Value) -> Option<(String, u32)> {
        match self.obj(v)? {
            RObj::Proc {
                template,
                kind: ProcKind::Normal,
                ..
            } => self.template_source_location(*template),
            RObj::Proc {
                kind: ProcKind::SetsMatch { inner, .. },
                ..
            } => self.proc_source_location(inner),
            _ => None,
        }
    }
    /// The file and line of proc template `template`'s literal.
    fn template_source_location(&self, template: usize) -> Option<(String, u32)> {
        let def = self.procs.get(template)?;
        let file = def.file.as_ref()?;
        (def.line > 0).then(|| (file.path.clone(), def.line))
    }
    /// `Proc#parameters`. Shaped like [`Self::method_parameters`], with one
    /// difference the reference is explicit about: a NON-lambda proc reports its
    /// required positionals as `:opt`, because a block accepts a call that does
    /// not supply them. The `lambda:` keyword forces either reading.
    ///
    /// ```console
    /// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p proc { |a| }.parameters, lambda { |a| }.parameters'
    /// [[:opt, :a]]
    /// [[:req, :a]]
    /// ```
    pub fn proc_parameters(
        &self,
        v: &Value,
        lambda: Option<bool>,
    ) -> Vec<(&'static str, Option<String>)> {
        match self.obj(v) {
            Some(RObj::Proc {
                template,
                is_lambda,
                kind,
                ..
            }) => {
                // A curried or composed proc has no written parameter list left;
                // MRI describes all three as taking a bare rest.
                if matches!(
                    kind,
                    ProcKind::Curried { .. }
                        | ProcKind::MethodCurried { .. }
                        | ProcKind::Composed { .. }
                ) {
                    return vec![("rest", None)];
                }
                let p = &self.procs[*template];
                // The parser desugars a block's keyword params into one synthetic
                // trailing capture param, which is not a parameter of the proc.
                let positional = match p.params.last().map(String::as_str) {
                    Some("__blockkw") => &p.params[..p.params.len() - 1],
                    _ => &p.params[..],
                };
                let mut out = written_params(
                    positional,
                    // A block template does not record trailing required
                    // params; its optionals are taken to end at the last one.
                    PositionalShape {
                        splat: p.splat,
                        opt: p.arity.opt as usize,
                        post: 0,
                    },
                    &p.arity.kwnames,
                    &p.arity.kwreq,
                    p.arity.kwsplat.as_deref(),
                    p.arity.blockparam.as_deref(),
                );
                if !lambda.unwrap_or(*is_lambda) {
                    for e in out.iter_mut() {
                        if e.0 == "req" {
                            e.0 = "opt";
                        }
                    }
                }
                out
            }
            // `Symbol#to_proc` takes the receiver plus whatever the method takes.
            Some(RObj::SymProc(_)) => vec![("req", None), ("rest", None)],
            Some(RObj::Method {
                recv,
                name,
                unbound,
                ..
            }) => self.method_parameters(recv, name, *unbound),
            _ => Vec::new(),
        }
    }
    /// `Method#arity`. A written method reports the count of its required
    /// parameters, negated (`-(n+1)`) when the call shape is not a single fixed
    /// count; a built-in reports the arity the reference interpreter declares for
    /// it. `-1` is the last resort for a method nothing describes.
    pub fn method_arity(&self, recv: &Value, name: &str, unbound: bool) -> i64 {
        match self.resolve_method_shape(recv, name, unbound) {
            Some(MethodShape::Def { def, .. }) => ArityFacts::of_method(&def).arity_value(true),
            Some(MethodShape::Block { template, .. }) => ArityFacts::of_block(
                &self.procs[template].arity,
                self.procs[template].splat.is_some(),
            )
            .arity_value(true),
            Some(MethodShape::Builtin { arity, .. }) => arity as i64,
            None => -1,
        }
    }
    /// A method's minimum and maximum (`None` = unbounded) argument counts, as
    /// MRI's `method_min_max_arity`. A builtin knows only its arity value.
    pub fn method_min_max(&self, recv: &Value, name: &str, unbound: bool) -> (i64, Option<i64>) {
        match self.resolve_method_shape(recv, name, unbound) {
            Some(MethodShape::Def { def, .. }) => ArityFacts::of_method(&def).min_max(),
            Some(MethodShape::Block { template, .. }) => ArityFacts::of_block(
                &self.procs[template].arity,
                self.procs[template].splat.is_some(),
            )
            .min_max(),
            Some(MethodShape::Builtin { arity, .. }) if arity >= 0 => {
                (arity as i64, Some(arity as i64))
            }
            Some(MethodShape::Builtin { arity, .. }) => (-(arity as i64) - 1, None),
            None => (0, None),
        }
    }

    // ---- public accessors used by builtins (fine-grained borrows) ---------

    pub fn as_array(&self, v: &Value) -> Option<Vec<Value>> {
        match self.obj(v) {
            Some(RObj::Array(xs)) => Some(xs.clone()),
            _ => None,
        }
    }
    pub fn set_array(&mut self, v: &Value, xs: Vec<Value>) {
        if let Some(RObj::Array(slot)) = self.obj_mut(v) {
            *slot = xs;
        }
    }

    /// `a.push(…)` / `a << x` against the array where it lives. `None` when `v`
    /// is not an array, so the caller can fall through to the general path.
    ///
    /// The general path reads the array out with [`Self::as_array`], which
    /// clones the whole backing `Vec`, appends to the clone and writes it back.
    /// That is a full copy per element appended, so building an array one push
    /// at a time cost time quadratic in its length.
    pub fn array_push(&mut self, v: &Value, items: &[Value]) -> Option<()> {
        match self.obj_mut(v) {
            Some(RObj::Array(xs)) => {
                xs.extend_from_slice(items);
                Some(())
            }
            _ => None,
        }
    }

    /// One value by key, without copying the map. `None` when `v` is not a Hash;
    /// `Some(None)` when the key is absent.
    ///
    /// This and its siblings exist because `as_hash` hands back a CLONE of the
    /// whole `IndexMap`, so reaching one pair through it costs a copy of every
    /// pair — see the fast-path note in `dispatch_hash`.
    pub fn hash_at(&self, v: &Value, k: &RKey) -> Option<Option<Value>> {
        match self.obj(v) {
            Some(RObj::Hash { map, .. }) => Some(map.get(k).cloned()),
            _ => None,
        }
    }

    /// Whether a key is present, without copying the map.
    pub fn hash_has_key(&self, v: &Value, k: &RKey) -> Option<bool> {
        match self.obj(v) {
            Some(RObj::Hash { map, .. }) => Some(map.contains_key(k)),
            _ => None,
        }
    }

    /// A hash's pair count, without copying it.
    pub fn hash_len(&self, v: &Value) -> Option<usize> {
        match self.obj(v) {
            Some(RObj::Hash { map, .. }) => Some(map.len()),
            _ => None,
        }
    }

    /// Insert in place, without copying the map. `None` when `v` is not a Hash.
    pub fn hash_insert(&mut self, v: &Value, k: RKey, val: Value) -> Option<()> {
        match self.obj_mut(v) {
            Some(RObj::Hash { map, .. }) => {
                map.insert(k, val);
                Some(())
            }
            _ => None,
        }
    }

    /// Remove in place, without copying the map. `shift_remove` keeps insertion
    /// order, which is the order Ruby iterates a Hash in.
    pub fn hash_remove(&mut self, v: &Value, k: &RKey) -> Option<Option<Value>> {
        match self.obj_mut(v) {
            Some(RObj::Hash { map, .. }) => Some(map.shift_remove(k)),
            _ => None,
        }
    }

    /// An array's length without copying it. `None` when `v` is not an array.
    pub fn array_len(&self, v: &Value) -> Option<usize> {
        match self.obj(v) {
            Some(RObj::Array(xs)) => Some(xs.len()),
            _ => None,
        }
    }

    /// Overwrite one element by non-negative index, without copying the array.
    /// `None` when `v` is not an array or the index is past the end — growing
    /// the array is the caller's business, and is not a fast path.
    pub fn array_set(&mut self, v: &Value, i: usize, val: Value) -> Option<()> {
        match self.obj_mut(v) {
            Some(RObj::Array(xs)) if i < xs.len() => {
                xs[i] = val;
                Some(())
            }
            _ => None,
        }
    }

    /// One element by non-negative index, without copying the array. `None`
    /// when `v` is not an array; `Some(None)` when the index is past the end.
    pub fn array_at(&self, v: &Value, i: usize) -> Option<Option<Value>> {
        match self.obj(v) {
            Some(RObj::Array(xs)) => Some(xs.get(i).cloned()),
            _ => None,
        }
    }
    /// The String content of `v` BORROWED rather than copied. [`RubyHost::as_str`]
    /// clones, because nearly every caller holds the content across a call back
    /// into the interpreter and so cannot keep the host borrowed. A caller that
    /// finishes inside the borrow — one that only measures or scans the receiver
    /// — should use this and skip the copy.
    pub fn str_ref<'a>(&'a self, v: &'a Value) -> Option<Cow<'a, str>> {
        match self.obj(v) {
            Some(RObj::Str(s)) => Some(s.view()),
            _ => match v {
                Value::Str(s) => Some(Cow::Borrowed(s)),
                _ => None,
            },
        }
    }
    /// The String object `v`'s content, borrowed: its bytes and encoding.
    pub fn rstr(&self, v: &Value) -> Option<&RStr> {
        match self.obj(v) {
            Some(RObj::Str(s)) => Some(s),
            _ => None,
        }
    }
    /// The String object `v`'s content, for an in-place change.
    pub fn rstr_mut(&mut self, v: &Value) -> Option<&mut RStr> {
        match self.obj_mut(v) {
            Some(RObj::Str(s)) => Some(s),
            _ => None,
        }
    }
    /// The bytes of the String `v` (a heap String or an immediate one),
    /// borrowed.
    pub fn str_bytes<'a>(&'a self, v: &'a Value) -> Option<&'a [u8]> {
        match self.obj(v) {
            Some(RObj::Str(s)) => Some(s.bytes()),
            _ => match v {
                Value::Str(s) => Some(s.as_bytes()),
                _ => None,
            },
        }
    }
    pub fn as_str(&self, v: &Value) -> Option<String> {
        match self.obj(v) {
            Some(RObj::Str(s)) => Some(s.view().into_owned()),
            _ => match v {
                Value::Str(s) => Some(s.to_string()),
                _ => None,
            },
        }
    }
    pub fn set_str(&mut self, v: &Value, s: String) {
        if let Some(RObj::Str(slot)) = self.obj_mut(v) {
            slot.set_view(s);
        }
    }
    pub fn as_hash(&self, v: &Value) -> Option<IndexMap<RKey, Value>> {
        match self.obj(v) {
            Some(RObj::Hash { map, .. }) => Some(map.clone()),
            _ => None,
        }
    }
    pub fn set_hash(&mut self, v: &Value, m: IndexMap<RKey, Value>) {
        if let Some(RObj::Hash { map, .. }) = self.obj_mut(v) {
            *map = m;
        }
    }
    /// Whether `v` is a String-endpoint or object-endpoint Range.
    pub fn is_str_or_obj_range(&self, v: &Value) -> bool {
        matches!(
            self.obj(v),
            Some(RObj::StrRange { .. } | RObj::ObjRange { .. })
        )
    }
    pub fn as_range(&self, v: &Value) -> Option<(i64, i64, bool)> {
        match self.obj(v) {
            Some(RObj::Range { lo, hi, exclusive }) => Some((*lo, *hi, *exclusive)),
            _ => None,
        }
    }
    pub fn as_symbol(&self, v: &Value) -> Option<String> {
        match self.obj(v) {
            Some(RObj::Symbol(s)) => Some(s.clone()),
            _ => None,
        }
    }
    /// A value usable as a block as it stands: a Proc of any kind or a Method.
    pub fn is_block_callable(&self, v: &Value) -> bool {
        self.is_proc(v) || matches!(self.obj(v), Some(RObj::Method { .. }))
    }
    pub fn is_proc(&self, v: &Value) -> bool {
        matches!(
            self.obj(v),
            Some(RObj::Proc { .. })
                | Some(RObj::SymProc(_))
                | Some(RObj::CycleProc(_))
                | Some(RObj::RaiseProc { .. })
                | Some(RObj::SeqProc(_))
                | Some(RObj::StepProc { .. })
                | Some(RObj::ProduceProc { .. })
                | Some(RObj::DeriveProc { .. })
        )
    }
    pub fn has_method(&self, name: &str) -> bool {
        self.methods.contains_key(name)
    }
    /// Names defined live on this host — top-level methods, classes/modules,
    /// constants, and globals (`$name`). The REPL merges these with the static
    /// keyword/builtin corpus so a `def`/`class`/assignment made on a prior
    /// prompt completes on the next one. Class and const names overlap (a class
    /// is a const), so the result is de-duplicated by the caller.
    pub fn repl_completion_names(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        out.extend(self.methods.keys().cloned());
        out.extend(self.classes.keys().cloned());
        out.extend(self.consts.keys().cloned());
        // Globals carry their `$` sigil so they complete as `$name`.
        out.extend(self.globals.keys().map(|g| format!("${g}")));
        out
    }
    /// Whether a bare name resolves as a callable method — a class method (or
    /// `new`) when `self` is a class ref, an instance method on `self`'s class,
    /// or a top-level method.
    /// Whether the class/module `cls` responds to `name` as a class method: its
    /// own class methods, a `define_singleton_method`, an instance method on its
    /// singleton class (`Klass.singleton_class.class_eval { def m }`), the common
    /// Module/Class reflection surface, and inherited Class/Module instance
    /// methods. Used by both `responds_to` (bare self-calls) and `respond_to?` on
    /// a class receiver — sinatra's `set` DSL branches on `respond_to?("opt=")`.
    pub fn class_responds_to(&self, cls: &str, name: &str) -> bool {
        matches!(name, "new" | "allocate")
            || matches!(
                name,
                "name"
                    | "to_s"
                    | "inspect"
                    | "singleton_class"
                    | "instance_methods"
                    | "public_instance_methods"
                    | "private_instance_methods"
                    | "class_variables"
                    | "constants"
                    | "ancestors"
                    | "superclass"
            )
            || self.find_class_method(cls, name).is_some()
            || self.find_class_define_method(cls, name).is_some()
            || self.find_singleton_class_method(cls, name).is_some()
            || self.find_class_alias(cls, name).is_some()
            || self.find_method("Class", name).is_some()
            || self.find_method("Module", name).is_some()
    }
    pub fn responds_to(&self, name: &str) -> bool {
        let this = self.current_self();
        if let Some(cls) = self.classref_name(&this) {
            return self.class_responds_to(&cls, name);
        }
        if let Some(cls) = self.object_class(&this) {
            if self.find_method(&cls, name).is_some()
                || self.find_define_method(&cls, name).is_some()
                || self.attr_access(&cls, name).is_some()
            {
                return true;
            }
            // A Struct member accessor (`x` / `x=`) is handled at dispatch, not as
            // a stored method, so a bare self-call to it must still resolve.
            if let Some((members, _)) = self.struct_def(&cls) {
                let member = name.strip_suffix('=').unwrap_or(name);
                if members.iter().any(|m| m == member) {
                    return true;
                }
            }
        }
        // A per-object singleton (`def obj.m`, `class << obj`) or a
        // `define_singleton_method` block on the current self.
        if self.find_singleton_method(&this, name).is_some()
            || self.find_singleton_define_method(&this, name).is_some()
        {
            return true;
        }
        self.methods.contains_key(name)
    }
    /// How MRI names a receiver in a NoMethodError: `nil`/`true`/`false` as the
    /// literal, `class C`/`module M` for a class or module reference, and
    /// `an instance of C` for every other value. The one renderer for all of
    /// them, so a message raised from the numeric hook reads the same as one
    /// raised from method dispatch — several sites used to print the bare class
    /// name, which is the phrasing MRI uses for NOTHING.
    pub fn receiver_phrase(&self, v: &Value) -> String {
        match v {
            _ if is_main(v) => "main".to_string(),
            Value::Undef => "nil".to_string(),
            Value::Bool(true) => "true".to_string(),
            Value::Bool(false) => "false".to_string(),
            _ => match self.classref_name(v) {
                Some(c) => format!("{} {c}", self.class_or_module_word(&c)),
                None => format!("an instance of {}", self.class_of(v)),
            },
        }
    }
    /// The class name of any value — the dynamic class for a user object, the
    /// builtin class name otherwise.
    pub fn class_of(&self, v: &Value) -> String {
        if let Value::Obj(id) = v {
            if let Some(cls) = self.class_overrides.get(id) {
                return cls.clone();
            }
        }
        match self.obj(v) {
            Some(RObj::Object { class, .. }) => class.clone(),
            // A `module M` reference is an instance of `Module`, a `class C` one
            // an instance of `Class` — `Class < Module`, so only the module side
            // needs distinguishing.
            Some(RObj::ClassRef(n)) => if Self::is_refinement_class(n) {
                "Refinement"
            } else if self.is_module_name(n) {
                "Module"
            } else {
                "Class"
            }
            .to_string(),
            _ => self.class_name(v).to_string(),
        }
    }
    /// The user class of `v`: an object's own, or the subclass of a builtin
    /// collection a native value was built as.
    pub fn user_class(&self, v: &Value) -> Option<String> {
        if let Value::Obj(id) = v {
            if let Some(cls) = self.class_overrides.get(id) {
                return Some(cls.clone());
            }
        }
        self.object_class(v)
    }
    /// A copy of the builtin-subclass instance `v` as the plain builtin.
    pub fn as_plain_builtin(&mut self, v: &Value) -> Value {
        let copy = self.dup_value(v);
        if let Value::Obj(id) = &copy {
            self.class_overrides.shift_remove(id);
        }
        copy
    }
    /// The class used to *route* a value to its builtin method table: the raw
    /// native type for an override-backed builtin-subclass instance (so `Hash`
    /// ops still reach `dispatch_hash`), else `class_of`. Method resolution and
    /// `#class` use `class_of` (the override); only the native-op router uses this.
    pub fn dispatch_class(&self, v: &Value) -> String {
        if let Value::Obj(id) = v {
            if self.class_overrides.contains_key(id) {
                return self.class_name(v).to_string();
            }
        }
        self.class_of(v)
    }
    /// Follow the `alias_method`/`alias` chain for `name` on `class` (and its
    /// ancestors) to the underlying target name, when that target is *not* a
    /// bytecode method `find_method_owner` already resolves — i.e. a native
    /// builtin method (`class Params < Hash; alias_method :to_params_hash, :to_h`)
    /// or a reopened-builtin alias. Returns `None` when no alias applies.
    pub fn alias_target(&self, class: &str, name: &str) -> Option<String> {
        let anc = self.class_ancestry(class);
        let mut cur = name.to_string();
        let mut changed = false;
        for _ in 0..50 {
            let next = anc
                .iter()
                .find_map(|a| self.method_aliases.get(a).and_then(|m| m.get(&cur)));
            match next {
                Some(t) if *t != cur => {
                    cur = t.clone();
                    changed = true;
                }
                _ => break,
            }
        }
        // A snapshot alias of a native method resolves to that native method name.
        if let Some(native) = Self::native_alias_target(&cur) {
            return Some(native.to_string());
        }
        changed.then_some(cur)
    }
    /// Record that native value `v` is really an instance of user subclass
    /// `class` (a `X < Hash`/`Array`/`String`). See `class_overrides`.
    pub fn set_class_override(&mut self, v: &Value, class: &str) {
        if let Value::Obj(id) = v {
            self.class_overrides.insert(*id, class.to_string());
        }
    }
    /// If `class` is a *user* class whose superclass chain roots at a builtin
    /// collection, the builtin base (`"Hash"`/`"Array"`/`"String"`) whose native
    /// representation should back its instances; else `None`.
    pub fn builtin_container_root(&self, class: &str) -> Option<&'static str> {
        // Only user-defined classes need native backing; a bare `Hash`/`Array`
        // is already native.
        if !self.classes.contains_key(class) {
            return None;
        }
        let mut cur = Some(class.to_string());
        let mut guard = 0;
        while let Some(n) = cur {
            guard += 1;
            if guard > 100 {
                break;
            }
            match n.as_str() {
                "Hash" => return Some("Hash"),
                "Array" => return Some("Array"),
                "String" => return Some("String"),
                "Set" => return Some("Set"),
                _ => {}
            }
            cur = self
                .classes
                .get(&n)
                .and_then(|d| d.superclass.clone())
                .map(|s| self.resolve_class_alias(&s, &n));
        }
        None
    }
    pub fn value_to_key(&self, v: &Value) -> RKey {
        self.to_key(v)
    }
    /// A Hash key as a value. A String key is the frozen copy MRI's
    /// `rb_hash_key_str` stores in place of an unfrozen one, so it reads back
    /// frozen (`{s => 1}.keys.first.frozen?` is true).
    pub fn key_value(&mut self, k: &RKey) -> Value {
        let v = self.key_to_value(k);
        if matches!(k, RKey::Str(_) | RKey::ByteStr(..)) {
            self.freeze_value(&v);
        }
        v
    }

    fn intern(&mut self, name: &str) -> Value {
        if let Some(id) = self.symbols.get(name) {
            return Value::Obj(*id);
        }
        let v = self.alloc(RObj::Symbol(name.to_string()));
        if let Value::Obj(id) = v {
            self.symbols.insert(name.to_string(), id);
        }
        v
    }

    // ---- variable / scope -------------------------------------------------

    /// The scope local/`self`/block access should target: a captured scope while
    /// a block runs, else the top method frame.
    fn cur_scope(&self) -> &Scope {
        self.active_scope
            .as_ref()
            .unwrap_or(&self.frames.last().unwrap().scope)
    }
    /// The active local-variable environment (shared, interior-mutable).
    fn cur_env(&self) -> Env {
        self.cur_scope().locals.clone()
    }
    /// DAP: number of active frames (call depth), for step-over/out granularity.
    pub fn frame_depth(&self) -> usize {
        self.frames.len()
    }
    /// The innermost `n` frame method names (deepest first) — debug aid.
    pub fn frame_method_tail(&self, n: usize) -> Vec<String> {
        self.frames
            .iter()
            .rev()
            .take(n)
            .filter_map(|f| f.scope.method_name.clone())
            .collect()
    }
    /// DAP: record the source line currently executing in the top frame.
    pub fn set_cur_line(&mut self, line: u32) {
        if let Some(f) = self.frames.last_mut() {
            f.line = line;
        }
    }
    /// DAP: the call stack as (method-or-`"main"`, current line), innermost first.
    pub fn dbg_stack(&self) -> Vec<(String, u32)> {
        self.frames
            .iter()
            .rev()
            .map(|f| {
                (
                    f.scope.method_name.clone().unwrap_or_else(|| "main".into()),
                    f.line,
                )
            })
            .collect()
    }
    /// DAP: the innermost frame's locals as (name, inspect), skipping synthetic
    /// temporaries (`__…`).
    pub fn dbg_locals(&mut self) -> Vec<(String, String)> {
        let env = self.cur_env();
        let names: Vec<String> = env
            .lock()
            .unwrap()
            .vars
            .keys()
            .filter(|k| !k.starts_with("__"))
            .cloned()
            .collect();
        names
            .into_iter()
            .map(|n| {
                let v = self.get_local(&n);
                (n, self.inspect(&v))
            })
            .collect()
    }
    /// Read a local, walking the scope chain to enclosing environments.
    /// `Kernel#binding`: capture the scope local access currently targets.
    pub fn capture_binding(&mut self) -> Value {
        let scope = self.cur_scope().clone();
        self.bindings.push(scope);
        let id = (self.bindings.len() - 1) as u32;
        self.alloc(RObj::Binding { id })
    }
    /// The scope a `Binding` captured, if `v` is one.
    pub fn binding_scope(&self, v: &Value) -> Option<Scope> {
        match self.obj(v) {
            Some(RObj::Binding { id }) => self.bindings.get(*id as usize).cloned(),
            _ => None,
        }
    }
    /// The `self` a `Binding` captured (`Binding#receiver`).
    pub fn binding_receiver(&self, v: &Value) -> Value {
        self.binding_scope(v)
            .map(|s| s.self_obj)
            .unwrap_or(Value::Undef)
    }
    /// `Kernel#local_variables`: the user-visible locals of the current scope,
    /// innermost scope first, each once. Synthetic compiler temporaries (`__…`)
    /// are not locals of the program.
    pub fn local_names(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut env = Some(self.cur_env());
        while let Some(e) = env {
            let data = e.lock().unwrap();
            for name in data.vars.keys() {
                let user = name
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_lowercase() || c == '_')
                    && !name.starts_with("__")
                    && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
                if user && !out.contains(name) {
                    out.push(name.clone());
                }
            }
            env = data.parent.clone();
        }
        out
    }
    pub fn get_local(&self, name: &str) -> Value {
        let mut env = self.cur_env();
        loop {
            if let Some(v) = env.lock().unwrap().vars.get(name).cloned() {
                return v;
            }
            let parent = env.lock().unwrap().parent.clone();
            match parent {
                Some(p) => env = p,
                None => break,
            }
        }
        // The implicit block parameter `it` (Ruby 3.4+) is bound under the
        // reserved name `__it__` (see the parser). Looking it up only after the
        // ordinary chain misses gives MRI's precedence: a real local named `it`
        // wins, so `it = 5; [1, 2].map { it }` is `[5, 5]` while
        // `[1, 2].map { it }` is `[1, 2]`.
        if name == "it" {
            return self.get_local("__it__");
        }
        Value::Undef
    }
    /// Assign a local: update it where it already exists in the chain (so a block
    /// mutates an enclosing variable), else create it in the innermost scope.
    pub fn set_local(&self, name: &str, v: Value) {
        let mut env = self.cur_env();
        loop {
            if env.lock().unwrap().vars.contains_key(name) {
                env.lock().unwrap().vars.insert(name.to_string(), v);
                return;
            }
            let parent = env.lock().unwrap().parent.clone();
            match parent {
                Some(p) => env = p,
                None => break,
            }
        }
        self.cur_env()
            .lock()
            .unwrap()
            .vars
            .insert(name.to_string(), v);
    }
    pub fn local_defined(&self, name: &str) -> bool {
        let mut env = self.cur_env();
        loop {
            if env.lock().unwrap().vars.contains_key(name) {
                return true;
            }
            let parent = env.lock().unwrap().parent.clone();
            match parent {
                Some(p) => env = p,
                None => break,
            }
        }
        // Same fallback as `get_local`: `it` also names the implicit block
        // parameter bound as `__it__`. Both lookups must agree, or a bare `it`
        // would be reported undefined and re-dispatched as a method call.
        if name == "it" {
            return self.local_defined("__it__");
        }
        false
    }
    pub fn get_global(&self, name: &str) -> Value {
        if name == "~" {
            return self.last_match.clone();
        }
        // Asked each time: a forked child has its own.
        if name == "$" {
            return Value::Int(i64::from(std::process::id()));
        }
        self.globals.get(name).cloned().unwrap_or(Value::Undef)
    }
    /// A match global read off `$~`: `Some` for `$~`, `$&`, `` $` ``, `$'`, `$+`
    /// and `$1`.. (nil without a match, or for a group that did not take
    /// part), `None` for every other name.
    pub fn match_global(&mut self, name: &str) -> Option<Value> {
        let digits = !name.is_empty() && name.bytes().all(|b| b.is_ascii_digit()) && name != "0";
        if !(digits || matches!(name, "~" | "&" | "`" | "'" | "+")) {
            return None;
        }
        self.sync_match_owner();
        let md = self.last_match.clone();
        if name == "~" {
            return Some(md);
        }
        let part = match name {
            "`" => Some(MatchPart::Pre),
            "'" => Some(MatchPart::Post),
            _ => None,
        };
        if let Some(part) = part {
            return Some(self.matchdata_text(&md, part).unwrap_or(Value::Undef));
        }
        let Some((groups, ..)) = self.as_matchdata(&md) else {
            return Some(Value::Undef);
        };
        let text = match name {
            "&" => groups.first().cloned().flatten(),
            "+" => groups.iter().skip(1).rev().find_map(|g| g.clone()),
            _ => name
                .parse::<usize>()
                .ok()
                .and_then(|i| groups.get(i).cloned().flatten()),
        };
        Some(text.map_or(Value::Undef, |t| self.new_string(t)))
    }
    /// Point the `$~` slot at the frame whose code is running: park the slot's
    /// value under its previous owner and take the running frame's.
    fn sync_match_owner(&mut self) {
        let owner = match self
            .active_scope
            .as_ref()
            .or(self.frames.last().map(|f| &f.scope))
        {
            Some(s) => s.frame_id,
            None => return,
        };
        if owner == self.match_owner {
            return;
        }
        let live = std::mem::replace(&mut self.last_match, Value::Undef);
        if self.match_owner != u64::MAX && !matches!(live, Value::Undef) {
            self.parked_matches.insert(self.match_owner, live);
        }
        self.last_match = self.parked_matches.remove(&owner).unwrap_or(Value::Undef);
        self.match_owner = owner;
    }
    /// The method activation `frame_id` has returned: its `$~` is gone.
    pub fn drop_frame_match(&mut self, frame_id: u64) {
        if self.match_owner == frame_id {
            self.last_match = Value::Undef;
            self.match_owner = u64::MAX;
        }
        if !self.parked_matches.is_empty() {
            self.parked_matches.remove(&frame_id);
        }
    }
    pub fn set_global(&mut self, name: &str, v: Value) {
        if name == "~" {
            self.sync_match_owner();
            self.last_match = v;
            return;
        }
        self.globals.insert(name.to_string(), v);
    }

    // ── output capture ───────────────────────────────────────────────────
    //
    // Every write a *program* makes to a native stream funnels through
    // `write_out`: `puts`/`print`/`p`/`printf`, `$stdout.write`, and ERB's
    // `run`. Diagnostics the runtime itself emits (the REPL banner, a crash
    // backtrace from `main`) deliberately do not — they belong to the process,
    // not to the program.

    /// Start capturing program output in-process. Any text already captured is
    /// discarded, so each run starts clean.
    pub fn begin_capture(&mut self) {
        self.capture = Some(String::new());
    }

    /// Stop capturing and take everything written since [`begin_capture`],
    /// returning the empty string when capture was not on.
    ///
    /// [`begin_capture`]: RubyHost::begin_capture
    pub fn end_capture(&mut self) -> String {
        self.capture.take().unwrap_or_default()
    }

    /// Whether output is being captured.
    pub fn capturing(&self) -> bool {
        self.capture.is_some()
    }

    /// Write program output: into the capture buffer when capturing, else to the
    /// native stream `stderr` selects. `s` is written verbatim — `puts` has
    /// already decided about the trailing newline.
    pub fn write_out(&mut self, s: &[u8], stderr: bool) -> std::io::Result<()> {
        // The capture buffer is text; bytes that are not UTF-8 read into it
        // lossily, while the native streams get them as they are.
        if let Some(buf) = &mut self.capture {
            buf.push_str(&String::from_utf8_lossy(s));
            return Ok(());
        }
        use std::io::Write;
        if stderr {
            let mut o = std::io::stderr();
            o.write_all(s)?;
            o.flush()
        } else {
            let mut o = std::io::stdout();
            o.write_all(s)?;
            o.flush()
        }
    }
    pub fn get_const(&self, name: &str) -> Value {
        self.consts.get(name).cloned().unwrap_or(Value::Undef)
    }
    /// Whether `name` is a registered constant — true even when its value is nil
    /// (`Value::Undef`), which `get_const` cannot distinguish from unset. Lets a
    /// deliberately-nil constant (`File::ALT_SEPARATOR = nil`) read back as nil
    /// instead of raising `uninitialized constant`.
    pub fn has_const(&self, name: &str) -> bool {
        self.consts.contains_key(name)
    }
    pub fn set_const(&mut self, name: &str, v: Value) {
        self.consts.insert(name.to_string(), v);
    }
    /// `Module#remove_const` — remove the constant (and, if it named a class/
    /// module, its registration). Returns the previous value.
    pub fn remove_const(&mut self, name: &str) -> Value {
        let old = self.consts.shift_remove(name).unwrap_or(Value::Undef);
        self.classes_mut().shift_remove(name);
        old
    }
    /// The names of user-defined constants in the flat store (`Module#constants`).
    pub fn const_names(&self) -> Vec<String> {
        self.consts.keys().cloned().collect()
    }
    /// The constants `Mod.constants` lists for `module`: those defined directly
    /// in it (`X = 1` / `const_set`, stored flat as `Mod::X`) and the classes
    /// and modules nested one level inside it, then — with `inherit` — the same
    /// for each ancestor short of `Object`. Names are unqualified, deduplicated.
    pub fn module_constants(&self, module: &str, inherit: bool) -> Vec<String> {
        let mut owners = vec![module.to_string()];
        if inherit {
            owners.extend(self.class_ancestry(module).into_iter().filter(|a| {
                a != module && !matches!(a.as_str(), "Object" | "Kernel" | "BasicObject")
            }));
        }
        let mut out: Vec<String> = Vec::new();
        for owner in owners {
            let prefix = format!("{owner}::");
            let direct = |k: &String| -> Option<String> {
                k.strip_prefix(&prefix)
                    .filter(|rest| {
                        !rest.is_empty() && !rest.contains("::") && !rest.starts_with('#')
                    })
                    .map(str::to_string)
            };
            for name in self
                .consts
                .keys()
                .filter_map(direct)
                .chain(self.classes.keys().filter_map(direct))
            {
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        out
    }
    /// Register `autoload name, path`: a lazy `require path` fired the first time
    /// the fully-qualified constant `name` is read and found undefined.
    pub fn set_autoload(&mut self, name: &str, path: &str) {
        self.autoloads.insert(name.to_string(), path.to_string());
    }
    /// The pending autoload path for `name`, if any (`Module#autoload?`).
    pub fn autoload_path(&self, name: &str) -> Option<String> {
        self.autoloads.get(name).cloned()
    }
    /// Consume and return `name`'s autoload path, removing it so the require runs
    /// at most once even if the required file doesn't define the constant.
    pub fn take_autoload(&mut self, name: &str) -> Option<String> {
        self.autoloads.shift_remove(name)
    }
    // Instance vars live on the current `self` object; at the top level (self is
    // the main object) they fall back to a global-keyed table.
    pub fn get_ivar(&self, name: &str) -> Value {
        match self.current_self() {
            Value::Obj(id) => {
                match self.obj(&self.current_self()) {
                    Some(RObj::Object { ivars, .. }) => {
                        ivars.get(name).cloned().unwrap_or(Value::Undef)
                    }
                    // `@x` where `self` is a class/module (class-level ivar).
                    Some(RObj::ClassRef(cls)) => self
                        .class_ivars
                        .get(cls)
                        .and_then(|m| m.get(name))
                        .cloned()
                        .unwrap_or(Value::Undef),
                    // A native-handle self (a Thread/Fiber method body): side table.
                    _ => self
                        .obj_ivars
                        .get(&id)
                        .and_then(|m| m.get(name))
                        .cloned()
                        .unwrap_or(Value::Undef),
                }
            }
            _ => self
                .globals
                .get(&format!("@{name}"))
                .cloned()
                .unwrap_or(Value::Undef),
        }
    }
    /// Whether `@name` has been assigned on the current `self` — true for one
    /// assigned nil, which [`Self::get_ivar`] cannot tell from unset.
    pub fn ivar_defined(&self, name: &str) -> bool {
        let this = self.current_self();
        match &this {
            Value::Obj(id) => match self.obj(&this) {
                Some(RObj::Object { ivars, .. }) => ivars.contains_key(name),
                Some(RObj::ClassRef(cls)) => self
                    .class_ivars
                    .get(cls)
                    .is_some_and(|m| m.contains_key(name)),
                _ => self.obj_ivars.get(id).is_some_and(|m| m.contains_key(name)),
            },
            _ => self.globals.contains_key(&format!("@{name}")),
        }
    }
    /// The keys of the global table, in assignment order (without the `$`).
    pub fn global_names(&self) -> Vec<String> {
        self.globals.keys().cloned().collect()
    }
    /// Whether global `name` has been assigned — true for one assigned nil.
    pub fn global_defined(&self, name: &str) -> bool {
        self.globals.contains_key(name) || self.global_aliases.contains_key(name)
    }
    /// `alias $new $old`: from now on `$new` is another name of `$old`'s
    /// variable (`rb_alias_variable`).
    pub fn alias_global(&mut self, new: String, old: String) {
        let old = self.global_target(old);
        if new != old {
            self.global_aliases.insert(new, old);
        }
    }
    /// The variable global `name` stands for: itself unless aliased.
    pub fn global_target(&self, name: String) -> String {
        self.global_aliases.get(&name).cloned().unwrap_or(name)
    }
    pub fn set_ivar(&mut self, name: &str, v: Value) {
        let this = self.current_self();
        match this {
            Value::Obj(i) => match self.heap.get_mut(i as usize) {
                Some(RObj::Object { ivars, .. }) => {
                    ivars.insert(name.to_string(), v);
                }
                // `@x = v` where `self` is a class/module (class-level ivar).
                Some(RObj::ClassRef(cls)) => {
                    let cls = cls.clone();
                    self.class_ivars
                        .entry(cls)
                        .or_default()
                        .insert(name.to_string(), v);
                }
                // A native-handle self (Thread/Fiber method body): side table.
                _ => {
                    self.obj_ivars
                        .entry(i)
                        .or_default()
                        .insert(name.to_string(), v);
                }
            },
            _ => {
                self.globals.insert(format!("@{name}"), v);
            }
        }
    }

    // ---- classes / objects / self -----------------------------------------

    /// The receiver of the currently-active frame.
    pub fn current_self(&self) -> Value {
        self.cur_scope().self_obj.clone()
    }
    /// Register a user class.
    pub fn add_class(&mut self, name: String, def: ClassDef) {
        self.classes_mut().insert(name, def);
    }
    /// Register a runtime attribute accessor `field` on `class` (a reader and/or
    /// a writer), checked natively in dispatch as an `@field` get/set.
    pub fn add_attr(&mut self, class: &str, field: &str, reader: bool, writer: bool) {
        let e = self
            .attr_accessors
            .entry(class.to_string())
            .or_default()
            .entry(field.to_string())
            .or_insert((false, false));
        e.0 |= reader;
        e.1 |= writer;
        if reader {
            self.lift_undef(class, field);
        }
        if writer {
            self.lift_undef(class, &format!("{field}="));
        }
    }
    /// If `method` is a runtime attribute accessor on `class` or an ancestor,
    /// return `(field, is_writer)`; a trailing `=` selects the writer.
    pub fn attr_access(&self, class: &str, method: &str) -> Option<(String, bool)> {
        let (field, writer) = match method.strip_suffix('=') {
            Some(f) => (f, true),
            None => (method, false),
        };
        // Walk the full ancestry (superclasses AND included/prepended modules):
        // ActionController mixes its `attr_internal` accessors (`view_runtime`) in
        // via modules, so a plain superclass-only walk would miss them.
        for c in self.class_ancestry(class) {
            if let Some((r, w)) = self.attr_accessors.get(&c).and_then(|m| m.get(field)) {
                if (writer && *w) || (!writer && *r) {
                    return Some((field.to_string(), writer));
                }
            }
            // An `alias_method` of a native attr accessor (ActiveSupport's
            // `attr_internal`): the alias name maps to the underlying field.
            if let Some((f, w)) = self.attr_aliases.get(&c).and_then(|m| m.get(method)) {
                return Some((f.clone(), *w));
            }
        }
        None
    }
    /// Runtime `Class#include`/`prepend`/`extend`: append `module` to the class's
    /// mixin list (deduped), creating the ClassDef if needed. `kind` is
    /// `"include"`, `"prepend"`, or `"extend"`.
    pub fn class_mixin(&mut self, class: &str, module: &str, kind: &str) {
        let def = self.classes_mut().entry(class.to_string()).or_default();
        let list = match kind {
            "prepend" => &mut def.prepends,
            "extend" => &mut def.extends,
            _ => &mut def.includes,
        };
        let m = module.to_string();
        if !list.contains(&m) {
            list.push(m);
        }
    }
    /// Undo a `class_mixin`: drop `module` from the class's include/prepend/extend
    /// list. Used when re-routing a compile-time-registered include through a
    /// user `append_features` whose `super` re-adds it (ActiveSupport::Concern).
    pub fn remove_mixin(&mut self, class: &str, module: &str, kind: &str) {
        // Match by RESOLVED module name: the compile-time class-body extraction may
        // have stored an include unqualified ("Redirecting") because the module was
        // not yet registered when the class body compiled, while the runtime caller
        // passes the fully-qualified name ("ActionController::Redirecting"). Without
        // resolving, the entry is never dropped, so a Concern's `return false if
        // base < self` guard stays true and its dependencies are never included.
        let target = self.resolve_module_name(module, class);
        let list_names: Vec<String> = match self.classes.get(class) {
            Some(def) => match kind {
                "prepend" => def.prepends.clone(),
                "extend" => def.extends.clone(),
                _ => def.includes.clone(),
            },
            None => return,
        };
        let keep: Vec<bool> = list_names
            .iter()
            .map(|e| e != module && self.resolve_module_name(e, class) != target)
            .collect();
        if let Some(def) = self.classes_mut().get_mut(class) {
            let list = match kind {
                "prepend" => &mut def.prepends,
                "extend" => &mut def.extends,
                _ => &mut def.includes,
            };
            let mut i = 0;
            list.retain(|_| {
                let k = keep[i];
                i += 1;
                k
            });
        }
    }
    pub fn class_exists(&self, name: &str) -> bool {
        self.classes.contains_key(name)
    }
    /// `undef`/`undef_method`/`remove_method` — drop the class's own instance
    /// method `name`. Inherited definitions are left intact (a full `undef` would
    /// install a shadowing tombstone; removing the own method is enough for the
    /// load-time uses gems make of it).
    pub fn remove_instance_method(&mut self, cls: &str, name: &str) {
        if let Some(def) = self.classes_mut().get_mut(cls) {
            def.methods.shift_remove(name);
        }
        self.drop_define_method(cls, name);
        if let Some(attached) = Self::metaclass_attached(cls) {
            let attached = attached.to_string();
            self.remove_class_method(&attached, name);
        }
        for table in [
            self.method_aliases.get_mut(cls),
            self.alias_originals.get_mut(cls),
        ] {
            table.and_then(|m| m.shift_remove(name));
        }
        if let Some(m) = self.attr_aliases.get_mut(cls) {
            m.shift_remove(name);
        }
        let field = name.strip_suffix('=').unwrap_or(name);
        if let Some(rw) = self
            .attr_accessors
            .get_mut(cls)
            .and_then(|m| m.get_mut(field))
        {
            if field.len() < name.len() {
                rw.1 = false;
            } else {
                rw.0 = false;
            }
        }
    }
    /// `undef name` in `cls`: instances stop responding to it even where an
    /// ancestor or a built-in class defines it, until `cls` defines it again.
    pub fn undef_instance_method(&mut self, cls: &str, name: &str) {
        self.remove_instance_method(cls, name);
        if cls == "Object" {
            self.methods.shift_remove(name);
        }
        self.undefined_methods
            .insert((cls.to_string(), name.to_string()));
    }
    /// Whether `cls` itself undefines `name`.
    fn undefines(&self, cls: &str, name: &str) -> bool {
        !self.undefined_methods.is_empty()
            && self
                .undefined_methods
                .contains(&(cls.to_string(), name.to_string()))
    }
    /// Whether a call of `name` on `recv` meets an `undef` before a definition.
    pub fn receiver_undefines(&self, recv: &Value, name: &str) -> bool {
        if self.undefined_methods.is_empty() {
            return false;
        }
        match self.classref_name(recv) {
            Some(c) => self.class_method_undefined(&c, name),
            None => {
                let cls = self
                    .object_class(recv)
                    .unwrap_or_else(|| self.class_of(recv));
                self.method_undefined(&cls, name)
            }
        }
    }
    /// Whether an attr accessor (or an alias of one) `name` is declared by
    /// `cls` itself.
    pub fn attr_access_own(&self, cls: &str, name: &str) -> bool {
        let field = name.strip_suffix('=').unwrap_or(name);
        self.attr_accessors
            .get(cls)
            .and_then(|m| m.get(field))
            .is_some_and(|(r, w)| if field.len() < name.len() { *w } else { *r })
            || self
                .attr_aliases
                .get(cls)
                .is_some_and(|m| m.contains_key(name))
    }
    /// [`Self::method_undefined`] for a class method: `class << self; undef_method
    /// :new; end` on `cls` or a superclass that nothing nearer redefines.
    pub fn class_method_undefined(&self, cls: &str, name: &str) -> bool {
        if self.undefined_methods.is_empty() {
            return false;
        }
        for c in self.class_ancestry(cls) {
            if self.undefines(&format!("#<Class:{c}>"), name) {
                return true;
            }
            if self.has_own_class_method(&c, name) {
                return false;
            }
        }
        false
    }
    /// Whether an instance of `cls` has lost `name` to an `undef` nearer in its
    /// ancestry than any definition.
    pub fn method_undefined(&self, cls: &str, name: &str) -> bool {
        if self.undefined_methods.is_empty() {
            return false;
        }
        for c in self.class_ancestry(cls) {
            if self.undefines(&c, name) {
                return true;
            }
            if self.has_own_method(&c, name) || self.has_own_define_method(&c, name) {
                return false;
            }
        }
        false
    }
    /// Drop a class method (`def self.m`) so a later `singleton_class.define_method`
    /// redefinition wins over it — the two are the same singleton method in MRI,
    /// but rubylang stores them separately with the `def self.m` taking dispatch
    /// precedence (ActiveSupport's `redefine_singleton_method`).
    pub fn remove_class_method(&mut self, cls: &str, name: &str) {
        if let Some(def) = self.classes_mut().get_mut(cls) {
            def.class_methods.shift_remove(name);
        }
    }
    /// Register an anonymous class/module (`Class.new`/`Module.new`) under a fresh
    /// name and return it. The optional superclass seeds the `ClassDef`; the block
    /// body (if any) is run afterwards as a `class_eval` by the caller.
    /// The class a METACLASS name `#<Class:X>` is attached to, or `None` for any
    /// other name. An anonymous class (`Class.new`) is named `#<Class:0x…>` with
    /// an address, as MRI's `rb_class_path` shows it, and is NOT a metaclass: no
    /// class a program can name is spelled `0x` and hex digits.
    pub fn metaclass_attached(name: &str) -> Option<&str> {
        name.strip_prefix("#<Class:")
            .and_then(|r| r.strip_suffix('>'))
            .filter(|inner| {
                let anon = inner
                    .strip_prefix("0x")
                    .is_some_and(|h| !h.is_empty() && h.bytes().all(|b| b.is_ascii_hexdigit()));
                !inner.is_empty() && !anon
            })
    }
    /// The display address of heap object `id` — the one `Object#inspect`
    /// prints, and the one its singleton class's name carries.
    pub fn heap_address(id: u32) -> u64 {
        0x1_0000_0000u64 + id as u64 * 0x28
    }
    /// The name of heap object `id`'s singleton class, `#<Class:#<K:0x…>>`,
    /// carrying the same address the object inspects with.
    pub fn object_singleton_class_name(cls: &str, id: u32) -> String {
        format!("#<Class:#<{cls}:0x{:016x}>>", Self::heap_address(id))
    }
    /// A fresh `#<Class:0x…>` name for a class that has no constant yet. MRI
    /// shows an anonymous class by address; the counter keeps it unique,
    /// offset clear of the heap-object addresses.
    fn next_anon_name(&mut self, kind: &str) -> String {
        self.struct_counter += 1;
        format!(
            "#<{kind}:0x{:016x}>",
            0x2_0000_0000u64 + u64::from(self.struct_counter) * 0x28
        )
    }
    fn next_anon_class_name(&mut self) -> String {
        self.next_anon_name("Class")
    }
    pub fn define_anon_class(&mut self, superclass: Option<String>, is_module: bool) -> String {
        let name = self.next_anon_name(if is_module { "Module" } else { "Class" });
        self.classes_mut().insert(
            name.clone(),
            ClassDef {
                superclass,
                is_module,
                ..ClassDef::default()
            },
        );
        name
    }
    /// Register a `Struct.new(...)` definition under a fresh anonymous name and
    /// return that name (used as the class of its instances until renamed).
    pub fn define_struct(&mut self, members: Vec<String>, keyword_init: Option<bool>) -> String {
        let name = self.next_anon_class_name();
        self.struct_defs
            .insert(name.clone(), (members, keyword_init));
        name
    }
    /// `refine target do … end` inside `module_name`: a refinement class for
    /// `target` (reused when `target` is refined twice in one module). Returns
    /// its name.
    pub fn define_refinement(&mut self, module_name: &str, target: &str) -> String {
        if let Some((_, existing)) = self
            .refinement_defs
            .get(module_name)
            .and_then(|v| v.iter().find(|(t, _)| t == target))
        {
            return existing.clone();
        }
        let name = format!("#<refinement:{target}@{module_name}>");
        self.classes_mut().insert(
            name.clone(),
            ClassDef {
                superclass: None,
                is_module: true,
                ..ClassDef::default()
            },
        );
        self.refinement_defs
            .entry(module_name.to_string())
            .or_default()
            .push((target.to_string(), name.clone()));
        name
    }
    /// The `(target, refinement class)` pairs a module defined.
    pub fn refinements_of(&self, module_name: &str) -> Vec<(String, String)> {
        self.refinement_defs
            .get(module_name)
            .cloned()
            .unwrap_or_default()
    }
    /// Copy the Ruby-defined instance methods of `src` into `dst` (a
    /// refinement's `import_methods`). False when `src` defines none — a
    /// built-in module, whose methods have no Ruby body to copy.
    pub fn copy_methods_into(&mut self, src: &str, dst: &str) -> bool {
        let Some(methods) = self.classes.get(src).map(|c| c.methods.clone()) else {
            return false;
        };
        if methods.is_empty() {
            return false;
        }
        if let Some(d) = self.classes_mut().get_mut(dst) {
            d.methods.extend(methods);
        }
        true
    }
    /// The target class a refinement class refines.
    pub fn refinement_target(&self, refinement: &str) -> Option<String> {
        self.refinement_defs
            .values()
            .flatten()
            .find(|(_, r)| r == refinement)
            .map(|(t, _)| t.clone())
    }
    /// Whether `name` is a refinement class.
    pub fn is_refinement_class(name: &str) -> bool {
        name.starts_with("#<refinement:")
    }
    /// `using module_name`: activate each of its refinements (newest wins).
    pub fn activate_refinements(&mut self, module_name: &str) {
        for pair in self.refinements_of(module_name) {
            self.active_refinements.retain(|p| *p != pair);
            self.active_refinements.push(pair);
        }
        self.used_modules.retain(|m| m != module_name);
        self.used_modules.push(module_name.to_string());
    }
    /// `alias new old` among the top-level `def`s. False when `old` is not one.
    pub fn alias_top_level_method(&mut self, new_name: &str, old_name: &str) -> bool {
        match self.methods.get(old_name).cloned() {
            Some(def) => {
                self.methods.insert(new_name.to_string(), def);
                true
            }
            None => false,
        }
    }
    /// The names of the top-level `def`s (private methods of Object).
    pub fn top_level_method_names(&self) -> Vec<String> {
        self.methods
            .keys()
            .filter(|n| !n.starts_with("__"))
            .cloned()
            .collect()
    }
    /// `Module.used_modules`, newest first.
    pub fn used_modules(&self) -> Vec<String> {
        self.used_modules.iter().rev().cloned().collect()
    }
    /// Whether any refinement is active (a cheap gate for the dispatch path).
    pub fn refinements_active(&self) -> bool {
        !self.active_refinements.is_empty()
    }
    /// Skip the refined lookup of `name` for the next call that asks.
    pub fn skip_refined_once(&mut self, name: &str) {
        self.skip_refined = Some(name.to_string());
    }
    /// The active refinement method `name` that applies to `recv`, with the
    /// refinement class that owns it. The newest activation wins.
    pub fn find_refined_method(&mut self, recv: &Value, name: &str) -> Option<(MethodDef, String)> {
        if self.skip_refined.as_deref() == Some(name) {
            self.skip_refined = None;
            return None;
        }
        let class = match self.classref_name(recv) {
            // A class receiver sees refinements of `Class`/`Module`/`Object`.
            Some(_) => "Class".to_string(),
            None => self
                .object_class(recv)
                .unwrap_or_else(|| self.class_of(recv)),
        };
        let ancestry = self.class_ancestry(&class);
        for (target, refname) in self.active_refinements.iter().rev() {
            if !ancestry.iter().any(|a| a == target) && !(class == "Class" && target == "Module") {
                continue;
            }
            if let Some(def) = self.classes.get(refname).and_then(|c| c.methods.get(name)) {
                return Some((def.clone(), refname.clone()));
            }
        }
        None
    }
    /// The `(members, keyword_init)` of a struct class, if `name` names one.
    ///
    /// `keyword_init` is MRI's tri-state: `Some(true)`/`Some(false)` when the
    /// definition passed `keyword_init:`, `None` when it did not — which is
    /// exactly what `Struct#keyword_init?` reports back.
    pub fn struct_def(&self, name: &str) -> Option<(Vec<String>, Option<bool>)> {
        let owner = self.struct_owner(name)?;
        self.struct_defs.get(&owner).cloned()
    }
    /// The `Struct.new` / `Data.define` class that supplies `name`'s members:
    /// `name` itself, or the nearest ancestor in the superclass chain (a
    /// `class P < Point` or `Class.new(Point)` inherits the struct surface).
    pub fn struct_owner(&self, name: &str) -> Option<String> {
        if self.struct_defs.is_empty() {
            return None;
        }
        let mut cur = name.to_string();
        for _ in 0..64 {
            if self.struct_defs.contains_key(&cur) {
                return Some(cur);
            }
            cur = self.superclass_of(&cur)?;
        }
        None
    }
    /// Whether `name` is, or inherits from, a `Struct.new` / `Data.define` class.
    pub fn struct_defs_contain(&self, name: &str) -> bool {
        self.struct_defs.contains_key(name)
    }
    pub fn is_struct_class(&self, name: &str) -> bool {
        self.struct_owner(name).is_some()
    }
    /// `Data.define(:x, :y)` — an immutable value class. Reuses the struct member
    /// store (so accessors / `to_h` / `==` / `members` / Enumerable come for
    /// free), but is tagged as `Data` so instances are frozen, the constructor
    /// accepts positional *or* keyword args, `with` is available, and `inspect`
    /// uses the `#<data …>` form.
    pub fn define_data(&mut self, members: Vec<String>) -> String {
        let name = self.next_anon_class_name();
        self.struct_defs.insert(name.clone(), (members, None));
        self.data_classes.insert(name.clone());
        name
    }
    /// The opening of a Struct/Data instance's inspect: `#<struct Point` /
    /// `#<data D`. An instance of a class never bound to a constant (still
    /// `Struct:N`) has no name to show, so MRI prints just `#<struct` / `#<data`.
    /// A whole Struct/Data inspect from its `member=value` parts, spaced as
    /// `rb_struct_inspect` / `rb_data_inspect` space it: `#<struct S a=1>`,
    /// `#<struct a=1>`, `#<struct S>`, and `#<struct >` for an anonymous one
    /// with no members.
    pub fn struct_inspect(&self, class: &str, parts: &[String]) -> String {
        let head = self.struct_inspect_head(class);
        let named = !class.starts_with("#<");
        match (parts.is_empty(), named) {
            (true, true) => format!("{head}>"),
            _ => format!("{head} {}>", parts.join(", ")),
        }
    }
    pub fn struct_inspect_head(&self, class: &str) -> String {
        let kind = if self.is_data_class(class) {
            "data"
        } else {
            "struct"
        };
        if class.starts_with("#<") {
            format!("#<{kind}")
        } else {
            format!("#<{kind} {class}")
        }
    }
    /// Whether `name` is a `Data.define`d class (vs a plain `Struct`).
    pub fn is_data_class(&self, name: &str) -> bool {
        self.struct_owner(name)
            .is_some_and(|o| self.data_classes.contains(&o))
    }
    /// Whether the bundled stdlib `name` has already been run on this host, so a
    /// repeat `require` returns false without re-running it.
    pub fn embedded_stdlib_loaded(&self, name: &str) -> bool {
        self.embedded_stdlib_loaded.contains(name)
    }
    /// Record the bundled stdlib `name` as loaded. Called before its source runs,
    /// so a circular require inside it sees the library as already loaded.
    pub fn mark_embedded_stdlib_loaded(&mut self, name: &str) {
        self.embedded_stdlib_loaded.insert(name.to_string());
    }
    /// `require` of a natively implemented library: true the first time, false
    /// once loaded — and from the start for the ones MRI loads before the
    /// program runs. Loading one also loads what its MRI source requires, so
    /// `require "pp"` makes a later `require "prettyprint"` false.
    pub fn require_builtin_lib(&mut self, name: &str) -> bool {
        // `set` is preloaded in MRI 4 too (`require "set"` is false), but
        // tests/require.rs pins it true; left out pending that decision.
        const PRELOADED: &[&str] = &["thread", "fiber", "monitor", "did_you_mean", "rbconfig"];
        // What each library's own `require`s pull in (measured against MRI:
        // `require A; require B` answers false).
        const DEPS: &[(&str, &[&str])] = &[
            ("time", &["date"]),
            ("bigdecimal/util", &["bigdecimal"]),
            ("pp", &["prettyprint"]),
            ("tmpdir", &["fileutils", "etc"]),
            ("tempfile", &["fileutils", "tmpdir", "etc"]),
            ("cgi", &["cgi/escape"]),
            ("cgi/util", &["cgi/escape"]),
            ("erb", &["cgi/escape"]),
        ];
        let name = name.strip_suffix(".rb").unwrap_or(name);
        if PRELOADED.contains(&name) || !self.builtin_libs_loaded.insert(name.to_string()) {
            return false;
        }
        if let Some((_, deps)) = DEPS.iter().find(|(n, _)| *n == name) {
            for d in *deps {
                self.builtin_libs_loaded.insert(d.to_string());
            }
        }
        true
    }
    /// The Enumerator MRI builds over an `Enumerator::Generator` for the
    /// chunking methods (`chunk_while`, `slice_when`, `chunk`, `slice_before`,
    /// `slice_after`): materialized here, but sized nil and inspected as
    /// `#<Enumerator: #<Enumerator::Generator:0x…>:each>` as MRI does.
    /// Override how Enumerator `e` inspects.
    pub fn set_enum_label(&mut self, e: &Value, label: String) {
        if let Value::Obj(id) = e {
            self.enum_labels.insert(*id, label);
        }
    }
    pub fn new_chunk_enumerator(&mut self, chunks: Vec<Value>) -> Value {
        let e = self.new_enumerator(chunks, "each");
        self.set_enum_size_fn(&e, None, vec![]);
        let label = format!(
            "#<Enumerator: #<Enumerator::Generator:{}>:each>",
            self.object_address(&e)
        );
        if let Value::Obj(id) = e {
            self.enum_labels.insert(id, label);
        }
        e
    }
    /// Record that Enumerator `e` came from `to_enum`, whose `size` is what
    /// `size_fn` answers for `args` (nil without one).
    pub fn set_enum_size_fn(&mut self, e: &Value, size_fn: Option<Value>, args: Vec<Value>) {
        if let Value::Obj(id) = e {
            self.enum_size_fns.insert(*id, (size_fn, args));
        }
    }
    /// The `to_enum` size block and its arguments, when `e` came from `to_enum`.
    pub fn enum_size_fn(&self, e: &Value) -> Option<(Option<Value>, Vec<Value>)> {
        match e {
            Value::Obj(id) => self.enum_size_fns.get(id).cloned(),
            _ => None,
        }
    }
    /// Whether native library `name` has been required (or preloaded).
    pub fn builtin_lib_loaded(&self, name: &str) -> bool {
        self.builtin_libs_loaded.contains(name)
    }
    /// The class name a class variable read/write resolves against, given `self`:
    /// an instance's class, or a class-reference's own name.
    pub fn cvar_owner(&self, this: &Value) -> Option<String> {
        self.object_class(this).or_else(|| self.classref_name(this))
    }
    /// The class a `@@cvar` reference resolves against: the lexical class/module
    /// where the running code was defined (`def_class`), NOT the runtime receiver.
    /// A method mixed into another class via `extend`/`include` still reads its
    /// original module's class variables — ActionView's `register_template_handler`
    /// (defined in `Template::Handlers`, extended onto `Template`) mutates
    /// `Handlers`' `@@template_handlers`, not the extending class's. Falls back to
    /// the receiver's class for top-level code with no defining class.
    pub fn cvar_class(&self) -> Option<String> {
        let s = self.cur_scope();
        match &s.def_class {
            Some(dc) => Some(dc.clone()),
            None => self.cvar_owner(&s.self_obj),
        }
    }
    /// Fetch a compiled method body previously registered under `name` (used to
    /// retrieve the body of a runtime `def` by its synthetic retrieval name).
    pub fn method_def(&self, name: &str) -> Option<MethodDef> {
        self.methods.get(name).cloned()
    }
    /// `obj.extend(M)` — put module `M` (and the modules it includes) at the
    /// front of `obj`'s singleton ancestry, skipping any already there or in
    /// the object's class chain, as MRI does. The methods are then mixed into
    /// `obj`'s singleton method table so they answer on just this one object:
    /// the most recent extend wins, and a method the object defined itself
    /// (`def obj.m`, `define_singleton_method`) wins over every extend.
    pub fn extend_object(&mut self, id: u32, module: &str) {
        let class_chain = self.class_ancestry(&self.class_of(&Value::Obj(id)));
        let recorded = self.object_extends.get(&id).cloned().unwrap_or_default();
        let mut chain: Vec<String> = self
            .class_ancestry(module)
            .into_iter()
            .filter(|m| !recorded.contains(m) && !class_chain.contains(m))
            .collect();
        chain.extend(recorded);
        self.object_extends.insert(id, chain.clone());
        // Drop the previous extends' copies, then copy lowest precedence first
        // so a later (higher) module overwrites an earlier one.
        let previous = self.extended_singletons.remove(&id).unwrap_or_default();
        for n in &previous {
            if let Some(m) = self.singleton_methods.get_mut(&id) {
                m.shift_remove(n);
            }
            if let Some(m) = self.singleton_define_methods.get_mut(&id) {
                m.shift_remove(n);
            }
        }
        let own: HashSet<String> = self
            .singleton_methods
            .get(&id)
            .into_iter()
            .flat_map(|m| m.keys().cloned())
            .chain(
                self.singleton_define_methods
                    .get(&id)
                    .into_iter()
                    .flat_map(|m| m.keys().cloned()),
            )
            .collect();
        let mut copied = HashSet::new();
        for mname in chain.iter().rev() {
            if let Some(cd) = self.classes.get(mname).cloned() {
                for (n, def) in cd.methods {
                    if own.contains(&n) {
                        continue;
                    }
                    if let Some(m) = self.singleton_define_methods.get_mut(&id) {
                        m.shift_remove(&n);
                    }
                    self.singleton_methods
                        .entry(id)
                        .or_default()
                        .insert(n.clone(), def);
                    copied.insert(n);
                }
            }
            if let Some(dm) = self.define_methods.get(mname).cloned() {
                for (n, proc) in dm {
                    if own.contains(&n) {
                        continue;
                    }
                    if let Some(m) = self.singleton_methods.get_mut(&id) {
                        m.shift_remove(&n);
                    }
                    self.singleton_define_methods
                        .entry(id)
                        .or_default()
                        .insert(n.clone(), proc);
                    copied.insert(n);
                }
            }
        }
        self.extended_singletons.insert(id, copied);
    }

    /// Forget that `obj`'s singleton entry `name` came from an `extend`: the
    /// object is defining its own, which replaces the copied one.
    fn claim_singleton(&mut self, id: u32, name: &str) {
        if self
            .extended_singletons
            .get_mut(&id)
            .is_some_and(|s| s.remove(name))
        {
            if let Some(m) = self.singleton_methods.get_mut(&id) {
                m.shift_remove(name);
            }
            if let Some(m) = self.singleton_define_methods.get_mut(&id) {
                m.shift_remove(name);
            }
        }
    }

    /// Whether `obj`'s singleton entry `name` was copied in by an `extend`.
    pub fn is_extended_singleton(&self, id: u32, name: &str) -> bool {
        self.extended_singletons
            .get(&id)
            .is_some_and(|s| s.contains(name))
    }

    /// The object a per-object singleton class name (`#<Class:#<K:0x…>>`) is
    /// attached to: its class name and heap id.
    pub fn object_singleton_parts(name: &str) -> Option<(&str, u32)> {
        let inner = Self::metaclass_attached(name)?;
        let body = inner.strip_prefix("#<")?.strip_suffix('>')?;
        let (cls, hex) = body.rsplit_once(":0x")?;
        let addr = u64::from_str_radix(hex, 16).ok()?;
        let id = addr.checked_sub(0x1_0000_0000)?;
        (id % 0x28 == 0).then_some(())?;
        Some((cls, u32::try_from(id / 0x28).ok()?))
    }

    /// Register a per-object singleton method (`def obj.m`, `class << obj`).
    pub fn add_singleton_method(&mut self, id: u32, name: &str, def: MethodDef) {
        self.claim_singleton(id, name);
        self.singleton_methods
            .entry(id)
            .or_default()
            .insert(name.to_string(), def);
    }
    /// A per-object singleton method for `name`, if `v` is an object that has one.
    pub fn find_singleton_method(&self, v: &Value, name: &str) -> Option<MethodDef> {
        if self.singleton_methods.is_empty() {
            return None;
        }
        match v {
            Value::Obj(id) => self
                .singleton_methods
                .get(id)
                .and_then(|m| m.get(name))
                .cloned(),
            _ => None,
        }
    }
    /// Every singleton method name of `v`, sorted — `Object#singleton_methods`.
    /// A plain object contributes its `def obj.m` / `class << obj` methods plus
    /// any `define_singleton_method` block; a class or module contributes its
    /// class methods (`def self.m`), which ARE its singleton methods in MRI.
    pub fn singleton_method_names(&self, v: &Value, all: bool) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        if let Value::Obj(id) = v {
            if let Some(m) = self.singleton_methods.get(id) {
                names.extend(m.keys().cloned());
            }
            if let Some(m) = self.singleton_define_methods.get(id) {
                names.extend(m.keys().cloned());
            }
            // Methods registered THROUGH the metaclass: `class << obj;
            // attr_accessor :q; end` and `obj.singleton_class.define_method`.
            if let Some(sc) = self.singleton_class_name(v) {
                if let Some(attrs) = self.attr_accessors.get(&sc) {
                    for (field, (r, w)) in attrs {
                        if *r {
                            names.push(field.clone());
                        }
                        if *w {
                            names.push(format!("{field}="));
                        }
                    }
                }
                if let Some(m) = self.define_methods.get(&sc) {
                    names.extend(m.keys().cloned());
                }
            }
        }
        if let Some(cls) = self.classref_name(v) {
            self.class_singleton_method_names(&cls, all, &mut names);
        }
        // A class body that runs a block is stored as a synthetic
        // `__class_body__N` class method; like every `__`-prefixed internal
        // name it is excluded, as `instance_method_names_vis` excludes it.
        names.retain(|n| !n.starts_with("__"));
        names.sort();
        names.dedup();
        names
    }
    /// The class methods `Module#singleton_methods` lists for `cls`: its own
    /// (`def self.m`, `define_singleton_method`), and with `all` also the
    /// public/protected instance methods of every module it was extended with
    /// and, for a class, every superclass's singleton methods — the singleton
    /// class's ancestry up to the first non-singleton, as MRI walks it.
    fn class_singleton_method_names(&self, cls: &str, all: bool, names: &mut Vec<String>) {
        let mut cur = Some(cls.to_string());
        while let Some(c) = cur {
            if let Some(def) = self.classes.get(&c) {
                names.extend(
                    def.class_methods
                        .keys()
                        .filter(|k| def.class_visibility.get(*k) != Some(&Visibility::Private))
                        .cloned(),
                );
            }
            if let Some(m) = self.class_define_methods.get(&c) {
                names.extend(m.keys().cloned());
            }
            if !all {
                break;
            }
            let Some(def) = self.classes.get(&c) else {
                break;
            };
            for m in &def.extends {
                let module = self.resolve_module_name(m, &c);
                names.extend(self.instance_method_names_vis(
                    &module,
                    true,
                    &[Visibility::Public, Visibility::Protected],
                ));
            }
            cur = self.superclass_of(&c).filter(|s| s != &c);
        }
    }
    /// Whether class `cls` itself has class method `name` — `def self.m`,
    /// `define_singleton_method`, or a module it was extended with — not one
    /// inherited from a superclass (`Kernel#singleton_method`'s reach).
    pub fn has_own_class_method(&self, cls: &str, name: &str) -> bool {
        let defines = |c: &str| {
            self.classes
                .get(c)
                .is_some_and(|d| d.methods.contains_key(name))
                || self
                    .define_methods
                    .get(c)
                    .is_some_and(|m| m.contains_key(name))
        };
        self.classes.get(cls).is_some_and(|d| {
            d.class_methods.contains_key(name)
                || d.extends
                    .iter()
                    .any(|m| defines(&self.resolve_module_name(m, cls)))
        }) || self
            .class_define_methods
            .get(cls)
            .is_some_and(|m| m.contains_key(name))
    }
    /// Register a `define_singleton_method` (a block Proc) on a specific object.
    pub fn add_singleton_define_method(&mut self, id: u32, name: &str, proc: Value) {
        self.claim_singleton(id, name);
        self.singleton_define_methods
            .entry(id)
            .or_default()
            .insert(name.to_string(), proc);
    }
    /// A per-object `define_singleton_method` block for `name`, if `v` has one.
    /// The synthetic name of `v`'s per-object metaclass, `#<Class:#<Cls:0xID>>`
    /// — the same name `crate::builtins::dispatch` hands back from
    /// `Object#singleton_class`, so anything registered THROUGH that class
    /// (`class << obj; attr_accessor :q; end`) is found again from the object.
    /// `None` for a value that cannot carry a singleton.
    pub fn singleton_class_name(&self, v: &Value) -> Option<String> {
        let Value::Obj(id) = v else {
            return None;
        };
        if self.classref_name(v).is_some() {
            return None;
        }
        let cls = self.class_of(v);
        if matches!(cls.as_str(), "Symbol" | "Integer" | "Float") {
            return None;
        }
        Some(Self::object_singleton_class_name(&cls, *id))
    }
    pub fn find_singleton_define_method(&self, v: &Value, name: &str) -> Option<Value> {
        // `obj.singleton_class.define_method(:m)` registers on the metaclass
        // classref, not in `singleton_define_methods`, so look there too.
        if let Some(sc) = self.singleton_class_name(v) {
            if let Some(p) = self.define_methods.get(&sc).and_then(|m| m.get(name)) {
                return Some(p.clone());
            }
        }
        if self.singleton_define_methods.is_empty() {
            return None;
        }
        match v {
            Value::Obj(id) => self
                .singleton_define_methods
                .get(id)
                .and_then(|m| m.get(name))
                .cloned(),
            _ => None,
        }
    }
    /// Register a `Klass.define_singleton_method` block as a class method (proc-
    /// backed, inherited by subclasses).
    pub fn add_class_define_method(&mut self, class: &str, name: &str, proc: Value) {
        self.class_define_methods
            .entry(class.to_string())
            .or_default()
            .insert(name.to_string(), proc);
    }
    /// A `define_method` on the class's OWN singleton class `#<Class:class>`
    /// (`class.singleton_class.define_method`, `redefine_singleton_method`) — the
    /// class's own singleton method, which in MRI takes precedence over a class
    /// method inherited from an extended module's `ClassMethods`. Only the direct
    /// singleton class is consulted (not superclasses / includes), so it stays a
    /// same-level own-method check.
    pub fn own_singleton_define_method(&self, class: &str, name: &str) -> Option<Value> {
        let sclass = format!("#<Class:{class}>");
        self.define_methods
            .get(&sclass)
            .and_then(|m| m.get(name))
            .cloned()
    }
    /// A method defined on the singleton class of `class` or any of its
    /// superclasses (`Klass.singleton_class.class_eval { def m }` / `define_method`)
    /// — an *inherited* class method. Returns the owning singleton-class name (so
    /// the caller can invoke it), walking the object superclass chain because a
    /// singleton class's own superclass link is not modeled here.
    pub fn find_singleton_class_method(&self, class: &str, name: &str) -> Option<String> {
        let mut cur = Some(class.to_string());
        let mut guard = 0;
        while let Some(c) = cur {
            let sclass = format!("#<Class:{c}>");
            let has = self
                .define_methods
                .get(&sclass)
                .is_some_and(|m| m.contains_key(name))
                || self
                    .classes
                    .get(&sclass)
                    .is_some_and(|d| d.methods.contains_key(name));
            if has {
                return Some(sclass);
            }
            guard += 1;
            if guard > 100 {
                break;
            }
            cur = self.superclass_of(&c);
        }
        None
    }
    /// A `Klass.define_singleton_method` block for `name`, walking the superclass
    /// chain (a class-level singleton method is inherited like any class method).
    pub fn find_class_define_method(&self, class: &str, name: &str) -> Option<Value> {
        let mut cur = Some(class.to_string());
        let mut guard = 0;
        while let Some(c) = cur {
            // A `def self.m` via define_singleton_method / class-level define_method.
            if let Some(p) = self.class_define_methods.get(&c).and_then(|m| m.get(name)) {
                return Some(p.clone());
            }
            // `extend M` where M has an INSTANCE `define_method(:m)`: the module's
            // define-methods become the class's class methods. Rails'
            // AbstractController::Callbacks::ClassMethods defines before_action /
            // after_action / around_action this way (a `define_method` in a loop).
            if let Some(def) = self.classes.get(&c) {
                let extends = def.extends.clone();
                for module in extends.iter().rev() {
                    let resolved = self.resolve_module_name(module, &c);
                    for anc in self.module_self_ancestry(&resolved) {
                        if let Some(p) = self.define_methods.get(&anc).and_then(|m| m.get(name)) {
                            return Some(p.clone());
                        }
                    }
                }
            }
            guard += 1;
            if guard > 100 {
                break;
            }
            cur = self.superclass_of(&c);
        }
        None
    }
    /// Register a class method (`def self.m` equivalent) on a class at runtime
    /// (`def Klass.m`, `Klass.instance_eval { def m }`).
    pub fn add_class_method(&mut self, class: &str, name: &str, def: MethodDef) {
        let metaclass = format!("#<Class:{class}>");
        self.drop_define_method(&metaclass, name);
        self.lift_undef(&metaclass, name);
        self.classes
            .entry(class.to_string())
            .or_default()
            .class_methods
            .insert(name.to_string(), def);
    }
    /// Register an instance method on a class at runtime (`class_eval { def m }`).
    pub fn add_instance_method(&mut self, class: &str, name: &str, def: MethodDef) {
        // A `def` replaces a `define_method` of the same name on this class.
        self.drop_define_method(class, name);
        self.lift_undef(class, name);
        if let Some(m) = self.alias_originals.get_mut(class) {
            m.shift_remove(name);
        }
        self.classes
            .entry(class.to_string())
            .or_default()
            .methods
            .insert(name.to_string(), def);
    }
    /// A new definition of `name` in `class` ends an earlier `undef` of it.
    fn lift_undef(&mut self, class: &str, name: &str) {
        if self.undefines(class, name) {
            self.undefined_methods
                .remove(&(class.to_string(), name.to_string()));
        }
    }
    fn drop_define_method(&mut self, class: &str, name: &str) {
        if let Some(m) = self.define_methods.get_mut(class) {
            m.shift_remove(name);
        }
    }
    /// Register a `define_method`-created instance method (a block Proc) on a class.
    pub fn add_define_method(&mut self, class: &str, name: &str, proc: Value) {
        // It replaces a `def` of the same name on this class.
        if let Some(c) = self.classes.get_mut(class) {
            c.methods.shift_remove(name);
        }
        self.lift_undef(class, name);
        self.define_methods
            .entry(class.to_string())
            .or_default()
            .insert(name.to_string(), proc);
    }
    /// Whether `class` *itself* (not an ancestor) has a `define_method` for `name`.
    pub fn has_own_define_method(&self, class: &str, name: &str) -> bool {
        self.define_methods
            .get(class)
            .is_some_and(|m| m.contains_key(name))
    }
    /// Whether `class` *itself* (not an ancestor) defines the bytecode method `name`.
    pub fn has_own_method(&self, class: &str, name: &str) -> bool {
        self.classes
            .get(class)
            .is_some_and(|d| d.methods.contains_key(name))
    }
    /// A `define_method` block for `name`, walking the superclass chain.
    pub fn find_define_method(&self, class: &str, name: &str) -> Option<Value> {
        // Walk the full ancestry (included/prepended modules AND superclasses):
        // a `define_method` in a module body (`module M; define_method(:m){…}; end`,
        // as AbstractController::Callbacks generates `before_action`/`after_action`
        // in a loop) must be inherited by a class that includes M, not only found
        // on the class's own superclass chain.
        for c in self.class_ancestry(class) {
            if let Some(p) = self.define_methods.get(&c).and_then(|m| m.get(name)) {
                return Some(p.clone());
            }
            if self.undefines(&c, name) {
                return None;
            }
        }
        None
    }
    /// Register `alias_name` as an alias of `target` on `class`.
    pub fn add_alias(&mut self, class: &str, alias_name: &str, target: &str) {
        self.method_aliases
            .entry(class.to_string())
            .or_default()
            .insert(alias_name.to_string(), target.to_string());
    }
    /// `alias`/`alias_method` with Ruby snapshot semantics: the alias captures the
    /// target method *as it is now*, so a later redefinition of the target does
    /// not change what the alias resolves to. A user (bytecode/`define_method`)
    /// target is copied under the alias name; a native builtin target is recorded
    /// with a `\x01native:` marker so the alias forwards to the native method even
    /// after a subclass overrides the target — `HashWithIndifferentAccess` aliases
    /// the native `[]=` to `regular_writer`, then overrides `[]=`; without the
    /// snapshot the override recurses into itself through the alias.
    pub fn register_alias(&mut self, class: &str, alias_name: &str, target: &str) {
        if let Some((def, _)) = self.find_method_owner(class, target) {
            self.add_instance_method(class, alias_name, def);
            // Remember the original so `super` from the alias resolves as `target`
            // (the copied body may call `super`). Chase through an existing alias
            // so `alias a b; alias c a` records c's original as b's.
            let original = self
                .alias_originals
                .get(class)
                .and_then(|m| m.get(target))
                .cloned()
                .unwrap_or_else(|| target.to_string());
            self.alias_originals
                .entry(class.to_string())
                .or_default()
                .insert(alias_name.to_string(), original);
        } else if let Some(proc) = self.find_define_method(class, target) {
            self.define_methods
                .entry(class.to_string())
                .or_default()
                .insert(alias_name.to_string(), proc);
        } else if let Some((field, writer)) = self.attr_access(class, target) {
            // Aliasing a native attr accessor (ActiveSupport's `attr_internal`:
            // `alias_method :view_runtime=, :_view_runtime=`): the alias name reads
            // or writes the same underlying `@field`.
            self.attr_aliases
                .entry(class.to_string())
                .or_default()
                .insert(alias_name.to_string(), (field, writer));
        } else {
            // The target has no user definition — it is a native method (a class
            // method like `new`/`allocate`/`Time.at`, or an unresolved forward
            // reference). Snapshot it with the native marker so a *later*
            // redefinition of the target does not capture the alias (activesupport's
            // alias_method_chain: `alias_method :at_without_coercion, :at` before
            // `alias_method :at, :at_with_coercion` — a plain name alias would make
            // at_without_coercion resolve to at_with_coercion and recurse). The
            // native-marker dispatch invokes the builtin directly.
            self.method_aliases
                .entry(class.to_string())
                .or_default()
                .insert(alias_name.to_string(), format!("\u{1}native:{target}"));
        }
    }
    /// If a bareword/Kernel call `name` resolves (through the alias chain visible
    /// from `class`) to a snapshot alias of a native Kernel function, the native
    /// function name — so the caller can invoke the builtin directly, bypassing a
    /// later user redefinition of that name (Zeitwerk's `require` override).
    pub fn native_kernel_alias(&self, class: &str, name: &str) -> Option<String> {
        let anc = self.class_ancestry(class);
        let mut cur = name.to_string();
        for _ in 0..50 {
            let next = anc
                .iter()
                .find_map(|a| self.method_aliases.get(a).and_then(|m| m.get(&cur)));
            match next {
                Some(t) if *t != cur => cur = t.clone(),
                _ => break,
            }
        }
        Self::native_alias_target(&cur)
            .filter(|n| crate::builtins::is_kernel_function(n))
            .map(|n| n.to_string())
    }
    /// If `target` is a `\x01native:<name>` marker (a snapshot alias of a native
    /// method), the underlying native method name; else `None`.
    pub fn native_alias_target(target: &str) -> Option<&str> {
        target.strip_prefix("\u{1}native:")
    }
    /// The method an alias points to (walking the superclass chain), if any.
    pub fn find_alias(&self, class: &str, name: &str) -> Option<String> {
        let mut cur = Some(class.to_string());
        while let Some(c) = cur {
            if let Some(t) = self.method_aliases.get(&c).and_then(|m| m.get(name)) {
                return Some(t.clone());
            }
            cur = self.superclass_of(&c);
        }
        None
    }
    /// A *class-method* alias for `name` — one registered on the singleton class
    /// of `class` or any of its superclasses (`class << self; alias new! new`).
    /// Walks the object superclass chain (singleton classes are not linked here),
    /// so a subclass inherits an alias defined on an ancestor's singleton.
    pub fn find_class_alias(&self, class: &str, name: &str) -> Option<String> {
        let mut cur = Some(class.to_string());
        let mut guard = 0;
        while let Some(c) = cur {
            let sclass = format!("#<Class:{c}>");
            if let Some(t) = self.method_aliases.get(&sclass).and_then(|m| m.get(name)) {
                return Some(t.clone());
            }
            guard += 1;
            if guard > 100 {
                break;
            }
            cur = self.superclass_of(&c);
        }
        None
    }
    /// Read a class variable, walking up the superclass chain (class variables
    /// are shared across the hierarchy). `nil` if never assigned.
    pub fn get_cvar(&self, class_name: &str, var: &str) -> Value {
        let mut cur = Some(class_name.to_string());
        while let Some(c) = cur {
            if let Some(v) = self.class_vars.get(&c).and_then(|m| m.get(var)) {
                return v.clone();
            }
            cur = self.superclass_of(&c);
        }
        Value::Undef
    }
    /// Bare names (no `@@`) of every class variable visible from `class_name`,
    /// walking the superclass chain (`Module#class_variables`).
    pub fn class_var_names(&self, class_name: &str) -> Vec<String> {
        let mut names = Vec::new();
        let mut cur = Some(class_name.to_string());
        while let Some(c) = cur {
            if let Some(m) = self.class_vars.get(&c) {
                for k in m.keys() {
                    if !names.contains(k) {
                        names.push(k.clone());
                    }
                }
            }
            cur = self.superclass_of(&c);
        }
        names
    }
    /// Whether `var` (bare, no `@@`) is defined on `class_name` or an ancestor.
    pub fn cvar_defined(&self, class_name: &str, var: &str) -> bool {
        let mut cur = Some(class_name.to_string());
        while let Some(c) = cur {
            if self.class_vars.get(&c).is_some_and(|m| m.contains_key(var)) {
                return true;
            }
            cur = self.superclass_of(&c);
        }
        false
    }
    /// Assign a class variable: reuse the ancestor that already defines it,
    /// otherwise store it on `class_name`.
    pub fn set_cvar(&mut self, class_name: &str, var: &str, val: Value) {
        let mut owner = class_name.to_string();
        let mut cur = Some(class_name.to_string());
        while let Some(c) = cur {
            if self.class_vars.get(&c).is_some_and(|m| m.contains_key(var)) {
                owner = c;
                break;
            }
            cur = self.superclass_of(&c);
        }
        self.class_vars
            .entry(owner)
            .or_default()
            .insert(var.to_string(), val);
    }
    /// Rename an anonymous struct (`Struct:N`) to the constant it was assigned to,
    /// the first time that happens — matching how Ruby names an anonymous class.
    pub fn rename_struct(&mut self, old: &str, new: &str) {
        if let Some(def) = self.struct_defs.shift_remove(old) {
            self.struct_defs.insert(new.to_string(), def);
        }
        if self.data_classes.remove(old) {
            self.data_classes.insert(new.to_string());
        }
    }
    /// Re-register an anonymous class/module (`Class.new`/`Module.new`) under the
    /// constant it is first assigned to, so `Foo = Class.new` names it `Foo`
    /// (matching MRI) and `include Foo` (resolved by name) finds it. Also moves any
    /// class variables / class-level ivars keyed by the old anonymous name.
    pub fn is_anon_class(&self, name: &str) -> bool {
        (name.starts_with("#<Class:") || name.starts_with("#<Module:"))
            && self.classes.contains_key(name)
    }
    pub fn rename_class(&mut self, old: &str, new: &str) {
        if let Some(def) = self.classes_mut().shift_remove(old) {
            self.classes_mut().insert(new.to_string(), def);
        }
        if let Some(v) = self.class_vars.shift_remove(old) {
            self.class_vars.insert(new.to_string(), v);
        }
        if let Some(v) = self.class_ivars.shift_remove(old) {
            self.class_ivars.insert(new.to_string(), v);
        }
        if let Some(v) = self.define_methods.shift_remove(old) {
            self.define_methods.insert(new.to_string(), v);
        }
        if let Some(v) = self.class_define_methods.shift_remove(old) {
            self.class_define_methods.insert(new.to_string(), v);
        }
        if let Some(v) = self.attr_accessors.shift_remove(old) {
            self.attr_accessors.insert(new.to_string(), v);
        }
        if let Some(v) = self.method_aliases.shift_remove(old) {
            self.method_aliases.insert(new.to_string(), v);
        }
        self.rewrite_class_name(old, new);
    }
    /// Re-point every holder of the class name `old` at `new`: instances, class
    /// references (locals, hash keys, array slots) and the superclass / mixin
    /// lists of other classes. Classes are keyed by name, so an anonymous
    /// `Class.new` acquiring its constant name would otherwise leave instances
    /// created beforehand, and values still holding the old reference, dangling.
    fn rewrite_class_name(&mut self, old: &str, new: &str) {
        for obj in &mut self.heap {
            match obj {
                RObj::Object { class, .. } | RObj::ClassRef(class) if class == old => {
                    *class = new.to_string();
                }
                // A class used as a Hash key is keyed by name; rebuild in place
                // so the entry keeps its position.
                RObj::Hash { map, .. } if map.contains_key(&RKey::Class(old.to_string())) => {
                    *map = std::mem::take(map)
                        .into_iter()
                        .map(|(k, v)| match k {
                            RKey::Class(n) if n == old => (RKey::Class(new.to_string()), v),
                            k => (k, v),
                        })
                        .collect();
                }
                _ => {}
            }
        }
        let rename = |n: &mut String| {
            if n == old {
                *n = new.to_string();
            }
        };
        for def in self.classes_mut().values_mut() {
            def.superclass.iter_mut().for_each(rename);
            for list in [&mut def.includes, &mut def.prepends, &mut def.extends] {
                list.iter_mut().for_each(rename);
            }
        }
    }
    /// The stable `object_id` of the class `name`. A class is one object in
    /// Ruby, but each constant read here makes a fresh reference cell, so the id
    /// is keyed by name; ids start clear of the heap-handle range.
    pub fn class_object_id(&mut self, name: &str) -> i64 {
        let (index, _) = self.class_object_ids.insert_full(name.to_string(), ());
        (1 << 40) + (index as i64) * 8
    }
    /// The class or heap object whose `object_id` is `id`, if one is live.
    pub fn object_for_id(&mut self, id: i64) -> Option<Value> {
        if id >= 1 << 40 && id % 8 == 0 {
            let index = ((id - (1 << 40)) / 8) as usize;
            let name = self
                .class_object_ids
                .get_index(index)
                .map(|(n, _)| n.clone())?;
            return Some(self.class_ref(&name));
        }
        let slot = (id / 8).checked_sub(1)?;
        (id % 8 == 0 && (slot as usize) < self.heap.len()).then_some(Value::Obj(slot as u32))
    }
    /// Allocate an instance of `class`.
    pub fn new_object(&mut self, class: &str) -> Value {
        self.alloc(RObj::Object {
            class: class.to_string(),
            ivars: IndexMap::new(),
        })
    }
    pub fn class_ref(&mut self, name: &str) -> Value {
        self.alloc(RObj::ClassRef(name.to_string()))
    }
    /// Whether the constant `name` names a module rather than a class — either a
    /// built-in one (`Comparable`, `Enumerable`, …) or one the program opened
    /// with `module`. Drives `Module#class`, `is_a?`/`instance_of?`, and the
    /// singleton lookup chain, all of which differ between the two.
    pub fn is_module_name(&self, name: &str) -> bool {
        // `Module` and `Class` themselves are *classes* (`Module.class` is
        // `Class` in MRI), so only the table's module list and the program's own
        // `module` openings count.
        crate::arity_table::is_module(name) || self.classes.get(name).is_some_and(|d| d.is_module)
    }
    /// The class name of a user object, if `v` is one.
    /// The user's class of an instance of a subclassed built-in one
    /// (`class H < Hash`).
    pub fn derived_class(&self, v: &Value) -> Option<String> {
        let Value::Obj(id) = v else { return None };
        self.class_overrides.get(id).map(|c| c.to_string())
    }
    pub fn object_class(&self, v: &Value) -> Option<String> {
        match self.obj(v) {
            Some(RObj::Object { class, .. }) => Some(class.clone()),
            _ => None,
        }
    }
    /// The direct superclass of a user class, if registered.
    pub fn superclass_of(&self, name: &str) -> Option<String> {
        self.classes
            .get(name)
            .and_then(|d| d.superclass.clone())
            .map(|s| self.resolve_class_alias(&s, name))
    }
    /// Resolve a class name that may be a constant *alias* to a class value
    /// (`Alias = Base; class C < Alias`) to the real class it refers to. `class
    /// C < expr` stores `expr` as a static name, so an aliased superclass would
    /// otherwise name a non-class constant and break the ancestry chain. A name
    /// that is already a registered class is returned unchanged.
    /// Resolve a superclass name to the actual registered class. `from` is the
    /// class whose superclass is being resolved, so a suffix match that would
    /// point back at `from` (a self-inheritance cycle) is skipped — the common
    /// `class Ns::X < ::X` pattern (`ActiveSupport::Logger < ::Logger`,
    /// `I18n::ArgumentError < ::ArgumentError`) must resolve `X` to the top-level
    /// class, not the nested one being defined.
    pub fn resolve_class_alias(&self, name: &str, from: &str) -> String {
        // Already the fully-qualified registered class — use as-is.
        if self.classes.contains_key(name) {
            return name.to_string();
        }
        // A builtin class/exception name refers to the top-level builtin, never a
        // nested user class that merely shares the suffix.
        if self.is_builtin_class(name) || is_builtin_exception_name(name) {
            return name.to_string();
        }
        // Prefer the lexically-nearest class: walk `from`'s enclosing namespaces
        // and return the first registered `<namespace>::<name>`. This resolves a
        // bare superclass to the copy in the innermost enclosing scope — e.g. a
        // per-subclass nested class an `inherited` hook created at runtime
        // (`class Capture < NodeTranslator` inside `Compiler` → the runtime-made
        // `Compiler::NodeTranslator`, not the base one) — mirroring Ruby's lexical
        // constant lookup for the superclass, instead of an arbitrary suffix match.
        if !name.contains("::") {
            let mut prefix = from;
            while let Some(idx) = prefix.rfind("::") {
                prefix = &prefix[..idx];
                let cand = format!("{prefix}::{name}");
                if cand != from && self.classes.contains_key(&cand) {
                    return cand;
                }
            }
        }
        // A partial or short nested-class name that names a class registered
        // under its *fully-qualified* form. `class C < Foo::Bar` inside another
        // module captures `Foo::Bar`, but compile-time resolution only qualifies
        // names already registered, so forward/runtime references stay partial
        // (concurrent-ruby: `Concurrent::Delay` super `Synchronization::Lockable-
        // Object`, real class `Concurrent::Synchronization::LockableObject`).
        // Match the registered class whose qualified name ends with `::name`,
        // never `from` itself.
        let suffix = format!("::{name}");
        if let Some(full) = self
            .classes
            .keys()
            .find(|k| k.as_str() != from && k.ends_with(&suffix))
        {
            return full.clone();
        }
        // A constant holding a class — an alias (`Alias = Base`) or a runtime-
        // selected implementation (`Impl = case … end`). Resolve recursively so a
        // short name the constant points to is itself fully qualified. Try the
        // name as-is, then qualified against `from`'s enclosing namespaces: a
        // `class Concurrent::Map < Collection::MapImplementation` names the const
        // `Concurrent::Collection::MapImplementation`, not a bare one.
        let mut const_candidates = vec![name.to_string()];
        let mut cprefix = from;
        while let Some(idx) = cprefix.rfind("::") {
            cprefix = &cprefix[..idx];
            const_candidates.push(format!("{cprefix}::{name}"));
        }
        for cand in &const_candidates {
            let c = self.get_const(cand);
            if let Some(RObj::ClassRef(real)) = self.obj(&c) {
                if real != name && real != from {
                    return self.resolve_class_alias(real, from);
                }
            }
        }
        if !name.contains("::") {
            for (k, v) in &self.consts {
                if k.ends_with(&suffix) {
                    if let Some(RObj::ClassRef(real)) = self.obj(v) {
                        if real != name && real != from {
                            return self.resolve_class_alias(real, from);
                        }
                    }
                }
            }
        }
        name.to_string()
    }
    /// Whether `class` is an ancestor of (or equal to) `start` — walking the
    /// superclass chain and included modules.
    fn class_is_ancestor(&self, start: &str, class: &str) -> bool {
        let mut cur = Some(start.to_string());
        while let Some(name) = cur {
            if name == class {
                return true;
            }
            let Some(def) = self.classes.get(&name) else {
                break;
            };
            if def.includes.iter().any(|m| m == class) {
                return true;
            }
            cur = def
                .superclass
                .clone()
                .map(|s| self.resolve_class_alias(&s, &name));
        }
        false
    }
    /// Ruby `is_a?` / `Class === obj`: does `v` belong to `class` (builtin type,
    /// `Numeric`/`Object` super-types, or a user class/module ancestor)?
    pub fn is_a(&self, v: &Value, class: &str) -> bool {
        let actual = self.class_of(v);
        if actual == class || class == "Object" || class == "BasicObject" {
            return true;
        }
        if class == "Numeric"
            && matches!(
                actual.as_str(),
                "Integer" | "Float" | "Rational" | "Complex"
            )
        {
            return true;
        }
        // `Class < Module` in MRI: a class reference is both a Class and a Module.
        if class == "Module" && actual == "Class" {
            return true;
        }
        // MRI mixes Comparable into every built-in class whose `<=>` is an
        // ordering: `Symbol.ancestors` is `[Symbol, Comparable, Object, …]`.
        if class == "Comparable"
            && matches!(
                actual.as_str(),
                "Integer" | "Float" | "String" | "Symbol" | "Rational" | "Complex" | "Time"
            )
        {
            return true;
        }
        if class == "Enumerable"
            && matches!(
                actual.as_str(),
                "Array"
                    | "Hash"
                    | "Range"
                    | "Set"
                    | "Enumerator"
                    | "Enumerator::Lazy"
                    | "Enumerator::ArithmeticSequence"
                    | "Enumerator::Chain"
            )
        {
            return true;
        }
        // An Enumerator subclass IS an Enumerator (`(1..10).step(3).is_a?(Enumerator)`).
        if class == "Enumerator"
            && matches!(
                actual.as_str(),
                "Enumerator::Lazy" | "Enumerator::ArithmeticSequence" | "Enumerator::Chain"
            )
        {
            return true;
        }
        if actual == "DateTime" && matches!(class, "Date" | "Comparable") {
            return true;
        }
        // A module this object was `extend`ed with (`obj.extend(Enumerable)`).
        if let Value::Obj(id) = v {
            if self
                .object_extends
                .get(id)
                .is_some_and(|m| m.iter().any(|n| n == class))
            {
                return true;
            }
        }
        // A class or module that `extend`s `class`, or inherits from one that does.
        if let Some(name) = self.classref_name(v) {
            let extends = |c: &str| {
                self.classes.get(c).is_some_and(|d| {
                    d.extends.iter().any(|m| {
                        let m = self.resolve_module_name(m, c);
                        m == class || self.class_is_ancestor(&m, class)
                    })
                })
            };
            let includes = |c: &str| {
                let meta = format!("#<Class:{c}>");
                self.classes.contains_key(&meta) && self.class_is_ancestor(&meta, class)
            };
            if self
                .class_ancestry(&name)
                .iter()
                .any(|c| extends(c) || includes(c))
            {
                return true;
            }
        }
        // Walk the ancestry of the value's class when that class is user-defined
        // — covers both a plain user object and a native-backed builtin subclass
        // (`class Params < Hash`), whose `class_of` is the override, so
        // `params.is_a?(Hash)` and `is_a?(Enumerable)` hold.
        if self.classes.contains_key(&actual) && self.class_is_ancestor(&actual, class) {
            return true;
        }
        // Builtin exceptions (and user subclasses of them) only place correctly
        // through the full ancestry: `class_is_ancestor` stops at the first name
        // with no class-table entry, which is exactly where the builtin part of
        // the tree begins (`MyErr < ArgumentError < StandardError`).
        if is_builtin_exception_name(&actual)
            || self.classes.contains_key(&actual)
            // A `Struct.new` / `Data.define` class need not be in the class table
            // at all — it registers as a struct definition — so neither gate above
            // sees it, and `Trio.new(1, 2).is_a?(Struct)` was false while
            // `Trio.ancestors` already listed `Struct`.
            || self.is_struct_class(&actual)
        {
            return self.class_ancestry(&actual).iter().any(|a| a == class);
        }
        false
    }
    /// The ancestor chain of a class (self first), including modules, matching
    /// `Module#ancestors`. Builtin types use a fixed table; user classes walk
    /// their superclass chain and included modules, then close with the
    /// `Object`/`Kernel`/`BasicObject` root.
    /// Resolve a `prepend`/`include`/`extend` module reference recorded in a
    /// class body to its registered class-table name. A bare `Helpers` written
    /// inside `Rack::Request` names the nested `Rack::Request::Helpers`, which
    /// only registers at runtime; so try the enclosing namespace first, then the
    /// name as written, then a class alias. Falls back to the given name so the
    /// ancestor chain still lists it (matching Ruby, which shows the module even
    /// when unresolved here).
    pub fn resolve_module_name(&self, module: &str, enclosing: &str) -> String {
        let nested = format!("{enclosing}::{module}");
        if self.classes.contains_key(&nested) {
            return nested;
        }
        // Walk outward through the enclosing namespace: inside `module ActiveSupport`
        // a `module Callbacks` doing `extend Concern` names the sibling
        // `ActiveSupport::Concern`, not `ActiveSupport::Callbacks::Concern` or a
        // top-level `Concern`. Mirrors lexical constant resolution.
        let mut prefix = enclosing;
        while let Some(idx) = prefix.rfind("::") {
            prefix = &prefix[..idx];
            let cand = format!("{prefix}::{module}");
            if self.classes.contains_key(&cand) {
                return cand;
            }
        }
        if self.classes.contains_key(module) {
            return module.to_string();
        }
        let alias = self.resolve_class_alias(module, enclosing);
        if self.classes.contains_key(&alias) {
            return alias;
        }
        module.to_string()
    }
    /// The tail every ancestor chain ends in — the common root, preceded by the
    /// generating class when `name` is a `Struct.new` / `Data.define` class. MRI
    /// keeps that class in the chain, and it is where the generated surface is
    /// defined: `Struct` mixes in `Enumerable` (so a struct is `each`-able and
    /// answers `map`/`select`/…), while `Data` deliberately does not.
    fn ancestry_tail(&self, name: &str) -> Vec<String> {
        let mut out = Vec::new();
        if self.is_struct_class(name) {
            out.push(
                if self.is_data_class(name) {
                    "Data"
                } else {
                    "Struct"
                }
                .to_string(),
            );
            if !self.is_data_class(name) {
                out.push("Enumerable".to_string());
            }
        }
        out.extend(["Object", "Kernel", "BasicObject"].map(String::from));
        out
    }
    pub fn class_ancestry(&self, name: &str) -> Vec<String> {
        let own = |mods: &[&str]| {
            let mut v = vec![name.to_string()];
            v.extend(mods.iter().map(|s| s.to_string()));
            v.extend(self.ancestry_tail(name));
            v
        };
        // A METACLASS (`C.singleton_class`). Its chain mirrors the class chain:
        // each `#<Class:X>` is followed by the modules X was EXTENDED with, then
        // the metaclass of X's superclass, bottoming out at `#<Class:BasicObject>`
        // and closing with `Class, Module, Object, Kernel, BasicObject`. A module
        // has no superclass, so its metaclass closes straight into `Module`.
        // Without this the extended modules were nowhere in the chain and
        // `C.singleton_class.include?(Ext)` was false.
        // An OBJECT's singleton class (`obj.singleton_class`): itself, the
        // modules the object was extended with, then the object's class chain.
        if let Some((cls, id)) = Self::object_singleton_parts(name) {
            let mut out = vec![name.to_string()];
            out.extend(self.object_extends.get(&id).cloned().unwrap_or_default());
            out.extend(self.class_ancestry(cls));
            return dedup_keep_first(out);
        }
        if let Some(inner) = Self::metaclass_attached(name) {
            let mut out = vec![name.to_string()];
            let mut cur = inner.to_string();
            let mut first = true;
            // Bounded: the superclass walk ends at `BasicObject`, and the bound
            // keeps a malformed `superclass` cycle from spinning here.
            for _ in 0..256 {
                if !first {
                    out.push(format!("#<Class:{cur}>"));
                }
                first = false;
                if let Some(def) = self.classes.get(&cur) {
                    for m in def.extends.iter().rev() {
                        let r = self.resolve_module_name(m, &cur);
                        if !out.contains(&r) {
                            out.push(r);
                        }
                    }
                    if def.is_module {
                        break;
                    }
                }
                if cur == "BasicObject" {
                    out.push("Class".to_string());
                    break;
                }
                let next = self
                    .classes
                    .get(&cur)
                    .and_then(|d| d.superclass.clone())
                    .map(|s| self.resolve_class_alias(&s, &cur))
                    .unwrap_or_else(|| {
                        if cur == "Object" {
                            "BasicObject".to_string()
                        } else {
                            "Object".to_string()
                        }
                    });
                cur = next;
            }
            out.extend(
                ["Module", "Object", "Kernel", "BasicObject"]
                    .iter()
                    .map(|s| s.to_string()),
            );
            return dedup_keep_first(out);
        }
        let chain = match name {
            "BasicObject" => vec!["BasicObject".into()],
            "Object" => vec!["Object".into(), "Kernel".into(), "BasicObject".into()],
            // Bare modules are their own only ancestor here.
            "Kernel" | "Comparable" | "Enumerable" => vec![name.into()],
            // `Class < Module` in MRI, so `Class.superclass` is `Module` and a
            // Module method is callable on a Class.
            "Class" => own(&["Module"]),
            "Numeric" => own(&["Comparable"]),
            "Integer" | "Float" | "Rational" => own(&["Numeric", "Comparable"]),
            "Complex" => own(&["Numeric", "Comparable"]),
            "String" | "Symbol" | "Time" | "Date" => own(&["Comparable"]),
            "DateTime" => own(&["Date", "Comparable"]),
            "Array" | "Hash" | "Range" | "Set" | "Struct" | "Enumerator" => own(&["Enumerable"]),
            // `Enumerator::Lazy` and `Enumerator::ArithmeticSequence` are
            // Enumerator SUBCLASSES in MRI, so both carry Enumerator (and
            // through it Enumerable) in their chain.
            "Enumerator::Lazy" | "Enumerator::ArithmeticSequence" | "Enumerator::Chain" => {
                own(&["Enumerator", "Enumerable"])
            }
            // `File < IO`, and IO includes `File::Constants` and Enumerable.
            "StringIO" => own(&["Enumerable"]),
            "IO" => own(&["File::Constants", "Enumerable"]),
            "File" | "BasicSocket" => own(&["IO", "File::Constants", "Enumerable"]),
            "IPSocket" => own(&["BasicSocket", "IO", "File::Constants", "Enumerable"]),
            "TCPSocket" => own(&[
                "IPSocket",
                "BasicSocket",
                "IO",
                "File::Constants",
                "Enumerable",
            ]),
            "TCPServer" => own(&[
                "TCPSocket",
                "IPSocket",
                "BasicSocket",
                "IO",
                "File::Constants",
                "Enumerable",
            ]),
            // A user-defined `module M`: prepends, itself, then its includes.
            // A module has no superclass, so the `Object`/`Kernel`/`BasicObject`
            // tail a class carries must not appear — `module B; include A; end`
            // gives `[B, A]` in MRI, not `[B, A, Object, Kernel, BasicObject]`.
            _ if self.classes.get(name).is_some_and(|d| d.is_module) => {
                let def = &self.classes[name];
                let mut out: Vec<String> = def
                    .prepends
                    .iter()
                    .rev()
                    .map(|m| self.resolve_module_name(m, name))
                    .collect();
                out.push(name.to_string());
                for m in def.includes.iter().rev() {
                    let inc = self.resolve_module_name(m, name);
                    // A module's own includes contribute their chains too.
                    out.extend(self.class_ancestry(&inc));
                }
                dedup_keep_first(out)
            }
            _ => {
                if self.classes.contains_key(name) {
                    // A user-defined class: self, its included modules, then up
                    // the superclass chain; finally the common root.
                    let mut out = Vec::new();
                    let mut cur = Some(name.to_string());
                    while let Some(n) = cur {
                        // Prepended modules precede the class in the chain.
                        if let Some(def) = self.classes.get(&n) {
                            let mods: Vec<String> = def.prepends.clone();
                            for m in mods.iter().rev() {
                                out.push(self.resolve_module_name(m, &n));
                            }
                        }
                        out.push(n.clone());
                        match self.classes.get(&n) {
                            Some(def) => {
                                let mods: Vec<String> = def.includes.clone();
                                for m in mods.iter().rev() {
                                    out.push(self.resolve_module_name(m, &n));
                                }
                                cur = def
                                    .superclass
                                    .clone()
                                    .map(|s| self.resolve_class_alias(&s, &n));
                            }
                            None => {
                                // Superclass is a builtin (e.g. StandardError):
                                // splice in its ancestry and stop.
                                out.pop();
                                out.extend(self.class_ancestry(&n));
                                return dedup_keep_first(out);
                            }
                        }
                    }
                    out.extend(self.ancestry_tail(name));
                    dedup_keep_first(out)
                } else if is_builtin_exception_name(name) {
                    // Walk the real MRI exception tree, so `rescue StandardError`
                    // and `#is_a?` agree with it: most errors sit under
                    // StandardError, and several have their own intermediate
                    // parent (`NoMethodError < NameError < StandardError`).
                    let mut v = vec![name.to_string()];
                    let mut cur = name;
                    while let Some(parent) = builtin_exception_parent(cur) {
                        v.push(parent.to_string());
                        cur = parent;
                    }
                    v.extend(["Object", "Kernel", "BasicObject"].map(String::from));
                    v
                } else {
                    own(&[])
                }
            }
        };
        self.splice_reopened_mixins(chain)
    }
    /// A reopened BUILT-IN class or module (`class Object; include G; end`,
    /// `String.prepend(P)`, a top-level `include`) carries user mixins that the
    /// fixed built-in chains above do not list. Splice each class's prepends
    /// (with their own chains) in before it and its includes after it, as MRI
    /// inserts an included module right above the class.
    fn splice_reopened_mixins(&self, chain: Vec<String>) -> Vec<String> {
        let reopened = |c: &String| {
            self.classes
                .get(c)
                .is_some_and(|d| !d.includes.is_empty() || !d.prepends.is_empty())
        };
        if !chain.iter().any(reopened) {
            return chain;
        }
        let mut out = Vec::with_capacity(chain.len());
        for c in chain {
            let Some(def) = self.classes.get(&c).filter(|_| reopened(&c)) else {
                out.push(c);
                continue;
            };
            for m in def.prepends.iter().rev() {
                out.extend(self.class_ancestry(&self.resolve_module_name(m, &c)));
            }
            out.push(c.clone());
            for m in def.includes.iter().rev() {
                out.extend(self.class_ancestry(&self.resolve_module_name(m, &c)));
            }
        }
        dedup_keep_first(out)
    }
    /// The direct superclass name of a class (`Module#superclass`), or `None`
    /// for `BasicObject`. Derived from the ancestry, skipping modules.
    pub fn class_superclass(&self, name: &str) -> Option<String> {
        if name == "BasicObject" {
            return None;
        }
        // A PER-OBJECT metaclass `#<Class:#<Cls:0xID>>` sits directly under the
        // object's own class, unlike a class metaclass `#<Class:C>`, whose
        // superclass is `#<Class:Object>`:
        //   $ ruby -e "class C; end; p C.new.singleton_class.superclass"
        //   C
        if let Some(inner) = name
            .strip_prefix("#<Class:#<")
            .and_then(|s| s.strip_suffix(">>"))
            .and_then(|s| s.rsplit_once(":0x"))
            .map(|(c, _)| c)
        {
            return Some(inner.to_string());
        }
        // User class with an explicit superclass.
        if let Some(sc) = self.superclass_of(name) {
            return Some(sc);
        }
        // Otherwise the first ancestor after `name` that is not a module —
        // built-in (`Kernel`, `Comparable`) or user-defined (`include G`).
        self.class_ancestry(name)
            .into_iter()
            .skip(1)
            .find(|a| !self.is_module_name(a))
            .or_else(|| {
                // A user class with no explicit superclass inherits from Object.
                if self.classes.contains_key(name) {
                    Some("Object".to_string())
                } else {
                    None
                }
            })
    }
    /// Names of the classes (and, with `modules`, the modules) the program has
    /// defined, anonymous and singleton classes excluded, in definition order.
    pub fn defined_class_names(&self, modules: bool) -> Vec<String> {
        self.classes
            .iter()
            .filter(|(k, d)| !k.starts_with("#<") && (modules || !d.is_module))
            .map(|(k, _)| k.clone())
            .collect()
    }
    /// Immediate subclasses of `class` — every registered class whose direct
    /// superclass is `class` (`Class#subclasses`, Ruby 3.1+). Anonymous helper
    /// classes (`#<Class:N>`) are excluded, matching how Rails filters them.
    pub fn direct_subclasses(&self, class: &str) -> Vec<String> {
        self.classes
            .keys()
            .filter(|k| !k.starts_with("#<"))
            .filter(|k| self.class_superclass(k).as_deref() == Some(class))
            .cloned()
            .collect()
    }
    /// All transitive descendants of `class` (`ActiveSupport`'s `descendants`),
    /// breadth-first over `direct_subclasses`.
    pub fn all_descendants(&self, class: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut queue = self.direct_subclasses(class);
        while let Some(c) = queue.pop() {
            if out.contains(&c) {
                continue;
            }
            queue.extend(self.direct_subclasses(&c));
            out.push(c);
        }
        out
    }
    /// The Ruby `<` class relation: `Some(true)` when `a` is a proper descendant
    /// of `b`, `Some(false)` when `a == b` or `a` is an ancestor of `b`, and
    /// `None` when the two classes are unrelated.
    pub fn class_lt(&self, a: &str, b: &str) -> Option<bool> {
        if a == b {
            return Some(false);
        }
        if self.class_ancestry(a).iter().any(|c| c == b) {
            return Some(true); // b is an ancestor of a → a < b
        }
        if self.class_ancestry(b).iter().any(|c| c == a) {
            return Some(false); // a is an ancestor of b
        }
        None
    }
    /// Whether `name` is a builtin class/type name (for constant resolution).
    pub fn is_builtin_class(&self, name: &str) -> bool {
        // Every builtin exception is a class constant too.
        if is_builtin_exception_name(name) {
            return true;
        }
        matches!(
            name,
            "Integer"
                | "Float"
                | "Numeric"
                | "Rational"
                | "Complex"
                | "BigDecimal"
                | "String"
                | "Symbol"
                | "Array"
                | "Hash"
                | "Range"
                | "Proc"
                | "Method"
                | "UnboundMethod"
                | "Object"
                | "BasicObject"
                | "Module"
                | "Class"
                | "Kernel"
                | "Comparable"
                | "Enumerable"
                | "NilClass"
                | "TrueClass"
                | "FalseClass"
                | "Set"
                | "Struct"
                | "Data"
                | "Enumerator"
                // The Enumerator classes values of rubylang are instances of, so the
                // constant names what `.class` answers.
                | "Enumerator::Lazy"
                | "Enumerator::ArithmeticSequence"
                | "Enumerator::Chain"
                | "Enumerator::Yielder"
                | "Time"
                | "Date"
                | "DateTime"
                | "Date::Error"
                | "Math"
                // The `Errno` namespace itself, so `Errno::ENOENT` resolves as a
                // constant path rather than dispatching `ENOENT` on nil.
                | "Errno"
                | "JSON"
                | "ERB"
                | "Fiber"
                | "Thread"
                | "Mutex"
                | "Thread::Mutex"
                | "Monitor"
                | "Queue"
                | "Thread::Queue"
                | "SizedQueue"
                | "Thread::SizedQueue"
                | "ConditionVariable"
                | "Thread::ConditionVariable"
                | "File"
                | "Dir"
                | "IO"
                | "TCPServer"
                | "TCPSocket"
                | "BasicSocket"
                | "IPSocket"
                | "SecureRandom"
                | "Base64"
                | "Marshal"
                | "Digest"
                | "Digest::MD5"
                | "Digest::SHA1"
                | "Digest::SHA256"
                | "Digest::SHA384"
                | "Digest::SHA512"
                | "OpenStruct"
                | "SQLite3"
                | "SQLite3::Database"
                | "Fiddle"
                | "Fiddle::Handle"
                | "Fiddle::Function"
                | "Fiddle::Pointer"
                | "StringIO"
                | "Random"
                | "Regexp"
                | "MatchData"
                | "Encoding"
                | "Ractor"
                | "Etc"
                | "CGI"
                | "Timeout"
                | "Signal"
                | "Process"
                // `GC`/`ObjectSpace` are modeled as class-refs so their module
                // methods dispatch through `dispatch_classref` (GC control is a
                // no-op here; ObjectSpace's heap enumeration is limited).
                | "GC"
                | "ObjectSpace"
                // `Warning` — the category switches and the hook `Kernel#warn`
                // writes through (`dispatch_warning`).
                | "Warning"
                // `Zlib` and its stream classes — DEFLATE/zlib/gzip via `flate2`,
                // dispatched through `dispatch_classref`.
                | "Zlib"
                | "Zlib::Deflate"
                | "Zlib::GzipFile"
                | "Zlib::Inflate"
                | "Zlib::GzipWriter"
                | "Zlib::GzipReader"
                // `ENV` is modeled as a class-ref so its `[]`/`fetch`/… dispatch
                // through `dispatch_classref` (it is the process environment).
                | "ENV"
        )
    }
    pub fn classref_name(&self, v: &Value) -> Option<String> {
        match self.obj(v) {
            Some(RObj::ClassRef(n)) => Some(n.clone()),
            _ => None,
        }
    }
    /// The `#inspect` string for an IO/File handle (id into `io_handles`):
    /// `#<IO:<STDOUT>>` for the standard streams, `#<File:/path>` for an open
    /// file, `#<File:/path (closed)>` once closed. Matches MRI's `IO#inspect`.
    fn io_inspect_str(&self, id: u32) -> String {
        match self.io_handles.get(id as usize) {
            Some(IoCell::Stdout) => "#<IO:<STDOUT>>".to_string(),
            Some(IoCell::Stderr) => "#<IO:<STDERR>>".to_string(),
            Some(IoCell::Stdin) => "#<IO:<STDIN>>".to_string(),
            Some(IoCell::Stream(s)) => {
                let name = match &s.path {
                    Some(p) => p.clone(),
                    None if s.closed() => String::new(),
                    None => match &s.address {
                        Some(a) => format!("fd {}, {a}", s.fd),
                        None => format!("fd {}", s.fd),
                    },
                };
                let state = match (s.closed(), name.is_empty()) {
                    (false, _) => "",
                    (true, true) => "(closed)",
                    (true, false) => " (closed)",
                };
                format!("#<{}:{name}{state}>", s.class)
            }
            None => "#<IO:(invalid)>".to_string(),
        }
    }
    /// Look up `method` on `class`, walking the ancestor chain (own methods,
    /// then included modules, then the superclass), returning the method and the
    /// class/module it was defined in.
    /// Search a module (and its transitively prepended/included modules) for an
    /// instance method, resolving a partial module name to its registered class.
    /// This is what makes module-including-module work: a class that includes `A`
    /// finds `B`'s methods when `A` includes `B` (concurrent-ruby's `Obligation`
    /// includes `Dereferenceable`). Returns the method and its owning module.
    fn find_in_module(&self, module: &str, method: &str) -> Option<(MethodDef, String)> {
        let name = if self.classes.contains_key(module) {
            module.to_string()
        } else {
            self.resolve_class_alias(module, "")
        };
        let def = self.classes.get(&name)?;
        for p in def.prepends.iter().rev() {
            let rp = self.resolve_module_name(p, &name);
            if let Some(r) = self.find_in_module(&rp, method) {
                return Some(r);
            }
        }
        if let Some(m) = def.methods.get(method) {
            return Some((m.clone(), name.clone()));
        }
        if let Some(target) = self.method_aliases.get(&name).and_then(|a| a.get(method)) {
            let target = target.clone();
            if target != method {
                if let Some(r) = self.find_in_module(&name, &target) {
                    return Some(r);
                }
            }
        }
        for i in def.includes.iter().rev() {
            let ri = self.resolve_module_name(i, &name);
            if let Some(r) = self.find_in_module(&ri, method) {
                return Some(r);
            }
        }
        None
    }
    /// The builtin superclass of a reopened builtin class that carries no
    /// recorded `superclass` — so a method added to a reopened `Numeric` is found
    /// from an `Integer` receiver. activesupport reopens `Numeric` with
    /// `days`/`hours`/… that `Integer`/`Float` must inherit.
    fn builtin_superclass(name: &str) -> Option<String> {
        match name {
            "Integer" | "Float" | "Rational" | "Complex" => Some("Numeric".to_string()),
            _ => None,
        }
    }
    /// The builtin modules a builtin type includes — so a method added to a
    /// reopened `Enumerable`/`Comparable` is found from an `Array`/`Integer`
    /// receiver. activesupport reopens `Enumerable` with `index_by`/`pluck`/… and
    /// `Comparable`; every collection/number must inherit them.
    fn builtin_modules(name: &str) -> &'static [&'static str] {
        match name {
            "Array" | "Hash" | "Range" | "Set" | "Struct" | "Enumerator" => &["Enumerable"],
            "Integer" | "Float" | "Rational" | "Numeric" | "String" | "Symbol" | "Time"
            | "Date" | "DateTime" => &["Comparable"],
            // Object includes Kernel, so a reopened `module Kernel` (activesupport's
            // core-ext: silence_warnings, suppress, …) resolves for every object
            // and for bareword self-calls at the top level (self = main : Object).
            "Object" => &["Kernel"],
            _ => &[],
        }
    }
    pub fn find_method_owner(&self, class: &str, method: &str) -> Option<(MethodDef, String)> {
        let mut cur = Some(class.to_string());
        while let Some(name) = cur {
            if let Some(def) = self.classes.get(&name) {
                // Prepended modules sit ahead of the class's own methods (last
                // prepend wins, matching Ruby's reverse-order ancestor insertion).
                for module in def.prepends.iter().rev() {
                    let m = self.resolve_module_name(module, &name);
                    if let Some(r) = self.find_in_module(&m, method) {
                        return Some(r);
                    }
                }
                if let Some(m) = def.methods.get(method) {
                    return Some((m.clone(), name.clone()));
                }
                if self.undefines(&name, method) {
                    return None;
                }
                // An `alias`/`alias_method` on this class resolves to its target
                // method (activesupport's `alias :cattr_accessor :mattr_accessor`
                // on `Module`). Resolve the target from this class onward.
                if let Some(target) = self.method_aliases.get(&name).and_then(|m| m.get(method)) {
                    let target = target.clone();
                    // A native target still wins over an included module's method.
                    return self.find_method_owner(&name, &target);
                }
                // Included modules (transitively) take priority over the
                // superclass (last include wins). Resolve each include against
                // *this* class's namespace so a bare `include Helpers` inside
                // `Rack::Request` finds `Rack::Request::Helpers`, not an unrelated
                // `Sinatra::Helpers` a suffix match picks.
                for module in def.includes.iter().rev() {
                    let m = self.resolve_module_name(module, &name);
                    if let Some(r) = self.find_in_module(&m, method) {
                        return Some(r);
                    }
                }
            }
            // Builtin included modules (Enumerable/Comparable) — checked even when
            // the class itself was not reopened, since the *module* may have been.
            for module_name in Self::builtin_modules(&name) {
                if self.classes.contains_key(*module_name) {
                    if let Some(r) = self.find_in_module(module_name, method) {
                        return Some(r);
                    }
                }
            }
            cur = self
                .classes
                .get(&name)
                .and_then(|d| d.superclass.clone())
                .map(|s| self.resolve_class_alias(&s, &name))
                .or_else(|| Self::builtin_superclass(&name))
                .or_else(|| {
                    // A user class with no explicit superclass inherits from Object
                    // (whose builtin_modules include Kernel), so continue the walk
                    // there — a reopened `module Kernel` method (silence_warnings)
                    // must resolve for instances of any user class, not just main.
                    if self.classes.contains_key(&name) && name != "Object" && name != "BasicObject"
                    {
                        Some("Object".to_string())
                    } else {
                        None
                    }
                });
        }
        None
    }
    /// Look up `method` on `class`, walking the ancestor chain.
    pub fn find_method(&self, class: &str, method: &str) -> Option<MethodDef> {
        self.find_method_owner(class, method).map(|(m, _)| m)
    }
    /// Enumerate the instance-method names of a class for reflection
    /// (`Module#instance_methods`, `#public_instance_methods`). With
    /// `inherited == false`, only the class's own methods; with `true`, own plus
    /// every *user-defined* ancestor (included modules and superclasses) walked
    /// via `class_ancestry`. Builtin ancestors (`Object`/`Kernel`/`Comparable`/…)
    /// are not enumerable here, so the `true` set is bounded to the user-defined
    /// portion of the chain — it does not include MRI's builtin Kernel methods.
    /// `define_method`-created methods are included; synthetic/internal names
    /// (`__class_body__` and anything starting with `__`) are excluded. Names are
    /// deduplicated, keeping the first (nearest) occurrence.
    /// Ruby makes a handful of hook methods private by definition, so they never
    /// appear in `instance_methods`/`public_methods` however they were declared.
    /// This is MRI's `rb_method_entry_make` list exactly: `method_missing` is NOT
    /// on it, so a `def method_missing` is public (only `BasicObject`'s is private).
    const PRIVATE_HOOKS: &[&str] = &[
        "initialize",
        "initialize_copy",
        "initialize_clone",
        "initialize_dup",
        "respond_to_missing?",
    ];

    /// `Module#instance_methods` — the public AND protected names, which is what
    /// MRI returns (it excludes only private).
    pub fn instance_method_names(&self, class: &str, inherited: bool) -> Vec<String> {
        self.instance_method_names_vis(
            class,
            inherited,
            &[Visibility::Public, Visibility::Protected],
        )
    }

    /// The instance-method names of `class` whose visibility is one of `want` —
    /// the shared body behind `instance_methods` / `public_instance_methods` /
    /// `private_instance_methods` / `protected_instance_methods`.
    ///
    /// `PRIVATE_HOOKS` are private by definition in MRI however they were
    /// declared, so they answer to the private query and to no other.
    pub fn instance_method_names_vis(
        &self,
        class: &str,
        inherited: bool,
        want: &[Visibility],
    ) -> Vec<String> {
        let chain: Vec<String> = if inherited {
            self.class_ancestry(class)
        } else {
            vec![class.to_string()]
        };
        let mut out = Vec::new();
        for n in &chain {
            let vis_of = |k: &str| {
                if Self::PRIVATE_HOOKS.contains(&k) {
                    Visibility::Private
                } else {
                    self.own_visibility(n, k)
                }
            };
            let take = |keys: Box<dyn Iterator<Item = &String> + '_>, out: &mut Vec<String>| {
                for k in keys {
                    if !k.starts_with("__") && want.contains(&vis_of(k)) {
                        out.push(k.clone());
                    }
                }
            };
            if let Some(def) = self.classes.get(n) {
                take(Box::new(def.methods.keys()), &mut out);
            }
            if let Some(dm) = self.define_methods.get(n) {
                take(Box::new(dm.keys()), &mut out);
            }
            // A `Struct.new` / `Data.define` class owns its member readers (and,
            // for a Struct, the writers).
            if let Some((members, _)) = self.struct_defs.get(n) {
                let writers = !self.data_classes.contains(n);
                for m in members {
                    out.push(m.clone());
                    if writers {
                        out.push(format!("{m}="));
                    }
                }
            }
            // An object's singleton class owns the methods the object defined
            // itself; those an `extend` copied in belong to their module.
            if let Some((_, id)) = Self::object_singleton_parts(n) {
                let own = self
                    .singleton_methods
                    .get(&id)
                    .into_iter()
                    .flat_map(|m| m.keys())
                    .chain(
                        self.singleton_define_methods
                            .get(&id)
                            .into_iter()
                            .flat_map(|m| m.keys()),
                    )
                    .filter(|k| !self.is_extended_singleton(id, k));
                take(Box::new(own), &mut out);
            }
            // Accessors defined at run time (`attr_reader(*names)`) live in the
            // attribute registry, not in a method table.
            let attrs = self.attr_accessors.get(n).into_iter().flatten();
            let accessors = attrs.flat_map(|(field, (r, w))| {
                let reader = r.then(|| field.clone());
                let writer = w.then(|| format!("{field}="));
                reader.into_iter().chain(writer)
            });
            let accessors: Vec<String> = accessors.collect();
            take(Box::new(accessors.iter()), &mut out);
            // A class's own metaclass owns its class methods.
            if n.starts_with("#<Class:") {
                let mut owned: Vec<String> = Vec::new();
                if let Some(attached) = n.strip_prefix("#<Class:").and_then(|s| s.strip_suffix('>'))
                {
                    if let Some(def) = self.classes.get(attached) {
                        owned.extend(def.class_methods.keys().cloned());
                    }
                    if let Some(m) = self.class_define_methods.get(attached) {
                        owned.extend(m.keys().cloned());
                    }
                }
                if want.contains(&Visibility::Public) {
                    out.extend(owned.into_iter().filter(|k| !k.starts_with("__")));
                }
            }
            // `Comparable` and `Enumerable` have no entry in `classes` — their
            // methods are dispatched natively — so walking the tables alone
            // reported `Comparable.instance_methods` as empty and left every
            // mixin method out of an including class's list.
            let builtin: &[&str] = match n.as_str() {
                "Comparable" => crate::builtins::COMPARABLE_METHODS,
                "Enumerable" => crate::builtins::ENUMERABLE_METHODS,
                _ => &[],
            };
            if want.contains(&Visibility::Public) {
                out.extend(builtin.iter().map(|k| (*k).to_string()));
            }
        }
        dedup_keep_first(out)
    }

    /// The visibility `class` records for its OWN entry `method`, without
    /// consulting ancestors. Public when nothing is recorded.
    pub fn own_visibility(&self, class: &str, method: &str) -> Visibility {
        self.classes
            .get(class)
            .and_then(|d| d.visibility.get(method))
            .copied()
            .unwrap_or_default()
    }

    /// The effective visibility of `method` as seen through `class`: the entry
    /// recorded by the first ancestor that has an opinion, so a subclass can make
    /// an inherited method private (`private :to_s`) and a public redefinition
    /// further down wins over a private one further up.
    pub fn method_visibility(&self, class: &str, method: &str) -> Visibility {
        if Self::PRIVATE_HOOKS.contains(&method) {
            return Visibility::Private;
        }
        for n in self.class_ancestry(class) {
            if let Some(def) = self.classes.get(&n) {
                if let Some(v) = def.visibility.get(method) {
                    return *v;
                }
                // An ancestor that *defines* the method without recording a
                // visibility defines it public, and that definition shadows any
                // private entry further up the chain.
                if def.methods.contains_key(method) {
                    return Visibility::Public;
                }
            }
            if self
                .define_methods
                .get(&n)
                .is_some_and(|dm| dm.contains_key(method))
            {
                return Visibility::Public;
            }
        }
        // Nothing user-defined answers it: the built-in. `BasicObject#method_missing`
        // is private, so `Object.new.method_missing(:x)` is refused as private.
        if method == "method_missing" {
            Visibility::Private
        } else {
            Visibility::Public
        }
    }

    /// Record `vis` for `class`'s entry `method` (`private :m`, `public :m`, and
    /// the class-body modifier the compiler resolves).
    pub fn set_method_visibility(&mut self, class: &str, method: &str, vis: Visibility) {
        let def = self.classes_mut().entry(class.to_string()).or_default();
        if vis == Visibility::Public {
            def.visibility.shift_remove(method);
        } else {
            def.visibility.insert(method.to_string(), vis);
        }
    }

    /// Record `vis` for `class`'s CLASS method `method` —
    /// `private_class_method :m` / `public_class_method :m`.
    pub fn set_class_method_visibility(&mut self, class: &str, method: &str, vis: Visibility) {
        let def = self.classes_mut().entry(class.to_string()).or_default();
        if vis == Visibility::Public {
            def.class_visibility.shift_remove(method);
        } else {
            def.class_visibility.insert(method.to_string(), vis);
        }
    }

    /// The visibility of `class`'s class method `method`.
    ///
    /// Walks the superclass chain because a class method is inherited and so is
    /// the restriction on it: `private_class_method :new` on a base class hides
    /// `new` on every subclass. `extend`ed and `include`d modules are not walked
    /// — `private_class_method` records against the class it is called on, and a
    /// module's own instance-method visibility is a different map.
    pub fn class_method_visibility(&self, class: &str, method: &str) -> Visibility {
        let mut cur = Some(class.to_string());
        while let Some(name) = cur {
            let Some(def) = self.classes.get(&name) else {
                break;
            };
            if let Some(v) = def.class_visibility.get(method) {
                return *v;
            }
            // A subclass that redefines the class method defines it public, and
            // that shadows a private entry further up the chain.
            if def.class_methods.contains_key(method) {
                return Visibility::Public;
            }
            cur = def.superclass.clone();
        }
        Visibility::Public
    }
    /// Whether `method` is defined on `class` or any ancestor (own methods,
    /// included modules, superclasses, and `define_method`-created methods),
    /// regardless of visibility — the `*_method_defined?` builtins narrow the
    /// answer with [`RubyHost::method_visibility`] on top.
    pub fn is_method_defined(&self, class: &str, method: &str) -> bool {
        self.find_method_owner(class, method).is_some()
            || self.find_define_method(class, method).is_some()
    }
    /// Resolve a `super` call: find `method` in the receiver's linearized
    /// ancestry *after* the position of `def_class` (the current method's
    /// owner). Walking the receiver's full ancestry — not just `def_class`'s
    /// superclass — is what makes `prepend`/`include` super reach the class
    /// method that follows in `Module#ancestors` order.
    /// The original method name an alias was created from, for `super` resolution
    /// (walking `class` and its ancestors, since the alias may live on an ancestor).
    pub fn alias_original(&self, class: &str, alias_name: &str) -> Option<String> {
        for anc in self.class_ancestry(class) {
            if let Some(orig) = self
                .alias_originals
                .get(&anc)
                .and_then(|m| m.get(alias_name))
            {
                return Some(orig.clone());
            }
        }
        None
    }
    pub fn find_super(
        &self,
        recv_class: &str,
        def_class: &str,
        method: &str,
    ) -> Option<(MethodDef, String)> {
        let anc = self.class_ancestry(recv_class);
        let start = anc
            .iter()
            .position(|c| c == def_class)
            .map(|i| i + 1)
            .unwrap_or(0);
        for name in anc.iter().skip(start) {
            if let Some(def) = self.classes.get(name) {
                if let Some(m) = def.methods.get(method) {
                    return Some((m.clone(), name.clone()));
                }
            }
        }
        None
    }
    /// Like `find_class_method`, but also returns the class that actually owns
    /// the resolved method (needed as the `def_class` so `super` resumes above
    /// the defining class, not the lookup-origin subclass).
    pub fn find_class_method_owner(
        &self,
        class: &str,
        method: &str,
    ) -> Option<(MethodDef, String)> {
        let mut cur = Some(class.to_string());
        while let Some(name) = cur {
            let def = self.classes.get(&name)?;
            if let Some(m) = def.class_methods.get(method) {
                return Some((m.clone(), name.clone()));
            }
            for module in def.extends.iter().rev() {
                // Resolve the extended module lexically (nested, then outward
                // through the enclosing namespace) then through its own aliases
                // and includes. The owner is the MODULE the method actually lives
                // in (not the extending class) so `def_class` is correct — a `super`
                // resumes above the module, and a `@@cvar` reference resolves to the
                // module's class variables (ActionView's `register_template_handler`
                // extended onto `Template` still mutates `Handlers`' cvars).
                let resolved = self.resolve_module_name(module, &name);
                if let Some((m, owner)) = self.find_in_module(&resolved, method) {
                    return Some((m, owner));
                }
            }
            cur = def
                .superclass
                .clone()
                .map(|s| self.resolve_class_alias(&s, &name));
        }
        None
    }
    /// A class method (`def self.m`), walking the superclass chain.
    pub fn find_class_method(&self, class: &str, method: &str) -> Option<MethodDef> {
        let mut cur = Some(class.to_string());
        while let Some(name) = cur {
            let def = self.classes.get(&name)?;
            if let Some(m) = def.class_methods.get(method) {
                return Some(m.clone());
            }
            // `extend M` adds M's *instance* methods as class methods, after
            // the class's own `def self.m` (last extend wins). A bare `M` written
            // inside this class's body may name a sibling nested module
            // (`<name>::M`) — which registers at runtime, so it wasn't resolvable
            // when the extend was compiled — so try the class's own namespace
            // first, then the stored/top-level name.
            for module in def.extends.iter().rev() {
                let resolved = self.resolve_module_name(module, &name);
                if let Some((m, _)) = self.find_in_module(&resolved, method) {
                    return Some(m);
                }
            }
            cur = def
                .superclass
                .clone()
                .map(|s| self.resolve_class_alias(&s, &name));
        }
        None
    }
    /// A module's own ancestry (the module, its prepends, and its includes,
    /// recursively) in resolution order. Used to linearize an extended module's
    /// contribution to a class's singleton (class-method) ancestry.
    fn module_self_ancestry(&self, module: &str) -> Vec<String> {
        let mut out = Vec::new();
        self.collect_module_ancestry(module, &mut out, 0);
        out
    }
    fn collect_module_ancestry(&self, module: &str, out: &mut Vec<String>, depth: usize) {
        if depth > 50 || out.iter().any(|m| m == module) {
            return;
        }
        if let Some(def) = self.classes.get(module) {
            let prepends = def.prepends.clone();
            for p in prepends.iter().rev() {
                let rp = self.resolve_module_name(p, module);
                self.collect_module_ancestry(&rp, out, depth + 1);
            }
            out.push(module.to_string());
            let includes = def.includes.clone();
            for i in includes.iter().rev() {
                let ri = self.resolve_module_name(i, module);
                self.collect_module_ancestry(&ri, out, depth + 1);
            }
        } else {
            out.push(module.to_string());
        }
    }
    /// `super` from a singleton/class method: resume class-method lookup in the
    /// receiver's singleton (class-method) ancestry *after* the currently-running
    /// method's owner (`def_class`). `recv_class` is the actual receiver class, so
    /// the walk spans its whole superclass chain — a `def self.m` (`class << self`)
    /// AND an extended-module class method (`extend ClassMethods`) both resume
    /// correctly. `def_class` may be one of the extended modules (its owner), which
    /// has no superclass of its own, so a plain `superclass_of(def_class)` walk
    /// would miss the rest of the chain.
    pub fn find_super_class_method(
        &self,
        recv_class: &str,
        def_class: &str,
        method: &str,
    ) -> Option<(MethodDef, String)> {
        // Linearize the class-method ancestry: for each class up the superclass
        // chain, its own `def self.m` methods, then its extended modules (last
        // extend first) each expanded through their own include/prepend ancestry,
        // mirroring `find_class_method_owner`'s order. Expanding the module
        // ancestry is what lets `def_class` (which may be a module nested inside an
        // extended module) be found in the list.
        let mut sources: Vec<(String, bool)> = Vec::new(); // (name, is_extend_module)
        let mut cur = Some(recv_class.to_string());
        while let Some(name) = cur {
            let Some(def) = self.classes.get(&name) else {
                break;
            };
            sources.push((name.clone(), false));
            for module in def.extends.iter().rev() {
                let resolved = self.resolve_module_name(module, &name);
                for anc in self.module_self_ancestry(&resolved) {
                    sources.push((anc, true));
                }
            }
            cur = def
                .superclass
                .clone()
                .map(|s| self.resolve_class_alias(&s, &name));
        }
        // Dedup by name (keep first occurrence): a module reachable via more than
        // one path must appear once, else `super` could resume at a later copy of
        // the *same* owner and re-invoke the running method forever.
        {
            let mut seen = std::collections::HashSet::new();
            sources.retain(|(n, _)| seen.insert(n.clone()));
        }
        // Resume just after `def_class` (the running method's owner). If it is not
        // in the linearized ancestry, there is no super — returning None here (vs.
        // restarting at the top) avoids re-selecting the same method and recursing.
        let pos = sources.iter().position(|(n, _)| n == def_class)?;
        let start = pos + 1;
        for (name, is_module) in sources.iter().skip(start) {
            if *is_module {
                // An extended module's instance method becomes a class method;
                // `find_in_module` follows the module's own include/prepend chain.
                if let Some((m, owner)) = self.find_in_module(name, method) {
                    return Some((m, owner));
                }
            } else if let Some(def) = self.classes.get(name) {
                if let Some(m) = def.class_methods.get(method) {
                    return Some((m.clone(), name.clone()));
                }
            }
        }
        None
    }
    /// If `self_obj` is a user object whose class defines `method`, return the
    /// method, the owner class, and the receiver (for implicit-self calls).
    fn method_for_self(
        &self,
        self_obj: &Value,
        method: &str,
    ) -> Option<(MethodDef, String, Value)> {
        let class = self.object_class(self_obj)?;
        self.find_method_owner(&class, method)
            .map(|(m, owner)| (m, owner, self_obj.clone()))
    }
    /// `rb_ivar_lookup(obj, name, Qundef)`: the instance variable when one has
    /// been set — nil included — and `None` when it never was.
    pub fn ivar_lookup(&self, obj: &Value, name: &str) -> Option<Value> {
        match self.obj(obj) {
            Some(RObj::Object { ivars, .. }) => ivars.get(name).cloned(),
            _ => None,
        }
    }
    pub fn ivar_of(&self, obj: &Value, name: &str) -> Value {
        match self.obj(obj) {
            Some(RObj::Object { ivars, .. }) => ivars.get(name).cloned().unwrap_or(Value::Undef),
            // A Class/Module receiver: its instance variables are class-level
            // ivars, stored in `class_ivars` (mirrors `get_ivar`). Reflective
            // `instance_variable_get` must read the same store bare `@x` uses.
            Some(RObj::ClassRef(cls)) => self
                .class_ivars
                .get(cls)
                .and_then(|m| m.get(name))
                .cloned()
                .unwrap_or(Value::Undef),
            // Native-handle objects (Thread/Fiber/…): read from the side table.
            _ => match obj {
                Value::Obj(i) => self
                    .obj_ivars
                    .get(i)
                    .and_then(|m| m.get(name))
                    .cloned()
                    .unwrap_or(Value::Undef),
                _ => Value::Undef,
            },
        }
    }
    /// Set the instance variable `name` (bare, no `@`) on a specific object.
    pub fn set_ivar_of(&mut self, obj: &Value, name: &str, v: Value) {
        // A Class/Module receiver writes into `class_ivars` (mirrors `set_ivar`),
        // so reflective `instance_variable_set` and `class_eval { @x = … }` land
        // where `ivar_of`/bare `@x` read. Resolve the class name first so the
        // immutable `obj` borrow ends before the mutable store access.
        let cls = match self.obj(obj) {
            Some(RObj::ClassRef(cls)) => Some(cls.clone()),
            _ => None,
        };
        if let Some(cls) = cls {
            self.class_ivars
                .entry(cls)
                .or_default()
                .insert(name.to_string(), v);
            return;
        }
        if let Value::Obj(i) = obj {
            match self.heap.get_mut(*i as usize) {
                Some(RObj::Object { ivars, .. }) => {
                    ivars.insert(name.to_string(), v);
                }
                // Native-handle objects (Thread/Fiber/IO/…) store ivars in the
                // side table keyed by heap id.
                _ => {
                    self.obj_ivars
                        .entry(*i)
                        .or_default()
                        .insert(name.to_string(), v);
                }
            }
        }
    }
    /// Unset the instance variable `name` (bare, no `@`) on `obj` — object,
    /// class-level, or native-handle side table — answering its value, or
    /// `None` when it was never set.
    pub fn remove_ivar_of(&mut self, obj: &Value, name: &str) -> Option<Value> {
        let Value::Obj(i) = obj else { return None };
        match self.heap.get_mut(*i as usize) {
            Some(RObj::Object { ivars, .. }) => ivars.shift_remove(name),
            Some(RObj::ClassRef(cls)) => {
                let cls = cls.clone();
                self.class_ivars.get_mut(&cls)?.shift_remove(name)
            }
            _ => self.obj_ivars.get_mut(i)?.shift_remove(name),
        }
    }
    /// The instance-variable names of `obj`, each with its `@` sigil restored.
    pub fn ivar_names(&self, obj: &Value) -> Vec<String> {
        match self.obj(obj) {
            Some(RObj::Object { ivars, .. }) => ivars.keys().map(|k| format!("@{k}")).collect(),
            Some(RObj::ClassRef(cls)) => self
                .class_ivars
                .get(cls)
                .map(|m| m.keys().map(|k| format!("@{k}")).collect())
                .unwrap_or_default(),
            // Any other heap object keeps its instance variables in the side
            // table (`set_ivar_of`).
            _ => match obj {
                Value::Obj(i) => self
                    .obj_ivars
                    .get(i)
                    .map(|m| m.keys().map(|k| format!("@{k}")).collect())
                    .unwrap_or_default(),
                _ => Vec::new(),
            },
        }
    }
    /// The Strings `pack("p")` left `v` pointing at (see `pack_associates`).
    pub fn pack_associates(&self, v: &Value) -> Option<Vec<Value>> {
        match v {
            Value::Obj(id) => self.pack_associates.get(id).cloned(),
            _ => None,
        }
    }
    /// Mark the String `v` chilled (see `chilled`).
    pub fn mark_chilled(&mut self, v: &Value) {
        if let Value::Obj(id) = v {
            let (word, bit) = (*id as usize / 64, *id % 64);
            if self.chilled.len() <= word {
                self.chilled.resize(word + 1, 0);
            }
            self.chilled[word] |= 1 << bit;
        }
    }
    /// Mark the String `v`, which `Symbol#to_s` answered for `sym`, chilled.
    pub fn mark_chilled_symbol(&mut self, v: &Value, sym: &str) {
        if let Value::Obj(id) = v {
            self.chilled_symbol_strings.insert(*id, sym.to_string());
        }
    }
    /// Whether `v` is a chilled String (a literal's or `Symbol#to_s`'s).
    pub fn is_chilled(&self, v: &Value) -> bool {
        self.chill_of(v).is_some()
    }
    /// What chilled `v`: `Some(None)` a literal, `Some(Some(sym))` the
    /// `Symbol#to_s` of `sym`, `None` nothing.
    pub fn chill_of(&self, v: &Value) -> Option<Option<String>> {
        let Value::Obj(id) = v else {
            return None;
        };
        if let Some(sym) = self.chilled_symbol_strings.get(id) {
            return Some(Some(sym.clone()));
        }
        self.chilled
            .get(*id as usize / 64)
            .is_some_and(|w| w & (1 << (id % 64)) != 0)
            .then_some(None)
    }
    /// Clear `v`'s chilled mark, answering what it was (see [`Self::chill_of`]):
    /// what MRI's frozen check does to a chilled String it is about to change.
    pub fn unchill(&mut self, v: &Value) -> Option<Option<String>> {
        let was = self.chill_of(v)?;
        if let Value::Obj(id) = v {
            match was {
                Some(_) => {
                    self.chilled_symbol_strings.remove(id);
                }
                None => self.chilled[*id as usize / 64] &= !(1 << (id % 64)),
            }
        }
        Some(was)
    }
    /// Give the copy `to` of a chilled String `from` the same chill.
    pub fn copy_chill(&mut self, from: &Value, to: &Value) {
        match self.chill_of(from) {
            Some(Some(sym)) => self.mark_chilled_symbol(to, &sym),
            Some(None) => self.mark_chilled(to),
            None => {}
        }
    }
    /// `Symbol#name`: the Symbol's one frozen name String.
    pub fn symbol_name_string(&mut self, sym: &str) -> Value {
        if let Some(v) = self.symbol_names.get(sym) {
            return v.clone();
        }
        let v = self.new_string(sym.to_string());
        self.freeze_value(&v);
        self.symbol_names.insert(sym.to_string(), v.clone());
        v
    }
    /// Record the Strings the packed String `v` points at.
    pub fn set_pack_associates(&mut self, v: &Value, associates: Vec<Value>) {
        if let Value::Obj(id) = v {
            self.pack_associates.insert(*id, associates);
        }
    }
    /// Bind method parameters to the call arguments, honoring a single `*splat`
    /// parameter (params before it bind positionally, the splat collects the
    /// middle into an array, params after it bind from the tail). Omitted
    /// non-splat params are left unbound so the method prologue applies defaults.
    pub fn bind_params(
        &mut self,
        params: &[String],
        shape: PositionalShape,
        kwparams: &[String],
        kwsplat: Option<&str>,
        args: &[Value],
    ) -> IndexMap<String, Value> {
        // With keyword params (explicit or a `**` collector), the final positional
        // argument (if it is a Hash) is the keyword hash; bind the rest
        // positionally.
        let wants_kw = !kwparams.is_empty() || kwsplat.is_some();
        let (positional, kwhash): (&[Value], Option<IndexMap<RKey, Value>>) = if wants_kw {
            match args.last() {
                // Only a hash WRITTEN in keyword syntax binds here. Ruby 3
                // separated the two, so `m(1, {b: 3})` passes two positionals
                // even when `m` declares `b:` — see `kwargs_hashes`.
                Some(v) if self.is_kwargs(v) && matches!(self.obj(v), Some(RObj::Hash { .. })) => {
                    (&args[..args.len() - 1], self.as_hash(v))
                }
                _ => (args, None),
            }
        } else {
            (args, None)
        };

        // MRI's `setup_parameters_complex` order: the leading required params
        // take the first arguments and the trailing (post) required params the
        // last ones; the optional params take what is left over, left to
        // right, and only then does a `*rest` collect the surplus. An optional
        // param left without an argument stays unbound for its default.
        let PositionalShape { splat, opt, post } = shape;
        let mut locals = IndexMap::new();
        let n = positional.len();
        let named = params.len() - splat.is_some() as usize;
        let post = post.min(named);
        let opt = opt.min(named - post);
        let pre = named - post - opt;
        let opt_given = n.saturating_sub(pre + post).min(opt);
        let tail_start = n.saturating_sub(post).max(pre + opt_given);
        let positional_params: Vec<&String> = params
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != splat)
            .map(|(_, p)| p)
            .collect();
        for (i, p) in positional_params.iter().enumerate() {
            let arg = if i < pre + opt {
                (i < pre + opt_given).then(|| positional.get(i)).flatten()
            } else {
                positional.get(tail_start + (i - pre - opt))
            };
            if let Some(v) = arg {
                locals.insert((*p).clone(), v.clone());
            }
        }
        if let Some(si) = splat {
            let rest: Vec<Value> = positional
                .get(pre + opt_given..tail_start)
                .map(|s| s.to_vec())
                .unwrap_or_default();
            let arr = self.new_array(rest);
            locals.insert(params[si].clone(), arr);
        }
        // Bind keyword params from the keyword hash; omitted ones stay unbound so
        // the method prologue can apply their default (a required keyword left
        // unbound reads as nil).
        for kw in kwparams {
            let key = RKey::Sym(kw.clone());
            if let Some(v) = kwhash.as_ref().and_then(|m| m.get(&key)) {
                locals.insert(kw.clone(), v.clone());
            }
        }
        // A `**opts` collector receives the keyword entries not claimed by an
        // explicit keyword parameter.
        if let Some(name) = kwsplat {
            let mut rest = IndexMap::new();
            if let Some(m) = &kwhash {
                for (k, v) in m {
                    let claimed = matches!(k, RKey::Sym(s) if kwparams.iter().any(|p| p == s));
                    if !claimed {
                        rest.insert(k.clone(), v.clone());
                    }
                }
            }
            let h = self.new_hash(rest);
            locals.insert(name.to_string(), h);
        }
        locals
    }

    /// The `self`, method name, and defining class of the current frame (`super`).
    pub fn super_context(&mut self) -> (Value, Option<String>, Option<String>, Vec<Value>) {
        let s = self.cur_scope();
        let self_obj = s.self_obj.clone();
        let method_name = s.method_name.clone();
        let def_class = s.def_class.clone();
        (self_obj, method_name, def_class, self.zsuper_args())
    }
    /// The arguments a bare `super` (no parens) forwards: the CURRENT values of
    /// the enclosing method's formal parameters — positional (splat expanded)
    /// plus a rebuilt trailing keyword hash — read from the live locals. This
    /// matches MRI, where `super` re-passes the parameters as they stand now
    /// (including default values and any reassignment inside the method), not the
    /// raw arguments the method was originally called with. Falls back to the
    /// frame's original args when the method def can't be resolved.
    fn zsuper_args(&mut self) -> Vec<Value> {
        let s = self.cur_scope();
        let (Some(method), Some(def_class)) = (s.method_name.clone(), s.def_class.clone()) else {
            return self
                .frames
                .last()
                .map(|f| f.args.clone())
                .unwrap_or_default();
        };
        let Some(def) = self.find_method(&def_class, &method) else {
            return self
                .frames
                .last()
                .map(|f| f.args.clone())
                .unwrap_or_default();
        };
        let mut out = Vec::new();
        for (i, p) in def.params.iter().enumerate() {
            let v = self.get_local(p);
            if def.splat == Some(i) {
                // A `*rest` parameter holds an array — expand it inline.
                match self.as_array(&v) {
                    Some(items) => out.extend(items),
                    None => out.push(v),
                }
            } else {
                out.push(v);
            }
        }
        // Rebuild the trailing keyword hash from `name:` params and any `**opts`
        // collector, so `super` forwards keyword arguments too.
        if !def.kwparams.is_empty() || def.kwsplat.is_some() {
            let mut map: IndexMap<RKey, Value> = IndexMap::new();
            for kw in &def.kwparams {
                let v = self.get_local(kw);
                map.insert(RKey::Sym(kw.clone()), v);
            }
            if let Some(ks) = &def.kwsplat {
                let hv = self.get_local(ks);
                if let Some(h) = self.as_hash(&hv) {
                    for (k, val) in h {
                        map.insert(k, val);
                    }
                }
            }
            if !map.is_empty() {
                let hash = self.new_hash(map);
                out.push(hash);
            }
        }
        out
    }

    // ---- exceptions -------------------------------------------------------

    pub fn set_pending_exc(&mut self, v: Value) {
        self.pending_exc = Some(v);
    }
    pub fn take_pending_exc(&mut self) -> Option<Value> {
        self.pending_exc.take()
    }
    /// Whether a raised exception is currently pending (an `Err` in flight is a
    /// real raise, not a soft "bareword isn't a method" signal).
    pub fn has_pending_exc(&self) -> bool {
        self.pending_exc.is_some()
    }
    /// The MRI context label for the innermost active frame: `'<main>'` at the top
    /// level, `'<DefClass>#<method>'` inside an instance method (an unqualified
    /// top-level `def` reports `Object#name`, matching MRI's `-e:1:in 'Object#f'`),
    /// and `'<DefClass>.<method>'` inside a class/singleton method (`def self.m`),
    /// matching MRI's `-e:1:in 'A.f'`.
    fn innermost_context(&self) -> String {
        // A block body is a frame MRI names, and it names it for where the block
        // was WRITTEN — `pr` created at the top level and called from inside a
        // method is still `block in <main>`. The label is pushed when the body is
        // entered (see `enter_block_ctx`) together with the frame depth at that
        // moment, so a method CALLED from inside the block, which does push a
        // frame, is correctly the innermost one instead.
        let blocks = BLOCK_CTX.with(|s| s.borrow().len());
        self.context_at(self.frames.len(), blocks)
    }

    /// The label of the frame that was innermost when `frames` method frames
    /// and `blocks` block bodies were live — `innermost_context` as of an
    /// earlier moment, which is how each frame of `caller` is named.
    pub fn context_at(&self, frames: usize, blocks: usize) -> String {
        let block = BLOCK_CTX.with(|s| {
            let s = s.borrow();
            blocks.checked_sub(1).and_then(|i| s.get(i).cloned())
        });
        if let Some((depth, label)) = block {
            if depth >= frames {
                return label;
            }
        }
        let frame = frames.checked_sub(1).and_then(|i| self.frames.get(i));
        self.scope_context(frame.map(|f| &f.scope))
    }

    /// MRI's label for a built-in method's own frame: `Array#each`, named for
    /// the module that defines it, or `Integer.sqrt` for a class method.
    pub fn builtin_frame_label(&self, recv: &Value, name: &str) -> String {
        if let Some(RObj::ClassRef(cls)) = self.obj(recv) {
            return format!("{cls}.{name}");
        }
        let owner = self
            .builtin_owner(recv, name)
            .map(str::to_string)
            .unwrap_or_else(|| self.class_of(recv));
        format!("{owner}#{name}")
    }

    /// MRI's context label for one scope: `<main>` at the top level, `C#m` in an
    /// instance method, `C.m` in a class/singleton method.
    fn scope_context(&self, scope: Option<&Scope>) -> String {
        match scope.and_then(|s| s.method_name.as_ref().map(|m| (s, m))) {
            // A class/module body runs as a synthetic method; MRI labels its
            // frame `<class:C>` / `<module:M>` by the short name.
            Some((s, m)) if m.starts_with("__class_body__") => {
                let cls = s.def_class.as_deref().unwrap_or("Object");
                let short = cls.rsplit("::").next().unwrap_or(cls);
                let kind = if self.is_module_name(cls) {
                    "module"
                } else {
                    "class"
                };
                format!("<{kind}:{short}>")
            }
            Some((s, m)) => {
                let cls = s.def_class.clone().unwrap_or_else(|| "Object".into());
                // A class/singleton method's `self` is the class ref itself.
                let sep = if matches!(self.obj(&s.self_obj), Some(RObj::ClassRef(_))) {
                    '.'
                } else {
                    '#'
                };
                format!("{cls}{sep}{m}")
            }
            None if scope.is_some_and(|s| self.required_tops.contains(&s.frame_id)) => {
                "<top (required)>".into()
            }
            None => "<main>".into(),
        }
    }

    /// The label MRI gives a block body written `depth` literals deep inside
    /// `scope`: `block in <main>`, `block (2 levels) in K#m`.
    fn block_context(&self, scope: &Scope, depth: u32) -> String {
        let inner = self.scope_context(Some(scope));
        if depth <= 1 {
            format!("block in {inner}")
        } else {
            format!("block ({depth} levels) in {inner}")
        }
    }
    /// Append one MRI-format backtrace frame (`<src>:<line>:in '<ctx>'`) for the
    /// in-flight exception. Called from `abort` as an exception unwinds through
    /// each chunk boundary, so frames accumulate innermost-first (MRI's print
    /// order). Stored in a side table keyed by the exception's heap id (not on the
    /// object), so `e.instance_variables`/inspect are unaffected and a
    /// `rescue`/re-raise still finds the trace. No-op when no exception is pending.
    /// The backtrace frames recorded for exception `exc` — by its raise and
    /// unwind, or by `set_backtrace` — or `None` for one never raised.
    pub fn exc_backtrace(&self, exc: &Value) -> Option<Vec<String>> {
        match exc {
            Value::Obj(id) => self.exc_backtraces.get(id).cloned(),
            _ => None,
        }
    }
    /// Freeze the backtrace exception `exc` has collected so far (it was just
    /// rescued), so raising it again does not extend it.
    pub fn seal_backtrace(&mut self, exc: &Value) {
        if let Value::Obj(id) = exc {
            self.sealed_backtraces.insert(*id);
        }
    }
    /// Replace the backtrace of exception `exc` (`Exception#set_backtrace`);
    /// `None` clears it, so `#backtrace` answers nil again.
    /// Whether exception `exc`'s backtrace is final (see `sealed_backtraces`).
    pub fn backtrace_sealed(&self, exc: &Value) -> bool {
        matches!(exc, Value::Obj(id) if self.sealed_backtraces.contains(id))
    }
    /// The `backtrace_locations` Array cached for `exc`, if one was built.
    pub fn exc_backtrace_locations(&self, exc: &Value) -> Option<Value> {
        match exc {
            Value::Obj(id) => self.exc_backtrace_locations.get(id).cloned(),
            _ => None,
        }
    }
    /// Cache `locs` as `exc`'s `backtrace_locations`; `None` drops the cache.
    pub fn set_exc_backtrace_locations(&mut self, exc: &Value, locs: Option<Value>) {
        if let Value::Obj(id) = exc {
            match locs {
                Some(v) => {
                    self.exc_backtrace_locations.insert(*id, v);
                }
                None => {
                    self.exc_backtrace_locations.remove(id);
                }
            }
        }
    }
    /// Whether `exc`'s backtrace was given as Strings by `set_backtrace`.
    pub fn is_string_backtrace(&self, exc: &Value) -> bool {
        matches!(exc, Value::Obj(id) if self.string_backtraces.contains(id))
    }
    /// Record whether `exc`'s backtrace came from `set_backtrace` Strings.
    pub fn set_string_backtrace(&mut self, exc: &Value, strings: bool) {
        if let Value::Obj(id) = exc {
            if strings {
                self.string_backtraces.insert(*id);
            } else {
                self.string_backtraces.remove(id);
            }
        }
    }
    pub fn set_exc_backtrace(&mut self, exc: &Value, frames: Option<Vec<String>>) {
        if let Value::Obj(id) = exc {
            match frames {
                Some(f) => {
                    self.exc_backtraces.insert(*id, f);
                    self.sealed_backtraces.insert(*id);
                }
                None => {
                    self.exc_backtraces.shift_remove(id);
                    self.sealed_backtraces.remove(id);
                }
            }
        }
    }
    pub fn record_backtrace_frame(&mut self, src: &str, line: u32) {
        let Some(Value::Obj(id)) = self.pending_exc else {
            return;
        };
        if self.sealed_backtraces.contains(&id) {
            return;
        }
        let ctx = self.innermost_context();
        self.exc_backtraces
            .entry(id)
            .or_default()
            .push(format!("{src}:{line}:in '{ctx}'"));
    }
    /// Whether the pending exception is being raised now — it has no
    /// backtrace yet, so the stack it is raised from is still to be taken.
    pub fn pending_exc_needs_backtrace(&self) -> bool {
        match self.pending_exc {
            Some(Value::Obj(id)) => {
                !self.sealed_backtraces.contains(&id) && !self.exc_backtraces.contains_key(&id)
            }
            _ => false,
        }
    }
    /// Give the pending exception the backtrace of the stack it was raised
    /// from — every frame, as MRI's `rb_ec_backtrace_object` takes it at the
    /// raise, not just the frames the unwind will pass on its way to a
    /// `rescue`. `stack` is [`raise_backtrace`]'s.
    pub fn record_raise_backtrace(&mut self, stack: Vec<LiveFrame>) {
        let Some(Value::Obj(id)) = self.pending_exc else {
            return;
        };
        let frames = stack
            .into_iter()
            .map(|f| format!("{}:{}:in '{}'", f.path, f.line, f.label))
            .collect();
        self.exc_backtraces.insert(id, frames);
        self.sealed_backtraces.insert(id);
    }
    /// Label a String with the encoding `name`, which must be canonical
    /// (`"ASCII-8BIT"`, `"US-ASCII"`, `"ISO-8859-1"`, or [`BROKEN_UTF8`]). A text
    /// String is read as its Latin-1 view (see [`RStr::set_encoding`]); UTF-8
    /// text is the unlabelled default, spelled [`RubyHost::clear_string_encoding`].
    pub fn set_string_encoding(&mut self, v: &Value, name: &'static str) {
        if let Some(RObj::Str(s)) = self.obj_mut(v) {
            s.set_encoding(name);
            self.byte_strings = true;
        }
    }
    /// Drop a String's encoding, its Latin-1 view becoming its UTF-8 text.
    pub fn clear_string_encoding(&mut self, v: &Value) {
        if let Some(RObj::Str(s)) = self.obj_mut(v) {
            s.clear_encoding();
        }
    }
    /// A byte String's encoding name, or `None` for UTF-8 text.
    pub fn string_encoding(&self, v: &Value) -> Option<&'static str> {
        self.rstr(v).and_then(RStr::encoding)
    }
    /// The `Encoding` object for the encoding table row `info` — one per
    /// encoding for the life of the VM, as MRI keeps one per encoding index.
    pub fn encoding_value(&mut self, info: &'static crate::encoding_table::EncodingInfo) -> Value {
        if let Some(v) = self.encoding_objects.get(info.name) {
            return v.clone();
        }
        let enc = self.new_object("Encoding");
        let nm = self.new_string(info.name.to_string());
        self.set_ivar_of(&enc, "name", nm);
        self.encoding_objects.insert(info.name, enc.clone());
        enc
    }
    /// Whether `info` has been loaded — at boot, or since by an operation
    /// that loads it (MRI's `must_encindex` / `rb_enc_from_index` callers).
    pub fn encoding_loaded(&self, info: &crate::encoding_table::EncodingInfo) -> bool {
        info.preloaded || self.loaded_encodings.contains(info.name)
    }
    pub fn load_encoding(&mut self, info: &'static crate::encoding_table::EncodingInfo) {
        self.loaded_encodings.insert(info.name);
    }
    /// Tag a String heap object as ASCII-8BIT/BINARY (`String#b`,
    /// `force_encoding("BINARY")`).
    pub fn mark_binary_string(&mut self, v: &Value) {
        self.set_string_encoding(v, "ASCII-8BIT");
    }
    /// Clear a String's BINARY tag (`force_encoding("UTF-8")` and friends).
    pub fn unmark_binary_string(&mut self, v: &Value) {
        self.clear_string_encoding(v);
    }
    /// The bytes a String holds (an empty vector for a non-String).
    pub fn string_bytes(&self, v: &Value) -> Vec<u8> {
        self.str_bytes(v).unwrap_or_default().to_vec()
    }
    /// A new String holding `content`.
    pub fn new_rstr(&mut self, content: RStr) -> Value {
        self.byte_strings |= content.encoding().is_some();
        self.alloc(RObj::Str(content))
    }
    /// A new String of `bytes` under the non-UTF-8 encoding `enc`.
    pub fn new_byte_string(&mut self, bytes: Vec<u8>, enc: &'static str) -> Value {
        if enc == BROKEN_UTF8 {
            return self.new_utf8_from_bytes(bytes);
        }
        self.new_rstr(RStr::Bytes(bytes, enc))
    }
    /// A UTF-8 String holding `bytes`: plain text when they are valid UTF-8,
    /// else a [`BROKEN_UTF8`] byte String.
    pub fn new_utf8_from_bytes(&mut self, bytes: Vec<u8>) -> Value {
        self.new_rstr(RStr::from_utf8(bytes))
    }
    /// Replace the content of the String `v` outright, bytes and encoding.
    pub fn set_rstr(&mut self, v: &Value, content: RStr) {
        let byte_string = content.encoding().is_some();
        if let Some(RObj::Str(slot)) = self.obj_mut(v) {
            *slot = content;
        }
        self.byte_strings |= byte_string;
    }
    /// Store `view` — the characters as the text String methods see them
    /// (see [`RStr::view`]) — under the label `enc` (`None` for UTF-8 text).
    pub fn set_str_as(&mut self, v: &Value, view: String, enc: Option<&'static str>) {
        let content = match enc {
            None => RStr::Text(view),
            Some(BROKEN_UTF8) => RStr::from_utf8(crate::rstr::latin1_to_bytes(&view)),
            Some(e) => RStr::Bytes(crate::rstr::latin1_to_bytes(&view), e),
        };
        self.set_rstr(v, content);
    }
    /// Re-store the UTF-8 String `v` as `bytes` (text when valid, else broken).
    pub fn set_utf8_bytes(&mut self, v: &Value, bytes: Vec<u8>) {
        self.set_rstr(v, RStr::from_utf8(bytes));
    }
    /// Whether any byte String has been made at all — the cheap test that lets
    /// the common all-text program skip asking about each argument.
    pub fn any_tagged_strings(&self) -> bool {
        self.byte_strings
    }
    /// `rb_reg_prepare_enc` for a `/…/n` Regexp whose source is ASCII: move it
    /// to the encoding of the String `str_enc` it is matched against, and
    /// answer whether MRI warns about it — on the match that moves it from
    /// another encoding to one that is not ASCII-8BIT, for a String that is
    /// not ASCII. A Regexp keeps US-ASCII through ASCII-only Strings.
    pub fn prepare_binary_regexp(
        &mut self,
        re: &Value,
        str_enc: &'static str,
        ascii: bool,
    ) -> bool {
        let Value::Obj(id) = re else {
            return false;
        };
        let cur = self
            .binary_regexp_encodings
            .get(id)
            .copied()
            .unwrap_or("US-ASCII");
        if cur == str_enc || (ascii && cur == "US-ASCII") {
            return false;
        }
        self.binary_regexp_encodings.insert(*id, str_enc);
        str_enc != "ASCII-8BIT" && !ascii
    }
    /// Whether a `/…/n` Regexp has been made (see `binary_regexps`).
    pub fn any_binary_regexps(&self) -> bool {
        self.binary_regexps
    }
    /// Whether `v` is a [`BROKEN_UTF8`] String.
    pub fn is_broken_utf8(&self, v: &Value) -> bool {
        self.string_encoding(v) == Some(BROKEN_UTF8)
    }
    /// Whether the String `v` is UTF-8 by label: text, or a broken byte String.
    fn utf8_labelled(&self, v: &Value) -> bool {
        matches!(self.string_encoding(v), None | Some(BROKEN_UTF8))
    }
    /// Whether a String heap object is tagged ASCII-8BIT/BINARY.
    pub fn is_binary_string(&self, v: &Value) -> bool {
        self.string_encoding(v) == Some("ASCII-8BIT")
    }
    /// `is_ascii_string`: whether the String `v` holds ASCII characters only,
    /// which no String does under an encoding that spells them differently.
    pub fn string_ascii_only(&self, v: &Value) -> bool {
        match self.rstr(v) {
            Some(s) => s.is_ascii_only(),
            None => self.str_ref(v).map_or(true, |s| s.is_ascii()),
        }
    }
    /// Whether two Strings of different encodings cannot be joined
    /// (`enc_compatible_latter`): an empty one yields, and so does an ASCII-only
    /// one unless the other's encoding does not spell ASCII.
    fn encodings_clash(&self, a: &Value, b: &Value) -> bool {
        let (Some(x), Some(y)) = (self.rstr(a), self.rstr(b)) else {
            return false;
        };
        let superset = |s: &RStr| s.encoding().map_or(true, ascii_superset);
        !x.bytes().is_empty()
            && !y.bytes().is_empty()
            && (!superset(x)
                || !superset(y)
                || !(self.string_ascii_only(a) || self.string_ascii_only(b)))
    }
    /// Give the freshly built String `out` the encoding of the String `src` it
    /// was derived from — the `String#+` / `String#*` half of the rule
    /// `dispatch_string` applies to method results.
    ///
    /// `src_ascii` is whether `src`'s own content is 7-bit clean, which decides the
    /// one case where MRI
    /// does NOT inherit: an ASCII-only non-UTF-8 receiver combined with
    /// non-ASCII text upgrades to UTF-8 (`"abc".b + "é"` is UTF-8, while
    /// `[255].pack("C*") + "a"` stays ASCII-8BIT).
    pub fn inherit_string_encoding(&mut self, out: &Value, src: &Value, src_ascii: bool) {
        self.inherit_string_encoding_with(out, src, src_ascii, None)
    }
    /// [`RubyHost::inherit_string_encoding`] for a two-operand op, where `other`
    /// is the operand being combined with `src`.
    ///
    /// MRI's `rb_enc_compatible` rule, measured on 4.0.6: the operand that
    /// carries NON-ASCII content decides the result's encoding, and when neither
    /// does the receiver decides. So
    ///
    /// ```text
    /// 110.chr + 248.chr   # => ASCII-8BIT — the non-ASCII operand decides
    /// "abc"   + 248.chr   # => ASCII-8BIT — even against a UTF-8 receiver
    /// 110.chr + "abc".b   # => US-ASCII   — both ASCII-only, receiver decides
    /// "abc"   + 110.chr   # => UTF-8      — likewise
    /// ```
    ///
    /// Reading the RESULT's content instead (what `other: None` falls back to,
    /// for the one-operand `String#*`) cannot make that distinction: it sees
    /// non-ASCII in `110.chr + 248.chr` and cannot tell whether it came from
    /// bytes or from text, which is the difference between `"n\xF8"` and `"nø"`.
    ///
    /// Two operands that both carry non-ASCII content decide nothing when their
    /// encodings differ; MRI raises rather than picking one. This is the
    /// `rb_enc_compatible` failure case, and it is reachable only from `String#+`
    /// — the one-operand ops have nothing to disagree with.
    ///
    /// ```text
    /// 248.chr + "é"    # => Encoding::CompatibilityError
    /// 248.chr + "a"    # => "\xF8a"  — the operand is ASCII, so it yields
    /// "abc".b + "é"    # => "abcé"   — the receiver is ASCII, so it yields
    /// ```
    pub fn check_encoding_compatible(&mut self, a: &Value, b: &Value) -> Result<(), String> {
        let (ae, be) = (self.string_encoding(a), self.string_encoding(b));
        if ae == be {
            return Ok(());
        }
        if !self.encodings_clash(a, b) {
            return Ok(());
        }
        let name = |e: Option<&'static str>| match e {
            // MRI spells ASCII-8BIT `BINARY (ASCII-8BIT)` in this message.
            Some("ASCII-8BIT") => "BINARY (ASCII-8BIT)".to_string(),
            Some(n) => n.to_string(),
            None => "UTF-8".to_string(),
        };
        Err(crate::builtins::raise_exc(
            "Encoding::CompatibilityError",
            &format!(
                "incompatible character encodings: {} and {}",
                name(ae),
                name(be)
            ),
        ))
    }
    pub fn inherit_string_encoding_with(
        &mut self,
        out: &Value,
        src: &Value,
        src_ascii: bool,
        other: Option<&Value>,
    ) {
        let out_ascii = self.as_str(out).map(|s| s.is_ascii()).unwrap_or(true);
        match self.decide_string_encoding(out_ascii, src, src_ascii, other) {
            Some(enc) => self.set_string_encoding(out, enc),
            None => self.clear_string_encoding(out),
        }
    }
    /// The encoding [`RubyHost::inherit_string_encoding_with`] gives a result
    /// whose content is ASCII-only exactly when `out_ascii`.
    pub fn decide_string_encoding(
        &self,
        out_ascii: bool,
        src: &Value,
        src_ascii: bool,
        other: Option<&Value>,
    ) -> Option<&'static str> {
        if !(src_ascii && self.string_ascii_only(src)) {
            self.string_encoding(src)
        } else {
            let other_decides = match other {
                Some(o) => !self.string_ascii_only(o),
                None => !out_ascii,
            };
            match (other_decides, other) {
                (true, Some(o)) => self.string_encoding(o),
                // Without the operand in hand, non-ASCII in the result is read
                // as UTF-8 text — the `String#*` case, where the only source of
                // content is the receiver, so this is reached only when the
                // receiver was ASCII-only and the result is not.
                (true, None) => None,
                (false, _) => self.string_encoding(src),
            }
        }
    }
    /// The status a pending `SystemExit` carries, if that is what is pending.
    ///
    /// `exit` raises rather than leaving the process where it stands, so an
    /// `ensure` above it runs and a `rescue SystemExit` can stop it; reaching
    /// the top uncaught is what makes it an exit. Both top levels ask this —
    /// [`run_main`] for the interpreter and `aot::run_embedded` for a
    /// standalone binary, which never runs `run_main`.
    pub fn pending_system_exit(&self) -> Option<i32> {
        let exc = self.pending_exc.clone()?;
        (self.class_of(&exc) == "SystemExit").then(|| match self.ivar_of(&exc, "status") {
            Value::Int(n) => n as i32,
            _ => 0,
        })
    }

    /// The signal a pending `SignalException` stands for.
    pub fn pending_signal_number(&self) -> Option<i32> {
        let exc = self.pending_exc.as_ref()?;
        if !self.is_a(exc, "SignalException") {
            return None;
        }
        match self.ivar_of(exc, "signo") {
            Value::Int(n) => Some(n as i32),
            _ => None,
        }
    }

    /// Register a `Kernel#at_exit` proc.
    pub fn register_at_exit(&mut self, p: Value) {
        self.at_exit_procs.push(p);
    }

    /// Build an exception object of `class` carrying `message`.
    pub fn new_exception(&mut self, class: &str, message: &str) -> Value {
        let msg = self.new_string(message.to_string());
        let mut ivars = IndexMap::new();
        ivars.insert("message".to_string(), msg);
        self.alloc(RObj::Object {
            class: class.to_string(),
            ivars,
        })
    }
    /// Whether `class` is (or descends from) a builtin exception class. The
    /// builtin roots are name-based (`*Error`, `Exception`, `StopIteration`);
    /// user classes are resolved through the superclass chain.
    pub fn is_exception_class(&self, class: &str) -> bool {
        fn builtin(n: &str) -> bool {
            n.ends_with("Error")
                || matches!(
                    n,
                    "Exception" | "StopIteration" | "SystemExit" | "SignalException" | "Interrupt"
                )
                || n.starts_with("Errno::")
        }
        let mut cur = Some(class.to_string());
        while let Some(name) = cur {
            if builtin(&name) {
                return true;
            }
            cur = self.superclass_of(&name);
        }
        false
    }
    /// Whether an exception of class `exc_class` is caught by a `rescue` naming
    /// `rescued` (walks the exception's superclass chain; unknown classes match
    /// generously so a bare `StandardError` rescue still fires).
    pub fn exc_matches(&self, exc_class: &str, rescued: &str) -> bool {
        if exc_class == rescued || rescued == "Exception" {
            return true;
        }
        // A name we have no record of cannot be placed in the tree — many
        // builtins report a failure by message alone. Treat it as a plain
        // StandardError so a bare `rescue` still fires.
        if !self.classes.contains_key(exc_class) && !is_builtin_exception_name(exc_class) {
            return rescued == "StandardError";
        }
        self.class_ancestry(exc_class).iter().any(|a| a == rescued)
    }
    pub fn begin_def(&self, id: usize) -> Option<BeginDef> {
        self.begins.get(id).cloned()
    }
    pub fn proc_def(&self, id: usize) -> ProcDef {
        self.procs[id].clone()
    }

    /// A proc template's calling shape, WITHOUT its compiled body.
    ///
    /// The block call path used to take `procs[id].clone()`, which copies the
    /// whole chunk, and then cloned the chunk a second time to run it — two full
    /// copies of the compiled body per block invocation. A block whose body was
    /// large but mostly unexecuted therefore ran 6.6x slower than a tiny one for
    /// the same number of iterations (200 K yields: 1.43 s vs 9.41 s of CPU).
    pub fn proc_sig(&self, id: usize) -> ProcSig {
        let p = &self.procs[id];
        ProcSig {
            params: p.params.clone(),
            splat: p.splat,
            arity: p.arity.clone(),
        }
    }

    // ---- truthiness / conversion -----------------------------------------

    /// Ruby truth: everything is true except `nil` and `false`.
    pub fn truthy(&self, v: &Value) -> bool {
        !matches!(v, Value::Undef | Value::Bool(false))
    }

    /// The `(heap id, elision marker)` MRI would use if rendering `v` re-entered
    /// `v` itself. `None` for everything that cannot contain itself — the
    /// overwhelmingly common case, and one heap lookup.
    fn cycle_marker(&self, v: &Value) -> Option<(u32, String)> {
        let Value::Obj(id) = v else { return None };
        let marker = match self.obj(v)? {
            RObj::Array(_) => "[...]".to_string(),
            RObj::Hash { .. } => "{...}".to_string(),
            RObj::Set(_) => "Set[...]".to_string(),
            RObj::Object { class, .. } if self.is_struct_class(class) => format!(
                "#<{} {class}:...>",
                if self.is_data_class(class) {
                    "data"
                } else {
                    "struct"
                }
            ),
            // An object reached again from its own instance variables:
            // `#<Node:0x… ...>`, as `rb_obj_inspect` answers under recursion.
            RObj::Object { class, .. } if self.is_plain_object(class) => {
                format!("#<{class}:{} ...>", self.object_address(v))
            }
            _ => return None,
        };
        Some((*id, marker))
    }

    /// A user-defined (or bare `Object`) instance that inspects through
    /// `Object#inspect` — not a Struct/Data, an exception, or one of the
    /// natively rendered library objects (`Encoding`, `OpenStruct`).
    pub(crate) fn is_plain_object(&self, class: &str) -> bool {
        (class == "Object" || self.classes.contains_key(class))
            && !self.is_struct_class(class)
            && !self.is_exception_class(class)
            && !matches!(class, "Encoding" | "OpenStruct")
    }

    /// The `0x…` that `Object#inspect` prints, 16 hex digits as on a 64-bit MRI,
    /// derived from the heap slot so it is stable for the object's lifetime.
    pub(crate) fn object_address(&self, v: &Value) -> String {
        let id = match v {
            Value::Obj(id) => *id as u64,
            _ => 0,
        };
        format!("0x{:016x}", Self::heap_address(id as u32))
    }

    /// `to_s` — the human string form used by `puts`/interpolation. Renders the
    /// MRI elision marker instead of recursing when a container holds itself.
    pub fn to_s(&mut self, v: &Value) -> String {
        let Some((id, marker)) = self.cycle_marker(v) else {
            return self.uncycled_to_s(v);
        };
        if self.rendering.contains(&id) {
            return marker;
        }
        self.rendering.push(id);
        let out = self.uncycled_to_s(v);
        self.rendering.pop();
        out
    }

    fn uncycled_to_s(&mut self, v: &Value) -> String {
        if is_main(v) {
            return "main".to_string();
        }
        match v {
            Value::Undef => String::new(),
            Value::Bool(b) => b.to_string(),
            Value::Int(n) => n.to_string(),
            Value::Float(f) => fmt_float(*f),
            Value::Str(s) => s.to_string(),
            Value::Obj(_) => match self.obj(v).cloned() {
                Some(RObj::Str(s)) => s.view().into_owned(),
                Some(RObj::Symbol(s)) => s,
                Some(RObj::BigInt(b)) => b.to_string(),
                Some(RObj::Rational(r)) => format!("{}/{}", r.numer(), r.denom()),
                Some(RObj::Complex { re, im }) => self.complex_to_s(&re, &im),
                Some(RObj::Set(map)) => {
                    let items: Vec<Value> = map.values().cloned().collect();
                    self.inspect_set(v, &items)
                }
                Some(RObj::Time(t)) => t.to_s(),
                // `Range#to_s` is each endpoint's `to_s` (a nil one is empty).
                Some(RObj::ObjRange { lo, hi, exclusive }) => format!(
                    "{}{}{}",
                    self.to_s(&lo),
                    if exclusive { "..." } else { ".." },
                    self.to_s(&hi)
                ),
                Some(RObj::Date { days }) => self.date_to_s(days),
                Some(RObj::DateTime(dt)) => dt.to_s(),
                Some(RObj::Db { .. }) => "#<SQLite3::Database>".to_string(),
                // `Fiddle::Pointer#to_s` reads the pointed-to memory as a C
                // string (matching MRI); the library/function handles render a
                // short description.
                Some(RObj::FiddleHandle { id }) => format!("#<Fiddle::Handle id={id}>"),
                Some(RObj::FiddleFunc { addr, .. }) => {
                    format!("#<Fiddle::Function ptr=0x{addr:x}>")
                }
                Some(RObj::FiddlePtr { addr, size, .. }) => fiddle_read_cstr_or_len(addr, size),
                // MRI nests one `#<Enumerator::Lazy: …>` per pipeline stage
                // around the object `.lazy` was called on, tagged with the
                // operation that added it.
                Some(RObj::Lazy { ops, origin, .. }) => {
                    let mut s = format!("#<Enumerator::Lazy: {}>", self.inspect(&origin));
                    for op in &ops {
                        s = format!("#<Enumerator::Lazy: {s}:{}>", self.lazy_op_tag(op));
                    }
                    s
                }
                Some(RObj::Enumerator {
                    buf,
                    method,
                    source,
                    ..
                }) => {
                    if let Some(l) = match v {
                        Value::Obj(id) => self.enum_labels.get(id),
                        _ => None,
                    } {
                        return l.clone();
                    }
                    // MRI shows `#<Enumerator: <receiver>:<method>>`. The receiver
                    // is the recorded source when there is one; otherwise the
                    // materialized values stand in for it (they match for the
                    // common Array case).
                    let recv = match source {
                        Some(s) => self.inspect(&s),
                        None => self.inspect_array(&buf),
                    };
                    format!("#<Enumerator: {recv}:{method}>")
                }
                Some(RObj::ArithSeq(s)) => s.desc.clone(),
                Some(RObj::EnumChain(parts)) => {
                    format!("#<Enumerator::Chain: {}>", self.inspect_array(&parts))
                }
                Some(RObj::Generator { label: Some(l), .. }) => l,
                Some(RObj::Generator { .. }) => format!(
                    "#<Enumerator: #<Enumerator::Generator:{}>:each>",
                    self.object_address(v)
                ),
                Some(RObj::Yielder { .. }) | Some(RObj::FiberYielder) => {
                    "#<Enumerator::Yielder>".to_string()
                }
                Some(RObj::Fiber { .. }) => "#<Fiber (created)>".to_string(),
                Some(RObj::Binding { .. }) => format!("#<Binding:{}>", self.object_address(v)),
                Some(RObj::Thread { id }) => {
                    let cell = &self.threads[id as usize];
                    let state = match &cell.control {
                        _ if cell.done => "dead",
                        Some(c) if c.is_sleeping() => "sleep_forever",
                        _ => "run",
                    };
                    let origin = match cell.origin.as_str() {
                        "" => String::new(),
                        o => format!(" {o}"),
                    };
                    let name = match self.ivar_of(v, "__name") {
                        Value::Undef => String::new(),
                        n => format!("@{}", self.to_s(&n)),
                    };
                    let state = state.trim_end_matches("_forever");
                    format!("#<Thread:{}{name}{origin} {state}>", self.object_address(v))
                }
                Some(RObj::IoHandle { id }) => self.io_inspect_str(id),
                // An endless/beginless Range stores its open side as an i64
                // sentinel, and MRI renders that side as NOTHING (`1..`, `..10`)
                // — printing the sentinel leaked `1..9223372036854775807`.
                Some(RObj::Range { lo, hi, exclusive }) => {
                    let lo = if lo == RANGE_BEGINLESS {
                        String::new()
                    } else {
                        lo.to_string()
                    };
                    let hi = if hi == RANGE_ENDLESS {
                        String::new()
                    } else {
                        hi.to_string()
                    };
                    format!("{lo}{}{hi}", if exclusive { "..." } else { ".." })
                }
                Some(RObj::FloatRange { lo, hi, exclusive }) => format!(
                    "{}{}{}",
                    fmt_float(lo),
                    if exclusive { "..." } else { ".." },
                    fmt_float(hi)
                ),
                Some(RObj::StrRange { lo, hi, exclusive }) => {
                    format!("{lo}{}{hi}", if exclusive { "..." } else { ".." })
                }
                Some(RObj::Array(items)) => self.inspect_array(&items),
                Some(RObj::Hash { map, .. }) => self.inspect_hash(&map),
                // proc.c `rb_block_to_s`: the address, then where a block
                // literal was written or `(&:sym)` for `Symbol#to_proc`, and
                // ` (lambda)` for a lambda.
                Some(RObj::Proc { is_lambda, .. }) => {
                    let at = match self.proc_source_location(v) {
                        Some((file, line)) => format!(" {file}:{line}"),
                        None => String::new(),
                    };
                    let lambda = if is_lambda { " (lambda)" } else { "" };
                    format!("#<Proc:{}{at}{lambda}>", self.object_address(v))
                }
                Some(RObj::SymProc(s)) => {
                    let sym = if plain_symbol_name(&s) {
                        format!(":{s}")
                    } else {
                        format!(":{}", inspect_string(&s))
                    };
                    format!("#<Proc:{}(&{sym}) (lambda)>", self.object_address(v))
                }
                Some(RObj::CycleProc(_))
                | Some(RObj::RaiseProc { .. })
                | Some(RObj::SeqProc(_))
                | Some(RObj::StepProc { .. })
                | Some(RObj::ProduceProc { .. })
                | Some(RObj::DeriveProc { .. }) => format!("#<Proc:{}>", self.object_address(v)),
                Some(RObj::Method {
                    recv,
                    name,
                    unbound,
                    ..
                }) => self.method_inspect(&recv, &name, unbound),
                Some(RObj::Regexp { source, flags, .. }) => {
                    let on: String = "mix".chars().filter(|c| flags.contains(*c)).collect();
                    let off: String = "mix".chars().filter(|c| !flags.contains(*c)).collect();
                    format!("(?{on}-{off}:{})", regex_expr_str(&source))
                }
                // MatchData#to_s is the whole matched substring (group 0).
                Some(RObj::MatchData { groups, .. }) => {
                    groups.first().and_then(|g| g.clone()).unwrap_or_default()
                }
                Some(RObj::ClassRef(n)) => n,
                Some(RObj::Object { class, ivars }) => {
                    // A struct prints `#<struct Name a=1, b=2>`; an exception
                    // object prints its message; other objects show their class.
                    // OpenStruct#to_s aliases inspect (`#<OpenStruct a=1, b=2>`).
                    // An Encoding object stringifies to its name (`"UTF-8"`).
                    if class == "Encoding" {
                        return match ivars.get("name") {
                            Some(n) => self.to_s(&n.clone()),
                            None => "#<Encoding>".to_string(),
                        };
                    }
                    if class == "OpenStruct" {
                        let body: Vec<String> = ivars
                            .iter()
                            .map(|(k, val)| format!("{k}={}", self.inspect(&val.clone())))
                            .collect();
                        return if body.is_empty() {
                            "#<OpenStruct>".to_string()
                        } else {
                            format!("#<OpenStruct {}>", body.join(", "))
                        };
                    }
                    if let Some((members, _)) = self.struct_def(&class) {
                        let parts: Vec<String> = members
                            .iter()
                            .map(|m| {
                                let v = ivars.get(m).cloned().unwrap_or(Value::Undef);
                                format!("{m}={}", self.inspect(&v))
                            })
                            .collect();
                        self.struct_inspect(&class, &parts)
                    } else if self.is_exception_class(&class) {
                        // `exc_to_s`: the message, or the class name without one.
                        match ivars.get("message") {
                            Some(Value::Undef) | None => class,
                            Some(m) => self.to_s(&m.clone()),
                        }
                    } else if self.is_plain_object(&class) {
                        // `Kernel#to_s`: `#<Foo:0x…>`, never the ivars.
                        format!("#<{class}:{}>", self.object_address(v))
                    } else {
                        format!("#<{class}>")
                    }
                }
                None => "nil".to_string(),
            },
            _ => String::new(),
        }
    }

    /// `inspect` — the debug form used by `p`/`inspect` (quotes strings). Shares
    /// `rendering` with `to_s`, so a struct whose member is the struct itself
    /// elides once no matter which of the two entered first.
    pub fn inspect(&mut self, v: &Value) -> String {
        let in_cycle = matches!(v, Value::Obj(id) if self.rendering.contains(id));
        if self.deferred.is_none() || in_cycle || !self.user_rendered(v) {
            return self.inspect_itself(v);
        }
        let under = self.rendering.clone();
        let deferred = self.deferred.get_or_insert_with(Vec::new);
        deferred.push((v.clone(), under));
        format!("{DEFERRED}{}{DEFERRED}", deferred.len() - 1)
    }

    /// Whether rendering `v` runs user code: its own `inspect`, an exception's
    /// own `to_s` (`exc_inspect` prints it), or the hook that picks which
    /// instance variables `Kernel#inspect` shows.
    fn user_rendered(&self, v: &Value) -> bool {
        self.has_own_inspect(v)
            || self.object_class(v).is_some_and(|cls| {
                self.find_method(&cls, INSPECTED_IVARS).is_some()
                    || (self.is_exception_class(&cls)
                        && (self.find_method(&cls, "to_s").is_some()
                            || self.find_singleton_method(v, "to_s").is_some()))
            })
    }

    /// Whether `v` answers `inspect` with user code.
    pub fn has_own_inspect(&self, v: &Value) -> bool {
        if let Some(cls) = self.classref_name(v) {
            return self.find_class_method_owner(&cls, "inspect").is_some();
        }
        self.find_singleton_method(v, "inspect").is_some()
            || self.find_singleton_define_method(v, "inspect").is_some()
            || self.user_class(v).is_some_and(|cls| {
                self.find_method(&cls, "inspect").is_some()
                    || self.find_define_method(&cls, "inspect").is_some()
                    || self.find_alias(&cls, "inspect").is_some()
            })
    }

    /// The built-in rendering of `v`, with a `DEFERRED index DEFERRED`
    /// placeholder for every value inside it that user code renders. Those come
    /// back in the order they were met: running them needs the host borrow this
    /// call holds. `ivars` restricts the instance variables shown.
    pub fn inspect_deferring(
        &mut self,
        v: &Value,
        ivars: Option<&[String]>,
    ) -> (String, Vec<(Value, Vec<u32>)>) {
        let outer = self.deferred.replace(Vec::new());
        let out = match (ivars, self.obj(v).cloned()) {
            (Some(shown), Some(RObj::Object { class, ivars })) => {
                let ivars = ivars
                    .into_iter()
                    .filter(|(k, _)| {
                        shown
                            .iter()
                            .any(|s| s.strip_prefix('@') == Some(k.as_str()))
                    })
                    .collect();
                self.inspect_ivars(v, &class, &ivars)
            }
            _ => self.inspect_itself(v),
        };
        let met = std::mem::replace(&mut self.deferred, outer).unwrap_or_default();
        (out, met)
    }

    /// Make `under` the values being rendered, answering the previous ones.
    pub fn swap_rendering(&mut self, under: Vec<u32>) -> Vec<u32> {
        std::mem::replace(&mut self.rendering, under)
    }

    fn inspect_ivars(&mut self, v: &Value, class: &str, ivars: &IndexMap<String, Value>) -> String {
        let mut out = format!("#<{class}:{}", self.object_address(v));
        for (i, (k, val)) in ivars.iter().enumerate() {
            out.push_str(if i == 0 { " " } else { ", " });
            out.push_str(&format!("@{k}={}", self.inspect(&val.clone())));
        }
        out.push('>');
        out
    }

    fn inspect_itself(&mut self, v: &Value) -> String {
        let Some((id, marker)) = self.cycle_marker(v) else {
            return self.inspect_uncycled(v);
        };
        if self.rendering.contains(&id) {
            return marker;
        }
        self.rendering.push(id);
        let out = self.inspect_uncycled(v);
        self.rendering.pop();
        out
    }

    fn inspect_uncycled(&mut self, v: &Value) -> String {
        if is_main(v) {
            return "main".to_string();
        }
        match v {
            Value::Undef => "nil".to_string(),
            Value::Str(s) => inspect_string(s),
            Value::Obj(_) => match self.obj(v).cloned() {
                // A string tagged with a non-UTF-8 encoding escapes by byte
                // (`"\xFF"`), not by codepoint (`"ÿ"`) — MRI picks the
                // form from the encoding, so `#inspect` has to consult the tag.
                Some(RObj::Str(RStr::Text(s))) => inspect_string(&s),
                Some(RObj::Str(RStr::Bytes(b, BROKEN_UTF8))) => inspect_broken_utf8(&b),
                Some(RObj::Str(RStr::Bytes(b, enc))) => inspect_encoded(&b, enc),
                Some(RObj::Symbol(s)) => {
                    if plain_symbol_name(&s) {
                        format!(":{s}")
                    } else {
                        format!(":{}", inspect_string(&s))
                    }
                }
                Some(RObj::BigInt(b)) => b.to_string(),
                Some(RObj::Rational(r)) => format!("({}/{})", r.numer(), r.denom()),
                // MRI's `Complex#inspect` inspects each part, so a Rational part
                // is parenthesized (`(11/25)`), and an imaginary part that does
                // not end in a digit takes an explicit `*i`.
                Some(RObj::Complex { re, im }) => {
                    let re_s = self.inspect(&re);
                    // The sign comes from the VALUE, not its rendering: a
                    // negative Rational inspects as `(-1/8)`, whose leading
                    // character is a paren.
                    let negative = self.as_f64(&im).is_some_and(|f| f < 0.0);
                    let mag_v = if negative {
                        self.num_op(NumOp::Sub, &Value::Int(0), &im)
                            .unwrap_or_else(|_| im.clone())
                    } else {
                        im.clone()
                    };
                    let (sign, mag) = (if negative { "-" } else { "+" }, self.inspect(&mag_v));
                    let unit = if mag.ends_with(|c: char| c.is_ascii_digit()) {
                        "i"
                    } else {
                        "*i"
                    };
                    format!("({re_s}{sign}{mag}{unit})")
                }
                Some(RObj::Set(map)) => {
                    let items: Vec<Value> = map.values().cloned().collect();
                    self.inspect_set(v, &items)
                }
                Some(RObj::Array(items)) => self.inspect_array(&items),
                Some(RObj::Hash { map, .. }) => self.inspect_hash(&map),
                Some(RObj::Regexp { source, flags, .. }) => {
                    // `n` (NOENCODING) follows the letter options; `u` is not shown.
                    let f: String = "mixn".chars().filter(|c| flags.contains(*c)).collect();
                    format!("/{}/{f}", regex_expr_str(&source))
                }
                // `Time#inspect` shows a fractional second (unlike `#to_s`).
                Some(RObj::Time(t)) => t.inspect(),
                Some(RObj::Date { days }) => self.date_inspect(days),
                Some(RObj::DateTime(dt)) => dt.inspect(),
                Some(RObj::Db { .. }) => "#<SQLite3::Database>".to_string(),
                Some(RObj::FiddleHandle { id }) => format!("#<Fiddle::Handle id={id}>"),
                Some(RObj::FiddleFunc { addr, .. }) => {
                    format!("#<Fiddle::Function ptr=0x{addr:x}>")
                }
                // `Fiddle::Pointer#inspect` shows the address and known byte size
                // (MRI: `#<Fiddle::Pointer ptr=0x… size=N>`).
                Some(RObj::FiddlePtr { addr, size, .. }) => {
                    format!("#<Fiddle::Pointer ptr=0x{addr:x} size={size}>")
                }
                // A String range inspects its endpoints with quotes: `"a".."e"`.
                Some(RObj::StrRange { lo, hi, exclusive }) => {
                    format!("{lo:?}{}{hi:?}", if exclusive { "..." } else { ".." })
                }
                // MRI `range_inspect`: a nil endpoint is left out, unless both are.
                Some(RObj::ObjRange { lo, hi, exclusive }) => {
                    let both_nil = matches!((&lo, &hi), (Value::Undef, Value::Undef));
                    let lo_s = match lo {
                        Value::Undef if !both_nil => String::new(),
                        _ => self.inspect(&lo),
                    };
                    let hi_s = match hi {
                        Value::Undef if !both_nil => String::new(),
                        _ => self.inspect(&hi),
                    };
                    format!("{lo_s}{}{hi_s}", if exclusive { "..." } else { ".." })
                }
                // A match made by a String pattern (`sub`/`gsub`/`scan` with a
                // String) carries no Regexp yet, and MRI `match_inspect` shows it
                // as `#<MatchData: TEXT>` — the whole match by `to_s`, no groups —
                // until `#regexp` builds one.
                Some(RObj::MatchData { groups, regexp, .. }) if self.as_str(&regexp).is_some() => {
                    let whole = groups.first().and_then(|g| g.clone()).unwrap_or_default();
                    format!("#<MatchData: {whole}>")
                }
                // `#<MatchData "ll" 1:"l">` — whole match then numbered groups.
                // MRI `match_inspect` labels a named group by its name.
                Some(RObj::MatchData { groups, names, .. }) => {
                    let whole = groups.first().and_then(|g| g.clone()).unwrap_or_default();
                    let mut out = format!("#<MatchData {whole:?}");
                    for (i, g) in groups.iter().enumerate().skip(1) {
                        let label = names
                            .iter()
                            .rev()
                            .find(|(_, idx)| *idx == i)
                            .map_or_else(|| i.to_string(), |(n, _)| n.clone());
                        match g {
                            Some(s) => out.push_str(&format!(" {label}:{}", inspect_string(s))),
                            None => out.push_str(&format!(" {label}:nil")),
                        }
                    }
                    out.push('>');
                    out
                }
                // `Exception#inspect` is NOT the message — MRI wraps it with the
                // class, which is what makes `p e` in a rescue body readable:
                //
                //   $ /opt/homebrew/opt/ruby/bin/ruby -e 'p RuntimeError.new("x")'
                //   #<RuntimeError: x>
                //   $ /opt/homebrew/opt/ruby/bin/ruby -e 'p ArgumentError.new("")'
                //   ArgumentError
                //   $ /opt/homebrew/opt/ruby/bin/ruby -e 'p RuntimeError.new("a\nb")'
                //   #<RuntimeError:"a\nb">
                //
                // An empty message degrades to the bare class name, and a
                // multi-line one is inspected (and loses the space) so the form
                // stays on one line.
                Some(RObj::Object { class, ivars }) if self.is_exception_class(&class) => {
                    // No message is the class name (`exc_to_s`), so
                    // `RuntimeError.new` is `#<RuntimeError: RuntimeError>`.
                    let msg = match ivars.get("message") {
                        Some(Value::Undef) | None => class.clone(),
                        Some(m) => self.to_s(&m.clone()),
                    };
                    if msg.is_empty() {
                        class
                    } else if msg.contains('\n') {
                        format!("#<{class}:{}>", inspect_string(&msg))
                    } else {
                        format!("#<{class}: {msg}>")
                    }
                }
                // `Encoding#inspect` — MRI's `enc_inspect`: `#<Encoding:UTF-8>`, the
                // binary encoding as `BINARY (ASCII-8BIT)`, then ` (dummy)` for a
                // dummy encoding and ` (autoload)` for one not loaded yet.
                Some(RObj::Object { class, ivars }) if class == "Encoding" => {
                    let name = ivars
                        .get("name")
                        .map(|n| self.to_s(&n.clone()))
                        .unwrap_or_default();
                    let shown = if name == "ASCII-8BIT" {
                        "BINARY (ASCII-8BIT)"
                    } else {
                        &name
                    };
                    let (dummy, autoload) = match encoding_info(&name) {
                        Some(info) => (info.dummy, !self.encoding_loaded(info)),
                        None => (false, false),
                    };
                    format!(
                        "#<Encoding:{shown}{}{}>",
                        if dummy { " (dummy)" } else { "" },
                        if autoload { " (autoload)" } else { "" }
                    )
                }
                // `OpenStruct#inspect`: `#<OpenStruct a=1, b=2>` (ivars in order).
                Some(RObj::Object { class, ivars }) if class == "OpenStruct" => {
                    let body: Vec<String> = ivars
                        .iter()
                        .map(|(k, val)| format!("{k}={}", self.inspect(&val.clone())))
                        .collect();
                    if body.is_empty() {
                        "#<OpenStruct>".to_string()
                    } else {
                        format!("#<OpenStruct {}>", body.join(", "))
                    }
                }
                // `Object#inspect` (object.c `rb_obj_inspect`): the class, an
                // address, then every instance variable inspected —
                // `#<Point:0x000000010a1b2c38 @x=1, @y=2>`. It rendered the bare
                // `#<Point>`, hiding the state `p obj` exists to show. The address
                // is this object's heap slot, not MRI's pointer; no two runs of
                // MRI agree on it either.
                Some(RObj::Object { class, ivars }) if self.is_plain_object(&class) => {
                    self.inspect_ivars(v, &class, &ivars)
                }
                // A `keyword_init: true` struct class shows the option.
                Some(RObj::ClassRef(n))
                    if self.struct_def(&n).is_some_and(|(_, k)| k == Some(true)) =>
                {
                    format!("{n}(keyword_init: true)")
                }
                _ => self.uncycled_to_s(v),
            },
            _ => self.uncycled_to_s(v),
        }
    }

    /// `Set[1, 2]`, and `#<Sub: {1, 2}>` for an instance of a subclass.
    fn inspect_set(&mut self, set: &Value, items: &[Value]) -> String {
        let inner: Vec<String> = items.iter().map(|v| self.inspect(v)).collect();
        let inner = inner.join(", ");
        match self.user_class(set) {
            Some(cls) if cls != "Set" => format!("#<{cls}: {{{inner}}}>"),
            _ => format!("Set[{inner}]"),
        }
    }
    fn inspect_array(&mut self, items: &[Value]) -> String {
        let parts: Vec<String> = items.iter().map(|it| self.inspect(it)).collect();
        format!("[{}]", parts.join(", "))
    }
    fn inspect_hash(&mut self, map: &IndexMap<RKey, Value>) -> String {
        let parts: Vec<String> = map
            .iter()
            .map(|(k, v)| {
                let vs = self.inspect(v);
                format!("{}{vs}", self.hash_entry_prefix(k))
            })
            .collect();
        format!("{{{}}}", parts.join(", "))
    }
    /// What a hash entry writes BEFORE its value: `name: ` for a symbol key,
    /// `key => ` for every other kind.
    ///
    /// Shared with `builtins::inspect_of`, which has to render a hash itself
    /// when it holds an object whose class defines `inspect` — the key forms
    /// are the same either way, and one of them being a second copy is how they
    /// would drift.
    pub fn hash_entry_prefix(&mut self, k: &RKey) -> String {
        match k {
            // Ruby 3.4+ prints a symbol key as `name: value`; every other key
            // type keeps the `key => value` form.
            RKey::Sym(s) if !symbol_key_needs_quote(s) => format!("{s}: "),
            // A symbol key that needs quoting keeps the `key:` shorthand but
            // quotes the name: `{"a b": 1}`, as MRI does.
            RKey::Sym(s) => format!("{}: ", inspect_string(s)),
            _ => format!("{} => ", self.key_inspect(k)),
        }
    }

    pub fn key_inspect(&mut self, k: &RKey) -> String {
        match k {
            RKey::Int(n) => n.to_string(),
            RKey::Str(s) => inspect_string(s),
            RKey::ByteStr(s, enc) => {
                let v = self.key_to_value(&RKey::ByteStr(s.clone(), enc));
                self.inspect(&v)
            }
            RKey::Sym(s) if plain_symbol_name(s) => format!(":{s}"),
            RKey::Sym(s) => format!(":{}", inspect_string(s)),
            RKey::Bool(b) => b.to_string(),
            RKey::Nil => "nil".to_string(),
            RKey::FloatBits(b) => fmt_float(f64::from_bits(*b)),
            RKey::Class(n) => n.clone(),
            RKey::Array(ks) => {
                let parts: Vec<String> = ks.clone().iter().map(|k| self.key_inspect(k)).collect();
                format!("[{}]", parts.join(", "))
            }
            // Rendered in the canonical `Range#step` spelling. A Hash stores only
            // the KEY, not the object it was built from, so the `%` / `Numeric#step`
            // spellings a sequence may have inspected as are not recoverable here.
            RKey::ArithSeq(ks) => {
                let ks = ks.clone();
                let mut part = |i: usize| {
                    ks.get(i)
                        .map(|k| self.key_inspect(&k.clone()))
                        .unwrap_or_default()
                };
                let (b, e, st) = (part(0), part(1), part(2));
                let e = if e == "nil" { String::new() } else { e };
                let dots = if matches!(ks.get(3), Some(RKey::Bool(true))) {
                    "..."
                } else {
                    ".."
                };
                format!("(({b}{dots}{e}).step({st}))")
            }
            // `mix` order, matching `Regexp#inspect`.
            RKey::Regexp(source, bits) => {
                let flags: String = [(4, 'm'), (1, 'i'), (2, 'x')]
                    .iter()
                    .filter(|(b, _)| bits & b != 0)
                    .map(|(_, c)| *c)
                    .collect();
                format!("/{}/{flags}", regex_expr_str(source))
            }
            // Same open-side rendering the Range itself gets: an endless or
            // beginless side prints as nothing, never as the i64 sentinel.
            RKey::Range(lo, hi, excl) => {
                let lo = if *lo == RANGE_BEGINLESS {
                    String::new()
                } else {
                    lo.to_string()
                };
                let hi = if *hi == RANGE_ENDLESS {
                    String::new()
                } else {
                    hi.to_string()
                };
                format!("{lo}{}{hi}", if *excl { "..." } else { ".." })
            }
            RKey::StrRange(lo, hi, excl) => {
                format!("{lo:?}{}{hi:?}", if *excl { "..." } else { ".." })
            }
            RKey::FloatRange(lo, hi, excl) => format!(
                "{}{}{}",
                fmt_float(f64::from_bits(*lo)),
                if *excl { "..." } else { ".." },
                fmt_float(f64::from_bits(*hi))
            ),
            RKey::ObjRange(lo, hi, excl) => format!(
                "{}{}{}",
                self.key_inspect(lo),
                if *excl { "..." } else { ".." },
                self.key_inspect(hi)
            ),
            RKey::Identity(i) | RKey::Heap(_, KeyObj(i)) => self.inspect(&Value::Obj(*i)),
            // Hash/Set/BigInt/Rational/Complex keys have no shorthand rendering
            // of their own — rebuild the value and use the one `inspect`.
            k @ (RKey::Hash(_)
            | RKey::Set(_)
            | RKey::Big(_)
            | RKey::Rational(_)
            | RKey::Complex(..)) => {
                let v = self.key_to_value(&k.clone());
                self.inspect(&v)
            }
            // Only reachable through a container that keys itself, which the
            // renderer elides the same way.
            RKey::Recursive => "[...]".to_string(),
        }
    }

    fn class_name(&self, v: &Value) -> &'static str {
        match v {
            Value::Undef => "NilClass",
            Value::Bool(true) => "TrueClass",
            Value::Bool(false) => "FalseClass",
            Value::Int(_) => "Integer",
            Value::Float(_) => "Float",
            Value::Str(_) => "String",
            Value::Obj(_) => match self.obj(v) {
                Some(RObj::Str(_)) => "String",
                Some(RObj::BigInt(_)) => "Integer",
                Some(RObj::Rational(_)) => "Rational",
                Some(RObj::Complex { .. }) => "Complex",
                Some(RObj::Lazy { .. }) => "Enumerator::Lazy",
                Some(RObj::Enumerator { .. }) => "Enumerator",
                Some(RObj::ArithSeq(_)) => "Enumerator::ArithmeticSequence",
                Some(RObj::EnumChain(_)) => "Enumerator::Chain",
                Some(RObj::Generator { .. }) => "Enumerator",
                Some(RObj::Yielder { .. }) | Some(RObj::FiberYielder) => "Enumerator::Yielder",
                Some(RObj::Fiber { .. }) => "Fiber",
                Some(RObj::Binding { .. }) => "Binding",
                Some(RObj::Thread { .. }) => "Thread",
                Some(RObj::IoHandle { id }) => self
                    .io_handles
                    .get(*id as usize)
                    .map(|c| c.class_name())
                    .unwrap_or("IO"),
                Some(RObj::Time { .. }) => "Time",
                Some(RObj::Date { .. }) => "Date",
                Some(RObj::DateTime(_)) => "DateTime",
                Some(RObj::Db { .. }) => "SQLite3::Database",
                Some(RObj::FiddleHandle { .. }) => "Fiddle::Handle",
                Some(RObj::FiddleFunc { .. }) => "Fiddle::Function",
                Some(RObj::FiddlePtr { .. }) => "Fiddle::Pointer",
                Some(RObj::Set(_)) => "Set",
                Some(RObj::Array(_)) => "Array",
                Some(RObj::Hash { .. }) => "Hash",
                Some(RObj::Symbol(_)) => "Symbol",
                Some(RObj::Range { .. }) => "Range",
                Some(RObj::FloatRange { .. }) => "Range",
                Some(RObj::StrRange { .. }) => "Range",
                Some(RObj::ObjRange { .. }) => "Range",
                Some(RObj::Proc { .. })
                | Some(RObj::SymProc(_))
                | Some(RObj::CycleProc(_))
                | Some(RObj::RaiseProc { .. })
                | Some(RObj::SeqProc(_))
                | Some(RObj::StepProc { .. })
                | Some(RObj::ProduceProc { .. })
                | Some(RObj::DeriveProc { .. }) => "Proc",
                // An UnboundMethod is its own class in MRI, with its own surface
                // (`bind`/`bind_call` but no `call`/`receiver`), so it must not
                // report itself as a `Method`.
                Some(RObj::Method { unbound: true, .. }) => "UnboundMethod",
                Some(RObj::Method { .. }) => "Method",
                Some(RObj::Regexp { .. }) => "Regexp",
                Some(RObj::MatchData { .. }) => "MatchData",
                Some(RObj::ClassRef(n)) => {
                    if Self::is_refinement_class(n) {
                        "Refinement"
                    } else if self.is_module_name(n) {
                        "Module"
                    } else {
                        "Class"
                    }
                }
                Some(RObj::Object { .. }) => "Object",
                None => "Object",
            },
            _ => "Object",
        }
    }

    /// `Object#hash`: a stable integer hash consistent with `eql?`/`==` (equal
    /// values hash equally), derived from the value's canonical `RKey` — the same
    /// key Hash uses. So `"a".hash == "a".hash` and `[1,2].hash == [1,2].hash`,
    /// which gems' own hash-keyed caches (mustermann's `EqualityMap`) rely on.
    pub fn value_hash(&self, v: &Value) -> i64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        // A Time hashes by its exact instant, as `eql?` compares it.
        if let Some(RObj::Time(t)) = self.obj(v) {
            "Time".hash(&mut hasher);
            t.secs.hash(&mut hasher);
            return hasher.finish() as i64;
        }
        if let Some(instant) = self.date_instant(v) {
            "Date".hash(&mut hasher);
            instant.hash(&mut hasher);
            return hasher.finish() as i64;
        }
        self.to_key(v).hash(&mut hasher);
        hasher.finish() as i64
    }
    fn to_key(&self, v: &Value) -> RKey {
        let key = self.to_key_seen(v, &mut Vec::new());
        match (v, &key) {
            (_, RKey::Str(_) | RKey::ByteStr(..) | RKey::Sym(_) | RKey::Class(_)) => key,
            // An object without a representative is its own identity already.
            (Value::Obj(id), RKey::Identity(_)) if !self.user_key_canon.contains_key(id) => key,
            (Value::Obj(id), _) => RKey::Heap(Box::new(key), KeyObj(*id)),
            _ => key,
        }
    }

    /// `to_key`, carrying the stack of container heap ids already being keyed.
    /// A container that holds itself would otherwise recurse until the native
    /// stack overflows; MRI answers a finite `hash` for one, so the re-entry
    /// keys as [`RKey::Recursive`] and the walk terminates.
    fn to_key_seen(&self, v: &Value, seen: &mut Vec<u32>) -> RKey {
        if let Value::Obj(id) = v {
            if seen.contains(id) {
                return RKey::Recursive;
            }
            if matches!(
                self.obj(v),
                Some(RObj::Array(_) | RObj::Hash { .. } | RObj::Set(_) | RObj::Object { .. })
            ) {
                seen.push(*id);
                let k = self.to_key_inner(v, seen);
                seen.pop();
                return k;
            }
        }
        self.to_key_inner(v, seen)
    }

    fn to_key_inner(&self, v: &Value, seen: &mut Vec<u32>) -> RKey {
        match v {
            Value::Int(n) => RKey::Int(*n),
            // `0.0.eql?(-0.0)` is true in Ruby and the two are the SAME Hash key,
            // but their bit patterns differ — normalize the sign of zero away.
            Value::Float(f) => RKey::FloatBits(if *f == 0.0 {
                0f64.to_bits()
            } else {
                f.to_bits()
            }),
            Value::Bool(b) => RKey::Bool(*b),
            Value::Undef => RKey::Nil,
            Value::Str(s) => RKey::Str(s.to_string()),
            Value::Obj(_) => match self.obj(v) {
                Some(RObj::Str(s)) => match s.encoding() {
                    Some(enc) if !s.is_ascii_only() => RKey::ByteStr(s.view().into_owned(), enc),
                    _ => RKey::Str(s.view().into_owned()),
                },
                Some(RObj::Symbol(s)) => RKey::Sym(s.clone()),
                Some(RObj::ClassRef(n)) => RKey::Class(n.clone()),
                Some(RObj::Array(items)) => {
                    RKey::Array(items.iter().map(|e| self.to_key_seen(e, seen)).collect())
                }
                // A Hash and a Set are unordered for equality and hashing
                // (`{a: 1, b: 2}` equals `{b: 2, a: 1}` and hashes the same), so
                // both sort their entries into a canonical order before keying.
                Some(RObj::Hash { map, .. }) => {
                    let mut pairs: Vec<(RKey, RKey)> = map
                        .iter()
                        .map(|(k, v)| (k.clone(), self.to_key_seen(v, seen)))
                        .collect();
                    pairs.sort();
                    RKey::Hash(pairs)
                }
                Some(RObj::Set(items)) => {
                    let mut ks: Vec<RKey> = items.keys().cloned().collect();
                    ks.sort();
                    RKey::Set(ks)
                }
                // The non-`i64` numerics key by VALUE like every other number, so
                // `h[2**64]` and `h[Rational(1, 2)]` find their entry back. Each
                // keeps its own class, so `1`, `2**64`, `Rational(1, 1)` and
                // `Complex(1, 0)` remain four distinct keys as in Ruby.
                Some(RObj::BigInt(b)) => RKey::Big(b.clone()),
                Some(RObj::Rational(q)) => RKey::Rational(q.clone()),
                Some(RObj::Complex { re, im }) => {
                    let (re, im) = (re.clone(), im.clone());
                    RKey::Complex(
                        Box::new(self.to_key_seen(&re, seen)),
                        Box::new(self.to_key_seen(&im, seen)),
                    )
                }
                Some(RObj::ArithSeq(q)) => {
                    let (b, e, st, x) = (
                        q.begin.clone(),
                        q.end.clone(),
                        q.step.clone(),
                        q.exclude_end,
                    );
                    RKey::ArithSeq(vec![
                        self.to_key_seen(&b, seen),
                        self.to_key_seen(&e, seen),
                        self.to_key_seen(&st, seen),
                        RKey::Bool(x),
                    ])
                }
                Some(RObj::Range { lo, hi, exclusive }) => RKey::Range(*lo, *hi, *exclusive),
                Some(RObj::StrRange { lo, hi, exclusive }) => {
                    RKey::StrRange(lo.clone(), hi.clone(), *exclusive)
                }
                Some(RObj::FloatRange { lo, hi, exclusive }) => {
                    RKey::FloatRange(lo.to_bits(), hi.to_bits(), *exclusive)
                }
                Some(RObj::ObjRange { lo, hi, exclusive }) => {
                    let (lo, hi, exclusive) = (lo.clone(), hi.clone(), *exclusive);
                    RKey::ObjRange(
                        Box::new(self.to_key_seen(&lo, seen)),
                        Box::new(self.to_key_seen(&hi, seen)),
                        exclusive,
                    )
                }
                // A Struct/Data instance compares and hashes BY VALUE in Ruby —
                // two `P.new(1, 2)` are the same hash key and report the same
                // `hash` — so key it on its class plus its members.
                Some(RObj::Object { class, ivars }) if self.is_struct_class(class) => {
                    let mut parts = vec![RKey::Class(class.clone())];
                    parts.extend(ivars.values().map(|m| self.to_key_seen(m, seen)));
                    RKey::Array(parts)
                }
                // Keyed by the same `(source, options)` pair `eq_values`
                // compares, so `hash`/`eql?` stay consistent with `==`.
                Some(RObj::Regexp { source, flags, .. }) => {
                    RKey::Regexp(source.clone(), regex_option_bits(flags))
                }
                // Any other object hashes by IDENTITY (`Object#hash`/`#eql?`), or by
                // the representative `canon_user_keys` bound it to.
                _ => match v {
                    Value::Obj(id) => {
                        RKey::Identity(self.user_key_canon.get(id).copied().unwrap_or(*id))
                    }
                    _ => RKey::Nil,
                },
            },
            _ => RKey::Nil,
        }
    }
    fn key_to_value(&mut self, k: &RKey) -> Value {
        match k {
            RKey::Int(n) => Value::Int(*n),
            RKey::Str(s) => self.new_string(s.clone()),
            RKey::ByteStr(s, enc) => {
                let v = self.new_string(s.clone());
                self.set_string_encoding(&v, enc);
                v
            }
            RKey::Sym(s) => self.intern(s),
            RKey::Bool(b) => Value::Bool(*b),
            RKey::Nil => Value::Undef,
            RKey::FloatBits(b) => Value::Float(f64::from_bits(*b)),
            RKey::Class(n) => self.class_ref(n),
            RKey::Array(ks) => {
                let items: Vec<Value> = ks.clone().iter().map(|k| self.key_to_value(k)).collect();
                self.new_array(items)
            }
            RKey::ArithSeq(ks) => {
                let parts: Vec<Value> = ks.clone().iter().map(|k| self.key_to_value(k)).collect();
                let at = |i: usize| parts.get(i).cloned().unwrap_or(Value::Undef);
                self.arith_seq_from_parts(
                    at(0),
                    at(1),
                    at(2),
                    matches!(ks.get(3), Some(RKey::Bool(true))),
                )
            }
            RKey::Hash(pairs) => {
                let map: IndexMap<RKey, Value> = pairs
                    .clone()
                    .iter()
                    .map(|(k, v)| (k.clone(), self.key_to_value(v)))
                    .collect();
                self.new_hash(map)
            }
            RKey::Set(ks) => {
                let items: Vec<Value> = ks.clone().iter().map(|k| self.key_to_value(k)).collect();
                self.new_set(items)
            }
            RKey::Big(b) => self.new_bigint(b.clone()),
            RKey::Rational(q) => self.new_rational(q.clone()),
            RKey::Complex(re, im) => {
                let (re, im) = (self.key_to_value(re), self.key_to_value(im));
                self.new_complex(re, im)
            }
            RKey::Range(lo, hi, excl) => self.new_range(*lo, *hi, *excl),
            RKey::StrRange(lo, hi, excl) => self.new_str_range(lo.clone(), hi.clone(), *excl),
            RKey::ObjRange(lo, hi, excl) => {
                let (lo, hi) = (self.key_to_value(lo), self.key_to_value(hi));
                self.new_obj_range(lo, hi, *excl)
            }
            RKey::FloatRange(lo, hi, excl) => {
                self.new_float_range(f64::from_bits(*lo), f64::from_bits(*hi), *excl)
            }
            // Rebuilt with the flag letters in Ruby's canonical `mix` order, the
            // same order `to_s`/`inspect` render, so a Regexp taken back out of a
            // Hash key inspects exactly as the one put in.
            RKey::Regexp(source, bits) => {
                let flags: String = [(4, 'm'), (1, 'i'), (2, 'x')]
                    .iter()
                    .filter(|(b, _)| bits & b != 0)
                    .map(|(_, c)| *c)
                    .collect();
                // The source compiled once already; if the engine somehow
                // rejects it now there is no Regexp to answer with.
                self.new_regex(source, &flags).unwrap_or(Value::Undef)
            }
            RKey::Identity(i) | RKey::Heap(_, KeyObj(i)) => Value::Obj(*i),
            // A recursive container's key has no standalone value to rebuild;
            // the container it stands for is reachable from the outer key.
            RKey::Recursive => Value::Undef,
        }
    }

    /// MRI's `rb_cmperr`: the `ArgumentError` a `Comparable` operator raises
    /// when `<=>` answers nil.
    ///
    /// The operand is NAMED by `inspect` when it is a Float or a special
    /// constant — so a NaN reads `NaN` and `nil`/`:sym` read as themselves —
    /// and by its CLASS otherwise (`String`, `Array`, `Object`). MRI switches on
    /// `SPECIAL_CONST_P(y) || RB_FLOAT_TYPE_P(y)`; the equivalent here is a
    /// non-heap `Value` plus Symbol, which is a heap object here but a special
    /// constant there.
    pub fn cmp_failed(&mut self, recv: &Value, other: &Value) -> String {
        let by_inspect = match other {
            Value::Int(_) | Value::Float(_) | Value::Bool(_) | Value::Undef => true,
            _ => matches!(self.obj(other), Some(RObj::Symbol(_))),
        };
        let rhs = if by_inspect {
            self.inspect(other)
        } else {
            self.class_of(other)
        };
        crate::builtins::raise_exc(
            "ArgumentError",
            &format!("comparison of {} with {rhs} failed", self.class_of(recv)),
        )
    }

    // ---- numeric hook (Ruby semantics for non-native operands) ------------

    /// Called by fusevm when a native numeric op has a non-`Int`/`Float`
    /// operand: string/array `+`, string `*`, cross-type `==`, ordering.
    pub fn num_op(&mut self, op: NumOp, a: &Value, b: &Value) -> Result<Value, String> {
        use NumOp::*;
        // Equality is defined across every type pair.
        match op {
            Eq => return Ok(Value::Bool(self.eq_values(a, b))),
            Ne => return Ok(Value::Bool(!self.eq_values(a, b))),
            _ => {}
        }
        // Unary negation: the VM's `Negate` op forwards a heap number (BigInt or
        // Rational — the native Int/Float paths negate in-VM) here as
        // `(Neg, x, Undef)`. Preserve the operand's type.
        if matches!(op, Neg) {
            let rat = match self.obj(a) {
                Some(RObj::Rational(r)) => Some(r.clone()),
                _ => None,
            };
            if let Some(r) = rat {
                return Ok(self.new_rational(-r));
            }
            if let Some(x) = self.as_bigint(a) {
                return Ok(self.new_bigint(-x));
            }
            // `-2i` / `-Complex(1, 2)` — negate both parts.
            if let Some((re, im)) = self.complex_parts(a) {
                let nr = self.num_op(Sub, &Value::Int(0), &re)?;
                let ni = self.num_op(Sub, &Value::Int(0), &im)?;
                return Ok(self.new_complex(nr, ni));
            }
            // `String#-@` returns a frozen copy of the string (Ruby's frozen-
            // string operator); a mutable string is duped and frozen, an already
            // frozen one returns itself.
            if self.as_str(a).is_some() && matches!(a, Value::Obj(_)) {
                let c = if self.is_frozen(a) {
                    a.clone()
                } else {
                    self.dup_value(a)
                };
                self.freeze_value(&c);
                return Ok(c);
            }
            return match a {
                Value::Int(n) => Ok(Value::Int(n.wrapping_neg())),
                Value::Float(f) => Ok(Value::Float(-*f)),
                // MRI names the receiver `an instance of C` (or the bare
                // literal for nil/true/false), never by its class alone.
                _ => Err(format!(
                    "undefined method '-@' for {}",
                    self.receiver_phrase(a)
                )),
            };
        }
        // Integer arithmetic that overflowed `i64`, or that involves a value
        // already promoted to `BigInt`. Division/modulo floor toward negative
        // infinity, matching Ruby.
        if let (Some(x), Some(y)) = (self.as_bigint(a), self.as_bigint(b)) {
            use num_integer::Integer as _;
            use num_traits::Zero as _;
            let arith = match op {
                Add => Some(x.clone() + &y),
                Sub => Some(x.clone() - &y),
                Mul => Some(x.clone() * &y),
                Div if !y.is_zero() => Some(x.div_floor(&y)),
                Mod if !y.is_zero() => Some(x.mod_floor(&y)),
                _ => None,
            };
            if let Some(v) = arith {
                return Ok(self.new_bigint(v));
            }
            match op {
                Div | Mod => return Err("divided by 0".to_string()),
                Lt => return Ok(Value::Bool(x < y)),
                Gt => return Ok(Value::Bool(x > y)),
                Le => return Ok(Value::Bool(x <= y)),
                Ge => return Ok(Value::Bool(x >= y)),
                _ => {}
            }
        }
        // Rational takes `< <= > >=` from Comparable, so they are DERIVED from
        // `Rational#<=>`: when that answers nil the operator raises rather than
        // answering false. The two cases where it answers nil are a NaN operand
        // and an operand with no rational value at all.
        //
        // Only when the RECEIVER is the Rational. `Float::NAN < Rational(1, 2)`
        // is `Float#<`, which is plain IEEE and answers false without ever
        // consulting `<=>`, so the check cannot be written as "either side is a
        // NaN" -- it is asymmetric, exactly as MRI is.
        if matches!(op, Lt | Gt | Le | Ge) && matches!(self.obj(a), Some(RObj::Rational(_))) {
            let comparable = match b {
                Value::Float(f) => !f.is_nan(),
                Value::Int(_) => true,
                _ => self.as_rational(b).is_some(),
            };
            if !comparable {
                return Err(self.cmp_failed(a, b));
            }
        }
        // Rational arithmetic (an integer operand is promoted to a rational). A
        // Float operand instead demotes the rational to Float, matching Ruby.
        if matches!(self.obj(a), Some(RObj::Rational(_)))
            || matches!(self.obj(b), Some(RObj::Rational(_)))
        {
            // `Rational#%` is Numeric's `num_modulo` (`x - y * x.div(y)`): it
            // raises on any zero divisor, `0.0` included, and answers a Float
            // remainder against a Float. One implementation, in `Rational#modulo`.
            // An Integer receiver coerces to a Rational first (`int_modulo` ->
            // `rb_num_coerce_bin`), so `5 % Rational(0)` raises the same way.
            if matches!(op, Mod) && !matches!(a, Value::Float(_)) {
                let ra = match self.obj(a) {
                    Some(RObj::Rational(_)) => Some(a.clone()),
                    _ => self.as_rational(a).map(|r| self.new_rational(r)),
                };
                if let Some(ra) = ra {
                    return crate::builtins::dispatch(&ra, "modulo", std::slice::from_ref(b), None);
                }
            }
            if matches!(a, Value::Float(_)) || matches!(b, Value::Float(_)) {
                use num_traits::ToPrimitive as _;
                let to_f = |this: &Self, v: &Value| -> f64 {
                    match v {
                        Value::Float(f) => *f,
                        Value::Int(n) => *n as f64,
                        _ => this.as_rational(v).and_then(|r| r.to_f64()).unwrap_or(0.0),
                    }
                };
                let (af, bf) = (to_f(self, a), to_f(self, b));
                return Ok(match op {
                    Add => Value::Float(af + bf),
                    Sub => Value::Float(af - bf),
                    Mul => Value::Float(af * bf),
                    Div => Value::Float(af / bf),
                    Lt => Value::Bool(af < bf),
                    Gt => Value::Bool(af > bf),
                    Le => Value::Bool(af <= bf),
                    Ge => Value::Bool(af >= bf),
                    _ => Value::Float(af),
                });
            }
            if let (Some(x), Some(y)) = (self.as_rational(a), self.as_rational(b)) {
                use num_traits::Zero as _;
                let r = match op {
                    Add => Some(x.clone() + &y),
                    Sub => Some(x.clone() - &y),
                    Mul => Some(x.clone() * &y),
                    Div if !y.is_zero() => Some(x.clone() / &y),
                    // Ruby Rational#%: a - b*(a/b).floor (floored modulo).
                    Mod if !y.is_zero() => {
                        let q = (x.clone() / &y).floor();
                        Some(x.clone() - &y * q)
                    }
                    _ => None,
                };
                if let Some(v) = r {
                    return Ok(self.new_rational(v));
                }
                match op {
                    Lt => return Ok(Value::Bool(x < y)),
                    Gt => return Ok(Value::Bool(x > y)),
                    Le => return Ok(Value::Bool(x <= y)),
                    Ge => return Ok(Value::Bool(x >= y)),
                    _ => {}
                }
            }
        }
        // Float arithmetic. The VM computes Float ops inline and never routes
        // them here, so this path exists for the recursive COMPONENT operations
        // a Complex/Rational with a Float part makes (`Complex(1.5, 2.5) * 2`
        // multiplies `1.5` by `2` through `num_op`).
        let complex_side = matches!(self.obj(a), Some(RObj::Complex { .. }))
            || matches!(self.obj(b), Some(RObj::Complex { .. }));
        if !complex_side && (matches!(a, Value::Float(_)) || matches!(b, Value::Float(_))) {
            // ORDERING against a Float is exact in Ruby, so it must not go
            // through the `as_f64` promotion the arithmetic below uses: rounding
            // `10**52` to a double lands it exactly on `(10**52).to_f` and
            // reports `10**52 <= (10**52).to_f` as true, where MRI says false.
            if matches!(op, Lt | Gt | Le | Ge) {
                if let Some(ord) = self.exact_num_cmp(a, b) {
                    return Ok(Value::Bool(match op {
                        Lt => ord.is_lt(),
                        Gt => ord.is_gt(),
                        Le => ord.is_le(),
                        _ => ord.is_ge(),
                    }));
                }
            }
            if let (Some(x), Some(y)) = (self.as_f64(a), self.as_f64(b)) {
                let out = match op {
                    Add => Some(Value::Float(x + y)),
                    Sub => Some(Value::Float(x - y)),
                    Mul => Some(Value::Float(x * y)),
                    Div => Some(Value::Float(x / y)),
                    // A zero divisor falls through to the method send, which raises.
                    Mod => crate::builtins::flodivmod(x, y).map(|(_, m)| Value::Float(m)),
                    Pow => Some(Value::Float(x.powf(y))),
                    Lt => Some(Value::Bool(x < y)),
                    Gt => Some(Value::Bool(x > y)),
                    Le => Some(Value::Bool(x <= y)),
                    Ge => Some(Value::Bool(x >= y)),
                    _ => None,
                };
                if let Some(v) = out {
                    return Ok(v);
                }
            }
        }
        // Complex arithmetic: `(a+bi) op (c+di)`, promoting a real operand to
        // `(real, 0)`. Component operations recurse through `num_op` so the parts
        // keep their own numeric types.
        let real = |v: &Value| {
            matches!(v, Value::Int(_) | Value::Float(_)) || self.as_rational(v).is_some()
        };
        let complex_operands = [a, b]
            .into_iter()
            .all(|v| real(v) || self.complex_parts(v).is_some());
        if complex_side && complex_operands {
            let (ar, ai) = self
                .complex_parts(a)
                .unwrap_or_else(|| (a.clone(), Value::Int(0)));
            let (br, bi) = self
                .complex_parts(b)
                .unwrap_or_else(|| (b.clone(), Value::Int(0)));
            let result = match op {
                Add => Some((self.num_op(Add, &ar, &br)?, self.num_op(Add, &ai, &bi)?)),
                Sub => Some((self.num_op(Sub, &ar, &br)?, self.num_op(Sub, &ai, &bi)?)),
                Mul => {
                    // (ar*br - ai*bi) + (ar*bi + ai*br)i
                    let rr1 = self.num_op(Mul, &ar, &br)?;
                    let rr2 = self.num_op(Mul, &ai, &bi)?;
                    let re = self.num_op(Sub, &rr1, &rr2)?;
                    let ii1 = self.num_op(Mul, &ar, &bi)?;
                    let ii2 = self.num_op(Mul, &ai, &br)?;
                    let im = self.num_op(Add, &ii1, &ii2)?;
                    Some((re, im))
                }
                // Division is `Complex#/` (complex.c `f_divide`); a real
                // dividend first coerces to `Complex(x, 0)` as `rb_num_coerce_bin`
                // does through `Complex#coerce`.
                Div if self.complex_parts(a).is_some() => {
                    return crate::builtins::dispatch(a, "/", std::slice::from_ref(b), None);
                }
                Div if matches!(a, Value::Int(_) | Value::Float(_))
                    || self.as_rational(a).is_some() =>
                {
                    let lhs = self.new_complex(a.clone(), Value::Int(0));
                    return crate::builtins::dispatch(&lhs, "/", std::slice::from_ref(b), None);
                }
                _ => None,
            };
            if let Some((re, im)) = result {
                return Ok(self.new_complex(re, im));
            }
        }
        // String and Array operators.
        match (self.obj(a).cloned(), op) {
            // `String + x` demands a String. `to_s`-ing the operand made
            // `"a" + 1` answer `"a1"` where Ruby raises a TypeError.
            (Some(RObj::Str(s)), Add) => {
                let s = s.view().into_owned();
                // A broken UTF-8 operand joins another UTF-8 one by BYTES; the
                // result is text again when the two halves complete each other.
                if (self.is_broken_utf8(a) || self.is_broken_utf8(b))
                    && self.as_str(b).is_some()
                    && self.utf8_labelled(a)
                    && self.utf8_labelled(b)
                {
                    let mut bytes = self.string_bytes(a);
                    bytes.extend(self.string_bytes(b));
                    return Ok(self.new_utf8_from_bytes(bytes));
                }
                return match self.as_str(b) {
                    Some(bs) => {
                        self.check_encoding_compatible(a, b)?;
                        let out = self.new_string(format!("{s}{bs}"));
                        self.inherit_string_encoding_with(&out, a, s.is_ascii(), Some(b));
                        Ok(out)
                    }
                    None => Err(self.no_conversion(b, "String")),
                };
            }
            (Some(RObj::Str(s)), Mul) => {
                let s = s.view().into_owned();
                // MRI REFUSES a negative repeat count rather than treating it as
                // zero: `"x" * -1` is `ArgumentError: negative argument`.
                let raw = self.to_int_operand(b)?;
                if raw < 0 {
                    return Err(crate::builtins::raise_exc(
                        "ArgumentError",
                        "negative argument",
                    ));
                }
                let n = raw as usize;
                let out = self.new_string(s.repeat(n));
                self.inherit_string_encoding(&out, a, s.is_ascii());
                return Ok(out);
            }
            (Some(RObj::Str(s)), Lt | Gt | Le | Ge) => {
                if let Some(RObj::Str(bs)) = self.obj(b) {
                    return Ok(Value::Bool(cmp_ord(op, s.view().cmp(&bs.view()))));
                }
            }
            (Some(RObj::Symbol(s)), Lt | Gt | Le | Ge) => {
                if let Some(RObj::Symbol(t)) = self.obj(b) {
                    return Ok(Value::Bool(cmp_ord(op, s.as_str().cmp(t.as_str()))));
                }
            }
            (Some(RObj::Array(mut xs)), Add) => {
                let Some(RObj::Array(ys)) = self.obj(b).cloned() else {
                    return Err(self.no_conversion(b, "Array"));
                };
                xs.extend(ys);
                return Ok(self.new_array(xs));
            }
            // `Array - Array`: difference, preserving order and duplicates in the
            // left operand that are absent from the right. This is the NATIVE
            // arrival of `-`; `Array#difference` reaches the same operation
            // through method dispatch, and both must use `eql?` membership.
            (Some(RObj::Array(xs)), Sub) => {
                if let Some(RObj::Array(ys)) = self.obj(b).cloned() {
                    let kept: Vec<Value> = xs
                        .iter()
                        .filter(|v| !ys.iter().any(|w| self.eql_values(v, w)))
                        .cloned()
                        .collect();
                    return Ok(self.new_array(kept));
                }
                return Err(self.no_conversion(b, "Array"));
            }
            // `Array * String` is `join`; `Array * Integer` repeats. Anything
            // else converts with `to_int` and so is a TypeError.
            (Some(RObj::Array(xs)), Mul) => {
                if self.as_str(b).is_some() {
                    return crate::builtins::dispatch(a, "join", std::slice::from_ref(b), None);
                }
                // MRI REFUSES a negative repeat count rather than treating it as
                // zero: `"x" * -1` is `ArgumentError: negative argument`.
                let raw = self.to_int_operand(b)?;
                if raw < 0 {
                    return Err(crate::builtins::raise_exc(
                        "ArgumentError",
                        "negative argument",
                    ));
                }
                let n = raw as usize;
                let mut out = Vec::with_capacity(xs.len() * n);
                for _ in 0..n {
                    out.extend(xs.iter().cloned());
                }
                return Ok(self.new_array(out));
            }
            _ => {}
        }
        // `Time` arithmetic and comparison. `Time - Time` is the Float number of
        // seconds between them; `Time ± Numeric` shifts by that many seconds and
        // stays a `Time`. Comparisons order two times by their epoch seconds.
        if let Some(ta) = self.as_time(a) {
            use num_traits::ToPrimitive as _;
            match op {
                Sub => {
                    if let Some(tb) = self.as_time(b) {
                        let d = &ta.secs - &tb.secs;
                        return Ok(Value::Float(d.to_f64().unwrap_or(0.0)));
                    }
                    if let Some(n) = self.exact_num(b) {
                        return Ok(self.new_rtime(crate::rtime::RTime::new(&ta.secs - n, ta.zone)));
                    }
                }
                Add => {
                    if self.as_time(b).is_some() {
                        return Err(crate::builtins::raise_exc("TypeError", "time + time?"));
                    }
                    if let Some(n) = self.exact_num(b) {
                        return Ok(self.new_rtime(crate::rtime::RTime::new(&ta.secs + n, ta.zone)));
                    }
                }
                Lt | Gt | Le | Ge => {
                    if let Some(tb) = self.as_time(b) {
                        return Ok(Value::Bool(cmp_ord(op, ta.secs.cmp(&tb.secs))));
                    }
                }
                _ => {}
            }
        }
        // `Date` arithmetic. `Date - Date` is the Rational number of days between
        // them (matching MRI, which yields a `Rational`); `Date ± Integer` shifts
        // by whole days and stays a `Date`. Comparisons order by day count.
        if let Some(da) = self.date_days(a) {
            match op {
                Sub => {
                    if let Some(db) = self.date_days(b) {
                        let r = num_rational::BigRational::from(num_bigint::BigInt::from(da - db));
                        return Ok(self.new_rational(r));
                    }
                    if let Some(n) = as_int(b) {
                        return Ok(self.new_date(da - n));
                    }
                }
                Add => {
                    if let Some(n) = as_int(b) {
                        return Ok(self.new_date(da + n));
                    }
                }
                Lt | Gt | Le | Ge => {
                    if let Some(db) = self.date_days(b) {
                        return Ok(Value::Bool(cmp_ord(op, da.cmp(&db))));
                    }
                }
                _ => {}
            }
        }
        // `DateTime` arithmetic and the mixed `Date` / `DateTime` pairs.
        if self.as_datetime(a).is_some()
            || (self.date_days(a).is_some() && self.as_datetime(b).is_some())
        {
            match op {
                Sub | Add => {
                    let name = if matches!(op, Sub) { "-" } else { "+" };
                    return crate::builtins::dispatch(a, name, std::slice::from_ref(b), None);
                }
                Lt | Gt | Le | Ge => {
                    if let (Some(x), Some(y)) = (self.date_instant(a), self.date_instant(b)) {
                        return Ok(Value::Bool(cmp_ord(op, x.cmp(&y))));
                    }
                }
                _ => {}
            }
        }
        // Class comparison operators (`Integer < Numeric`): true when the left
        // class is a proper subclass, false when equal or an ancestor, nil when
        // the two classes are unrelated.
        if matches!(op, Lt | Gt | Le | Ge) {
            if let (Some(x), Some(y)) = (self.classref_name(a), self.classref_name(b)) {
                let res = match op {
                    Lt => self.class_lt(&x, &y),
                    Gt => self.class_lt(&y, &x),
                    Le if x == y => Some(true),
                    Le => self.class_lt(&x, &y),
                    Ge if x == y => Some(true),
                    _ => self.class_lt(&y, &x),
                };
                return Ok(match res {
                    Some(b) => Value::Bool(b),
                    None => Value::Undef,
                });
            }
            if self.classref_name(a).is_some() {
                return Err(crate::builtins::raise_exc(
                    "TypeError",
                    "compared with non class/module",
                ));
            }
        }
        if matches!(op, Add) && self.class_name(a) == "Enumerator::Lazy" {
            return crate::builtins::dispatch(a, "+", std::slice::from_ref(b), None);
        }
        // `Enumerator#+` (enumerator_plus): an `Enumerator::Chain` of both.
        if matches!(op, Add)
            && matches!(
                self.class_name(a),
                "Enumerator" | "Enumerator::ArithmeticSequence" | "Enumerator::Chain"
            )
        {
            return Ok(self.new_enum_chain(vec![a.clone(), b.clone()]));
        }
        // Set `+` (union) and `-` (difference) arrive as native Add/Sub; the
        // bitwise-named set operators (`|`/`&`/`^`) route through method dispatch.
        if matches!(op, Add | Sub) && self.as_set(a).is_some() {
            let name = if matches!(op, Add) { "|" } else { "-" };
            return crate::builtins::dispatch(a, name, std::slice::from_ref(b), None);
        }
        // A NUMERIC receiver reaching here means the operand could not be
        // coerced, which Ruby reports as a TypeError naming both sides — not as
        // a missing method on a class that plainly has `+`.
        if matches!(op, Add | Sub | Mul | Div | Mod | Pow) {
            let recv_class = self.class_of(a);
            if matches!(
                recv_class.as_str(),
                "Integer" | "Float" | "Rational" | "Complex"
            ) {
                return Err(format!(
                    "{} can't be coerced into {recv_class}",
                    self.coerce_operand_name(b)
                ));
            }
        }
        // An ORDERING operator on a Comparable receiver is not a missing method:
        // `<` is defined, it asked `<=>`, and `<=>` answered nil. MRI reports
        // that as `comparison of Integer with String failed`. Only the
        // arithmetic half of this fallthrough had its own diagnostic, so `1 + "a"`
        // named both sides while `1 < "a"` claimed Integer has no `<`.
        if matches!(op, Lt | Gt | Le | Ge) {
            let cls = self.class_of(a);
            let comparable = crate::arity_table::ancestry(&cls)
                .is_some_and(|anc| anc.contains(&"Comparable"))
                || self
                    .expanded_ancestry(&cls)
                    .iter()
                    .any(|c| c == "Comparable");
            if comparable && cls != "Complex" {
                return Err(self.cmp_failed(a, b));
            }
        }
        // Same phrasing as method dispatch: an arithmetic operator that the
        // receiver does not have is an ordinary NoMethodError.
        Err(format!(
            "undefined method '{}' for {}",
            num_op_name(op),
            self.receiver_phrase(a)
        ))
    }

    /// How MRI names an operand inside a coercion TypeError: `nil`, `true` and
    /// `false` by literal, a Symbol by its `:name` form, anything else by class.
    pub fn coerce_operand_name(&self, v: &Value) -> String {
        match v {
            Value::Undef => "nil".to_string(),
            Value::Bool(true) => "true".to_string(),
            Value::Bool(false) => "false".to_string(),
            // MRI's `coerce_failed` inspects special constants and Floats
            // (`3.0 can't be coerced into Integer`) and names other objects by
            // class.
            Value::Float(f) => fmt_float(*f),
            _ => match self.obj(v) {
                Some(RObj::Symbol(s)) => format!(":{s}"),
                _ => self.class_of(v),
            },
        }
    }

    /// MRI's `no implicit conversion of X into <target>`, for an operand that
    /// had to be of a particular class. `nil`/`true`/`false` are named by
    /// literal; everything else by class.
    pub fn no_conversion(&self, v: &Value, target: &str) -> String {
        let named = match v {
            Value::Undef => "nil".to_string(),
            Value::Bool(true) => "true".to_string(),
            Value::Bool(false) => "false".to_string(),
            _ => self.class_of(v),
        };
        format!("no implicit conversion of {named} into {target}")
    }

    /// MRI's implicit integer conversion for a NATIVE operator operand. A Float
    /// truncates; `nil` and everything else raise rather than silently reading
    /// as 0, which had made `"ab" * nil` answer `""`.
    pub fn to_int_operand(&self, v: &Value) -> Result<i64, String> {
        match v {
            Value::Int(n) => Ok(*n),
            Value::Float(f) => Ok(*f as i64),
            Value::Undef => Err("no implicit conversion from nil to integer".to_string()),
            // A bignum IS an Integer, so `no_conversion` produced "no implicit
            // conversion of Integer into Integer" -- the wrong class and a
            // sentence that says nothing. MRI rejects a too-wide integer by
            // WIDTH:
            //   $ ruby -e "'ab' * (2**70)"
            //   -e:1:in '<main>': bignum too big to convert into 'long' (RangeError)
            _ if as_int(v).is_none() && self.as_bigint(v).is_some() => Err(
                crate::builtins::raise_exc("RangeError", "bignum too big to convert into 'long'"),
            ),
            _ => as_int(v).ok_or_else(|| self.no_conversion(v, "Integer")),
        }
    }

    /// Structural equality (`==`).
    /// Ruby's OTHER equality. `==` coerces across the numeric classes
    /// (`1 == 1.0`, `1 == 1r`) while `eql?` — the half of the `hash`/`eql?` pair
    /// that Hash keys, `uniq`, the Array set operators and `Set` are all defined
    /// in terms of — does not. The rule is RECURSIVE: a container is `eql?` to
    /// another only when their corresponding elements are, so `[1].eql?([1.0])`
    /// is false even though `[1] == [1.0]`, and likewise one and two levels
    /// deeper. Anything that is neither a number nor a container falls through
    /// to `==`, which is what Ruby's default `eql?` amounts to for it.
    pub fn eql_values(&self, a: &Value, b: &Value) -> bool {
        // Same cycle guard `eq_values` carries, for the same reason: `eql?` is
        // the recursive half of the `hash`/`eql?` pair, so `uniq`, the Array set
        // operators and `Set` all reach it, and a self-referential container
        // walked without a guard aborts the process.
        if let (Value::Obj(x), Value::Obj(y)) = (a, b) {
            if self.is_container(a) && self.is_container(b) {
                let pair = (*x, *y);
                if EQL_PAIRS.with(|p| p.borrow().contains(&pair)) {
                    return true;
                }
                EQL_PAIRS.with(|p| p.borrow_mut().push(pair));
                let out = self.eql_values_uncycled(a, b);
                EQL_PAIRS.with(|p| {
                    p.borrow_mut().pop();
                });
                return out;
            }
        }
        self.eql_values_uncycled(a, b)
    }

    fn eql_values_uncycled(&self, a: &Value, b: &Value) -> bool {
        let numeric = |c: &str| matches!(c, "Integer" | "Float" | "Rational" | "Complex");
        let (ca, cb) = (self.class_of(a), self.class_of(b));
        if ca != cb && numeric(&ca) && numeric(&cb) {
            return false;
        }
        // `eql?` on ranges is strict about the endpoints' classes: an Integer
        // range is not `eql?` to the Float range with the same numbers.
        if matches!(
            (self.obj(a), self.obj(b)),
            (Some(RObj::Range { .. }), Some(RObj::FloatRange { .. }))
                | (Some(RObj::FloatRange { .. }), Some(RObj::Range { .. }))
        ) {
            return false;
        }
        if let Some(((l1, h1, e1), (l2, h2, e2))) = self.obj_range_pair(a, b) {
            return e1 == e2 && self.eql_values(&l1, &l2) && self.eql_values(&h1, &h2);
        }
        // Two user objects that `canon_user_keys` bound to one representative
        // were found `eql?` by their own `hash`/`eql?`.
        if let (Value::Obj(x), Value::Obj(y)) = (a, b) {
            if let (Some(rx), Some(ry)) = (self.user_key_canon.get(x), self.user_key_canon.get(y)) {
                if rx == ry {
                    return true;
                }
            }
        }
        match (self.obj(a), self.obj(b)) {
            (Some(RObj::Array(x)), Some(RObj::Array(y))) => {
                x.len() == y.len() && x.iter().zip(y).all(|(p, q)| self.eql_values(p, q))
            }
            // A Hash's KEYS are already `eql?`-strict — they are `RKey`s, where an
            // Integer and a Float never share a variant — so only the values need
            // the recursion.
            (Some(RObj::Hash { map: x, .. }), Some(RObj::Hash { map: y, .. })) => {
                x.len() == y.len()
                    && x.iter()
                        .all(|(k, v)| y.get(k).is_some_and(|w| self.eql_values(v, w)))
            }
            (Some(RObj::Complex { re: xr, im: xi }), Some(RObj::Complex { re: yr, im: yi })) => {
                self.eql_values(xr, yr) && self.eql_values(xi, yi)
            }
            // A Struct/Data instance is `eql?` when it is the same class and
            // every member is `eql?` — `S.new(1)` and `S.new(1.0)` are not.
            (
                Some(RObj::Object {
                    class: sa,
                    ivars: ia,
                }),
                Some(RObj::Object {
                    class: sb,
                    ivars: ib,
                }),
            ) if self.is_struct_class(sa) => {
                sa == sb
                    && ia.len() == ib.len()
                    && ia
                        .iter()
                        .all(|(k, v)| ib.get(k).is_some_and(|w| self.eql_values(v, w)))
            }
            _ => self.eq_values(a, b),
        }
    }

    /// A Float's EXACT integer value, or `None` when it has none — it is NaN,
    /// infinite, or carries a fractional part. This is what makes Ruby's
    /// `Integer == Float` exact rather than a lossy promotion of the Integer:
    /// `2**64 == 2.0**64` is true because `2.0**64` is exactly `2**64`, while
    /// `(2**64 + 1) == 2.0**64` is false and `(10**23) == 1e23` is false.
    fn exact_float_int(v: &Value) -> Option<num_bigint::BigInt> {
        use num_traits::FromPrimitive as _;
        let f = match v {
            Value::Float(f) => *f,
            _ => return None,
        };
        if !f.is_finite() || f.fract() != 0.0 {
            return None;
        }
        num_bigint::BigInt::from_f64(f)
    }

    /// Order two numbers EXACTLY, or `None` when one of them is not a finite
    /// number (NaN/infinity, or not a number at all) and so has no exact
    /// rational value to compare. Every finite double IS a rational, so a mixed
    /// Integer/Float pair never has to round either side.
    pub fn exact_num_cmp(&self, a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
        use std::cmp::Ordering::{Greater, Less};
        let exact = |v: &Value| match v {
            Value::Float(f) if f.is_finite() => num_rational::BigRational::from_float(*f),
            Value::Float(_) => None,
            _ => self.as_rational(v),
        };
        // An infinite Float against a finite exact number orders by its sign
        // (`rb_integer_float_cmp`): `Float::INFINITY > 10**400`, even though
        // `(10**400).to_f` is itself infinite.
        match (a, b) {
            (Value::Float(x), _) if x.is_infinite() => {
                exact(b)?;
                return Some(if *x > 0.0 { Greater } else { Less });
            }
            (_, Value::Float(y)) if y.is_infinite() => {
                exact(a)?;
                return Some(if *y > 0.0 { Less } else { Greater });
            }
            _ => {}
        }
        Some(exact(a)?.cmp(&exact(b)?))
    }

    /// MRI's `rb_equal`, which is what every collection SEARCH uses — not `==`.
    ///
    /// `rb_equal` answers true immediately when the two operands are the same
    /// VALUE, and only then asks `==`. The two differ on exactly one value: a
    /// NaN is not `==` itself, but it IS itself, so MRI answers
    ///
    /// ```text
    /// $ /opt/homebrew/opt/ruby/bin/ruby -e 'p [Float::NAN].include?(Float::NAN)'
    /// true
    /// ```
    ///
    /// while `Float::NAN == Float::NAN` stays false. Identity here is bit
    /// equality on the `Value`, which is what MRI's flonum comparison amounts to;
    /// it can only ever turn a false into a true, since anything `==` already
    /// accepts is unaffected.
    pub fn rb_equal(&self, a: &Value, b: &Value) -> bool {
        if let (Value::Float(x), Value::Float(y)) = (a, b) {
            if x.to_bits() == y.to_bits() {
                return true;
            }
        }
        self.eq_values(a, b)
    }

    pub fn eq_values(&self, a: &Value, b: &Value) -> bool {
        // Container equality is a structural walk, so a container that holds
        // itself would recurse until the native stack overflows. MRI's
        // `rb_exec_recursive_paired` answers TRUE for a pair it is already
        // deciding, which is why
        //
        //   $ /opt/homebrew/opt/ruby/bin/ruby -e 'a=[1];a<<a;b=[1];b<<b;p a==b'
        //   true
        //
        // The guard is only armed for containers: everything else is compared
        // by value in one step and cannot re-enter.
        if let (Value::Obj(x), Value::Obj(y)) = (a, b) {
            if self.is_container(a) && self.is_container(b) {
                let pair = (*x, *y);
                if EQ_PAIRS.with(|p| p.borrow().contains(&pair)) {
                    return true;
                }
                EQ_PAIRS.with(|p| p.borrow_mut().push(pair));
                let out = self.eq_values_uncycled(a, b);
                EQ_PAIRS.with(|p| {
                    p.borrow_mut().pop();
                });
                return out;
            }
        }
        self.eq_values_uncycled(a, b)
    }

    /// Whether `v` is one of the containers whose equality walk descends into
    /// elements, and so can reach itself. A PLAIN object is excluded: its
    /// equality is one step (or a user `==`), it cannot cycle, and arming the
    /// guard for it only risks a false positive.
    fn is_container(&self, v: &Value) -> bool {
        match self.obj(v) {
            Some(RObj::Array(_) | RObj::Hash { .. } | RObj::Set(_)) => true,
            Some(RObj::Object { class, .. }) => self.is_struct_class(class),
            _ => false,
        }
    }

    /// `(begin, end, exclusive)` of an Integer or Float range as `f64`s, an open
    /// end as infinity. Only meaningful for comparing two numeric ranges.
    /// Endpoints of a Range whose endpoints are objects (`1..2.5` keeps its
    /// Integer begin), paired with the other range value when it is any Range kind.
    fn obj_range_pair(&self, a: &Value, b: &Value) -> Option<(RangeEnds, RangeEnds)> {
        let is_obj = |v: &Value| matches!(self.obj(v), Some(RObj::ObjRange { .. }));
        if !is_obj(a) && !is_obj(b) {
            return None;
        }
        let parts = |v: &Value| match self.obj(v) {
            Some(RObj::ObjRange { lo, hi, exclusive }) => {
                Some((lo.clone(), hi.clone(), *exclusive))
            }
            Some(RObj::FloatRange { lo, hi, exclusive }) => {
                Some((Value::Float(*lo), Value::Float(*hi), *exclusive))
            }
            Some(RObj::Range { lo, hi, exclusive }) => {
                Some((Value::Int(*lo), Value::Int(*hi), *exclusive))
            }
            _ => None,
        };
        Some((parts(a)?, parts(b)?))
    }
    fn numeric_range_parts(&self, v: &Value) -> (f64, f64, bool) {
        match self.obj(v) {
            Some(RObj::Range { lo, hi, exclusive }) => (
                if *lo == RANGE_BEGINLESS {
                    f64::NEG_INFINITY
                } else {
                    *lo as f64
                },
                if *hi == RANGE_ENDLESS {
                    f64::INFINITY
                } else {
                    *hi as f64
                },
                *exclusive,
            ),
            Some(RObj::FloatRange { lo, hi, exclusive }) => (*lo, *hi, *exclusive),
            _ => (f64::NAN, f64::NAN, false),
        }
    }
    fn eq_values_uncycled(&self, a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Int(x), Value::Int(y)) => x == y,
            (Value::Float(x), Value::Float(y)) => x == y,
            // `Integer == Float` is EXACT in Ruby, at every Integer width. Below
            // 2**53 an `as f64` cast is lossless, so that stays the fast path;
            // above it the cast rounds and would report `3**34` equal to
            // `(3**34).to_f`, which MRI says is false.
            (Value::Int(x), Value::Float(y)) | (Value::Float(y), Value::Int(x)) => {
                if x.unsigned_abs() <= (1u64 << 53) {
                    *x as f64 == *y
                } else {
                    Self::exact_float_int(&Value::Float(*y))
                        .is_some_and(|f| f == num_bigint::BigInt::from(*x))
                }
            }
            (Value::Bool(x), Value::Bool(y)) => x == y,
            (Value::Undef, Value::Undef) => true,
            // An Integer range equals the Float range of the same numbers
            // (`(1..3) == (1..3.0)`): the endpoints compare with `==`.
            (Value::Obj(_), Value::Obj(_))
                if matches!(
                    (self.obj(a), self.obj(b)),
                    (Some(RObj::Range { .. }), Some(RObj::FloatRange { .. }))
                        | (Some(RObj::FloatRange { .. }), Some(RObj::Range { .. }))
                ) =>
            {
                let (l1, h1, e1) = self.numeric_range_parts(a);
                let (l2, h2, e2) = self.numeric_range_parts(b);
                e1 == e2 && l1 == l2 && h1 == h2
            }
            (Value::Obj(_), Value::Obj(_)) if self.obj_range_pair(a, b).is_some() => {
                let ((l1, h1, e1), (l2, h2, e2)) = self.obj_range_pair(a, b).unwrap();
                e1 == e2 && self.eq_values(&l1, &l2) && self.eq_values(&h1, &h2)
            }
            // Rational equality (also equal to an integer of the same value —
            // `as_rational` converts an Integer of either width, which is why
            // this arm comes BEFORE the BigInt one: `2**64 == Rational(2**64, 1)`
            // has a BigInt on the left and only the rational path can answer it).
            // Against a Float, MRI's `Rational#==` really does go through
            // `to_f`, so `Rational(1, 3) == 1.0/3` is true.
            _ if matches!(self.obj(a), Some(RObj::Rational(_)))
                || matches!(self.obj(b), Some(RObj::Rational(_))) =>
            {
                match (self.as_rational(a), self.as_rational(b)) {
                    (Some(x), Some(y)) => x == y,
                    _ => match (self.as_f64(a), self.as_f64(b)) {
                        (Some(x), Some(y)) => x == y,
                        _ => false,
                    },
                }
            }
            // Integer equality across the i64/BigInt boundary (a promoted BigInt
            // is never equal to an i64, since it never holds an in-range value,
            // but two BigInts or a BigInt vs Int compare by value). Against a
            // Float, MRI compares EXACTLY rather than converting the Integer —
            // `(10**23) == 1e23` is false where `(10**23).to_f == 1e23` is true
            // — so the Float is the side that has to convert, and it only can
            // when it is finite and has no fractional part.
            _ if matches!(self.obj(a), Some(RObj::BigInt(_)))
                || matches!(self.obj(b), Some(RObj::BigInt(_))) =>
            {
                match (self.as_bigint(a), self.as_bigint(b)) {
                    (Some(x), Some(y)) => x == y,
                    (Some(x), None) => Self::exact_float_int(b).is_some_and(|y| x == y),
                    (None, Some(y)) => Self::exact_float_int(a).is_some_and(|x| x == y),
                    (None, None) => false,
                }
            }
            // A Complex equals a real number when its imaginary part is zero and
            // its real part is equal: `Complex(1, 0) == 1.0` is true.
            _ if matches!(self.obj(a), Some(RObj::Complex { .. }))
                != matches!(self.obj(b), Some(RObj::Complex { .. })) =>
            {
                let (cx, real) = match self.obj(a) {
                    Some(RObj::Complex { .. }) => (a, b),
                    _ => (b, a),
                };
                match self.complex_parts(cx) {
                    Some((re, im)) => {
                        self.eq_values(&im, &Value::Int(0)) && self.eq_values(&re, real)
                    }
                    None => false,
                }
            }
            _ => {
                let (oa, ob) = (self.obj(a), self.obj(b));
                match (oa, ob) {
                    // The same storage is the same bytes only under the same
                    // representation: a tagged (byte) String and a UTF-8 one
                    // holding non-ASCII never denote the same bytes, and two
                    // byte Strings under different labels are not comparable
                    // (`rb_str_comparable`), so `255.chr == "ÿ"` and
                    // `"\xff" == "\xff".b` are both false.
                    (Some(RObj::Str(x)), Some(RObj::Str(y))) => {
                        x.bytes() == y.bytes()
                            && (x.encoding() == y.encoding()
                                || x.bytes().is_empty()
                                || (x.is_ascii_only() && y.is_ascii_only()))
                    }
                    (Some(RObj::Symbol(x)), Some(RObj::Symbol(y))) => x == y,
                    (Some(RObj::Array(x)), Some(RObj::Array(y))) => {
                        // Element-wise through `rb_equal`, not `==`: MRI compares
                        // array elements with `rb_equal`, so `[NaN] == [NaN]` is
                        // true even though `NaN == NaN` is false.
                        x.len() == y.len() && x.iter().zip(y).all(|(p, q)| self.rb_equal(p, q))
                    }
                    // Hash equality is order-independent: same size and every key
                    // in `x` maps to an equal value in `y`.
                    (Some(RObj::Hash { map: x, .. }), Some(RObj::Hash { map: y, .. })) => {
                        x.len() == y.len()
                            && x.iter()
                                .all(|(k, v)| y.get(k).is_some_and(|w| self.eq_values(v, w)))
                    }
                    // Complex equality compares both parts.
                    (
                        Some(RObj::Complex { re: xr, im: xi }),
                        Some(RObj::Complex { re: yr, im: yi }),
                    ) => {
                        let (xr, xi, yr, yi) = (xr.clone(), xi.clone(), yr.clone(), yi.clone());
                        self.eq_values(&xr, &yr) && self.eq_values(&xi, &yi)
                    }
                    // Set equality is order-independent membership equality.
                    (Some(RObj::Set(x)), Some(RObj::Set(y))) => {
                        x.len() == y.len() && x.keys().all(|k| y.contains_key(k))
                    }
                    // Two Regexps are equal when their source and their options
                    // agree — `/a/ == /a/` is true even though each literal
                    // allocates its own object. Options compare as the NORMALIZED
                    // bitmask, not as the flag text, so `/a/im == /a/mi`. (MRI
                    // also compares the encoding; there is no per-Regexp encoding
                    // to compare here, so source and options decide it.)
                    (
                        Some(RObj::Regexp {
                            source: xs,
                            flags: xf,
                            ..
                        }),
                        Some(RObj::Regexp {
                            source: ys,
                            flags: yf,
                            ..
                        }),
                    ) => {
                        xs == ys
                            && regex_option_bits(xf) == regex_option_bits(yf)
                            && xf.contains('u') == yf.contains('u')
                    }
                    // Two Encoding objects are equal when they name the same
                    // encoding — MRI's encodings are shared singletons, so `==`
                    // compares by identity; we carry a fresh object per call and
                    // compare by name to the same effect.
                    (
                        Some(RObj::Object {
                            class: ca,
                            ivars: ia,
                        }),
                        Some(RObj::Object {
                            class: cb,
                            ivars: ib,
                        }),
                    ) if ca == "Encoding" && cb == "Encoding" => {
                        match (ia.get("name"), ib.get("name")) {
                            (Some(x), Some(y)) => self.eq_values(x, y),
                            _ => false,
                        }
                    }
                    // Two arithmetic sequences are equal when their four
                    // readers are — so `(1..10).step(3) == (1..10) % 3`, which
                    // MRI answers true even though the two `inspect` alike.
                    (Some(RObj::ArithSeq(x)), Some(RObj::ArithSeq(y))) => {
                        self.eq_values(&x.begin, &y.begin)
                            && self.eq_values(&x.end, &y.end)
                            && self.eq_values(&x.step, &y.step)
                            && x.exclude_end == y.exclude_end
                    }
                    // Two Ranges are equal when their endpoints and exclusivity
                    // match (integer, float, and string ranges each compare
                    // only against the same kind).
                    (
                        Some(RObj::Range {
                            lo: al,
                            hi: ah,
                            exclusive: ax,
                        }),
                        Some(RObj::Range {
                            lo: bl,
                            hi: bh,
                            exclusive: bx,
                        }),
                    ) => al == bl && ah == bh && ax == bx,
                    (
                        Some(RObj::FloatRange {
                            lo: al,
                            hi: ah,
                            exclusive: ax,
                        }),
                        Some(RObj::FloatRange {
                            lo: bl,
                            hi: bh,
                            exclusive: bx,
                        }),
                    ) => al == bl && ah == bh && ax == bx,
                    (
                        Some(RObj::StrRange {
                            lo: al,
                            hi: ah,
                            exclusive: ax,
                        }),
                        Some(RObj::StrRange {
                            lo: bl,
                            hi: bh,
                            exclusive: bx,
                        }),
                    ) => al == bl && ah == bh && ax == bx,
                    // Two class references are equal when they name the same
                    // class (`5.class == Integer`, `Integer == Integer`).
                    (Some(RObj::ClassRef(x)), Some(RObj::ClassRef(y))) => x == y,
                    // Two Times are equal when they name the same instant.
                    (Some(RObj::Time(x)), Some(RObj::Time(y))) => x.secs == y.secs,
                    // Two Dates are equal when they name the same day.
                    (Some(RObj::Date { days: x }), Some(RObj::Date { days: y })) => x == y,
                    // A DateTime equals a Date or DateTime naming the same instant.
                    (Some(RObj::DateTime(_)), _) | (_, Some(RObj::DateTime(_))) => {
                        self.date_instant(a) == self.date_instant(b)
                    }
                    // Two struct instances are equal when they share a class and
                    // all their members compare equal.
                    (
                        Some(RObj::Object {
                            class: cx,
                            ivars: ix,
                        }),
                        Some(RObj::Object { class: cy, .. }),
                    ) if cx == cy && self.struct_def(cx).is_some() => {
                        let members = self.struct_def(cx).unwrap().0;
                        let ix = ix.clone();
                        members.iter().all(|m| {
                            let bv = self.ivar_of(b, m);
                            self.eq_values(ix.get(m).unwrap_or(&Value::Undef), &bv)
                        })
                    }
                    // Two OpenStructs are equal when they carry the same
                    // attributes (name→value), order-independent like MRI.
                    (
                        Some(RObj::Object {
                            class: cx,
                            ivars: ix,
                        }),
                        Some(RObj::Object {
                            class: cy,
                            ivars: iy,
                        }),
                    ) if cx == "OpenStruct" && cy == "OpenStruct" => {
                        ix.len() == iy.len()
                            && ix
                                .iter()
                                .all(|(k, v)| iy.get(k).is_some_and(|w| self.eq_values(v, w)))
                    }
                    _ => matches!((a, b), (Value::Obj(i), Value::Obj(j)) if i == j),
                }
            }
        }
    }
}

/// Format an `f64` the way Ruby prints a Float (always shows a decimal point).
/// Ruby's `String#inspect`: wrap in double quotes and escape with Ruby's rules —
/// the named escapes `\a\b\t\n\v\f\r\e`, `\uXXXX` (4-digit uppercase) for other
/// control chars and `0x7f`, `\"`/`\\`, and `\#` when a `#` precedes `{`/`@`/`$`
/// (so the literal reads back unambiguously). Printable and multibyte UTF-8 is
/// verbatim.
/// Whether a Symbol's name can follow a bare `:` in `inspect` output. MRI
/// (`rb_enc_symname_type`, symbol.c) writes every other name quoted —
/// `:"weird sym"`, `:""`, `:"1a"` — so the form round-trips through `eval`.
pub fn plain_symbol_name(s: &str) -> bool {
    // Every operator method name is writable bare.
    const OPS: &[&str] = &[
        "+", "-", "*", "/", "%", "**", "==", "!=", "<", "<=", ">", ">=", "<=>", "===", "=~", "!~",
        "!", "~", "[]", "[]=", "<<", ">>", "&", "|", "^", "+@", "-@", "`",
    ];
    if OPS.contains(&s) {
        return true;
    }
    // MRI `is_special_global_name`: `$` and one punctuation character, `$-`
    // and one identifier character, or `$` and digits (`:$!`, `:$-w`, `:$12`).
    if let Some(rest) = s.strip_prefix('$') {
        let mut cs = rest.chars();
        let special = match cs.next() {
            Some(c) if "~*$?!@/\\;,.=:<>\"&`'+0".contains(c) => cs.next().is_none(),
            Some('-') => {
                matches!(cs.next(), Some(c) if c == '_' || c.is_alphanumeric())
                    && cs.next().is_none()
            }
            Some(c) if c.is_ascii_digit() => rest.chars().all(|c| c.is_ascii_digit()),
            _ => false,
        };
        if special {
            return true;
        }
    }
    // `@ivar` / `@@cvar` / `$gvar` keep their sigil; only a plain name may also
    // carry a trailing `?` (predicate), `!` (bang) or `=` (writer).
    let (sigil, body) = match s.strip_prefix("@@") {
        Some(rest) => (true, rest),
        None => match s.strip_prefix('@').or_else(|| s.strip_prefix('$')) {
            Some(rest) => (true, rest),
            None => (false, s),
        },
    };
    let core = match body.chars().last() {
        Some('?' | '!' | '=') if !sigil && body.chars().count() > 1 => &body[..body.len() - 1],
        _ => body,
    };
    let mut cs = core.chars();
    match cs.next() {
        Some(c) if c == '_' || c.is_alphabetic() => {}
        _ => return false,
    }
    cs.all(|c| c == '_' || c.is_alphanumeric())
}

/// hash.c `symbol_key_needs_quote`: whether a Symbol key is written quoted in
/// `Hash#inspect` (`{"a b": 1}`). Beyond the names a bare `:` cannot carry, a
/// sigiled or `!`-led name and any name ending in an operator character are
/// quoted, since `{<: 1}` or `{a=: 1}` would not read back as a key.
pub fn symbol_key_needs_quote(s: &str) -> bool {
    if s.is_empty() || !plain_symbol_name(s) || s.starts_with(['@', '$', '!']) {
        return true;
    }
    s.ends_with([
        '+', '-', '*', '/', '`', '%', '^', '&', '|', ']', '<', '=', '>', '~', '@',
    ])
}

/// The encoding a name or alias denotes, matched case-insensitively as MRI's
/// encoding name table is (`"utf-8"`, `"eucjp"`, `"binary"`). The
/// locale-dependent pseudo-names `locale`/`external`/`filesystem` resolve to
/// UTF-8, rubylang's fixed default external encoding; `internal` (no default
/// internal encoding) resolves to nothing.
pub fn encoding_info(name: &str) -> Option<&'static crate::encoding_table::EncodingInfo> {
    use crate::encoding_table::ENCODINGS;
    let name = match name.to_ascii_lowercase().as_str() {
        "locale" | "external" | "filesystem" => "UTF-8",
        _ => name,
    };
    ENCODINGS
        .iter()
        .find(|e| e.names.iter().any(|n| n.eq_ignore_ascii_case(name)))
}

pub fn inspect_string(s: &str) -> String {
    inspect_units(s.chars().map(Ok))
}

/// `String#inspect` of UTF-8 bytes some of which are not UTF-8: the characters
/// as `inspect_string` renders them, each invalid byte as `\xNN` (`"a\xFFé"`).
pub fn inspect_broken_utf8(bytes: &[u8]) -> String {
    inspect_units(bytes.utf8_chunks().flat_map(|chunk| {
        let chars = chunk.valid().chars().map(Ok);
        chars.chain(chunk.invalid().iter().map(|&b| Err(b)))
    }))
}

/// The inspect form of a UTF-8 String's characters, each `Ok(char)` or, for a
/// byte that is not part of a valid sequence, `Err(byte)`.
fn inspect_units(units: impl Iterator<Item = Result<char, u8>>) -> String {
    let mut out = String::from('"');
    let mut units = units.peekable();
    while let Some(unit) = units.next() {
        let c = match unit {
            Ok(c) => c,
            Err(b) => {
                out.push_str(&format!("\\x{b:02X}"));
                continue;
            }
        };
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '#' => {
                if matches!(units.peek(), Some(Ok('{' | '@' | '$'))) {
                    out.push_str("\\#");
                } else {
                    out.push('#');
                }
            }
            '\u{07}' => out.push_str("\\a"),
            '\u{08}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{0b}' => out.push_str("\\v"),
            '\u{0c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            '\u{1b}' => out.push_str("\\e"),
            // Anything MRI's `rb_enc_isprint` refuses, by its own Unicode
            // tables — the controls, unassigned code points (noncharacters
            // included), the line and paragraph separators — is escaped as
            // `\uXXXX`, or `\u{X}` past the BMP.
            c if !crate::unicode_tables::is_print(u32::from(c)) => {
                if u32::from(c) <= 0xFFFF {
                    out.push_str(&format!("\\u{:04X}", u32::from(c)));
                } else {
                    out.push_str(&format!("\\u{{{:X}}}", u32::from(c)));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Whether the encoding `name` spells the ASCII characters as ASCII.
pub(crate) fn ascii_superset(name: &str) -> bool {
    encoding_info(name).map_or(true, |info| info.ascii_compatible)
}

/// `String#inspect` of bytes under a non-UTF-8 encoding: ASCII characters as
/// themselves, any other as its code point (`\u00E9` in a Unicode encoding,
/// `\x{93FA}` or `\xE9` in another), a byte that is no character as `\xNN`.
fn inspect_encoded(bytes: &[u8], enc: &str) -> String {
    use crate::transcode::{code_of, Codec, Unit};
    let codec = match Codec::of(enc) {
        Some(codec)
            if !matches!(codec, Codec::Marked { .. })
                && !(codec.single_byte() && ascii_superset(enc)) =>
        {
            codec
        }
        _ => return inspect_string_bytes(&crate::rstr::bytes_to_latin1(bytes)),
    };
    let mut out = String::from("\"");
    let mut ascii = String::new();
    let flush = |ascii: &mut String, out: &mut String| {
        let quoted = inspect_string_bytes(ascii);
        out.push_str(&quoted[1..quoted.len() - 1]);
        ascii.clear();
    };
    for (unit, raw) in codec.units(bytes) {
        if let Unit::Char(c @ ('\x07'..='\r' | '\x1b' | ' '..='\x7f'), _) = unit {
            ascii.push(c);
            continue;
        }
        flush(&mut ascii, &mut out);
        match unit {
            Unit::Char(c, _) if codec.is_unicode() => match u32::from(c) {
                c @ 0..=0xFFFF => out.push_str(&format!("\\u{c:04X}")),
                c => out.push_str(&format!("\\u{{{c:X}}}")),
            },
            Unit::Char(..) | Unit::Undefined(_) if raw.len() > 1 => {
                out.push_str(&format!("\\x{{{:X}}}", code_of(raw)));
            }
            _ => raw
                .iter()
                .for_each(|b| out.push_str(&format!("\\x{b:02X}"))),
        }
    }
    flush(&mut ascii, &mut out);
    out.push('"');
    out
}

/// `String#inspect` for a string whose encoding is NOT UTF-8 (ASCII-8BIT or
/// US-ASCII — see [`RubyHost::string_encoding`]).
///
/// MRI escapes such a string by BYTE, not by codepoint: everything outside
/// printable ASCII that has no named escape comes out as `\xNN` in uppercase
/// hex, where [`inspect_string`] would emit the `\uXXXX` form MRI reserves for
/// UTF-8. Measured against MRI 4.0.6:
///
/// ```text
/// p 1.chr        # => "\x01"     (US-ASCII)   vs  p "\x01"  # => "" (UTF-8)
/// p 255.chr      # => "\xFF"     (ASCII-8BIT)
/// p "\x7f".b     # => "\x7F"
/// ```
///
/// The named escapes, the `"`/`\` pairs and the `#`-before-`{@$` guard are
/// shared with the UTF-8 form, because MRI applies those identically in both.
///
/// # Which bytes
///
/// Binary strings are built by `Integer#chr` and `Array#pack` under the Latin-1
/// convention this crate uses throughout for byte content (byte `NN` is stored
/// as `U+00NN` — see the `Array#pack` notes in `builtins.rs`), so a char in
/// `U+0000..=U+00FF` is emitted as the single byte it stands for. A char above
/// that range cannot have come from that convention and is emitted as its real
/// UTF-8 bytes, which is what MRI shows for text tagged binary
/// (`"日".b` is `"\xE6\x97\xA5"`).
///
/// The one case the two readings collide on is `U+0080..=U+00FF` reached by
/// tagging genuine text (`"È".b`: MRI says `"\xC3\x88"`, the Latin-1 reading
/// says `"\xC8"`). That ambiguity is inherent to storing byte strings as UTF-8
/// and is the same one already documented for `String#bytes` vs `Array#pack`;
/// resolving it needs a real ASCII-8BIT representation, not a different escape.
pub fn inspect_string_bytes(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '#' => {
                if matches!(chars.peek(), Some('{') | Some('@') | Some('$')) {
                    out.push_str("\\#");
                } else {
                    out.push('#');
                }
            }
            '\u{07}' => out.push_str("\\a"),
            '\u{08}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{0b}' => out.push_str("\\v"),
            '\u{0c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            '\u{1b}' => out.push_str("\\e"),
            ' '..='~' => out.push(c),
            c if (c as u32) <= 0xff => out.push_str(&format!("\\x{:02X}", c as u32)),
            c => {
                let mut buf = [0u8; 4];
                for b in c.encode_utf8(&mut buf).as_bytes() {
                    out.push_str(&format!("\\x{b:02X}"));
                }
            }
        }
    }
    out.push('"');
    out
}

/// The shortest round-tripping decimal digit string for `|f|`, plus the position
/// of the decimal point relative to it — the `digits` / `decpt` pair MRI gets
/// from `ruby_dtoa(value, 0, 0, ...)`.
///
/// Rust's `{:e}` already emits the shortest representation that round-trips, so
/// the digits are read off it and the exponent shifted by one (`{:e}` puts the
/// point after the first digit, `decpt` puts it before them all).
///
/// The two disagree only when two shortest strings both round-trip and sit
/// EXACTLY as far from the value: `{:e}` rounds that tie up, while `dtoa`'s
/// final "round off last digit" step (`j == 0 && dig & 1` bumps) keeps the
/// even last digit. `1e15 + 0.25` (exactly `…000.25`) is `1000000000000000.2`
/// in MRI, not `.3`.
fn dtoa_shortest(f: f64) -> (String, i32) {
    let s = format!("{:e}", f.abs());
    let (mant, exp) = s.split_once('e').unwrap_or((s.as_str(), "0"));
    let decpt = exp.parse::<i32>().unwrap_or(0) + 1;
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    (dtoa_tie_to_even(f.abs(), digits, decpt), decpt)
}

/// Given the shortest round-tripping `digits` (point at `decpt`) for `f >= 0`,
/// swap an odd last digit for its even neighbour when that neighbour has the
/// same length, also round-trips, and is exactly as close to `f`.
fn dtoa_tie_to_even(f: f64, digits: String, decpt: i32) -> String {
    use num_bigint::BigInt;
    use num_rational::BigRational;
    use num_traits::Signed as _;
    let last = digits.as_bytes()[digits.len() - 1];
    if (last - b'0') % 2 == 0 || !f.is_finite() {
        return digits;
    }
    let scale = decpt - digits.len() as i32;
    // The even neighbours differ from `digits` in the last digit only (an odd
    // digit never carries), so they are cheap to build; most do not even
    // round-trip, which rules a tie out before any exact arithmetic.
    let head = &digits[..digits.len() - 1];
    let Some(alt) = [last - 1, last + 1]
        .map(|b| format!("{head}{}", b as char))
        .into_iter()
        .find(|alt| format!("{alt}e{scale}").parse::<f64>() == Ok(f))
    else {
        return digits;
    };
    let exact = BigRational::from_float(f).unwrap();
    let value_of = |s: &str| {
        let d: BigInt = s.parse().unwrap();
        let ten = BigInt::from(10).pow(scale.unsigned_abs());
        if scale >= 0 {
            BigRational::from(d * ten)
        } else {
            BigRational::new(d, ten)
        }
    };
    if (value_of(&alt) - &exact).abs() == (value_of(&digits) - &exact).abs() {
        alt
    } else {
        digits
    }
}

/// `Float#to_s`, ported from MRI `flo_to_s` (numeric.c).
///
/// The choice between fixed and exponential notation is driven by the *shortest
/// representation*, not by magnitude: a value keeps fixed notation whenever the
/// decimal point falls inside the digit string (`decpt < digs`), however large
/// it is. That is why `1e15` prints as `1.0e+15` but `3333333333333333.5`, which
/// is larger, prints in full.
fn fmt_float(f: f64) -> String {
    if !f.is_finite() {
        return if f.is_nan() {
            "NaN".to_string()
        } else if f > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    /// `DBL_DIG` — past this many leading places MRI gives up on fixed notation.
    const DBL_DIG: i32 = 15;
    let (digits, decpt) = dtoa_shortest(f);
    let digs = digits.len() as i32;
    let mut out = if f.is_sign_negative() {
        "-".to_string()
    } else {
        String::new()
    };
    if decpt > 0 {
        if decpt < digs {
            // The point lands between digits: split the string there.
            let (int, frac) = digits.split_at(decpt as usize);
            out.push_str(int);
            out.push('.');
            out.push_str(frac);
            return out;
        }
        if decpt <= DBL_DIG {
            // Every digit is integral; pad out to the point and add a bare `.0`.
            out.push_str(&digits);
            out.extend(std::iter::repeat('0').take((decpt - digs) as usize));
            out.push_str(".0");
            return out;
        }
    } else if decpt > -4 {
        // A small magnitude still prints in full: `0.` then the leading zeros.
        out.push_str("0.");
        out.extend(std::iter::repeat('0').take((-decpt) as usize));
        out.push_str(&digits);
        return out;
    }
    // Exponential form: one digit, a point, the rest (or a filler `0`), then a
    // signed exponent padded to at least two digits.
    out.push_str(&digits[..1]);
    out.push('.');
    if digs > 1 {
        out.push_str(&digits[1..]);
    } else {
        out.push('0');
    }
    out.push_str(&format!("e{:+03}", decpt - 1));
    out
}

fn as_int(v: &Value) -> Option<i64> {
    match v {
        Value::Int(n) => Some(*n),
        Value::Float(f) => Some(*f as i64),
        _ => None,
    }
}

/// `Method#parameters` for a WRITTEN parameter list. Ruby fixes the order —
/// required positionals, optional positionals, `*rest`, post-splat required
/// positionals — so the `opt` count identifies which of the pre-splat names carry
/// defaults, and everything after the splat is required again. `kwsplat` is the
/// `**rest` name, or `Some("")` when the collector is present but its name was
/// desugared away (a block's, which the parser rewrites into a capture param).
/// The parameter list `method_inspect` writes from `Method#parameters`,
/// MRI's quirks included: an anonymous `**` after another parameter eats the
/// separator before it, and an anonymous `&` alone reads `...`.
fn method_params_signature(params: &[(&'static str, Option<String>)]) -> String {
    let is = |i: usize, kind: &str, name: &str| {
        params
            .get(i)
            .is_some_and(|(k, n)| *k == kind && n.as_deref() == Some(name))
    };
    let forwarding =
        params.len() == 3 && is(0, "rest", "*") && is(1, "keyrest", "**") && is(2, "block", "&");
    let mut out = String::new();
    for (i, (kind, name)) in params.iter().enumerate() {
        let name = name.clone().unwrap_or_else(|| {
            match *kind {
                "req" | "opt" => "_",
                "block" => "block",
                "nokey" => "nil",
                _ => "",
            }
            .to_string()
        });
        let cut_separator = |out: &mut String| {
            let keep = out.len().saturating_sub(2);
            out.truncate(keep);
        };
        match *kind {
            "req" => out.push_str(&name),
            "opt" => out.push_str(&format!("{name}=...")),
            "keyreq" => out.push_str(&format!("{name}:")),
            "key" => out.push_str(&format!("{name}: ...")),
            "rest" if name == "*" => out.push_str(if forwarding { "..." } else { "*" }),
            "rest" => out.push_str(&format!("*{name}")),
            "keyrest" if name != "**" => out.push_str(&format!("**{name}")),
            "keyrest" if i > 0 => cut_separator(&mut out),
            "keyrest" => out.push_str("**"),
            "block" if name == "&" && forwarding => cut_separator(&mut out),
            "block" if name == "&" => out.push_str("..."),
            "block" => out.push_str(&format!("&{name}")),
            "nokey" => out.push_str("**nil"),
            _ => {}
        }
        if i + 1 < params.len() {
            out.push_str(", ");
        }
    }
    out
}

fn written_params(
    params: &[String],
    shape: PositionalShape,
    kwnames: &[String],
    kwreq: &[String],
    kwsplat: Option<&str>,
    blockparam: Option<&str>,
) -> Vec<(&'static str, Option<String>)> {
    let PositionalShape { splat, opt, post } = shape;
    let mut out: Vec<(&'static str, Option<String>)> = Vec::new();
    // The optional params sit right before the `*rest`, or, without one,
    // right before the `post` trailing required params.
    let opt_end = splat.unwrap_or(params.len().saturating_sub(post));
    let opt_start = opt_end.saturating_sub(opt);
    for (i, p) in params.iter().enumerate() {
        let mut name = p.trim_start_matches('*').to_string();
        let kind = if Some(i) == splat {
            "rest"
        } else if (opt_start..opt_end).contains(&i) {
            "opt"
        } else {
            "req"
        };
        // A DESTRUCTURING parameter — `->(a, (b, c)) {}` — has no written name.
        // The parser gives it a synthetic one to bind against, and MRI reports
        // such a parameter as a one-element entry:
        //
        // ```console
        // $ /opt/homebrew/opt/ruby/bin/ruby -e 'p ->(a, (b, c)) {}.parameters'
        // [[:req, :a], [:req]]
        // ```
        if name == "__excess" {
            continue;
        }
        // An anonymous `*` (or the one `...` forwards through) is `:*`.
        if kind == "rest" && (name.is_empty() || name == crate::parser::FWD_REST) {
            name = "*".to_string();
        }
        let written =
            !name.starts_with("__destructure_") && name != crate::compiler::ATTR_WRITER_PARAM;
        out.push((kind, written.then_some(name)));
    }
    for k in kwnames {
        let kind = if kwreq.contains(k) { "keyreq" } else { "key" };
        out.push((kind, Some(k.clone())));
    }
    if let Some(ks) = kwsplat {
        if ks == crate::parser::NO_KEYWORDS_PARAM {
            out.push(("nokey", None));
        } else {
            let name = ks.trim_start_matches('*');
            let anon = name.is_empty()
                || name == crate::parser::FWD_KW
                || name == crate::parser::ANON_KWREST_PARAM
                || name == "__kwrest";
            out.push(("keyrest", Some(if anon { "**" } else { name }.to_string())));
        }
    }
    if let Some(bp) = blockparam {
        let name = bp.trim_start_matches('&');
        let anon = name.is_empty()
            || name == crate::parser::FWD_BLK
            || name == crate::parser::ANON_BLOCK_PARAM;
        out.push(("block", Some(if anon { "&" } else { name }.to_string())));
    }
    out
}

/// Remove duplicate entries from an ancestry list, keeping the first occurrence
/// (a module included at several levels appears once, at its earliest position).
fn dedup_keep_first(items: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    items
        .into_iter()
        .filter(|x| seen.insert(x.clone()))
        .collect()
}

/// Every installed gem's `lib/` directory, so `require "gem"` resolves like
/// RubyGems (modern Ruby auto-activates gem libs onto $LOAD_PATH). Gem roots come
/// from `GEM_HOME`/`GEM_PATH` (colon-separated) when set, else rubylang's own gem
/// home `~/.rubylang` — rubylang is self-contained and does not read a system MRI
/// install (`gem install` writes into `~/.rubylang`, see `gem.rs`). Each root
/// holds `gems/<name>-<ver>/`, whose `lib/` (when present) goes on the load path.
/// Best-effort — unreadable dirs are skipped silently.
fn gem_lib_dirs() -> Vec<String> {
    use std::path::PathBuf;
    let mut roots: Vec<PathBuf> = Vec::new();
    for var in ["GEM_HOME", "GEM_PATH"] {
        if let Ok(v) = std::env::var(var) {
            for p in v.split(':').filter(|s| !s.is_empty()) {
                roots.push(PathBuf::from(p));
            }
        }
    }
    if roots.is_empty() {
        // rubylang's own gem home: `~/.rubylang` holds `gems/` + `specifications/`
        // exactly like a RubyGems root, so the scan below reads it unchanged. No
        // MRI system path is consulted — the runtime is standalone.
        if let Some(home) = dirs::home_dir() {
            roots.push(home.join(".rubylang"));
        }
    }
    let mut libs = Vec::new();
    for root in roots {
        let spec_dir = root.join("specifications");
        if let Ok(rd) = std::fs::read_dir(root.join("gems")) {
            for e in rd.flatten() {
                let gem_dir = e.path();
                // A gem's real require dirs come from its gemspec's `require_paths`
                // (usually `["lib"]`, but some — concurrent-ruby — use a custom
                // path like `lib/concurrent-ruby`). Fall back to `lib`.
                let spec = spec_dir.join(format!("{}.gemspec", e.file_name().to_string_lossy()));
                let paths = gemspec_require_paths(&spec).unwrap_or_else(|| vec!["lib".into()]);
                for p in paths {
                    let lib = gem_dir.join(&p);
                    if lib.is_dir() {
                        libs.push(lib.to_string_lossy().into_owned());
                    }
                }
            }
        }
    }
    libs
}

/// Extract the quoted `require_paths` from a gemspec (`s.require_paths = ["lib",
/// "ext"]`), stripping `.freeze`. `None` if the file is unreadable or has no
/// `require_paths` line. A lightweight scan — gemspecs are Ruby, but this line is
/// a plain array literal in practice.
fn gemspec_require_paths(spec: &std::path::Path) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(spec).ok()?;
    let line = text.lines().find(|l| l.contains("require_paths"))?;
    let open = line.find('[')?;
    let close = line[open..].find(']')? + open;
    let inner = &line[open + 1..close];
    let paths: Vec<String> = inner
        .split(',')
        .filter_map(|part| {
            let p = part.trim().trim_end_matches(".freeze").trim();
            let p = p.trim_matches(|c| c == '"' || c == '\'');
            (!p.is_empty()).then(|| p.to_string())
        })
        .collect();
    (!paths.is_empty()).then_some(paths)
}

/// Whether `name` is a builtin exception class: one of MRI's own, or of a
/// library implemented natively here.
pub fn is_builtin_exception_name(name: &str) -> bool {
    name == "Exception" || builtin_exception_parent(name).is_some()
}

/// The direct superclass of a builtin exception class, as MRI's `error.c` and
/// its libraries declare it. None for `Exception`, which has no exception
/// parent, and for any other name.
fn builtin_exception_parent(name: &str) -> Option<&'static str> {
    Some(match name {
        // Direct children of Exception — deliberately NOT rescued by a bare
        // `rescue`, which is the whole point of keeping them off StandardError.
        "NoMemoryError"
        | "ScriptError"
        | "SecurityError"
        | "SignalException"
        | "StandardError"
        | "SystemExit"
        | "SystemStackError"
        | "Timeout::ExitException" => "Exception",
        "LoadError" | "NotImplementedError" | "SyntaxError" => "ScriptError",
        "Interrupt" => "SignalException",
        "ArgumentError"
        | "EncodingError"
        | "FiberError"
        | "IOError"
        | "IndexError"
        | "LocalJumpError"
        | "NameError"
        | "NoMatchingPatternError"
        | "RangeError"
        | "RegexpError"
        | "RuntimeError"
        | "SocketError"
        | "SystemCallError"
        | "ThreadError"
        | "TypeError"
        | "ZeroDivisionError"
        | "Math::DomainError"
        | "JSON::JSONError"
        | "Zlib::Error"
        | "SQLite3::Exception"
        | "Fiddle::Error" => "StandardError",
        // Every `Errno::*` is a SystemCallError, which is what makes
        // `rescue SystemCallError` catch a missing file the same way MRI does.
        n if n.starts_with("Errno::") => "SystemCallError",
        "UncaughtThrowError" | "Date::Error" => "ArgumentError",
        "EOFError" | "IO::TimeoutError" => "IOError",
        "KeyError" | "StopIteration" => "IndexError",
        "ClosedQueueError" | "Ractor::ClosedError" => "StopIteration",
        "NoMethodError" => "NameError",
        "FloatDomainError" => "RangeError",
        "FrozenError" | "Timeout::Error" | "Ractor::Error" => "RuntimeError",
        "NoMatchingPatternKeyError" => "NoMatchingPatternError",
        "Regexp::TimeoutError" => "RegexpError",
        "Socket::ResolutionError" => "SocketError",
        "Encoding::CompatibilityError"
        | "Encoding::ConverterNotFoundError"
        | "Encoding::InvalidByteSequenceError"
        | "Encoding::UndefinedConversionError" => "EncodingError",
        "Ractor::IsolationError"
        | "Ractor::MovedError"
        | "Ractor::RemoteError"
        | "Ractor::UnsafeError" => "Ractor::Error",
        "JSON::ParserError" | "JSON::GeneratorError" => "JSON::JSONError",
        "JSON::NestingError" => "JSON::ParserError",
        "Zlib::BufError"
        | "Zlib::DataError"
        | "Zlib::MemError"
        | "Zlib::NeedDict"
        | "Zlib::StreamEnd"
        | "Zlib::StreamError"
        | "Zlib::VersionError"
        | "Zlib::GzipFile::Error" => "Zlib::Error",
        "SQLite3::SQLException" => "SQLite3::Exception",
        "Fiddle::DLError" => "Fiddle::Error",
        _ => return None,
    })
}

fn cmp_ord(op: NumOp, o: std::cmp::Ordering) -> bool {
    use std::cmp::Ordering::*;
    match op {
        NumOp::Lt => o == Less,
        NumOp::Gt => o == Greater,
        NumOp::Le => o != Greater,
        NumOp::Ge => o != Less,
        _ => false,
    }
}

fn num_op_name(op: NumOp) -> &'static str {
    match op {
        NumOp::Add => "+",
        NumOp::Sub => "-",
        NumOp::Mul => "*",
        NumOp::Div => "/",
        NumOp::Mod => "%",
        NumOp::Pow => "**",
        NumOp::Lt => "<",
        NumOp::Gt => ">",
        NumOp::Le => "<=",
        NumOp::Ge => ">=",
        _ => "<op>",
    }
}

// ===========================================================================
// Running chunks: method calls, block invocation, top-level program.
// ===========================================================================

thread_local! {
    /// Set while `ruby --dap` is debugging: `run_chunk_on` then installs the DAP
    /// line-marker extension handler and runs the pure interpreter (no tracing
    /// JIT) so every `Op::Extended(DBG_LINE)` marker fires. Off for normal runs.
    static DEBUG_MODE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The most VMs kept for reuse. Deep recursion checks out one per active frame;
/// past this depth the extras are dropped on return rather than retained.
const VM_POOL_MAX: usize = 64;

/// Which chunk a pooled VM is holding.
///
/// `VM::reset` takes an OWNED `Chunk`, so running a method or block normally
/// means copying its compiled body on every call. When the VM being recycled
/// already holds exactly that chunk, it can be handed its own back
/// (`mem::take` + `reset`) and the copy disappears — but only if "exactly that
/// chunk" can be decided, which is what this is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ChunkId {
    /// No stable identity: the top level, a required file, an ad-hoc chunk.
    /// Never matches anything, so those keep copying as before.
    None,
    /// `procs[i]`. The proc table is append-only and `rebase_program` keeps a
    /// later program's ids above the current length, so an index is never reused
    /// for a different template.
    Proc(usize),
    /// A `MethodDef`'s minted id — see `next_method_chunk_id`. Minted per
    /// construction, so redefining a method yields a new id and its stale VM is
    /// simply never asked for again.
    Method(u64),
}

impl ChunkId {
    /// Whether a VM tagged `other` is holding THIS chunk. `None` never matches,
    /// not even itself.
    fn same(self, other: ChunkId) -> bool {
        !matches!(self, ChunkId::None) && self == other
    }
}

thread_local! {
    /// VMs recycled across nested chunk runs — see `run_chunk_pooled`. Per
    /// thread because a `VM` is not shared, and because each Ruby `Thread` runs
    /// its own chunks.
    static VM_POOL: std::cell::RefCell<Vec<(ChunkId, Box<VM>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// A fresh id for a `MethodDef`'s chunk. Process-wide and monotonic, so two
/// different definitions never share one; a `MethodDef` CLONE keeps its id,
/// which is correct because the clone's chunk is identical.
pub fn next_method_chunk_id() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Enable/disable DAP debug execution (installs the line-marker hook path).
pub fn set_debug_mode(on: bool) {
    DEBUG_MODE.with(|d| d.set(on));
}

/// Register every rubylang builtin + the numeric hook on a VM, then run it.
fn run_chunk_on(chunk: Chunk) -> Result<Value, String> {
    run_chunk_pooled(ChunkId::None, &[], || chunk)
}

/// Run the block template `id`'s body. The chunk is fetched from the host only
/// when no pooled VM already holds it, so a repeated block call copies nothing.
pub fn run_proc_chunk(id: usize) -> Result<Value, String> {
    let file = with_host(|h| h.procs[id].file.clone());
    let pushed = enter_code_file(file.as_deref());
    let r = run_chunk_pooled(ChunkId::Proc(id), &[], || {
        with_host(|h| h.procs[id].chunk.clone())
    });
    leave_code_file(pushed);
    r
}

/// Run a method's body chunk, seeding the leading frame slots with the call's
/// positional args when the method binds its params into slots (`slot_params`,
/// Slice 2). Identical to `run_chunk_on(def.chunk.clone())` when `slot_params` is
/// 0 (every param host-bound).
fn run_method_chunk(def: &MethodDef, args: &[Value]) -> Result<Value, String> {
    let n = def.slot_params as usize;
    let seed: Vec<Value> = (0..n)
        .map(|i| args.get(i).cloned().unwrap_or(Value::Undef))
        .collect();
    let pushed = enter_code_file(def.file.as_deref());
    let r = run_chunk_pooled(ChunkId::Method(def.chunk_id), &seed, || {
        (*def.chunk).clone()
    });
    leave_code_file(pushed);
    r
}

/// A VM holding the chunk `id` names: a recycled one, or a new one. Boxed, and
/// made in a frame of its own, because a VM is several kilobytes that every
/// nested Ruby call would otherwise keep on the native stack.
#[inline(never)]
fn take_pooled_vm(id: ChunkId, fetch: impl FnOnce() -> Chunk) -> Box<VM> {
    let recycled = VM_POOL.with(|p| {
        let mut pool = p.borrow_mut();
        pool.iter()
            .rposition(|(k, _)| id.same(*k))
            .map(|i| pool.swap_remove(i).1)
    });
    if let Some(mut vm) = recycled {
        let own = std::mem::take(&mut vm.chunk);
        vm.reset(own);
        return vm;
    }
    if let Some((_, mut vm)) = VM_POOL.with(|p| p.borrow_mut().pop()) {
        vm.reset(fetch());
        return vm;
    }
    let mut vm = Box::new(VM::new(fetch()));
    crate::builtins::install(&mut vm);
    vm.set_numeric_hook(std::sync::Arc::new(|op, a, b| {
        crate::builtins::numeric_hook(op, a, b)
    }));
    vm
}

/// Build the VM for `chunk`, seed its leading frame slots with `slot_seed`
/// (`slot_params` binding, empty for the common case), and run it — via the
/// linked AOT native driver when the chunk carries one, else the interpreter.
fn run_chunk_pooled(
    id: ChunkId,
    slot_seed: &[Value],
    fetch: impl FnOnce() -> Chunk,
) -> Result<Value, String> {
    // Every method call and every block invocation lands here, and each one used
    // to pay for two things that a recycled VM already has:
    //
    //   * `VM::new` + `install` — 57 `register_builtin` calls, each growing the
    //     VM's builtin table, plus an Arc for the numeric hook.
    //   * a full copy of the chunk, because `VM::reset` takes an owned one. That
    //     cost is proportional to the BODY SIZE, so a 200-op body that never ran
    //     still made every call 2.2x (methods) / 6.6x (blocks) slower than a
    //     one-line body.
    //
    // `VM::reset` clears the stack, frames, globals and JIT recorder while
    // preserving the builtin table and the tracing-JIT flag, so the first cost
    // goes away for any recycled VM. The second goes away only for a VM that is
    // already holding this exact chunk, which is what `ChunkId` decides: hand it
    // back its own chunk and nothing is copied at all.
    //
    // Popping before the run and pushing after keeps this re-entrant — a nested
    // call takes the next VM, or makes one.
    let mut vm = take_pooled_vm(id, fetch);
    // In a `--build --native` binary each method/block chunk carries a non-zero
    // `native_id` and its AOT-lowered native driver is linked in (see aot.rs). Run
    // that machine code directly on the VM instead of interpreting the ops — the
    // driver still needs the builtins + numeric hook installed (its threaded ops
    // call back through them), just not the interpreter loop or the tracing JIT.
    let native = crate::aot::native_entry(vm.chunk.native_id);
    // Seed the leading frame slots with the caller's positional args before the
    // body runs (native driver or interpreter both read them via `GetSlot`).
    for (i, v) in slot_seed.iter().enumerate() {
        vm.set_slot(i as u16, v.clone());
    }
    let outcome = if let Some(entry) = native {
        // AOT native: the linked driver runs the chunk and stores its result.
        let _ = entry(&mut *vm as *mut VM);
        vm.take_aot_result()
    } else if DEBUG_MODE.with(|d| d.get()) {
        // The DAP line marker pauses the interpreter; the tracing JIT would
        // compile hot loops and skip the markers, so it stays off in debug mode.
        vm.set_extension_handler(Box::new(|vm, id, _| {
            if id == ext::DBG_LINE {
                crate::dap::on_debug_line(vm);
            }
        }));
        vm.run()
    } else {
        vm.enable_tracing_jit();
        vm.run()
    };
    // Read everything needed off the VM, then recycle it — including on the
    // error paths, which is why the result is computed before the release.
    let result = match with_host(|h| h.take_error()) {
        Some(e) => Err(e),
        None => match outcome {
            VMResult::Ok(v) => Ok(v),
            VMResult::Halted => Ok(vm.stack.last().cloned().unwrap_or(Value::Undef)),
            // A native op that failed in the numeric hook raised a Ruby
            // exception without passing through a builtin's `abort`, so its
            // innermost frame (the op's line) is recorded here.
            VMResult::Error(e) => {
                let native = take_native_raise_frame();
                if with_host(|h| h.has_pending_exc()) {
                    let line = vm
                        .chunk
                        .lines
                        .get(vm.ip.wrapping_sub(1))
                        .copied()
                        .unwrap_or(0);
                    let src = current_file_path().unwrap_or_else(|| "-e".into());
                    if with_host(|h| h.pending_exc_needs_backtrace()) {
                        let mut stack = raise_backtrace(line);
                        if let (Some(label), Some(top)) = (native, stack.first()) {
                            let frame = LiveFrame {
                                path: top.path.clone(),
                                line: top.line,
                                label,
                            };
                            stack.insert(0, frame);
                        }
                        with_host(|h| h.record_raise_backtrace(stack));
                    } else {
                        with_host(|h| h.record_backtrace_frame(&src, line));
                    }
                }
                Err(e)
            }
        },
    };
    VM_POOL.with(|p| {
        let mut pool = p.borrow_mut();
        // Bounded so a deeply recursive program does not keep every VM it ever
        // needed alive for the rest of the process.
        if pool.len() < VM_POOL_MAX {
            pool.push((id, vm));
        }
    });
    result
}

/// Run the top-level program chunk. Clears any leftover control signal (a
/// top-level `return` just halts the program).
pub fn run_main(chunk: Chunk) -> Result<Value, String> {
    let r = run_chunk_on(chunk);
    // A backstop. `throw` now raises `UncaughtThrowError` at the throw site when
    // no `catch` for its tag is open, so a Throw signal reaching here means one
    // whose `catch` went away while it was unwinding rather than the ordinary
    // uncaught case.
    let uncaught = with_host(|h| match h.signal.take() {
        Some(Signal::Throw(tag, _)) => Some(h.inspect(&tag)),
        _ => None,
    });
    if let Some(tag) = uncaught {
        return Err(format!("uncaught throw {tag} (UncaughtThrowError)"));
    }
    // A `SystemExit` that reached the top is what `exit` asked for: it ends the
    // process with its status and prints NOTHING. It is an exception the whole
    // way up — which is how an `ensure` above the `exit` runs and a
    // `rescue SystemExit` stops it — and only arriving here makes it an exit.
    if r.is_err() {
        if let Some(code) = with_host(|h| h.pending_system_exit()) {
            let code = run_at_exit_handlers().unwrap_or(code);
            with_host(|h| h.pending_exc = None);
            // Embedded (output captured): the run ends here, not the process.
            if with_host(|h| h.capturing()) {
                with_host(|h| h.exit_status = Some(code));
                return r;
            }
            // Buffered output written before the `exit` has to reach the
            // terminal: `process::exit` runs no destructors.
            use std::io::Write;
            let _ = std::io::stdout().flush();
            std::process::exit(code);
        }
    }
    // An uncaught `SignalException` ends the process by that signal, only an
    // `Interrupt` being reported first.
    if let Some(sig) = with_host(|h| h.pending_signal_number()).filter(|_| r.is_err()) {
        if with_host(|h| !h.capturing()) {
            let interrupt = with_host(|h| {
                h.pending_exc
                    .as_ref()
                    .is_some_and(|e| h.is_a(e, "Interrupt"))
            });
            let report = uncaught_report().filter(|_| interrupt);
            run_at_exit_handlers();
            if let Some(text) = report {
                eprintln!("{text}");
            }
            crate::process::die_by_signal(sig);
        }
    }
    // An uncaught Ruby exception prints in MRI's shape (`<src>:<line>:in '<ctx>':
    // <msg> (<Class>)` + backtrace). `abort` captured each frame as the exception
    // unwound; format them here at the top-level boundary.
    if r.is_err() {
        if let Some(formatted) = uncaught_report() {
            return Err(formatted);
        }
    }
    r
}

/// The pending uncaught exception as MRI prints it, which is taken off the
/// pending slot: a user `detailed_message` / `message` / `to_s` override runs
/// with a clean state.
pub fn uncaught_report() -> Option<String> {
    let exc = with_host(|h| h.pending_exc.take())?;
    Some(crate::builtins::uncaught_report_of(&exc))
}

/// Run the `at_exit` handlers, last registered first, as the program ends —
/// after a normal end, an uncaught exception or an `exit`, but not `exit!`. A
/// handler may register another, which runs next. A handler that raises has
/// its error printed and the rest still run, as MRI does. Answers the exit
/// status a handler decided: the one a `SystemExit` carried, or 1 for any
/// other exception; `None` when every handler returned normally.
pub fn run_at_exit_handlers() -> Option<i32> {
    let mut status = None;
    // What ended the program is `$!` to the handlers.
    with_host(|h| {
        if let Some(e) = h.pending_exc.take() {
            h.set_global("!", e);
        }
    });
    // `trap("EXIT")` runs ahead of the `at_exit` handlers.
    let trap = with_host(|h| h.traps.shift_remove(&0));
    let mut next = trap.filter(|t| with_host(|h| h.as_str(t)).is_none());
    let is_trap = next.is_some();
    let trap_args = [Value::Int(0)];
    let mut args = if is_trap { &trap_args[..] } else { &[] };
    while let Some(p) = next.take().or_else(|| with_host(|h| h.at_exit_procs.pop())) {
        if let Err(e) = call_proc(&p, std::mem::take(&mut args)) {
            with_host(|h| {
                h.signal = None;
                h.error = None;
            });
            if let Some(code) = with_host(|h| h.pending_system_exit()) {
                with_host(|h| h.pending_exc = None);
                status = Some(code);
            } else {
                let msg = uncaught_report().unwrap_or(e);
                eprintln!("{msg}");
                status = Some(1);
            }
        }
    }
    crate::io::flush_all();
    status
}

/// Run a `require`/`load`d file's top-level chunk in its own fresh top-level
/// scope, so the required file's local variables neither leak into nor read from
/// the requiring file's locals (MRI evaluates a required file at the top-level
/// `main` binding, not the caller's). Constants, classes, methods, and globals
/// still persist on the shared host — they are not frame-local. A leftover
/// top-level control signal from the required file is cleared (its `return`/
/// `throw` just ends that file's evaluation).
pub fn run_required_main(chunk: Chunk) -> Result<Value, String> {
    let saved_active = with_host(|h| {
        let frame_id = next_frame_id();
        h.required_tops.insert(frame_id);
        h.frames.push(Frame {
            scope: Scope {
                // A required file always runs at the top level with `self` = the
                // `main` object (heap slot 0), regardless of where `require` was
                // called from. Using nil here broke a top-level `require` inside a
                // file that was itself required from a class body (concurrent-ruby
                // → `require` on nil).
                locals: new_env(),
                block: None,
                self_obj: Value::Obj(0),
                method_name: None,
                def_class: None,
                frame_id,
            },
            args: Vec::new(),
            line: 0,
        });
        h.active_scope.take()
    });
    let r = run_chunk_on(chunk);
    with_host(|h| {
        h.frames.pop();
        h.active_scope = saved_active;
        h.signal.take();
    });
    r
}

thread_local! {
    /// Nonzero while an advice handler is executing. Weaving is suppressed for
    /// the duration so a handler's own dispatch is never re-advised (prevents
    /// self-advising and infinite recursion).
    static IN_ADVICE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn in_advice() -> bool {
    IN_ADVICE.with(|f| f.get() > 0)
}

/// Fire one advice handler by name, propagating any raise. `args` is what the
/// handler receives (the call args for `before`, the result for `after`/`around`).
fn fire_advice(handler: &str, args: &[Value]) -> Result<Value, String> {
    IN_ADVICE.with(|f| f.set(f.get() + 1));
    let r = call_method(handler, args, None);
    IN_ADVICE.with(|f| f.set(f.get() - 1));
    r
}

/// Like `fire_advice`, but hands the handler a block (for true around-advice: the
/// block, when yielded, re-runs the intercepted method's original body).
fn fire_advice_block(handler: &str, args: &[Value], block: Option<Value>) -> Result<Value, String> {
    IN_ADVICE.with(|f| f.set(f.get() + 1));
    let r = call_method(handler, args, block);
    IN_ADVICE.with(|f| f.set(f.get() - 1));
    r
}

/// Run the around-advice chain for an intercepted call: each handler runs in
/// place of the body and receives the original args plus a block that runs the
/// next inner layer (another around handler, or finally the real body) once.
/// The outermost handler's return value is the call's result.
#[allow(clippy::too_many_arguments)]
fn run_around(
    handlers: &[String],
    def: &MethodDef,
    self_obj: &Value,
    args: &[Value],
    block: &Option<Value>,
    method_name: &Option<String>,
    def_class: &Option<String>,
) -> Result<Value, String> {
    let base = with_host(|h| h.around_len());
    let idx = with_host(|h| {
        h.push_around(
            handlers.to_vec(),
            def.clone(),
            self_obj.clone(),
            args.to_vec(),
            block.clone(),
            method_name.clone(),
            def_class.clone(),
        )
    });
    let r = drive_around(idx);
    with_host(|h| h.truncate_around(base));
    r
}

/// Advance one layer of an around weave. With handlers remaining, fire the next
/// one with a fresh native block bound to the rest; with none left, run the real
/// method body once (un-advised — `IN_ADVICE` is nonzero while a handler runs).
fn drive_around(idx: usize) -> Result<Value, String> {
    let call = with_host(|h| h.around_call(idx));
    match call.handlers.split_first() {
        None => run_method(
            &call.def,
            call.self_obj,
            &call.args,
            call.block,
            call.method_name,
            call.def_class,
        ),
        Some((handler, rest)) => {
            let child = with_host(|h| {
                h.push_around(
                    rest.to_vec(),
                    call.def.clone(),
                    call.self_obj.clone(),
                    call.args.clone(),
                    call.block.clone(),
                    call.method_name.clone(),
                    call.def_class.clone(),
                )
            });
            let blk = with_host(|h| h.new_around_block(child));
            fire_advice_block(handler, &call.args, Some(blk))
        }
    }
}

/// `:a, :b` — the MRI rendering of a keyword-name list in an `ArgumentError`.
fn kw_list(names: &[String]) -> String {
    names
        .iter()
        .map(|n| format!(":{n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The `ArgumentError` MRI raises before a method body runs, or `Ok(())`.
///
/// Three checks, in MRI's order: positional count, then unknown keywords, then
/// missing keywords. Messages match `vm_args.c` exactly — `expected N`,
/// `expected N..M` (with optional params), `expected N+` (with a splat), plus the
/// `; required keyword: x` suffix a signature with required keywords carries.
///
/// This is what makes a wrong call a *raise* rather than a silent nil binding —
/// `def f(x, y); end; f(1)` used to run the body with `y` unbound.
fn check_arity(def: &MethodDef, args: &[Value]) -> Result<(), String> {
    check_call_arity(&ArityFacts::of_method(def), args)
}

/// The parameter-count facts a call is checked against. `def`, `->`, `lambda`,
/// `define_method` and `Method#to_proc` all share this one description so they
/// raise the identical `ArgumentError` and report the identical `arity`.
pub struct ArityFacts<'a> {
    /// Positional params with no default, on both sides of a `*rest`.
    req: u16,
    /// Positional params with a default.
    opt: u16,
    has_rest: bool,
    /// Every declared keyword name (required and optional).
    kwnames: &'a [String],
    /// The keyword params with no default.
    kwreq: &'a [String],
    has_kwrest: bool,
    /// `def m(**nil)`: passing any keyword is an ArgumentError.
    no_kw: bool,
}

impl<'a> ArityFacts<'a> {
    pub fn of_method(def: &'a MethodDef) -> Self {
        ArityFacts {
            req: def.req,
            opt: def.opt,
            has_rest: def.splat.is_some(),
            kwnames: &def.kwparams,
            kwreq: &def.kwreq,
            has_kwrest: def
                .kwsplat
                .as_deref()
                .is_some_and(|k| k != crate::parser::NO_KEYWORDS_PARAM),
            no_kw: def.kwsplat.as_deref() == Some(crate::parser::NO_KEYWORDS_PARAM),
        }
    }
    /// Takes the written `BlockArity` and whether the template has a `*rest`,
    /// rather than a whole `ProcDef` — the block call path holds only the
    /// template's SHAPE, never a copy of its compiled body.
    pub fn of_block(arity: &'a crate::ast::BlockArity, has_rest: bool) -> Self {
        ArityFacts {
            req: arity.req,
            opt: arity.opt,
            has_rest,
            kwnames: &arity.kwnames,
            kwreq: &arity.kwreq,
            has_kwrest: arity
                .kwsplat
                .as_deref()
                .is_some_and(|k| k != crate::parser::NO_KEYWORDS_PARAM),
            no_kw: arity.kwsplat.as_deref() == Some(crate::parser::NO_KEYWORDS_PARAM),
        }
    }
    /// MRI's `rb_iseq_min_max_arity`: the mandatory count, and the maximum
    /// acceptable positional count (`None` = unlimited, i.e. a `*rest`). A
    /// keyword hash counts as one toward the maximum, and required keywords
    /// contribute exactly one to the minimum however many there are.
    pub fn min_max(&self) -> (i64, Option<i64>) {
        let min = self.req as i64 + !self.kwreq.is_empty() as i64;
        let max = if self.has_rest {
            None
        } else {
            Some(
                self.req as i64
                    + self.opt as i64
                    + (!self.kwnames.is_empty() || self.has_kwrest) as i64,
            )
        };
        (min, max)
    }
    /// `Proc#arity` / `Method#arity`. A lambda (and a method) reports a negative
    /// `-min-1` whenever its call shape is not a single fixed count; a plain
    /// proc goes negative only for a `*rest`, since it binds everything else
    /// leniently (MRI `rb_proc_arity`).
    pub fn arity_value(&self, strict: bool) -> i64 {
        let (min, max) = self.min_max();
        let fixed = if strict {
            max == Some(min)
        } else {
            max.is_some()
        };
        if fixed {
            min
        } else {
            -min - 1
        }
    }
}

/// Three checks, in MRI's order: positional count, then unknown keywords, then
/// missing keywords.
fn check_call_arity(def: &ArityFacts, args: &[Value]) -> Result<(), String> {
    if def.no_kw {
        let passed = args.last().is_some_and(|v| {
            with_host(|h| h.is_kwargs(v) && h.as_hash(v).is_some_and(|m| !m.is_empty()))
        });
        if passed {
            return Err(crate::builtins::raise_exc(
                "ArgumentError",
                "no keywords accepted",
            ));
        }
    }
    let wants_kw = !def.kwnames.is_empty() || def.has_kwrest;
    // With keyword params, a trailing Hash argument is the keyword hash and does
    // not count as positional (`bind_params` splits it the same way).
    let (positional, kwhash) = if wants_kw {
        match args.last() {
            // Only a hash written in KEYWORD syntax is the keyword hash. One
            // passed positionally is the last positional argument and is counted
            // as one, which is what makes `m(1, {b: 3})` on `def m(a, b:)` the
            // ArgumentError MRI raises rather than a silent keyword bind.
            Some(v) if with_host(|h| h.is_kwargs(v) && h.as_hash(v).is_some()) => {
                (args.len() - 1, with_host(|h| h.as_hash(v)))
            }
            _ => (args.len(), None),
        }
    } else {
        (args.len(), None)
    };

    let (req, opt) = (def.req as usize, def.opt as usize);
    let ok = if def.has_rest {
        positional >= req
    } else {
        positional >= req && positional <= req + opt
    };
    if !ok {
        let expected = if def.has_rest {
            format!("{req}+")
        } else if opt > 0 {
            format!("{req}..{}", req + opt)
        } else {
            req.to_string()
        };
        // MRI appends the required keywords whenever the signature has any, even
        // when the call did supply them.
        let suffix = match def.kwreq.len() {
            0 => String::new(),
            1 => format!("; required keyword: {}", def.kwreq[0]),
            _ => format!("; required keywords: {}", def.kwreq.join(", ")),
        };
        return Err(crate::builtins::raise_exc(
            "ArgumentError",
            &format!("wrong number of arguments (given {positional}, expected {expected}{suffix})"),
        ));
    }

    if !wants_kw {
        return Ok(());
    }
    // MISSING is reported before UNKNOWN: `def k(x:)` called as `k(a: 1)` is
    // "missing keyword: :x" in MRI, not "unknown keyword: :a".
    let missing: Vec<String> = def
        .kwreq
        .iter()
        .filter(|k| {
            !kwhash
                .as_ref()
                .is_some_and(|m| m.contains_key(&RKey::Sym((*k).clone())))
        })
        .cloned()
        .collect();
    if !missing.is_empty() {
        let label = if missing.len() == 1 {
            "missing keyword"
        } else {
            "missing keywords"
        };
        return Err(crate::builtins::raise_exc(
            "ArgumentError",
            &format!("{label}: {}", kw_list(&missing)),
        ));
    }
    // A `**opts` collector absorbs every unlisted keyword, so only a signature
    // without one can have an unknown keyword.
    if !def.has_kwrest {
        let unknown: Vec<String> = kwhash
            .iter()
            .flat_map(|m| m.keys())
            .filter_map(|k| match k {
                RKey::Sym(s) if !def.kwnames.iter().any(|p| p == s) => Some(s.clone()),
                _ => None,
            })
            .collect();
        if !unknown.is_empty() {
            let label = if unknown.len() == 1 {
                "unknown keyword"
            } else {
                "unknown keywords"
            };
            return Err(crate::builtins::raise_exc(
                "ArgumentError",
                &format!("{label}: {}", kw_list(&unknown)),
            ));
        }
    }
    Ok(())
}

/// Invoke a top-level `def` (one in the flat method table, not on any class) on
/// `self_obj` — what a bound `Method` for a top-level method calls.
pub fn run_top_method(
    def: &MethodDef,
    self_obj: Value,
    name: &str,
    args: &[Value],
    block: Option<Value>,
) -> Result<Value, String> {
    run_method(def, self_obj, args, block, Some(name.to_string()), None)
}

/// Run a resolved method: push a fresh frame bound to `self_obj`, bind args, and
/// run the body with locals targeting that new top frame.
#[allow(clippy::too_many_arguments)]
fn run_method(
    def: &MethodDef,
    self_obj: Value,
    args: &[Value],
    block: Option<Value>,
    method_name: Option<String>,
    def_class: Option<String>,
) -> Result<Value, String> {
    // Ruby-level recursion guard: cap the frame depth well below the Rust stack
    // limit so runaway Ruby recursion raises a catchable SystemStackError
    // (host.rs maps "stack level too deep" to it) with a Ruby backtrace, instead
    // of overflowing the native stack and aborting the process.
    if with_host(|h| h.frame_depth()) > 2000 || stack_exhausted() {
        return Err("stack level too deep".to_string());
    }
    if crate::thread::poll_interrupts()? {
        return Ok(Value::Undef);
    }
    // AOP weave. Fast path: `intercepts::any()` is an O(1) empty-check, so a call
    // with no registered advice pays only one bool test and takes `None`. The
    // `in_advice` guard keeps a handler's own calls from being advised.
    let advice: Option<Vec<(Advice, String)>> = if intercepts::any() && !in_advice() {
        method_name
            .as_deref()
            .map(intercepts::matches)
            .filter(|m| !m.is_empty())
    } else {
        None
    };
    if let Some(adv) = &advice {
        for (kind, handler) in adv {
            if *kind == Advice::Before {
                fire_advice(handler, args)?;
            }
        }
        // True around-advice: the handler runs INSTEAD of the body. It receives
        // the original call args and a block that, when yielded, runs the real
        // method body once — un-advised, because the IN_ADVICE guard set while a
        // handler runs suppresses re-weaving. The handler's return value is the
        // call's result whether or not it yielded (MRI around semantics). `after`
        // advice observes that final result.
        let arounds: Vec<String> = adv
            .iter()
            .filter(|(k, _)| *k == Advice::Around)
            .map(|(_, h)| h.clone())
            .collect();
        if !arounds.is_empty() {
            let val = run_around(
                &arounds,
                def,
                &self_obj,
                args,
                &block,
                &method_name,
                &def_class,
            )?;
            for (kind, handler) in adv {
                if *kind == Advice::After {
                    fire_advice(handler, std::slice::from_ref(&val))?;
                }
            }
            return Ok(val);
        }
    }
    // A synthetic class/module body (`__class_body__N`) runs with `self` = the
    // class. A `def` directly in its body — including one nested in an `if`/`else`
    // the compiler couldn't hoist — must register on that class, so make the class
    // the active `def` target for the body's duration.
    let class_body_target = match (&method_name, &def_class) {
        (Some(n), Some(c)) if n.starts_with("__class_body__") => Some(c.clone()),
        _ => None,
    };
    if let Err(e) = check_arity(def, args) {
        let scope = Scope {
            locals: new_env(),
            block: None,
            self_obj,
            method_name,
            def_class,
            frame_id: 0,
        };
        let label = with_host(|h| h.scope_context(Some(&scope)));
        record_callee_backtrace(def.file.as_deref(), def.line, label);
        return Err(e);
    }
    let block = crate::builtins::coerce_block_arg(block)?;
    let frame_id = next_frame_id();
    let saved_active = with_host(|h| {
        let mut binding = h.bind_params(
            &def.params,
            def.positional_shape(),
            &def.kwparams,
            def.kwsplat.as_deref(),
            args,
        );
        // `&blk` captures the passed block as a Proc (or nil if none was given).
        if let Some(bp) = &def.blockparam {
            binding.insert(bp.clone(), block.clone().unwrap_or(Value::Undef));
        }
        h.frames.push(Frame {
            scope: Scope {
                locals: env_with(binding),
                block,
                self_obj,
                method_name,
                def_class,
                frame_id,
            },
            args: args.to_vec(),
            line: 0,
        });
        // A method body runs against its own top frame, not any captured block
        // scope in effect at the call site.
        h.active_scope.take()
    });
    // Isolate the `def` target: a bare `def` inside an ordinary method body must
    // hoist normally even when called from within a `class_eval`/`instance_eval`.
    // Only touched when an eval is actually in flight (empty stack = no-op).
    let def_target_pushed = DEF_TARGET.with(|t| {
        let mut b = t.borrow_mut();
        if let Some(cls) = &class_body_target {
            b.push((
                DefTarget::Instance(cls.clone()),
                DefMode::Visible(Visibility::Public),
            ));
            true
        } else if b.is_empty() {
            false
        } else {
            b.push((DefTarget::None, DefMode::Visible(Visibility::Public)));
            true
        }
    });
    let r = run_method_chunk(def, args);
    if def_target_pushed {
        DEF_TARGET.with(|t| {
            t.borrow_mut().pop();
        });
    }
    let sig = with_host(|h| {
        h.frames.pop();
        h.active_scope = saved_active;
        // This activation's `$~` dies with it.
        h.drop_frame_match(frame_id);
        h.signal.take()
    });
    let result = match sig {
        // A local method-body `return` (untagged) ends this method.
        Some(Signal::Return(v, None)) => Ok(v),
        // A block's non-local `return` targeting THIS activation ends it too;
        // one targeting an outer frame keeps unwinding (re-arm and propagate).
        Some(Signal::Return(v, Some(home))) => {
            if home == frame_id {
                Ok(v)
            } else {
                with_host(|h| h.signal = Some(Signal::Return(v, Some(home))));
                r
            }
        }
        // A `throw` must keep unwinding past this method boundary to reach its
        // `catch`; re-arm the signal so the caller's chunk halts too.
        Some(other @ Signal::Throw(..)) => {
            with_host(|h| h.signal = Some(other));
            r
        }
        // A `break` from a block this method `yield`ed ends the method here, but
        // the value belongs to the call site the block literal was written on —
        // re-arm it so that site's `finish_block_call` produces it. Verified
        // against ruby 4.0.6: `def y; yield; p :afty; :fell; end; p(y { break 3 })`
        // prints `3` and never prints `:afty`. Dropping it (the old `_` arm) made
        // the whole call evaluate to nil.
        Some(other @ (Signal::Break(_) | Signal::BreakOut(..))) => {
            with_host(|h| h.signal = Some(other));
            r
        }
        _ => r,
    };
    // AOP `after`/`around` weave: only on a normal (Ok) return, after the frame is
    // gone so handlers run at the call site's scope. `after` observes the result;
    // `around` replaces it (post-transform).
    let Some(adv) = advice else {
        return result;
    };
    match result {
        Ok(val) => {
            // `around` never reaches here (handled above, before the body ran);
            // only `after` observes the raw-body result.
            for (kind, handler) in &adv {
                if *kind == Advice::After {
                    fire_advice(handler, std::slice::from_ref(&val))?;
                }
            }
            Ok(val)
        }
        err => err,
    }
}

/// Invoke a top-level / implicit-self method by name. If the current `self` is a
/// user object, its class methods take priority (an unqualified call inside an
/// instance method dispatches on `self`).
pub fn call_method(name: &str, args: &[Value], block: Option<Value>) -> Result<Value, String> {
    let self_obj = with_host(|h| h.current_self());
    if let Some((def, owner, recv)) = with_host(|h| h.method_for_self(&self_obj, name)) {
        return run_method(&def, recv, args, block, Some(name.into()), Some(owner));
    }
    let def = with_host(|h| h.methods.get(name).cloned());
    let Some(def) = def else {
        // MRI names the receiver even when the call had none written — a
        // top-level call reports `for main`. Omitting the clause produced a
        // sentence in no MRI's vocabulary, and the two callers that recognise
        // this message both accept the longer form.
        return Err(format!(
            "undefined method '{name}' for {}",
            with_host(|h| h.receiver_phrase(&self_obj))
        ));
    };
    run_method(&def, self_obj, args, block, Some(name.into()), None)
}

/// Invoke an instance method `name` on `recv` (an object of class `class`),
/// resolving it through the ancestor chain.
/// Run the captured definition `def` (owned by `owner`) as `name` on `recv`.
pub fn call_method_def(
    recv: Value,
    def: &MethodDef,
    owner: &str,
    name: &str,
    args: &[Value],
    block: Option<Value>,
) -> Result<Value, String> {
    run_method(
        def,
        recv,
        args,
        block,
        Some(name.into()),
        Some(owner.into()),
    )
}

pub fn call_instance_method(
    recv: Value,
    class: &str,
    name: &str,
    args: &[Value],
    block: Option<Value>,
) -> Result<Value, String> {
    let (def, owner) = with_host(|h| h.find_method_owner(class, name)).ok_or_else(|| {
        format!(
            "undefined method '{name}' for {}",
            with_host(|h| h.receiver_phrase(&recv))
        )
    })?;
    run_method(&def, recv, args, block, Some(name.into()), Some(owner))
}

/// Invoke a class method (`def self.m`) with `self` bound to the class ref.
pub fn call_class_method(
    recv: Value,
    def: &MethodDef,
    name: &str,
    def_class: &str,
    args: &[Value],
    block: Option<Value>,
) -> Result<Value, String> {
    run_method(
        def,
        recv,
        args,
        block,
        Some(name.into()),
        Some(def_class.into()),
    )
}

/// Invoke `super`: resume the method lookup above the current frame's defining
/// class. `args` is `None` to forward the current method's arguments.
pub fn call_super(explicit_args: Option<Vec<Value>>) -> Result<Value, String> {
    call_super_blk(explicit_args, None)
}

/// `super` with an optional block override. `block_override` is `Some` for
/// `super { … }` / `super(args) { … }` (a fresh block); `None` forwards the
/// current method's block.
pub fn call_super_blk(
    explicit_args: Option<Vec<Value>>,
    block_override: Option<Value>,
) -> Result<Value, String> {
    let (self_obj, method, def_class, cur_args) = with_host(|h| h.super_context());
    let (Some(method), Some(def_class)) = (method, def_class) else {
        return Err("super called outside of a method".to_string());
    };
    // `super` from a refined method reaches the method the refinement
    // overrides: the refined lookup is skipped once and the call re-dispatches
    // on the receiver, which finds the class's own definition (or builtin).
    if RubyHost::is_refinement_class(&def_class) {
        let args = explicit_args.unwrap_or(cur_args);
        let block = match block_override {
            Some(b) => Some(b),
            None => with_host(|h| h.cur_scope().block.clone()),
        };
        with_host(|h| h.skip_refined_once(&method));
        return crate::builtins::dispatch(&self_obj, &method, &args, block);
    }
    // If the running method is an alias of a user method, `super` resolves as the
    // original name (Ruby aliases preserve the super binding).
    let method = with_host(|h| h.alias_original(&def_class, &method)).unwrap_or(method);
    // `super` from a singleton/class method (`def self.m`): the receiver is a
    // class ref with no object class, so resolve through the singleton-class
    // ancestry (class methods above `def_class`) rather than the instance chain.
    if with_host(|h| h.object_class(&self_obj)).is_none() {
        if let Some(cls) = with_host(|h| h.classref_name(&self_obj)) {
            if let Some((def, owner)) =
                with_host(|h| h.find_super_class_method(&cls, &def_class, &method))
            {
                let args = explicit_args.unwrap_or(cur_args);
                let block = match block_override {
                    Some(b) => Some(b),
                    None => with_host(|h| h.cur_scope().block.clone()),
                };
                return run_method(&def, self_obj, &args, block, Some(method), Some(owner));
            }
            // No class method above: fall through to the shared error/no-op paths
            // below with the class name as the linearization root.
            let _ = cls;
        }
    }
    // Linearize from the receiver's actual class so prepend/include super hits
    // the next method in ancestry order; class-method super (self_obj is a class
    // ref, no object class) falls back to the owner's chain.
    let recv_class = with_host(|h| h.object_class(&self_obj)).unwrap_or_else(|| def_class.clone());
    let Some((def, owner)) = with_host(|h| h.find_super(&recv_class, &def_class, &method)) else {
        // No user-defined super method in the ancestor chain. A `super` from a
        // user `initialize` up to a native superclass initializer is the common
        // case: `Exception#initialize(msg)` records the message; every other
        // `Object#initialize` is a no-op. Anything else is a genuine error.
        if method == "initialize" {
            let args = explicit_args.unwrap_or(cur_args);
            let is_exc = with_host(|h| h.is_exception_class(&recv_class));
            if is_exc {
                crate::builtins::exception_initialize(&self_obj, &recv_class, &args)?;
            } else if with_host(|h| h.is_a(&self_obj, "StringIO")) {
                crate::stringio::initialize(&self_obj, &args)?;
            } else if with_host(|h| h.is_struct_class(&recv_class)) {
                crate::builtins::struct_default_init(&self_obj, &recv_class, &args)?;
            } else if let Some(root) =
                with_host(|h| h.builtin_container_root(&h.class_of(&self_obj)))
            {
                // Array/Hash/String/Set#initialize fills the receiver.
                let block = match block_override {
                    Some(b) => Some(b),
                    None => with_host(|h| h.cur_scope().block.clone()),
                };
                let built = crate::builtins::dispatch_classref(root, "new", &args, block)?;
                with_host(|h| {
                    if let (Some(new), Some(slot)) = (h.obj(&built).cloned(), h.obj_mut(&self_obj))
                    {
                        *slot = new;
                    }
                });
            }
            return Ok(Value::Undef);
        }
        // `super` from an override of a base Object hook whose default is native,
        // not a Ruby method. `Object#respond_to_missing?` defaults to false, so
        // `name.start_with?("x") || super` in an override resolves cleanly.
        if method == "respond_to_missing?" {
            return Ok(Value::Bool(false));
        }
        // `super` from a user override of `Class#subclasses`/`descendants` reaches
        // the native hierarchy walk. Rails stacks overrides (Railtie#subclasses ->
        // DescendantsTracker::ReloadedClassesFiltering#subclasses -> super) that all
        // bottom out here.
        if matches!(method.as_str(), "subclasses" | "descendants") {
            if let Some(cls) = with_host(|h| h.classref_name(&self_obj)) {
                let names = with_host(|h| {
                    if method == "subclasses" {
                        h.direct_subclasses(&cls)
                    } else {
                        h.all_descendants(&cls)
                    }
                });
                let refs: Vec<Value> = names
                    .iter()
                    .map(|n| with_host(|h| h.class_ref(n)))
                    .collect();
                return Ok(with_host(|h| h.new_array(refs)));
            }
            return Ok(with_host(|h| h.new_array(vec![])));
        }
        // `super` from an override of an Exception introspection method (Rails
        // wraps exceptions and overrides these, chaining up via `super`). The
        // native default is the stored value, or empty/nil.
        if matches!(method.as_str(), "backtrace" | "backtrace_locations") {
            let stored = with_host(|h| h.ivar_of(&self_obj, "backtrace"));
            return Ok(if matches!(stored, Value::Undef) {
                with_host(|h| h.new_array(vec![]))
            } else {
                stored
            });
        }
        if method == "cause" {
            return Ok(with_host(|h| h.ivar_of(&self_obj, "cause")));
        }
        // `super` from a user override of `Module#include`/`prepend`/`extend`
        // (self is the class, args are the modules) performs the real mixin. e.g.
        // concurrent-ruby's ReInclude#include calls `super(*modules)` then replays
        // the include into dependents.
        if matches!(method.as_str(), "include" | "prepend" | "extend") {
            let args = explicit_args.clone().unwrap_or_else(|| cur_args.clone());
            if let Some(cls) = with_host(|h| h.classref_name(&self_obj)) {
                for a in &args {
                    if let Some(m) = with_host(|h| h.classref_name(a)) {
                        with_host(|h| h.class_mixin(&cls, &m, &method));
                    }
                }
            }
            return Ok(self_obj.clone());
        }
        // `super` from an override of `Module#append_features`/`prepend_features`
        // (self is the module, arg is the base) performs the real mixin: the
        // default native behavior adds the module's instance methods to the base.
        // ActiveSupport::Concern#append_features calls `super` to do exactly this.
        if matches!(method.as_str(), "append_features" | "prepend_features") {
            let args = explicit_args.clone().unwrap_or_else(|| cur_args.clone());
            if let (Some(module), Some(base)) = (
                with_host(|h| h.classref_name(&self_obj)),
                args.first().and_then(|a| with_host(|h| h.classref_name(a))),
            ) {
                let kind = if method == "append_features" {
                    "include"
                } else {
                    "prepend"
                };
                with_host(|h| h.class_mixin(&base, &module, kind));
            }
            return Ok(Value::Undef);
        }
        // `super` from an override of a Module/Class lifecycle hook whose default
        // is a native no-op. activesupport concerns call `super` in `included`/
        // `extended` to chain up the ancestry; the base hook returns nil.
        if matches!(
            method.as_str(),
            "included"
                | "extended"
                | "prepended"
                | "inherited"
                | "method_added"
                | "method_removed"
                | "method_undefined"
                | "singleton_method_added"
                | "singleton_method_removed"
                | "singleton_method_undefined"
        ) {
            return Ok(Value::Undef);
        }
        // `super` from an override of the native `Module#autoload`. activesupport's
        // `Autoload#autoload` derives a path from the constant name by convention,
        // then calls `super(const, path)` to register it. Register natively under
        // the receiver's namespace.
        if method == "autoload" {
            let args = explicit_args.unwrap_or(cur_args);
            if let (Some(const_arg), Some(path_arg)) = (args.first(), args.get(1)) {
                if let Some(cls) = with_host(|h| h.classref_name(&self_obj)) {
                    let const_name = with_host(|h| h.to_s(const_arg));
                    let path = with_host(|h| h.as_str(path_arg)).unwrap_or_default();
                    let full = format!("{cls}::{const_name}");
                    with_host(|h| h.set_autoload(&full, &path));
                }
            }
            return Ok(Value::Undef);
        }
        // A user override of a universal type query that calls `super` gets the
        // native behavior. Re-dispatching would re-enter the override (infinite
        // recursion), so compute it directly here (mustermann's `Node#is_a?`
        // normalizes a Symbol type then `super(type)`).
        if matches!(method.as_str(), "is_a?" | "kind_of?" | "instance_of?") {
            let args = explicit_args.clone().unwrap_or_else(|| cur_args.clone());
            let ans = args
                .first()
                .and_then(|arg| {
                    with_host(|h| h.classref_name(arg)).map(|cname| {
                        if method == "instance_of?" {
                            with_host(|h| h.class_of(&self_obj)) == cname
                        } else {
                            with_host(|h| h.is_a(&self_obj, &cname))
                        }
                    })
                })
                .unwrap_or(false);
            return Ok(Value::Bool(ans));
        }

        // `super` from a `method_missing` override: the default `BasicObject#
        // method_missing` raises NoMethodError for the unhandled name. A
        // `Delegator#method_missing` calls `super` when the wrapped object does
        // not respond to the forwarded method.
        if method == "method_missing" {
            let args = explicit_args.clone().unwrap_or_else(|| cur_args.clone());
            let mname = args
                .first()
                .map(|a| with_host(|h| h.to_s(a)))
                .unwrap_or_default();
            let target = with_host(|h| match h.classref_name(&self_obj) {
                Some(c) => format!("class {c}"),
                None => format!("an instance of {}", h.class_of(&self_obj)),
            });
            return Err(crate::builtins::raise_exc(
                "NoMethodError",
                &format!("undefined method '{mname}' for {target}"),
            ));
        }
        // `super` from a `def self.new` override — the default `Class#new`:
        // allocate an instance of the *receiver* class (so a subclass's `new`
        // makes the subclass) and run its `initialize`.
        if method == "new" {
            let args = explicit_args.unwrap_or(cur_args);
            let target =
                with_host(|h| h.classref_name(&self_obj)).unwrap_or_else(|| recv_class.clone());
            let obj = with_host(|h| h.new_object(&target));
            if let Some((def, owner)) = with_host(|h| h.find_method_owner(&target, "initialize")) {
                run_method(
                    &def,
                    obj.clone(),
                    &args,
                    block_override,
                    Some("initialize".into()),
                    Some(owner),
                )?;
            }
            return Ok(obj);
        }
        // `super` reaching a *native* builtin method: a user override on a
        // subclass of (or reopening of) Hash/Array/String/etc. calling `super`
        // (`class Params < Hash; def delete(k); …; super; end`). Dispatch straight
        // to the builtin table by the receiver's raw type, bypassing user methods
        // so we don't re-enter the override. Only attempt when the raw type
        // differs from the linearization root (i.e. there is a builtin base).
        let base = with_host(|h| h.dispatch_class(&self_obj));
        if base != recv_class {
            let args = explicit_args.clone().unwrap_or_else(|| cur_args.clone());
            let block = match block_override.clone() {
                Some(b) => Some(b),
                None => with_host(|h| h.cur_scope().block.clone()),
            };
            // `inspect`/`to_s` render the elements, whose own `inspect` may run.
            let r = if matches!(method.as_str(), "inspect" | "to_s") {
                crate::builtins::dispatch_native(&self_obj, &method, &args, block)
            } else {
                crate::builtins::dispatch_by_type(&base, &self_obj, &method, &args, block)
            };
            match &r {
                Ok(_) => return r,
                Err(e) if !e.starts_with("undefined method") => return r,
                _ => {}
            }
        }
        // `super` from a Ruby override of an Exception method (`message`,
        // `to_s`, `detailed_message`, `full_message`, …) reaches the built-in.
        if crate::builtins::is_exception_class(&recv_class) {
            let args = explicit_args.clone().unwrap_or_else(|| cur_args.clone());
            let block = match block_override.clone() {
                Some(b) => Some(b),
                None => with_host(|h| h.cur_scope().block.clone()),
            };
            let r = crate::builtins::dispatch_object_native(
                &self_obj,
                &recv_class,
                &method,
                &args,
                block,
            );
            match &r {
                Ok(_) => return r,
                Err(e) if !e.starts_with("undefined method") => return r,
                // Not a built-in after all: drop the NoMethodError the miss
                // raised, so the fallbacks below report their own answer.
                _ => {
                    with_host(|h| h.take_pending_exc());
                }
            }
            // `Exception#inspect` (`exc_inspect`): the class and `to_s`.
            if method == "inspect" {
                let s = crate::builtins::dispatch(&self_obj, "to_s", &[], None)?;
                let msg = with_host(|h| h.to_s(&s));
                let shown = if msg.is_empty() {
                    recv_class.clone()
                } else if msg.contains('\n') {
                    format!("#<{recv_class}:{}>", inspect_string(&msg))
                } else {
                    format!("#<{recv_class}: {msg}>")
                };
                return Ok(with_host(|h| h.new_string(shown)));
            }
        }
        // `super` reaching an alias whose target is a native method: `alias
        // send_action send` in AbstractController::Base, which Rails'
        // BasicImplicitRender#send_action overrides with a `super` call. The alias
        // is stored as a native marker (not a user MethodDef), so `find_super`
        // above misses it — resolve the native target and dispatch it. (Unlike
        // `native_kernel_alias`, this accepts any native target, e.g. `send`.)
        if let Some(native) = with_host(|h| {
            h.find_alias(&recv_class, &method)
                .and_then(|t| RubyHost::native_alias_target(&t).map(str::to_string))
        }) {
            let args = explicit_args.clone().unwrap_or_else(|| cur_args.clone());
            let block = match block_override.clone() {
                Some(b) => Some(b),
                None => with_host(|h| h.cur_scope().block.clone()),
            };
            return crate::builtins::dispatch(&self_obj, &native, &args, block);
        }
        // `super` reaching a native attr accessor above the override: Rails'
        // AbstractController::Base does `attr_internal :response_body`, and
        // ActionController::Metal#response_body= (a real method override) calls
        // `super` to reach that base writer. `find_super` only walks real methods,
        // so resolve the attr accessor and read/write its field.
        if let Some((field, is_writer)) = with_host(|h| h.attr_access(&recv_class, &method)) {
            let args = explicit_args.clone().unwrap_or_else(|| cur_args.clone());
            return Ok(if is_writer {
                let v = args.first().cloned().unwrap_or(Value::Undef);
                with_host(|h| h.set_ivar_of(&self_obj, &field, v.clone()));
                v
            } else {
                with_host(|h| h.ivar_of(&self_obj, &field))
            });
        }
        // `super` from a copy hook. `Object` really does define
        // `initialize_copy`/`initialize_dup`/`initialize_clone` in MRI, and the
        // copy is already made by the time the hook runs, so the base
        // implementation has nothing left to do — but it must EXIST, since the
        // documented way to write one is to call `super` first.
        if matches!(
            method.as_str(),
            "initialize_copy" | "initialize_dup" | "initialize_clone"
        ) {
            return Ok(self_obj.clone());
        }
        // `super` from an override of a method every object has (`inspect`,
        // `to_s`, `==`, `hash`, `respond_to?`, `freeze`, …) reaches the native
        // one of `Object`/`Kernel` (for a class receiver, of `Module`/`Class`).
        if with_host(|h| {
            h.object_class(&self_obj).is_some() || h.classref_name(&self_obj).is_some()
        }) {
            let args = explicit_args.clone().unwrap_or_else(|| cur_args.clone());
            let block = match block_override.clone() {
                Some(b) => Some(b),
                None => with_host(|h| h.cur_scope().block.clone()),
            };
            match crate::builtins::dispatch_native(&self_obj, &method, &args, block) {
                Err(e) if e.starts_with(&format!("undefined method '{method}' for ")) => {
                    with_host(|h| h.take_pending_exc());
                }
                r => return r,
            }
        }
        return Err(crate::builtins::no_superclass_method(&self_obj, &method));
    };
    let args = explicit_args.unwrap_or(cur_args);
    // A `super { … }` block overrides; otherwise forward the current block.
    let block = match block_override {
        Some(b) => Some(b),
        None => with_host(|h| h.cur_scope().block.clone()),
    };
    run_method(&def, self_obj, &args, block, Some(method), Some(owner))
}

/// Run a proc *template* (by id) in the current frame — used for `begin`/`rescue`
/// /`ensure` bodies, which do not open a new scope. Params (the `rescue => e`
/// binding) are bound into the current frame and restored afterward.
fn run_template(id: usize, args: &[Value]) -> Result<Value, String> {
    let def = with_host(|h| h.proc_def(id));
    let saved: Vec<(String, Option<Value>)> = with_host(|h| {
        def.params
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let prev = h.get_local(p);
                let had = h.local_defined(p);
                h.set_local(p, args.get(i).cloned().unwrap_or(Value::Undef));
                (p.clone(), had.then_some(prev))
            })
            .collect()
    });
    let r = run_proc_chunk(id);
    with_host(|h| {
        let env = h.cur_env();
        for (p, prev) in saved {
            match prev {
                Some(v) => {
                    env.lock().unwrap().vars.insert(p, v);
                }
                None => {
                    env.lock().unwrap().vars.shift_remove(&p);
                }
            }
        }
    });
    r
}

/// Infer a Ruby exception class from a bare error message produced by a builtin
/// that returned `Err(msg)` without an explicit `raise_exc`. Mirrors the class
/// MRI would raise for the same condition; defaults to `RuntimeError` (Ruby's
/// default for a bare `raise "msg"`).
pub(crate) fn infer_exc_class(msg: &str) -> String {
    let m = msg;
    if m.starts_with("undefined method") || m.starts_with("undefined singleton method") {
        "NoMethodError"
    } else if m.starts_with("undefined local variable")
        || m.starts_with("uninitialized constant")
        || m.starts_with("undefined method 'const")
    {
        "NameError"
    } else if m.starts_with("wrong number of arguments") || m.contains("wrong number of arguments")
    {
        "ArgumentError"
    } else if m.starts_with("can't modify frozen") {
        "FrozenError"
    } else if m.starts_with("no implicit conversion")
        || m.contains("can't be coerced")
        || m.contains("is not a class")
        || m.contains("is not a module")
        || m.contains("is not a symbol")
    {
        "TypeError"
    } else if m.contains("divided by 0") {
        "ZeroDivisionError"
    } else if m.starts_with("key not found") || m.starts_with("index") && m.contains("out of") {
        "KeyError"
    } else if m.starts_with("No such file") || m.contains("Errno::") {
        "IOError"
    } else if m.starts_with("stack level too deep") {
        "SystemStackError"
    } else {
        "RuntimeError"
    }
    .to_string()
}

/// Run a `begin`/`rescue`/`ensure` block. The body runs; a raised exception is
/// matched against each `rescue` clause (by class); `ensure` always runs. An
/// unrescued exception is re-raised so an outer `begin` (or the top level) sees
/// it.
pub fn run_begin(begin_id: usize) -> Result<Value, String> {
    let Some(bd) = with_host(|h| h.begin_def(begin_id)) else {
        return Err("bad begin id".to_string());
    };

    // The body may run more than once: a `retry` inside a matching `rescue`
    // clause restarts it from the top.
    let result = loop {
        let mut result = run_template(bd.body, &[]);

        let err = result.as_ref().err().cloned();
        let Some(e) = err else {
            break result;
        };
        // Only a *raised exception* (pending_exc set) is rescuable; a bare
        // `return`/`break` signal must fall through untouched.
        let has_signal = with_host(|h| h.signal.is_some());
        if has_signal {
            break result;
        }
        let mut exc = with_host(|h| h.take_pending_exc());
        // A Rust-level `Err(msg)` with no pending-exception object still marks a
        // raised Ruby exception — many builtins `return Err(msg)` directly rather
        // than routing through `raise_exc`. Without an object, `rescue => e` would
        // bind `e` to nil (sinatra's `handle_exception!` then crashes on
        // `boom.message`). Synthesize one, inferring the class from the message so
        // `rescue NoMethodError`/etc. still matches.
        if exc.is_none() {
            let class = infer_exc_class(&e);
            let v = with_host(|h| h.new_exception(&class, &e));
            exc = Some(v);
        }
        let exc_class = exc
            .as_ref()
            .and_then(|v| with_host(|h| h.object_class(v)))
            .unwrap_or_else(|| "StandardError".to_string());
        let excv = exc.clone().unwrap_or(Value::Undef);
        let mut handled = false;
        let mut retrying = false;
        for rd in &bd.rescues {
            // A bare `rescue` (no classes, no splat) catches StandardError and
            // nothing above it — `SystemExit`, `LoadError`, `NotImplementedError`
            // and friends deliberately fall through it, as in MRI.
            let is_bare = rd.classes.is_empty()
                && rd.splat.is_none()
                && with_host(|h| h.exc_matches(&exc_class, "StandardError"));
            let static_match = rd
                .classes
                .iter()
                .any(|c| with_host(|h| h.exc_matches(&exc_class, c)));
            // A `rescue *expr` splat: run its proc for the class(es) and match.
            let splat_match = if !is_bare && !static_match {
                match rd.splat {
                    Some(sid) => {
                        let cv = run_template(sid, &[])?;
                        let listed = with_host(|h| h.as_array(&cv)).unwrap_or_else(|| vec![cv]);
                        let mut hit = false;
                        for c in &listed {
                            hit = rescue_matches(c, &excv, &exc_class)?;
                            if hit {
                                break;
                            }
                        }
                        hit
                    }
                    None => false,
                }
            } else {
                false
            };
            let matches = is_bare || static_match || splat_match;
            if matches {
                // Ruby exposes the exception being handled as `$!` for the
                // duration of the clause (whether or not it is bound via
                // `=> e`), then restores the prior value on exit — supporting
                // nested begin/rescue.
                let prev_bang = with_host(|h| h.get_global("!"));
                with_host(|h| h.seal_backtrace(&excv));
                with_host(|h| h.set_global("!", excv.clone()));
                result = run_template(rd.body, &[]);
                with_host(|h| h.set_global("!", prev_bang));
                handled = true;
                // A `retry` in the clause clears itself and restarts the body.
                retrying = take_retry_signal();
                break;
            }
        }
        if retrying {
            continue;
        }
        if !handled {
            // Re-raise for an outer handler.
            with_host(|h| h.pending_exc = exc);
            result = Err(e);
        }
        break result;
    };

    if let Some(eid) = bd.ensure {
        // `ensure` always runs; an exception it raises supersedes the result.
        // While an exception is propagating through it, `$!` is that exception.
        // What is leaving the `begin` — a signal or an exception — is set aside:
        // the calls the clause makes have signals and exceptions of their own.
        let (signal, in_flight) = with_host(|h| {
            let signal = h.signal.take();
            let exc = h
                .pending_exc
                .take_if(|_| result.is_err() && signal.is_none());
            (signal, exc)
        });
        let prev_bang = with_host(|h| h.get_global("!"));
        if let Some(exc) = &in_flight {
            with_host(|h| h.set_global("!", exc.clone()));
        }
        let ran = run_template(eid, &[]);
        if in_flight.is_some() {
            with_host(|h| h.set_global("!", prev_bang));
        }
        // Leaving the clause itself (`return`, `break`, `raise`) replaces it.
        if ran.is_err() || with_host(|h| h.signal.is_some()) {
            return ran;
        }
        with_host(|h| {
            h.signal = signal;
            if in_flight.is_some() {
                h.pending_exc = in_flight;
            }
        });
    }
    result
}

/// Whether the `rescue` entry `c` catches `exc`: MRI asks `c === exc`, of a class
/// or module only.
fn rescue_matches(c: &Value, exc: &Value, exc_class: &str) -> Result<bool, String> {
    let Some(name) = with_host(|h| h.classref_name(c)) else {
        return Err(crate::builtins::raise_exc(
            "TypeError",
            "class or module required for rescue clause",
        ));
    };
    if with_host(|h| h.exc_matches(exc_class, &name)) {
        return Ok(true);
    }
    if with_host(|h| h.find_class_method(&name, "===").is_none()) {
        return Ok(false);
    }
    let r = crate::builtins::dispatch(c, "===", std::slice::from_ref(exc), None)?;
    Ok(with_host(|h| h.truthy(&r)))
}

/// Invoke a block/proc with the given arguments in the frame it was *created*
/// in (Ruby blocks capture and mutate the lexical surrounding scope). Block
/// params are bound for the duration and restored afterward. A single Array
/// argument to a multi-parameter block is destructured, matching Ruby.
pub fn call_proc(proc_val: &Value, args: &[Value]) -> Result<Value, String> {
    call_proc_self(proc_val, args, None)
}

// ---- Fiber (stackful coroutines, same-thread via corosensei) ----------------

thread_local! {
    /// Id of the fiber whose body is currently executing on this thread, or
    /// `None` at the root. `Fiber.yield` suspends this fiber; yielding at the
    /// root is a FiberError.
    static CUR_FIBER: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };

    /// Live fibers for THIS thread, indexed by `RObj::Fiber.id`. Fibers are
    /// thread-owned — a corosensei `Coroutine` holds a native stack plus a raw
    /// yielder pointer valid only on its creating thread — so they live here, not
    /// on the shared `Send` `RubyHost`. (MRI likewise forbids resuming a fiber on
    /// a thread other than the one that created it.)
    static FIBERS: RefCell<Vec<FiberCell>> = const { RefCell::new(Vec::new()) };

    /// This OS thread's own `Thread.current` object, created on first request.
    static CURRENT_THREAD: RefCell<Option<Value>> = const { RefCell::new(None) };

    /// A stable "main fiber" object returned by `Fiber.current` at the root
    /// (outside any `Fiber.new` body), created on first request.
    static MAIN_FIBER: RefCell<Option<Value>> = const { RefCell::new(None) };
}

/// `Fiber.current` — a stable object identifying the running fiber. At the root
/// this is a cached main-fiber object; only identity is modeled (i18n stores it
/// as a config `owner` and later compares), not resume/alive state. Full
/// per-fiber identity inside a `Fiber.new` body is not distinguished yet.
pub fn current_fiber() -> Value {
    if let Some(v) = MAIN_FIBER.with(|c| c.borrow().clone()) {
        return v;
    }
    let v = with_host(|h| h.new_object("Fiber"));
    MAIN_FIBER.with(|c| *c.borrow_mut() = Some(v.clone()));
    v
}

/// Register a `Thread` object for `cell`.
fn alloc_thread(cell: ThreadCell) -> Value {
    with_host(|h| {
        let id = h.threads.len() as u32;
        h.threads.push(cell);
        let v = h.alloc(RObj::Thread { id });
        h.threads[id as usize].object = v.clone();
        v
    })
}

/// `Thread.current` — the `Thread` object of the running OS thread.
pub fn current_thread() -> Value {
    if let Some(v) = CURRENT_THREAD.with(|c| c.borrow().clone()) {
        return v;
    }
    let v = alloc_thread(ThreadCell {
        result: None,
        exc: None,
        done: false,
        control: Some(crate::thread::control()),
        origin: String::new(),
        object: Value::Undef,
    });
    CURRENT_THREAD.with(|c| *c.borrow_mut() = Some(v.clone()));
    v
}

/// Record the calling thread as the program's main one.
pub fn set_main_thread() {
    let t = current_thread();
    let id = crate::thread::control().id;
    with_host(|h| h.main_thread = Some((id, t)));
    crate::thread::set_main();
}

/// Whether the calling thread is the program's main one.
pub fn on_main_thread() -> bool {
    let id = crate::thread::control().id;
    with_host(|h| h.main_thread.as_ref().map_or(true, |(m, _)| *m == id))
}

/// `Thread.main`.
pub fn main_thread() -> Value {
    with_host(|h| h.main_thread.as_ref().map(|(_, t)| t.clone())).unwrap_or_else(current_thread)
}

pub fn is_current_thread(thread: &Value) -> bool {
    current_thread() == *thread
}

/// Access this thread's fiber table.
fn with_fibers<R>(f: impl FnOnce(&mut Vec<FiberCell>) -> R) -> R {
    FIBERS.with(|c| f(&mut c.borrow_mut()))
}

impl RubyHost {
    /// Swap the volatile execution context in one shot, returning the previous
    /// one. Used to install a fiber's context on resume and pull it back out on
    /// suspend/return, keeping caller and fiber execution states isolated.
    fn install_fiber_ctx(&mut self, mut c: FiberContext) -> FiberContext {
        std::mem::swap(&mut self.active_scope, &mut c.active_scope);
        std::mem::swap(&mut self.signal, &mut c.signal);
        std::mem::swap(&mut self.catch_tags, &mut c.catch_tags);
        std::mem::swap(&mut self.pending_exc, &mut c.pending_exc);
        std::mem::swap(&mut self.error, &mut c.error);
        std::mem::swap(&mut self.frames, &mut c.frames);
        std::mem::swap(&mut self.enum_sinks, &mut c.enum_sinks);
        std::mem::swap(&mut self.around_stack, &mut c.around_stack);
        CALL_SITES.with(|s| std::mem::swap(&mut *s.borrow_mut(), &mut c.call_sites));
        c
    }
}

/// The root frame a fiber's execution context starts with, so `cur_scope` never
/// hits an empty `frames` before the fiber body's proc pushes its own frame.
fn fiber_root_frame() -> Frame {
    Frame {
        scope: Scope {
            locals: new_env(),
            block: None,
            self_obj: Value::Undef,
            method_name: None,
            def_class: None,
            frame_id: next_frame_id(),
        },
        args: Vec::new(),
        line: 0,
    }
}

/// `Fiber.new { |first| ... }`: build a suspended stackful coroutine whose body
/// runs the block. Nothing executes until the first `resume`.
pub fn new_fiber(block: Value) -> Result<Value, String> {
    let id = with_fibers(|fibers| {
        let id = fibers.len() as u32;
        fibers.push(FiberCell {
            coro: None,
            yielder: std::ptr::null(),
            ctx: FiberContext {
                frames: vec![fiber_root_frame()],
                ..FiberContext::default()
            },
            floor: 0,
            depth: 0,
            done: false,
        });
        id
    });
    let stack = corosensei::stack::DefaultStack::new(THREAD_STACK).map_err(|e| {
        crate::builtins::raise_exc(
            "FiberError",
            &format!("can't alloc machine stack to fiber: {e}"),
        )
    })?;
    let floor = corosensei::stack::Stack::limit(&stack).get() + STACK_RESERVE;
    let coro = corosensei::Coroutine::with_stack(
        stack,
        move |yielder: &corosensei::Yielder<Value, Value>, first: Value| {
            // Same thread → publish the yielder pointer so `Fiber.yield` (running
            // deep inside this body's VM) can reach it. Valid for the body's life.
            with_fibers(|fibers| fibers[id as usize].yielder = yielder as *const _ as *const ());
            // The first resume value becomes the block's single parameter (MRI).
            call_proc(&block, std::slice::from_ref(&first))
        },
    );
    with_fibers(|fibers| {
        fibers[id as usize].coro = Some(coro);
        fibers[id as usize].floor = floor;
    });
    Ok(with_host(|h| h.alloc(RObj::Fiber { id })))
}

/// `Fiber.yield(v)` — suspend the running fiber, handing `v` to `resume`'s
/// caller; returns the value the next `resume(x)` supplies. FiberError at root.
pub fn fiber_yield(v: Value) -> Result<Value, String> {
    let id = match CUR_FIBER.with(|c| c.get()) {
        Some(id) => id,
        None => {
            return Err(crate::builtins::raise_exc(
                "FiberError",
                "attempt to yield on a not resumed fiber",
            ))
        }
    };
    let yp = with_fibers(|fibers| fibers[id as usize].yielder);
    // SAFETY: same-thread coroutine; the yielder lives for the whole fiber body,
    // and we only reach here from inside that body (its stack is live).
    let yielder = unsafe { &*(yp as *const corosensei::Yielder<Value, Value>) };
    let answer = yielder.suspend(v);
    if let Some(home) = UNWIND_FIBER.with(|c| c.take()) {
        raise_break_out(home);
    }
    Ok(answer)
}

thread_local! {
    /// Set for the resume that unwinds a fiber: the home its break is bound for.
    static UNWIND_FIBER: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

/// End a suspended fiber early: its `Fiber.yield` breaks out for `home`, so the
/// body's `ensure` clauses run.
pub fn fiber_unwind(fiber: &Value, home: u64) -> Result<(), String> {
    UNWIND_FIBER.with(|c| c.set(Some(home)));
    fiber_resume(fiber, Value::Undef).map(|_| ())
}

/// `fiber.resume(v)` — run the fiber until its next `Fiber.yield` or its block
/// returns. FiberError on a dead (returned) fiber. Preserves the shared host:
/// the coroutine is taken out so the body re-enters `with_host` freely, and the
/// volatile context is swapped so the caller's scope/signal survive the switch.
pub fn fiber_resume(fiber: &Value, v: Value) -> Result<Value, String> {
    let id = match with_host(|h| h.obj(fiber).cloned()) {
        Some(RObj::Fiber { id }) => id,
        _ => return Err("not a fiber".into()),
    };
    if with_fibers(|fibers| fibers[id as usize].done) {
        return Err(crate::builtins::raise_exc(
            "FiberError",
            "attempt to resume a terminated fiber",
        ));
    }
    let mut coro = with_fibers(|fibers| fibers[id as usize].coro.take())
        .ok_or_else(|| crate::builtins::raise_exc("FiberError", "double resume of a fiber"))?;

    // Install the fiber's context; keep the caller's in a local across resume.
    let fiber_ctx = with_fibers(|fibers| std::mem::take(&mut fibers[id as usize].ctx));
    let caller_ctx = with_host(|h| h.install_fiber_ctx(fiber_ctx));
    let prev = CUR_FIBER.with(|c| c.replace(Some(id)));
    let (floor, depth) = with_fibers(|fibers| {
        let f = &fibers[id as usize];
        (f.floor, f.depth)
    });
    let prev_depth = PROC_DEPTH.with(|c| c.replace(depth));
    let prev_floor = STACK_FLOOR.with(|c| c.replace(floor));

    let out = coro.resume(v); // no host borrow held; body drives its own VM

    STACK_FLOOR.with(|c| c.set(prev_floor));
    let depth = PROC_DEPTH.with(|c| c.replace(prev_depth));
    CUR_FIBER.with(|c| c.set(prev));
    // Pull the fiber's context back out, restore the caller's.
    let mut fiber_ctx = with_host(|h| h.install_fiber_ctx(caller_ctx));

    let out = match out {
        corosensei::CoroutineResult::Yield(y) => Ok(y),
        corosensei::CoroutineResult::Return(r) => {
            with_fibers(|fibers| fibers[id as usize].done = true);
            if r.is_err() {
                // The raise happened on the fiber's side of the swap, so the
                // exception OBJECT sits in the fiber's context while only the
                // message string rides out in the `Err`. Hand the object back to
                // the caller, or `rescue` would rebuild it from that string and
                // every `raise TypeError` would arrive as a bare RuntimeError.
                if let Some(exc) = fiber_ctx.pending_exc.take() {
                    with_host(|h| h.set_pending_exc(exc));
                }
            }
            r // block's value, or a propagated raise
        }
    };
    with_fibers(|fibers| {
        fibers[id as usize].ctx = fiber_ctx;
        // A finished fiber gives its stack back.
        let f = &mut fibers[id as usize];
        f.depth = depth;
        f.coro = (!f.done).then_some(coro);
    });
    out
}

/// `fiber.alive?` — false once the block has returned.
pub fn fiber_alive(fiber: &Value) -> bool {
    match with_host(|h| h.obj(fiber).cloned()) {
        Some(RObj::Fiber { id }) => with_fibers(|fibers| !fibers[id as usize].done),
        _ => false,
    }
}

// ---- Thread (real OS threads serialized by the GVL) ------------------------

/// The stack of a Ruby thread or fiber: address space, committed only as it is
/// used.
const THREAD_STACK: usize = 128 << 20;

/// The most a stack keeps in reserve past the point where the recursion guard
/// trips, for the native code running between two guarded calls.
const STACK_RESERVE: usize = 4 << 20;

/// The smallest stack guarded by bytes. One Ruby call can take a tenth of a
/// default 2 MiB Rust thread in a debug build, which leaves no room for a
/// reserve; there only the frame count applies. The interpreter's own threads
/// and fibers are far larger.
const GUARDED_STACK: usize = 4 << 20;

thread_local! {
    /// The address the running stack may not grow below: this thread's own
    /// stack, or the running fiber's.
    static STACK_FLOOR: std::cell::Cell<usize> = std::cell::Cell::new(thread_stack_floor());
}

/// The calling thread's `STACK_FLOOR`, from the bounds the system gives for it.
fn thread_stack_floor() -> usize {
    // SAFETY: plain queries about the calling thread, into locals.
    let (low, size) = unsafe {
        let me = libc::pthread_self();
        #[cfg(target_os = "macos")]
        {
            let size = libc::pthread_get_stacksize_np(me);
            let top = libc::pthread_get_stackaddr_np(me) as usize;
            (top.saturating_sub(size), size)
        }
        #[cfg(target_os = "linux")]
        {
            let mut attr: libc::pthread_attr_t = std::mem::zeroed();
            let (mut low, mut size) = (std::ptr::null_mut(), 0);
            if libc::pthread_getattr_np(me, &mut attr) == 0 {
                libc::pthread_attr_getstack(&attr, &mut low, &mut size);
                libc::pthread_attr_destroy(&mut attr);
            }
            (low as usize, size)
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            let _ = me;
            (0, 0)
        }
    };
    if size < GUARDED_STACK {
        return 0;
    }
    low + STACK_RESERVE.min(size / 16)
}

/// The current stack position, near enough for the recursion guard.
#[inline(never)]
fn stack_position() -> usize {
    let here = 0u8;
    std::hint::black_box(&here) as *const u8 as usize
}

/// Whether the running stack is down to its reserve.
fn stack_exhausted() -> bool {
    stack_position() < STACK_FLOOR.with(|c| c.get())
}

/// `Thread.new(*args) { |*args| … }` — spawn an OS thread running `block` under
/// the GVL. The new thread waits for its spawner to release it, giving MRI's
/// one-Ruby-thread-at-a-time semantics.
pub fn spawn_thread(block: Value, args: Vec<Value>) -> Result<Value, String> {
    let origin = crate::builtins::block_origin(&block);
    let thread = alloc_thread(ThreadCell {
        result: None,
        exc: None,
        done: false,
        control: None,
        origin,
        object: Value::Undef,
    });
    with_host(|h| h.live_threads += 1);
    // The child shares this program's heap. Cloning the handle only bumps its
    // refcount; it neither locks nor swaps the current VM.
    let vm = current_vm();
    let me = thread.clone();
    let spawned = std::thread::Builder::new()
        .stack_size(THREAD_STACK)
        .spawn(move || {
            install_current_vm(vm);
            CURRENT_THREAD.with(|c| *c.borrow_mut() = Some(me.clone()));
            with_gvl(|| run_thread_body(&me, &block, &args));
            crate::thread::wake_parked();
            // The cached object belongs to a heap this thread is leaving.
            CURRENT_THREAD.with(|c| *c.borrow_mut() = None);
        });
    if let Err(e) = spawned {
        with_host(|h| h.live_threads -= 1);
        return Err(crate::builtins::raise_exc(
            "ThreadError",
            &format!("can't create Thread: {e}"),
        ));
    }
    crate::thread::thread_started();
    Ok(thread)
}

/// Run `f` on the cell of a `Thread` object.
fn with_thread_cell<R>(thread: &Value, f: impl FnOnce(&mut ThreadCell) -> R) -> Option<R> {
    with_host(|h| match h.obj(thread) {
        Some(RObj::Thread { id }) => {
            let id = *id as usize;
            h.threads.get_mut(id).map(f)
        }
        _ => None,
    })
}

/// The body an OS thread runs, under the GVL: a fresh execution context, the
/// block, and the outcome published for `join`/`value`.
fn run_thread_body(me: &Value, block: &Value, args: &[Value]) {
    let control = crate::thread::control();
    with_thread_cell(me, |c| c.control = Some(control.clone()));
    let fresh = FiberContext {
        frames: vec![fiber_root_frame()],
        ..FiberContext::default()
    };
    with_host(|h| {
        h.install_fiber_ctx(fresh);
        for g in THREAD_GLOBALS {
            h.set_global(g, Value::Undef);
        }
    });
    let r = call_proc(block, args);
    let exc = match r {
        Err(_) => with_host(|h| h.take_pending_exc()),
        Ok(_) => None,
    };
    with_host(|h| h.signal = None);
    let r = match r {
        // `Thread#kill` and `Thread.exit` end the thread without a value.
        _ if control.killed.load(std::sync::atomic::Ordering::SeqCst) => Ok(Value::Undef),
        r => r,
    };
    let is_exit = exc
        .as_ref()
        .is_some_and(|e| with_host(|h| h.class_of(e)) == "SystemExit");
    if let (Err(e), false) = (&r, is_exit) {
        crate::thread::report_failure(me, exc.as_ref(), e);
    }
    if let (true, Some(e)) = (is_exit, &exc) {
        // `exit` in a thread ends the program, from the main thread.
        crate::thread::raise_in_main(e);
    }
    with_thread_cell(me, |c| {
        c.result = Some(if is_exit { Ok(Value::Undef) } else { r });
        c.exc = exc.filter(|_| !is_exit);
        c.done = true;
    });
    with_host(|h| {
        h.live_threads -= 1;
        h.install_fiber_ctx(FiberContext::default());
    });
}

/// What a finished thread left: its value, or its exception raised again.
pub fn thread_outcome(thread: &Value) -> Result<Value, String> {
    let (result, exc) =
        with_thread_cell(thread, |c| (c.result.clone(), c.exc.clone())).unwrap_or((None, None));
    if let (Some(Err(_)), Some(exc)) = (&result, exc) {
        with_host(|h| h.set_pending_exc(exc));
    }
    result.unwrap_or(Ok(Value::Undef))
}

/// Whether a finished thread ended with an exception.
pub fn thread_failed(thread: &Value) -> bool {
    with_thread_cell(thread, |c| matches!(c.result, Some(Err(_)))).unwrap_or(false)
}

/// `Thread#alive?` — true until the body has finished.
pub fn thread_alive(thread: &Value) -> bool {
    with_thread_cell(thread, |c| !c.done).unwrap_or(false)
}

pub fn thread_control(thread: &Value) -> Option<Arc<crate::thread::Control>> {
    with_thread_cell(thread, |c| c.control.clone()).flatten()
}

/// `Thread.list`: the main thread and every live one.
pub fn live_thread_list() -> Value {
    current_thread();
    with_host(|h| {
        let list = h
            .threads
            .iter()
            .filter(|t| !t.done)
            .map(|t| t.object.clone())
            .collect();
        h.new_array(list)
    })
}

/// In the child of a `fork`: this thread is the only one, and the main one.
pub fn after_fork() {
    let me = current_thread();
    with_host(|h| {
        h.live_threads = 0;
        h.parked_forever = 0;
        for i in 0..h.threads.len() {
            h.threads[i].done = true;
        }
    });
    with_thread_cell(&me, |c| c.done = false);
    set_main_thread();
}

/// End a forked child whose block answered `r`, as a program ends: `at_exit`
/// handlers, an uncaught exception reported, buffers written.
pub fn finish_child(r: Result<Value, String>) -> ! {
    std::process::exit(finish_program(r))
}

/// Run the end of a program that answered `r` and give its exit status.
fn finish_program(r: Result<Value, String>) -> i32 {
    let mut code = 0;
    with_host(|h| h.signal = None);
    if let Err(e) = r {
        code = match with_host(|h| h.pending_system_exit()) {
            Some(code) => code,
            None => {
                eprintln!("{}", uncaught_report().unwrap_or(e));
                1
            }
        };
    }
    run_at_exit_handlers().unwrap_or(code)
}

/// The tag that unwinds a killed thread; no `catch` can name it.
const KILL_TAG: Value = Value::Int(i64::MIN);

fn timeout_tag(token: u64) -> Value {
    Value::Int(i64::MIN + 1 + token as i64)
}

/// Unwind the thread: `ensure` clauses run, `rescue` clauses do not.
pub fn raise_kill_signal() {
    with_host(|h| h.signal = Some(Signal::Throw(KILL_TAG, Value::Undef)));
}

/// Unwind to the `Timeout.timeout` with this token.
pub fn raise_timeout_signal(token: u64) {
    with_host(|h| h.signal = Some(Signal::Throw(timeout_tag(token), Value::Undef)));
}

/// Whether the thread is unwinding to that `Timeout.timeout`, which it now has
/// reached.
pub fn take_timeout_signal(token: u64) -> bool {
    take_throw(&timeout_tag(token)).is_some()
}

// ---- SQLite3 side table ---------------------------------------------------

/// Open a `SQLite3::Database` on `path` (`":memory:"` — or the empty string — for
/// an in-memory DB), registering the owned `rusqlite::Connection` in the host
/// side table and returning a fresh `RObj::Db` handle. The connection is opened
/// before the host borrow so no nested `with_host` is held. Errors (bad path,
/// permissions) surface as the message for a `SQLite3::SQLException`.
pub fn db_open(path: &str) -> Result<Value, String> {
    let conn = if path == ":memory:" || path.is_empty() {
        rusqlite::Connection::open_in_memory()
    } else {
        rusqlite::Connection::open(path)
    }
    .map_err(|e| e.to_string())?;
    Ok(with_host(|h| {
        let id = h.db_handles.len() as u32;
        h.db_handles.push(Some(DbCell {
            conn,
            results_as_hash: false,
        }));
        h.alloc(RObj::Db { id })
    }))
}

/// The `db_handles` index behind a `Db` value, if `v` is one.
fn db_id(v: &Value) -> Option<u32> {
    match with_host(|h| h.obj(v).cloned()) {
        Some(RObj::Db { id }) => Some(id),
        _ => None,
    }
}

/// Prepare `sql`, bind the positional `binds`, run it, and collect the result as
/// `(column_names, rows)` where each row is the raw sqlite column values. The
/// whole prepare/step loop runs inside a single `with_host` borrow because a
/// `SqlVal` (`rusqlite::types::Value`) is owned native data that never touches
/// the object heap — the caller converts to Ruby `Value`s afterward, avoiding a
/// second `&mut self` borrow while the connection is live. Non-SELECT statements
/// (DDL/DML) execute here too and simply return zero rows.
pub fn db_execute(
    v: &Value,
    sql: &str,
    binds: &[SqlVal],
) -> Result<(Vec<String>, Vec<Vec<SqlVal>>), String> {
    let id = db_id(v).ok_or_else(|| "not a database handle".to_string())?;
    with_host(|h| {
        let cell = h
            .db_handles
            .get(id as usize)
            .and_then(|c| c.as_ref())
            .ok_or_else(|| "cannot use a closed database".to_string())?;
        let mut stmt = cell.conn.prepare(sql).map_err(|e| e.to_string())?;
        let ncol = stmt.column_count();
        let cols: Vec<String> = stmt.column_names().iter().map(|s| s.to_string()).collect();
        // The sqlite3 gem leaves any placeholder with no supplied bind as NULL
        // (`execute(sql, "one")` against two `?`s binds the second to NULL). Pad
        // to the statement's parameter count so rusqlite's strict count check
        // matches that lenient behavior.
        let nparams = stmt.parameter_count();
        let mut binds = binds.to_vec();
        binds.resize(binds.len().max(nparams), SqlVal::Null);
        let mut rows = stmt
            .query(rusqlite::params_from_iter(binds.iter()))
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            let mut r = Vec::with_capacity(ncol);
            for i in 0..ncol {
                let val: SqlVal = row.get(i).map_err(|e| e.to_string())?;
                r.push(val);
            }
            out.push(r);
        }
        Ok((cols, out))
    })
}

/// `db.last_insert_row_id` — the rowid of the most recent successful INSERT.
pub fn db_last_insert_rowid(v: &Value) -> i64 {
    match db_id(v) {
        Some(id) => with_host(|h| {
            h.db_handles
                .get(id as usize)
                .and_then(|c| c.as_ref())
                .map(|c| c.conn.last_insert_rowid())
                .unwrap_or(0)
        }),
        None => 0,
    }
}

/// `db.changes` — rows modified by the most recent INSERT/UPDATE/DELETE.
pub fn db_changes(v: &Value) -> i64 {
    match db_id(v) {
        Some(id) => with_host(|h| {
            h.db_handles
                .get(id as usize)
                .and_then(|c| c.as_ref())
                .map(|c| c.conn.changes() as i64)
                .unwrap_or(0)
        }),
        None => 0,
    }
}

/// `db.close` — drop the connection (closing the file), leaving the handle
/// closed. Idempotent.
pub fn db_close(v: &Value) {
    if let Some(id) = db_id(v) {
        with_host(|h| {
            if let Some(slot) = h.db_handles.get_mut(id as usize) {
                *slot = None;
            }
        });
    }
}

/// `db.closed?` — true once `close` has run (or `v` is not a live handle).
pub fn db_closed(v: &Value) -> bool {
    match db_id(v) {
        Some(id) => with_host(|h| !matches!(h.db_handles.get(id as usize), Some(Some(_)))),
        None => true,
    }
}

/// `db.results_as_hash = flag`.
pub fn db_set_results_as_hash(v: &Value, on: bool) {
    if let Some(id) = db_id(v) {
        with_host(|h| {
            if let Some(Some(cell)) = h.db_handles.get_mut(id as usize) {
                cell.results_as_hash = on;
            }
        });
    }
}

/// Whether `db.results_as_hash` is set (rows returned as Hashes).
pub fn db_results_as_hash(v: &Value) -> bool {
    match db_id(v) {
        Some(id) => with_host(
            |h| matches!(h.db_handles.get(id as usize), Some(Some(c)) if c.results_as_hash),
        ),
        None => false,
    }
}

// ---- Fiddle (FFI) side table ----------------------------------------------

/// `Fiddle.dlopen(path)` / `Fiddle::Handle.new(path)`. A `nil`/empty path opens
/// the current process' global symbol scope (`dlopen(NULL)`), so libc symbols
/// already loaded into the process — `strlen`, `abs`, `sqrt`, `getenv` — are
/// resolvable without naming a library file. A path opens that shared object
/// with `RTLD_LAZY | RTLD_GLOBAL` (the sqlite3-gem/MRI default). Returns a fresh
/// `RObj::FiddleHandle` value.
pub fn fiddle_dlopen(path: Option<&str>) -> Result<Value, String> {
    let lib = match path {
        None => libloading::os::unix::Library::this(),
        Some(p) => {
            // SAFETY: `dlopen` of a user-named library. This runs arbitrary
            // constructor code in the loaded object, exactly as MRI's
            // `Fiddle.dlopen` does — the operation is inherently unsafe and its
            // safety is the caller's responsibility (a bad path only errors).
            unsafe {
                libloading::os::unix::Library::open(Some(p), libc::RTLD_LAZY | libc::RTLD_GLOBAL)
                    .map_err(|e| e.to_string())?
            }
        }
    };
    Ok(with_host(|h| {
        let id = h.fiddle_libs.len() as u32;
        h.fiddle_libs.push(Some(FiddleLib(lib)));
        h.alloc(RObj::FiddleHandle { id })
    }))
}

/// Resolve `name` in a `Fiddle::Handle` to its raw code address (`handle[name]`
/// / `handle.sym(name)`). Errors if the handle is closed or the symbol is
/// missing (MRI raises `Fiddle::DLError`).
pub fn fiddle_sym(v: &Value, name: &str) -> Result<u64, String> {
    let id = match with_host(|h| h.obj(v).cloned()) {
        Some(RObj::FiddleHandle { id }) => id,
        _ => return Err("not a Fiddle::Handle".to_string()),
    };
    with_host(|h| {
        let lib = h
            .fiddle_libs
            .get(id as usize)
            .and_then(|l| l.as_ref())
            .ok_or_else(|| "closed handle".to_string())?;
        // libloading appends a trailing NUL if absent; pass it explicitly.
        let mut sym_bytes = name.as_bytes().to_vec();
        sym_bytes.push(0);
        // SAFETY: `dlsym`. The returned `Symbol` borrows the library; `into_raw`
        // detaches it into a bare address that stays valid while the library is
        // loaded (it lives in `fiddle_libs` until `#close`). We only read the
        // address, never call through this typing.
        let sym: libloading::os::unix::Symbol<*mut std::ffi::c_void> =
            unsafe { lib.0.get(&sym_bytes).map_err(|e| e.to_string())? };
        Ok(sym.into_raw() as u64)
    })
}

/// The `(addr, arg type codes, ret type code)` behind a `Fiddle::Function`.
pub fn fiddle_func_parts(v: &Value) -> Option<(u64, Vec<i32>, i32)> {
    match with_host(|h| h.obj(v).cloned()) {
        Some(RObj::FiddleFunc { addr, args, ret }) => Some((addr, args, ret)),
        _ => None,
    }
}

/// The `(addr, size)` behind a `Fiddle::Pointer`.
pub fn fiddle_ptr_parts(v: &Value) -> Option<(u64, i64)> {
    match with_host(|h| h.obj(v).cloned()) {
        Some(RObj::FiddlePtr { addr, size, .. }) => Some((addr, size)),
        _ => None,
    }
}

/// Build a `Fiddle::Function` value from a resolved address and its runtime
/// signature (argument type codes + return type code).
pub fn fiddle_func_new(addr: u64, args: Vec<i32>, ret: i32) -> Value {
    with_host(|h| h.alloc(RObj::FiddleFunc { addr, args, ret }))
}

/// `handle.close` — drop the library (unloads it), leaving the handle closed.
pub fn fiddle_handle_close(v: &Value) {
    if let Some(RObj::FiddleHandle { id }) = with_host(|h| h.obj(v).cloned()) {
        with_host(|h| {
            if let Some(slot) = h.fiddle_libs.get_mut(id as usize) {
                *slot = None;
            }
        });
    }
}

/// Allocate an owned, heap-backed `Fiddle::Pointer` from `buf` and record its
/// stable data address. `size` is the logical byte size exposed to Ruby
/// (`Pointer#size`); `buf` may carry a trailing NUL beyond `size` so `#to_s`
/// reads a valid C string.
pub fn fiddle_alloc(buf: Vec<u8>, size: i64) -> Value {
    with_host(|h| {
        let id = h.fiddle_mem.len() as u32;
        h.fiddle_mem.push(Some(buf.into_boxed_slice()));
        let addr = h.fiddle_mem[id as usize].as_ref().unwrap().as_ptr() as u64;
        h.alloc(RObj::FiddlePtr {
            addr,
            size,
            owned: Some(id),
        })
    })
}

/// A `Fiddle::Pointer` that borrows memory it does not own (a `TYPE_VOIDP`
/// result, or `Pointer.new(addr)`). `size` 0 means "unknown length".
pub fn fiddle_ptr_raw(addr: u64, size: i64) -> Value {
    with_host(|h| {
        h.alloc(RObj::FiddlePtr {
            addr,
            size,
            owned: None,
        })
    })
}

/// `ptr.free` — release an owned buffer. A no-op on a borrowed pointer.
pub fn fiddle_free(v: &Value) {
    if let Some(RObj::FiddlePtr {
        owned: Some(id), ..
    }) = with_host(|h| h.obj(v).cloned())
    {
        with_host(|h| {
            if let Some(slot) = h.fiddle_mem.get_mut(id as usize) {
                *slot = None;
            }
        });
    }
}

/// Read a NUL-terminated C string at `addr`. Empty for a null pointer.
///
/// SAFETY: dereferences a raw address the caller asserts is a valid, live,
/// NUL-terminated C string. A wrong address crashes the process — this is the
/// documented low-level contract of `Fiddle::Pointer#to_s`, matching MRI.
pub fn fiddle_read_cstr(addr: u64) -> String {
    if addr == 0 {
        return String::new();
    }
    unsafe {
        std::ffi::CStr::from_ptr(addr as *const std::os::raw::c_char)
            .to_string_lossy()
            .into_owned()
    }
}

/// Read exactly `len` bytes at `addr` as a (lossily-decoded) String. Empty for a
/// null pointer or zero length.
///
/// SAFETY: reads `len` bytes from a raw address the caller asserts is valid and
/// at least `len` bytes long (Fiddle's low-level contract).
pub fn fiddle_read_bytes(addr: u64, len: usize) -> String {
    if addr == 0 || len == 0 {
        return String::new();
    }
    unsafe {
        let sl = std::slice::from_raw_parts(addr as *const u8, len);
        String::from_utf8_lossy(sl).into_owned()
    }
}

/// Read one raw byte at `addr` (`Fiddle::Pointer#[i]`), unmangled — the `String`
/// read path lossily re-encodes non-UTF-8 bytes, so a direct byte read is needed.
pub fn fiddle_read_byte(addr: u64) -> u8 {
    if addr == 0 {
        return 0;
    }
    unsafe { *(addr as *const u8) }
}

/// Write `bytes` into the memory at `addr` (`Fiddle::Pointer#[]=`). The caller
/// clamps the length to the pointer's own buffer size, so this never writes past
/// an owned `malloc` allocation. A null address or empty slice is a no-op.
pub fn fiddle_write_bytes(addr: u64, bytes: &[u8]) {
    if addr == 0 || bytes.is_empty() {
        return;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), addr as *mut u8, bytes.len());
    }
}

/// The default `#to_s` reading used by host `to_s`: a known-size pointer reads
/// that many bytes, else it reads up to the first NUL. Used so `puts ptr` /
/// interpolation match `Fiddle::Pointer#to_s`.
pub fn fiddle_read_cstr_or_len(addr: u64, size: i64) -> String {
    if size > 0 {
        // A sized buffer that ends in (or contains) a NUL still stops at it,
        // matching MRI, so `Pointer["abc"].to_s` is "abc" not "abc\0…".
        let raw = fiddle_read_bytes(addr, size as usize);
        match raw.find('\0') {
            Some(i) => raw[..i].to_string(),
            None => raw,
        }
    } else {
        fiddle_read_cstr(addr)
    }
}

// ---- IO / File side table -------------------------------------------------

/// The `io_handles` index behind an `IoHandle` value, if `v` is one.
pub fn io_id(v: &Value) -> Option<u32> {
    with_host(|h| match h.obj(v) {
        Some(RObj::IoHandle { id }) => Some(*id),
        _ => None,
    })
}

/// Write `s` as program output on stdout — the funnel `puts`/`print`/`p` and
/// the other Kernel writers use, so an embedder's capture catches them all.
pub fn write_stdout(s: &str) -> Result<(), String> {
    write_stdout_bytes(s.as_bytes())
}

/// Write to the process's own stdout or stderr, a failure being the error MRI
/// raises (`Errno::EPIPE` once a pipeline's reader is gone).
fn standard_write(s: &[u8], stderr: bool) -> Result<(), String> {
    with_host(|h| h.write_out(s, stderr)).map_err(|e| {
        crate::io::errno_error(
            e.raw_os_error().unwrap_or(libc::EIO),
            "rb_sys_fail_on_write",
            Some(if stderr { "<STDERR>" } else { "<STDOUT>" }),
        )
    })
}

/// [`write_stdout`] for output that is bytes rather than text (a byte String).
pub fn write_stdout_bytes(s: &[u8]) -> Result<(), String> {
    if redirected_write("stdout", s) {
        return Ok(());
    }
    standard_write(s, false)
}

/// Write `s` as program output on stderr (`warn`, `$stderr.write`).
pub fn write_stderr(s: &str) {
    if !redirected_write("stderr", s.as_bytes()) {
        // Nowhere is left to report a failure to.
        let _ = with_host(|h| h.write_out(s.as_bytes(), true));
    }
}

/// Whether `$stdout` / `$stderr` (named by `global`) still holds a standard
/// stream rather than a reassigned `StringIO` or writer object.
pub fn is_standard_stream(global: &str) -> bool {
    let target = with_host(|h| h.get_global(global));
    match io_id(&target) {
        Some(id) => with_host(|h| {
            matches!(
                h.io_handles.get(id as usize),
                Some(IoCell::Stdout) | Some(IoCell::Stderr)
            )
        }),
        None => matches!(target, Value::Undef),
    }
}

/// Kernel output goes to whatever `$stdout` / `$stderr` currently holds, as
/// MRI's `rb_io_puts` on `rb_stdout` does: reassigned to a `StringIO` (the
/// usual output-capture idiom) or any object with `write`, the text is sent
/// there. Answers false when the global still holds a standard stream, which
/// the caller then writes itself.
fn redirected_write(global: &str, s: &[u8]) -> bool {
    if is_standard_stream(global) {
        return false;
    }
    let target = with_host(|h| h.get_global(global));
    let text = with_host(|h| h.new_utf8_from_bytes(s.to_vec()));
    let _ = crate::builtins::dispatch(&target, "write", &[text], None);
    true
}

/// Write to `\$stdout`/`\$stderr` themselves: through the host's output funnel
/// rather than the process descriptors, so a capturing embedder sees it.
pub fn io_write_standard(v: &Value, s: &[u8]) -> Result<usize, String> {
    let stderr = match io_id(v) {
        Some(0) => false,
        Some(1) => true,
        _ => {
            return Err(crate::builtins::raise_exc(
                "IOError",
                "not opened for writing",
            ))
        }
    };
    standard_write(s, stderr)?;
    Ok(s.len())
}

/// The `IO#lineno` counter of a handle (lines read by `gets` and friends).
pub fn io_lineno(v: &Value) -> i64 {
    io_id(v)
        .map(|id| with_host(|h| h.io_linenos.get(&id).copied().unwrap_or(0)))
        .unwrap_or(0)
}

pub fn io_set_lineno(v: &Value, n: i64) {
    if let Some(id) = io_id(v) {
        with_host(|h| h.io_linenos.insert(id, n));
    }
}

/// `IO#sync`: the sync-mode flag. Until `sync=` sets it, MRI answers `true`
/// for `$stderr` and for sockets (both are opened unbuffered) and `false` for
/// `$stdout`, `$stdin` and files.
pub fn io_sync(v: &Value) -> bool {
    let Some(id) = io_id(v) else { return false };
    with_host(|h| {
        h.io_syncs
            .get(&id)
            .copied()
            .unwrap_or_else(|| matches!(h.io_handles.get(id as usize), Some(IoCell::Stderr)))
    })
}

/// `IO#sync=`: record the sync-mode flag.
pub fn io_set_sync(v: &Value, on: bool) {
    if let Some(id) = io_id(v) {
        with_host(|h| h.io_syncs.insert(id, on));
    }
}

/// Register an owned `IoCell` in the host side table, returning a fresh
/// `IoHandle` value pointing at it.
pub fn io_alloc_cell(cell: IoCell) -> Value {
    with_host(|h| {
        let id = h.io_handles.len() as u32;
        h.io_handles.push(cell);
        h.alloc(RObj::IoHandle { id })
    })
}

thread_local! {
    /// Nested Ruby-level `Proc`/block bodies currently running on this thread.
    /// See the guard in [`call_proc_self_ctx`].
    static PROC_DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The same activation ceiling `run_method` applies to `def` bodies, so block
/// recursion and method recursion fail at the same depth.
const PROC_DEPTH_LIMIT: usize = 2000;

/// Counts one nested block activation for as long as it is alive. A `Drop`
/// guard rather than a manual decrement because the body has many early exits
/// (`break`/`return` signals, raised exceptions, the delegating `ProcKind`s),
/// and a leaked increment would make an unrelated later call raise.
struct ProcDepth;

impl ProcDepth {
    fn enter() -> Result<Self, String> {
        let depth = PROC_DEPTH.with(|c| {
            let next = c.get() + 1;
            c.set(next);
            next
        });
        if depth > PROC_DEPTH_LIMIT || stack_exhausted() {
            PROC_DEPTH.with(|c| c.set(c.get() - 1));
            return Err("stack level too deep".to_string());
        }
        Ok(ProcDepth)
    }
}

impl Drop for ProcDepth {
    fn drop(&mut self) {
        PROC_DEPTH.with(|c| c.set(c.get().saturating_sub(1)));
    }
}

/// Like `call_proc`, but `self_override` (when given) rebinds `self` inside the
/// proc body — used for `define_method`, where the block runs as an instance
/// method with `self` = the receiver, yet still closes over its defining scope.
pub fn call_proc_self(
    proc_val: &Value,
    args: &[Value],
    self_override: Option<&Value>,
) -> Result<Value, String> {
    call_proc_self_ctx(proc_val, args, self_override, None, None)
}

/// Call a proc with a block of its own, bound to its `&blk` parameter — what
/// `Proc#call`/`#()`/`#[]`/`#yield` do when handed a block (`->(&b){ b.call }`).
pub fn call_proc_block(
    proc_val: &Value,
    args: &[Value],
    block: Option<Value>,
) -> Result<Value, String> {
    call_proc_self_ctx(proc_val, args, None, None, block)
}

/// Like [`call_proc_self`], but `method_ctx = Some((name, owner))` marks the proc
/// as running as a `define_method`-created instance method: `super` inside the
/// body then resolves against `name` in `owner`'s ancestry (not the proc's
/// defining scope). Without this, `define_method(:m) { super() }` would `super`
/// on the enclosing `__class_body__`.
pub fn call_proc_self_ctx(
    proc_val: &Value,
    args: &[Value],
    self_override: Option<&Value>,
    method_ctx: Option<(String, String)>,
    passed_block: Option<Value>,
) -> Result<Value, String> {
    // A block body does NOT push a `Frame` — it swaps `active_scope` — so
    // `run_method`'s frame-depth guard cannot see recursion that goes through
    // `Proc#call`, a `define_method` body, or a Hash default proc. Those paths
    // ran until the native stack overflowed and the process aborted:
    //
    //   $ ruby -e 'h = Hash.new { |hh, k| hh[k] }; h[:a]'
    //   fatal runtime error: stack overflow, aborting
    //
    // where MRI raises a rescuable SystemStackError. This counter closes that
    // hole at the same 2000 activations the method guard uses, an order of
    // magnitude below where the native stack actually gives out.
    let _depth = ProcDepth::enter()?;
    if crate::thread::poll_interrupts()? {
        return Ok(Value::Undef);
    }
    let (template, scope, kind, is_lambda, home) = match with_host(|h| h.obj(proc_val).cloned()) {
        Some(RObj::Proc {
            template,
            scope,
            kind,
            is_lambda,
            home,
        }) => (template, scope, kind, is_lambda, home),
        // A bound `Method` used as a block/proc (`map(&obj.method(:m))`): re-dispatch
        // the stored method on its captured receiver, with the Kernel fallback so a
        // bound Kernel method (`method(:puts)`) works off the `main` object too.
        Some(RObj::Method {
            recv, name, via, ..
        }) => {
            return match via {
                Some(class) => call_instance_method(recv.clone(), &class, &name, args, None),
                None => crate::builtins::call_bound(&recv, &name, args, None),
            };
        }
        Some(RObj::RaiseProc { class, message }) => {
            return Err(crate::builtins::raise_exc(&class, &message));
        }
        // The native `cycle` generator body: driven with a yielder (`args[0]`),
        // it pushes the captured elements round and round. The yielder returns a
        // break signal once its limit is hit (`first(n)`/`take(n)`), which unwinds
        // this loop; an empty buffer yields nothing (finite, empty).
        Some(RObj::CycleProc(buf)) => {
            if buf.is_empty() {
                return Ok(Value::Undef);
            }
            let Some(yielder) = args.first().cloned() else {
                return Err("no yielder is available".to_string());
            };
            loop {
                for v in &buf {
                    crate::builtins::dispatch(&yielder, "<<", std::slice::from_ref(v), None)?;
                    if has_pending_signal() {
                        return Ok(Value::Undef);
                    }
                }
            }
        }
        // The endless-Range generator body: count up forever until the yielder's
        // limit breaks out.
        Some(RObj::SeqProc(lo)) => {
            let Some(yielder) = args.first().cloned() else {
                return Err("no yielder is available".to_string());
            };
            let mut i = lo;
            loop {
                crate::builtins::dispatch(&yielder, "<<", &[Value::Int(i)], None)?;
                if has_pending_signal() {
                    return Ok(Value::Undef);
                }
                i += 1;
            }
        }
        // The `Enumerator.produce` generator body: yield the seed, then the
        // block's value for each previous one, forever — until the yielder's
        // limit breaks out, or the block raises `StopIteration`, which MRI
        // treats as the end of the sequence rather than an error.
        Some(RObj::ProduceProc { init, block }) => {
            let Some(yielder) = args.first().cloned() else {
                return Err("no yielder is available".to_string());
            };
            // No seed: the block is called once with nil for the first value.
            let mut cur = match init {
                Some(v) => v,
                None => match call_proc(&block, &[Value::Undef]) {
                    Ok(v) => v,
                    Err(e) if is_stop_iteration(&e) => return Ok(Value::Undef),
                    Err(e) => return Err(e),
                },
            };
            loop {
                crate::builtins::dispatch(&yielder, "<<", std::slice::from_ref(&cur), None)?;
                if has_pending_signal() {
                    return Ok(Value::Undef);
                }
                cur = match call_proc(&block, std::slice::from_ref(&cur)) {
                    Ok(v) => v,
                    Err(e) if is_stop_iteration(&e) => return Ok(Value::Undef),
                    Err(e) => return Err(e),
                };
            }
        }
        // The limitless-`step` generator body: add `by` forever until the
        // yielder's limit breaks out. `+` keeps the sequence in the receiver's
        // numeric class and promotes on overflow, as MRI's does.
        Some(RObj::StepProc { from, by, float }) => {
            let Some(yielder) = args.first().cloned() else {
                return Err("no yielder is available".to_string());
            };
            if float {
                let to_f = |v: &Value| -> Result<f64, String> {
                    match crate::builtins::dispatch(v, "to_f", &[], None)? {
                        Value::Float(f) => Ok(f),
                        other => Ok(match other {
                            Value::Int(n) => n as f64,
                            _ => 0.0,
                        }),
                    }
                };
                let (base, unit) = (to_f(&from)?, to_f(&by)?);
                let mut i = 0.0f64;
                loop {
                    let v = Value::Float(i * unit + base);
                    crate::builtins::dispatch(&yielder, "<<", &[v], None)?;
                    if has_pending_signal() {
                        return Ok(Value::Undef);
                    }
                    i += 1.0;
                }
            }
            let mut cur = from;
            loop {
                crate::builtins::dispatch(&yielder, "<<", std::slice::from_ref(&cur), None)?;
                if has_pending_signal() {
                    return Ok(Value::Undef);
                }
                cur = crate::builtins::dispatch(&cur, "+", std::slice::from_ref(&by), None)?;
            }
        }
        // A derived generator body: pull the source in batches and forward the
        // reshaped values, so the transform never materializes an infinite source.
        Some(RObj::DeriveProc { src, kind }) => {
            let Some(yielder) = args.first().cloned() else {
                return Err("no yielder is available".to_string());
            };
            return crate::builtins::drive_derived(&src, &kind, &yielder);
        }
        // A `Symbol#to_proc` proc used as a block value: send the symbol's method
        // to the first argument.
        Some(RObj::SymProc(s)) => {
            return match args.split_first() {
                Some((recv, rest)) => crate::builtins::dispatch(recv, &s, rest, None),
                None => Err("no receiver given".to_string()),
            };
        }
        // `&obj` for anything that is not already a proc is `obj.to_proc` in
        // Ruby, which is how a Hash reaches block position:
        //   $ ruby -e "p [:a].map(&{a: 9})"   #=> [9]
        // Converting once (and only to something DIFFERENT) keeps an object
        // whose `to_proc` answers self from recursing.
        Some(_) | None => {
            let conv = crate::builtins::probe_dispatch(proc_val, "to_proc", &[])
                .filter(|c| c != proc_val)
                .ok_or_else(|| crate::builtins::conv_error(proc_val, "Proc"))?;
            return crate::builtins::dispatch(&conv, "call", args, None);
        }
    };

    // Derived procs (curry / composition) delegate rather than run a template.
    match kind {
        // Either half may be any callable — a Method, or an object with `call`
        // — not only a Proc, as MRI composes through `#call`.
        ProcKind::Composed { first, second } => {
            let call = |f: &Value, a: &[Value]| {
                if with_host(|h| h.is_proc(f)) {
                    call_proc(f, a)
                } else {
                    crate::builtins::dispatch(f, "call", a, None)
                }
            };
            let mid = call(&first, args)?;
            return call(&second, std::slice::from_ref(&mid));
        }
        ProcKind::Curried { arity, collected } => {
            let mut all = collected.clone();
            all.extend_from_slice(args);
            if all.len() >= arity {
                // Enough args gathered: run the base template with all of them.
                // The base keeps the original's lambda-ness, so currying a lambda
                // and then over-applying it (`f.curry.call(1, 2, 3)`) still raises.
                let base = with_host(|h| {
                    h.alloc(RObj::Proc {
                        template,
                        scope: scope.clone(),
                        is_lambda,
                        kind: ProcKind::Normal,
                        home,
                    })
                });
                return call_proc(&base, &all);
            }
            // Still short: return a new curried proc that remembers what we have.
            return Ok(with_host(|h| {
                h.alloc(RObj::Proc {
                    template,
                    scope: scope.clone(),
                    is_lambda: false,
                    kind: ProcKind::Curried {
                        arity,
                        collected: all,
                    },
                    home,
                })
            }));
        }
        ProcKind::MethodCurried {
            target,
            arity,
            collected,
        } => {
            let mut all = collected.clone();
            all.extend_from_slice(args);
            if all.len() >= arity {
                return call_proc(&target, &all);
            }
            return Ok(with_host(|h| {
                h.alloc(RObj::Proc {
                    template,
                    scope: scope.clone(),
                    is_lambda: true,
                    kind: ProcKind::MethodCurried {
                        target: target.clone(),
                        arity,
                        collected: all,
                    },
                    home,
                })
            }));
        }
        ProcKind::Walk(id) => return crate::builtins::walk_step(id, args),
        ProcKind::Collect(idx) => {
            // A multi-value `yield a, b` collects as an Array element, matching
            // how `to_a` groups multiple yielded values; a single value is stored
            // as-is.
            let elem = match args {
                [] => Value::Undef,
                [single] => single.clone(),
                many => with_host(|h| h.new_array(many.to_vec())),
            };
            with_host(|h| h.enum_sinks[idx].push(elem));
            return Ok(Value::Undef);
        }
        ProcKind::SetsMatch {
            inner,
            matches,
            next,
        } => {
            with_host(|h| {
                if let Some(RObj::Proc {
                    kind: ProcKind::SetsMatch { next: n, .. },
                    ..
                }) = h.obj_mut(proc_val)
                {
                    *n += 1;
                }
                if let Some(md) = matches.get(next) {
                    h.set_global("~", md.clone());
                }
            });
            return call_proc(&inner, args);
        }

        ProcKind::Around(idx) => {
            // A native around block: `yield` in an around handler re-runs the
            // intercepted method's original body once. Yield args are ignored —
            // the original runs with its own captured arguments (MRI around).
            return drive_around(idx);
        }
        ProcKind::Normal => {}
    }

    let def = with_host(|h| h.proc_sig(template));

    // A lambda — and a `define_method` body, which MRI also gives method
    // semantics — is arity-checked before its body runs, exactly like a `def`.
    // A plain block is lenient: it binds missing params to nil and drops extras.
    let strict = is_lambda || method_ctx.is_some();
    if strict {
        let facts = ArityFacts::of_block(&def.arity, def.splat.is_some());
        if let Err(e) = check_call_arity(&facts, args) {
            let (file, line, label) = with_host(|h| {
                let p = &h.procs[template];
                let label = h.block_context(&scope, p.block_depth);
                (p.file.clone(), p.line, label)
            });
            record_callee_backtrace(file.as_deref(), line, label);
            return Err(e);
        }
    }

    // Auto-splat: a block with more than one parameter slot destructures a single
    // array argument — `pairs.each { |k, v| … }`, and also `{ |first, *rest| … }`.
    // A lone `*rest` (one slot) does not auto-splat. A lambda never auto-splats:
    // `[[1,2]].map(&->(x, y){ … })` raises in MRI rather than unpacking the pair.
    //
    // Keyword params were desugared into a trailing `__blockkw` capture (see
    // the parser's `desugar_block_kwargs`). It is not a positional slot: it
    // takes the call's keyword hash, and only a hash passed AS keywords — a
    // positional `{k: 2}` stays positional, as in MRI — and it neither counts
    // toward auto-splatting nor shifts where a `*rest`'s trailing params bind.
    let kw_cap = def.params.last().is_some_and(|p| p == "__blockkw");
    let (args, kwhash) = match args.last() {
        Some(last) if kw_cap && with_host(|h| h.is_kwargs(last)) => {
            (&args[..args.len() - 1], last.clone())
        }
        _ => (args, Value::Undef),
    };
    let params = &def.params[..def.params.len() - kw_cap as usize];
    let bound: Vec<Value> = if !strict && params.len() > 1 && args.len() == 1 {
        match with_host(|h| h.as_array(&args[0])) {
            Some(items) => items,
            None => args.to_vec(),
        }
    } else {
        args.to_vec()
    };

    // The block runs in a fresh child env chained to its captured scope, so its
    // params are block-local while enclosing variables stay read/writable — and a
    // closure created inside keeps this env alive (via `Rc`) after the block ends.
    let child = child_env(scope.locals.clone());
    if kw_cap {
        child
            .lock()
            .unwrap()
            .vars
            .insert("__blockkw".to_string(), kwhash);
    }
    match def.splat {
        None => {
            for (i, p) in params.iter().enumerate() {
                child
                    .lock()
                    .unwrap()
                    .vars
                    .insert(p.clone(), bound.get(i).cloned().unwrap_or(Value::Undef));
            }
        }
        Some(si) => {
            // Params before the splat bind positionally; the splat collects the
            // middle; params after it bind from the end.
            let after = params.len() - si - 1;
            for (i, p) in params.iter().take(si).enumerate() {
                let v = bound.get(i).cloned().unwrap_or(Value::Undef);
                child.lock().unwrap().vars.insert(p.clone(), v);
            }
            let splat_end = bound.len().saturating_sub(after).max(si);
            let rest: Vec<Value> = bound
                .get(si..splat_end)
                .map(|s| s.to_vec())
                .unwrap_or_default();
            let arr = with_host(|h| h.new_array(rest));
            child.lock().unwrap().vars.insert(params[si].clone(), arr);
            for (j, p) in params.iter().skip(si + 1).enumerate() {
                let v = bound.get(splat_end + j).cloned().unwrap_or(Value::Undef);
                child.lock().unwrap().vars.insert(p.clone(), v);
            }
        }
    }
    // `&blk` captures the block this proc was called with (nil if none). It is
    // deliberately not a positional param — see the parser's `block_param`.
    if let Some(bp) = &def.arity.blockparam {
        let v = passed_block.clone().unwrap_or(Value::Undef);
        child.lock().unwrap().vars.insert(bp.clone(), v);
    }
    // Its keyword parameters and block-locals are the block's own (nil until
    // the keyword preludes assign them), so a same-named enclosing local is
    // never written through them.
    for name in crate::compiler::block_own_locals(&def.arity) {
        child
            .lock()
            .unwrap()
            .vars
            .entry(name)
            .or_insert(Value::Undef);
    }
    // The block's "home": the method activation it was defined in. A non-local
    // `return` from this block unwinds to that frame.
    let home_frame = scope.frame_id;
    // This body is a frame MRI names `block in X` — see `innermost_context`. The
    // label comes from the block's CAPTURED scope, because MRI names a block for
    // where it was WRITTEN and not for where it was called from, and it is built
    // here because `..scope` below moves that scope.
    let block_ctx = with_host(|h| {
        let label = h.block_context(&scope, h.procs[template].block_depth);
        (h.frames.len(), label)
    });
    let mut block_scope = Scope {
        locals: child,
        self_obj: self_override
            .cloned()
            .unwrap_or_else(|| scope.self_obj.clone()),
        ..scope
    };
    // Running as a `define_method` method: rebind the super context so `super`
    // resolves against this method name in the owner's ancestry.
    if let Some((name, owner)) = method_ctx {
        block_scope.method_name = Some(name);
        block_scope.def_class = Some(owner);
    }
    let prev_active = with_host(|h| h.active_scope.replace(block_scope));
    BLOCK_CTX.with(|s| s.borrow_mut().push(block_ctx));
    // `redo` re-runs the body from the top with the SAME scope — the params keep
    // their bound values and any local the body already assigned survives (MRI
    // does not re-bind either), so the child env is deliberately not rebuilt.
    let r = loop {
        let r = run_proc_chunk(template);
        if r.is_err() || !take_redo_signal() {
            break r;
        }
    };
    with_host(|h| {
        h.active_scope = prev_active;
    });
    // A `next` inside the block becomes the block's value; break/return propagate.
    // The block's own frame label stays pushed across this, because the orphaned
    // `break` below RAISES from inside the block and MRI names that frame the
    // block's: `-e:1:in 'block in <main>': break from proc-closure`.
    let sig = with_host(|h| h.signal.take());
    let out = match sig {
        Some(Signal::Next(v)) => Ok(v),
        // In a lambda, `return` and `break` are local — they end the lambda and
        // become its value (MRI lambda semantics).
        Some(Signal::Return(v, _)) | Some(Signal::Break(v)) if is_lambda => Ok(v),
        // A plain block's `return` is non-local: tag the still-untagged signal
        // with this block's home frame so it unwinds to its defining method,
        // passing through any intermediate yielder frames. An already-tagged
        // return (from a nested block) keeps its original target.
        Some(Signal::Return(v, None)) => {
            with_host(|h| h.signal = Some(Signal::Return(v, Some(home_frame))));
            r
        }
        // A `break` whose home invocation has already returned has nothing left
        // to break out of, and MRI raises rather than unwinding — AT the call, so
        // a `rescue` around `pr.call` catches it and the program continues. See
        // `enter_block_home` for why this is a property of the proc and not of
        // the stack. Letting the signal escape instead silently abandoned the
        // rest of the statement and exited 0.
        Some(Signal::Break(_)) if take_lexical_break() && !block_home_is_live(home) => {
            Err(crate::builtins::raise_exc_with(
                "LocalJumpError",
                "break from proc-closure",
                &[("reason", with_host(|h| h.new_symbol("break")))],
            ))
        }
        Some(other) => {
            with_host(|h| h.signal = Some(other));
            r
        }
        None => r,
    };
    BLOCK_CTX.with(|s| {
        s.borrow_mut().pop();
    });
    out
}

/// The block passed to the current method (for `yield`).
pub fn current_block() -> Option<Value> {
    with_host(|h| h.cur_scope().block.clone())
}

/// Set a control signal (break/next/return) — checked by the frame/loop above.
pub fn raise_signal_break(v: Value) {
    with_host(|h| h.signal = Some(Signal::Break(v)));
}
pub fn raise_signal_next(v: Value) {
    with_host(|h| h.signal = Some(Signal::Next(v)));
}
pub fn raise_signal_return(v: Value) {
    with_host(|h| h.signal = Some(Signal::Return(v, None)));
}
pub fn raise_signal_retry() {
    with_host(|h| h.signal = Some(Signal::Retry));
}
pub fn raise_signal_redo() {
    with_host(|h| h.signal = Some(Signal::Redo));
}
/// Raise a `throw(tag, value)` control signal, unwinding to the matching
/// `catch(tag)` above (see `take_throw`).
pub fn raise_signal_throw(tag: Value, value: Value) {
    with_host(|h| h.signal = Some(Signal::Throw(tag, value)));
}

/// Record that a `catch(tag)` block is running, so a `throw` inside it can tell
/// that it has somewhere to land.
pub fn push_catch_tag(tag: Value) {
    with_host(|h| h.catch_tags.push(tag));
}

/// Drop the innermost recorded `catch` tag, however the block was left.
pub fn pop_catch_tag() {
    with_host(|h| {
        h.catch_tags.pop();
    });
}

/// Whether a `catch` for `tag` is on the stack — the question `throw` asks
/// before unwinding. Matching is by the same equality `take_throw` uses, so a
/// tag that would be caught is exactly one that reports as active.
pub fn catch_tag_active(tag: &Value) -> bool {
    with_host(|h| h.catch_tags.iter().any(|t| t == tag))
}
/// If a pending `throw` signal carries a tag equal (by object identity, like
/// Ruby) to `tag`, consume it and return its thrown value. A non-matching throw
/// (or any other signal) is left in place so it keeps unwinding.
pub fn take_throw(tag: &Value) -> Option<Value> {
    with_host(|h| {
        if let Some(Signal::Throw(t, _)) = &h.signal {
            if t == tag {
                if let Some(Signal::Throw(_, v)) = h.signal.take() {
                    return Some(v);
                }
            }
        }
        None
    })
}
/// Consume a pending `retry` signal, returning whether one was set.
pub fn take_retry_signal() -> bool {
    with_host(|h| {
        if matches!(h.signal, Some(Signal::Retry)) {
            h.signal = None;
            true
        } else {
            false
        }
    })
}
/// Consume a pending `redo` signal, returning whether one was set. Used both by
/// `call_proc` (to re-run a block body) and by the native-loop handoff op.
pub fn take_redo_signal() -> bool {
    with_host(|h| {
        if matches!(h.signal, Some(Signal::Redo)) {
            h.signal = None;
            true
        } else {
            false
        }
    })
}
thread_local! {
    /// Set by `MKPROC`, cleared by the very next block-carrying call op: "the
    /// block operand about to be consumed is a LITERAL written at that call
    /// site", which is exactly the frame MRI targets a `break` at.
    ///
    /// The compiler emits `MKPROC` as the last operand before its call op (both
    /// in `compile_call` and for `super { ... }`), and only for a block literal
    /// — a forwarded `&expr` compiles the expression instead — so this flag is
    /// always read by the owning call and never by a forwarding one.
    static BLOCK_LITERAL_CALL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `MKPROC` ran: the next block-carrying call op owns any `break` its block
/// raises.
pub fn mark_block_literal() {
    BLOCK_LITERAL_CALL.with(|c| c.set(true));
}

thread_local! {
    /// The invocations currently on the stack that a block's `break` can target,
    /// innermost last. An id is pushed when a call ADOPTS a block literal and
    /// popped when that call returns, so "is this proc's home still running?" is
    /// membership here. See `enter_block_home`.
    static BLOCK_HOMES: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

/// Adopt `block` for the call about to run, and return the id to hand back to
/// [`leave_block_home`].
///
/// A block's `break` targets the method invocation the block was passed TO, and
/// MRI raises `LocalJumpError: break from proc-closure` once that invocation has
/// returned — `proc { break 1 }.call` and `keep { break 1 }.call` both, because
/// `Kernel#proc` and `keep` are long gone by the time the proc is called. What
/// makes it a property of the PROC and not of the stack is
/// `[1].each { pr.call }`: `each` owns a `break` of its own and MRI still raises
/// for `pr`, so a count of owners on the stack cannot be the rule.
///
/// Stamping at ADOPTION rather than at creation is what gets both columns right:
/// the literal in `m { break 2 }` is stamped with `m`'s id and `m` is still
/// running when `b.call` reaches the `break`, while the literal in
/// `proc { break 1 }` is stamped with the `proc` call's id, which dies when
/// `proc` returns the object.
pub fn enter_block_home(block: Option<&Value>) -> Option<u64> {
    let block = block?;
    let id = next_block_home();
    let stamped = with_host(|h| match h.obj_mut(block) {
        Some(RObj::Proc { home, .. }) => {
            *home = Some(id);
            true
        }
        _ => false,
    });
    if !stamped {
        return None;
    }
    BLOCK_HOMES.with(|s| s.borrow_mut().push(id));
    Some(id)
}

/// A home id no other call has.
pub fn next_block_home() -> u64 {
    NEXT_BLOCK_HOME.with(|c| {
        let id = c.get();
        c.set(id + 1);
        id
    })
}

/// The call that adopted a block has returned: its id leaves the stack, so a
/// `break` reaching that block from now on is an orphan.
pub fn leave_block_home(id: Option<u64>) {
    if id.is_some() {
        BLOCK_HOMES.with(|s| {
            s.borrow_mut().pop();
        });
    }
}

thread_local! {
    /// The block bodies currently executing, innermost last: the MRI label for
    /// each, paired with `frames.len()` when it was entered. The depth is what
    /// tells a block apart from a METHOD it called — that method pushes a frame,
    /// so `frames.len()` grows past the recorded one and the method is innermost.
    static BLOCK_CTX: RefCell<Vec<(usize, String)>> = const { RefCell::new(Vec::new()) };

    static NEXT_BLOCK_HOME: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };

    /// Whether the pending `Signal::Break` came from the `break` KEYWORD.
    ///
    /// Not every break is a `break`: the generator yielder raises one to stop a
    /// block early once `first(n)`/`take(n)` has enough
    /// (`crate::builtins`'s `yielder_push`), and that is an internal mechanism
    /// with no home to outlive — `Enumerator.new { |y| … }.first(2)` is an
    /// ordinary answer in MRI, not a `LocalJumpError`. So the orphan check asks
    /// for the mark rather than assuming it: an unmarked break behaves exactly
    /// as it always did.
    static LEXICAL_BREAK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

// ---- the live call stack (`caller`, `caller_locations`, `warn uplevel:`) ----

/// One call op that is still running: where it is in the source and what was
/// live when it started. Every Ruby frame that is waiting on a call has
/// exactly one of these on top of it, so the stack of them, read innermost
/// first, is the program's backtrace at this instant — the same list MRI
/// walks for `caller`.
struct CallSite {
    /// Depth of `FILE_PATH_STACK` at the call — the file is read back only if
    /// a backtrace is asked for, so the hot path never copies a path.
    file_depth: usize,
    line: u32,
    /// `frames.len()` and `BLOCK_CTX` depth at the call; together they name
    /// the frame the call was made FROM (see `RubyHost::context_at`).
    frames: usize,
    blocks: usize,
    /// For a call that passes a block: the receiver and method name. When the
    /// callee turns out to be a built-in that yields, MRI shows the built-in
    /// as a frame of its own (`-e:1:in 'Array#each'`), labelled from these.
    yielder: Option<(Value, String)>,
    /// The label of a built-in that is running Ruby code of its own while
    /// this call waits on it (`Kernel#require_relative` running the required
    /// file): MRI lists the built-in as a frame between the two.
    native: Option<&'static str>,
}

thread_local! {
    /// The live call sites, outermost first. Thread-local, which also makes
    /// it per-Fiber: a Fiber runs on its own thread with its own stack.
    static CALL_SITES: RefCell<Vec<CallSite>> = const { RefCell::new(Vec::new()) };
}

/// Record a call op at `line` that is about to dispatch. Returns the depth to
/// hand back to [`leave_call_site`] once the call is done. `yielder` is the
/// receiver and method name of a call that carries a block.
pub fn enter_call_site(line: u32, yielder: Option<(Value, String)>) -> usize {
    let file_depth = FILE_PATH_STACK.with(|s| s.borrow().len());
    let blocks = BLOCK_CTX.with(|s| s.borrow().len());
    let frames = with_host(|h| h.frames.len());
    CALL_SITES.with(|s| {
        let mut s = s.borrow_mut();
        let depth = s.len();
        s.push(CallSite {
            file_depth,
            line,
            frames,
            blocks,
            yielder,
            native: None,
        });
        depth
    })
}

thread_local! {
    /// The core method a native operator op ran into when it raised (`String#+`
    /// for `"a" + 1`), for the backtrace the failed op records.
    static NATIVE_RAISE_FRAME: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Note (or clear) the core method a failing native operator raised in.
pub fn set_native_raise_frame(label: Option<String>) {
    NATIVE_RAISE_FRAME.with(|f| *f.borrow_mut() = label);
}

fn take_native_raise_frame() -> Option<String> {
    NATIVE_RAISE_FRAME.with(|f| f.borrow_mut().take())
}

/// Whether the innermost call site was recorded at `line` of the code now running.
fn at_own_call_site(line: u32) -> bool {
    let files = FILE_PATH_STACK.with(|s| s.borrow().len());
    let blocks = BLOCK_CTX.with(|s| s.borrow().len());
    let frames = with_host(|h| h.frames.len());
    CALL_SITES.with(|s| {
        s.borrow().last().is_some_and(|site| {
            (site.line, site.file_depth, site.blocks, site.frames) == (line, files, blocks, frames)
                && site.native.is_none()
        })
    })
}

/// The backtrace of a raise at `line`: the live stack with the raising op as
/// its frame 0, so a built-in yielding to the raising block shows as the
/// frame above it (`Array#each`), as it does for `caller(0)`.
pub fn raise_backtrace(line: u32) -> Vec<LiveFrame> {
    // A call op that raises while its own site is still recorded is that frame.
    if at_own_call_site(line) {
        return live_backtrace();
    }
    let depth = enter_call_site(line, None);
    let stack = live_backtrace();
    leave_call_site(depth);
    stack
}

/// Give the ArgumentError a call's arity check raised its backtrace: the callee,
/// at its definition, above the frames of the call (`raise_argument_error`).
fn record_callee_backtrace(file: Option<&SourceFile>, line: u32, label: String) {
    if !with_host(|h| h.pending_exc_needs_backtrace()) {
        return;
    }
    let path = file.map(|f| f.path.clone()).or_else(current_file_path);
    let mut stack = vec![LiveFrame {
        path: path.unwrap_or_else(|| "-e".into()),
        line,
        label,
    }];
    stack.extend(live_backtrace());
    with_host(|h| h.record_raise_backtrace(stack));
}

/// Name the built-in the innermost call site is waiting on (see
/// `CallSite::native`) until [`clear_native_frame`]. Called by a built-in
/// from inside its own call, so that site is the built-in's.
pub fn mark_native_frame(label: &'static str) {
    CALL_SITES.with(|s| {
        if let Some(site) = s.borrow_mut().last_mut() {
            site.native = Some(label);
        }
    });
}

/// Undo [`mark_native_frame`] once the built-in's Ruby code has finished.
pub fn clear_native_frame() {
    CALL_SITES.with(|s| {
        if let Some(site) = s.borrow_mut().last_mut() {
            site.native = None;
        }
    });
}

/// Drop the call site [`enter_call_site`] recorded at `depth` — and any a
/// `throw`/`break` unwound past without leaving — once its call returns.
pub fn leave_call_site(depth: usize) {
    CALL_SITES.with(|s| s.borrow_mut().truncate(depth));
}

/// One frame of the live backtrace: path, line, MRI label.
pub struct LiveFrame {
    pub path: String,
    pub line: u32,
    pub label: String,
}

/// The backtrace at this instant, innermost first, as MRI's `caller(0)`
/// reports it: frame 0 is the call op that asked for it (the line of the
/// `caller` / `warn` call itself, labelled with the frame it was made in).
///
/// A built-in called with a block that is running that block right now gets a
/// frame of its own, at the line of the call that invoked it, as in MRI. A
/// built-in that reaches Ruby code some other way (`sort` calling a user
/// `<=>`, `send`) has no call site of its own and is not listed.
pub fn live_backtrace() -> Vec<LiveFrame> {
    let paths = FILE_PATH_STACK.with(|s| s.borrow().clone());
    let path_at = |depth: usize| {
        depth
            .checked_sub(1)
            .and_then(|i| paths.get(i).cloned())
            .unwrap_or_else(|| "-e".into())
    };
    CALL_SITES.with(|sites| {
        let sites = sites.borrow();
        let mut out = Vec::with_capacity(sites.len());
        for (i, site) in sites.iter().enumerate().rev() {
            let path = path_at(site.file_depth);
            // The call above this one ran inside a block, without a method frame
            // in between: the callee here is a built-in yielding to that block.
            let yielding = sites
                .get(i + 1)
                .is_some_and(|inner| inner.frames == site.frames && inner.blocks > site.blocks);
            if let (true, Some((recv, name))) = (yielding, &site.yielder) {
                let label = with_host(|h| h.builtin_frame_label(recv, name));
                out.push(LiveFrame {
                    path: path.clone(),
                    line: site.line,
                    label,
                });
            }
            if let Some(label) = site.native {
                out.push(LiveFrame {
                    path: path.clone(),
                    line: site.line,
                    label: label.to_string(),
                });
            }
            let label = with_host(|h| h.context_at(site.frames, site.blocks));
            out.push(LiveFrame {
                path,
                line: site.line,
                label,
            });
        }
        out
    })
}

/// Record that the break now being raised is the `break` keyword's.
pub fn mark_lexical_break() {
    LEXICAL_BREAK.with(|c| c.set(true));
}

/// Read and clear the mark.
fn take_lexical_break() -> bool {
    LEXICAL_BREAK.with(|c| c.replace(false))
}

/// Whether a `break` from a proc whose home is `home` still has somewhere to go.
///
/// `None` means no call ever adopted it, which is NOT the same as dead: a proc
/// this machinery never saw keeps behaving as it always did rather than becoming
/// an error.
fn block_home_is_live(home: Option<u64>) -> bool {
    match home {
        None => true,
        Some(id) => BLOCK_HOMES.with(|s| s.borrow().contains(&id)),
    }
}

/// Read and clear the block-literal marker. Called at the *entry* of a
/// block-carrying call handler, before dispatch, since running the block can
/// set the flag again for calls nested inside it.
pub fn take_block_literal() -> bool {
    BLOCK_LITERAL_CALL.with(|c| c.replace(false))
}

pub fn take_break() -> Option<Value> {
    with_host(|h| match &h.signal {
        Some(Signal::Break(_)) => {
            if let Some(Signal::Break(v)) = h.signal.take() {
                Some(v)
            } else {
                None
            }
        }
        _ => None,
    })
}
/// After `block` was yielded to: turn a `break` out of it into one bound for the
/// call that adopted the block, so that no loop or iterator the yield sits in
/// takes it.
pub fn defer_break(block: &Value) {
    with_host(|h| {
        let home = match h.obj(block) {
            Some(RObj::Proc { home: Some(id), .. }) => *id,
            _ => return,
        };
        if !matches!(h.signal, Some(Signal::Break(_)))
            || !BLOCK_HOMES.with(|s| s.borrow().contains(&home))
        {
            return;
        }
        if let Some(Signal::Break(v)) = h.signal.take() {
            h.signal = Some(Signal::BreakOut(v, home));
        }
    })
}
/// Raise a break bound for `home`.
pub fn raise_break_out(home: u64) {
    with_host(|h| h.signal = Some(Signal::BreakOut(Value::Undef, home)));
}
/// Consume a pending break bound for `home`.
pub fn take_break_out(home: u64) -> Option<Value> {
    with_host(|h| match &h.signal {
        Some(Signal::BreakOut(_, id)) if *id == home => match h.signal.take() {
            Some(Signal::BreakOut(v, _)) => Some(v),
            _ => None,
        },
        _ => None,
    })
}
/// Consume a pending `next` signal, returning its value. Any other signal is
/// left in place so it keeps unwinding.
pub fn take_next() -> Option<Value> {
    with_host(|h| match &h.signal {
        Some(Signal::Next(_)) => match h.signal.take() {
            Some(Signal::Next(v)) => Some(v),
            _ => None,
        },
        _ => None,
    })
}
/// Whether the pending signal is a `break`, `next` or `redo` — the three a
/// native loop owns and will re-dispatch itself, rather than letting it unwind
/// the chunk.
pub fn pending_signal_is_loop_flow() -> bool {
    with_host(|h| {
        matches!(
            h.signal,
            Some(Signal::Break(_)) | Some(Signal::Next(_)) | Some(Signal::Redo)
        )
    })
}
/// Whether a `break` signal is pending, without consuming it.
pub fn peek_break() -> Value {
    with_host(|h| Value::Bool(matches!(h.signal, Some(Signal::Break(_)))))
}
pub fn has_pending_signal() -> bool {
    with_host(|h| h.signal.is_some())
}

/// Compile-time guard: `RubyHost` must stay `Send` — the GVL model shares one
/// host across `Thread`s. If a future field reintroduces `Rc`/a raw pointer/a
/// non-`Send` handle, this fails to compile (fix the field, don't delete this).
const _: fn() = || {
    fn assert_send<T: Send>() {}
    assert_send::<RubyHost>();
};

/// A Range's begin, end and exclude-end flag.
type RangeEnds = (Value, Value, bool);

// ---- `Warning` categories ----------------------------------------------------

/// The warning categories MRI defines, in `Warning.categories` order.
pub const WARNING_CATEGORIES: &[&str] = &[
    "deprecated",
    "experimental",
    "performance",
    "strict_unused_block",
];

/// Which `WARNING_CATEGORIES` are enabled, one bit each. Process-wide, as in
/// MRI, so every Thread and Fiber sees one `Warning[:deprecated]`.
static WARNING_ENABLED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// MRI's start-up switches for warning level `level` (`-W0`..`-W2`): `-W0`
/// turns every category off, the default level leaves only `experimental`
/// on, and `-w`/`-W2` turns `deprecated` on as well.
pub fn reset_warning_categories(level: u8) {
    let bits = match level {
        0 => 0,
        1 => 0b10,
        _ => 0b11,
    };
    WARNING_ENABLED.store(bits, std::sync::atomic::Ordering::Relaxed);
}

/// `Warning[category]` for a known category name.
pub fn warning_enabled(category: &str) -> bool {
    WARNING_CATEGORIES
        .iter()
        .position(|c| *c == category)
        .is_some_and(|i| WARNING_ENABLED.load(std::sync::atomic::Ordering::Relaxed) & (1 << i) != 0)
}

/// `Warning[category] = on` for a known category name.
pub fn set_warning_enabled(category: &str, on: bool) {
    if let Some(i) = WARNING_CATEGORIES.iter().position(|c| *c == category) {
        let bit = 1 << i;
        if on {
            WARNING_ENABLED.fetch_or(bit, std::sync::atomic::Ordering::Relaxed);
        } else {
            WARNING_ENABLED.fetch_and(!bit, std::sync::atomic::Ordering::Relaxed);
        }
    }
}
