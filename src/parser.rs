//! Recursive-descent / precedence-climbing parser for the Ruby subset rubylang
//! lowers. Produces `Vec<Stmt>`. Binary operators use a binding-power table
//! (`bp`); `**` and assignment are right-associative. Command (paren-less) calls
//! are recognized when a bare identifier is immediately followed by a token that
//! unambiguously starts an argument.
//!
//! Interpolation: double-quoted string bodies captured by the lexer are
//! re-scanned here for `#{ … }`, and each embedded expression is parsed with a
//! nested `Parser` over its own token stream.

use crate::ast::*;
use crate::lexer::{lex, Tok, Token};

/// A block/lambda parameter list under construction. `params`/`splat` are the
/// flat form the runtime binds by position; `preludes` are the assignments
/// prepended to the body that re-create defaults, keyword extraction and `(a,
/// b)` destructuring; `arity` records the shape as written, which the flat form
/// no longer shows (see [`BlockArity`]).
#[derive(Default)]
struct ParamAcc {
    params: Vec<String>,
    splat: Option<usize>,
    preludes: Vec<Expr>,
    kwparams: Vec<(String, Option<Expr>)>,
    kwsplat: Option<String>,
    arity: BlockArity,
}

impl ParamAcc {
    /// Finish the list: desugar any keyword params into a synthetic trailing
    /// capture param plus preludes, and freeze the written arity.
    fn finish(mut self) -> (Vec<String>, Option<usize>, Vec<Expr>, BlockArity) {
        self.arity.kwnames = self.kwparams.iter().map(|(n, _)| n.clone()).collect();
        self.arity.kwreq = self
            .kwparams
            .iter()
            .filter(|(_, d)| d.is_none())
            .map(|(n, _)| n.clone())
            .collect();
        self.arity.kwsplat = self.kwsplat.clone();
        if !self.kwparams.is_empty() || self.kwsplat.is_some() {
            Parser::desugar_block_kwargs(
                &mut self.params,
                &mut self.preludes,
                self.kwparams,
                self.kwsplat,
            );
        }
        (self.params, self.splat, self.preludes, self.arity)
    }
}

/// The synthetic keyword-splat name a `def m(**nil)` parameter list records.
pub const NO_KEYWORDS_PARAM: &str = "**nil";

/// A parsed block/lambda parameter list: the flat parameter names, the splat
/// index (if any), the destructuring "prelude" assignments to prepend to
/// the block body (unpacking each `(a, b)` group from its temp parameter), and
/// the written parameter shape.
type BlockParams = (Vec<String>, Option<usize>, Vec<Expr>, BlockArity);

/// Synthetic local names the `...` forwarding sugar binds on both sides: a
/// `def m(...)` captures the caller's args into these, and a nested `m(...)`
/// call spreads them straight back out (`*rest`, `**kw`, `&blk`). The reserved
/// `__fwd_*__` names follow the parser's existing sentinel convention
/// (`__blkx__`, `__symargs__`) — chosen not to collide with real user locals.
pub const FWD_REST: &str = "__fwd_rest__";
pub const FWD_KW: &str = "__fwd_kw__";
pub const FWD_BLK: &str = "__fwd_blk__";

/// The names an anonymous block `**` / `&` parameter binds under (nothing can
/// spell them), which `parameters` reports as MRI's `:**` / `:&`.
pub const ANON_KWREST_PARAM: &str = "__anon_kwrest__";
pub const ANON_BLOCK_PARAM: &str = "__anon_block__";

pub struct Parser {
    toks: Vec<Token>,
    pos: usize,
    /// Counter for unique temporaries (safe-navigation desugaring).
    tmp: usize,
    /// When set, a trailing `do … end` is NOT grabbed as a call's block — it
    /// belongs to an enclosing `while`/`until`/`for`/`case` whose condition is
    /// being parsed (`while cond do … end`: the `do` binds to `while`).
    no_do_block: bool,
    /// True while parsing a method/command argument, where a trailing `=>` is a
    /// hash pair and `in`/`=>` one-line pattern matching is not allowed (MRI: the
    /// one-line pattern forms live at the `expr` level, above `arg`). A
    /// parenthesized group resets this so `foo((x in P))` still parses.
    no_pattern: bool,
    /// True while parsing a call argument, where the `rescue` modifier and the
    /// low keywords `and`/`or`/`not` are NOT part of the argument — they bind
    /// looser than the command call, so `p x rescue y` is `(p x) rescue y` and
    /// `p 1 and puts 2` is `(p 1) and (puts 2)` (both are MRI syntax errors as
    /// bare call args; the modifier belongs to the enclosing statement). A
    /// parenthesized group resets this so `foo((x rescue y))` still parses.
    no_rescue_mod: bool,
    /// Per-block stack tracking the highest numbered parameter (`_1`..`_9`) and
    /// `it` referenced in a block that declared no explicit `|params|`. Top of
    /// stack is the block currently being parsed; a bare `_2` sets it to ≥2. When
    /// the block closes, a non-zero max synthesizes params `_1.._max`.
    nparam_stack: Vec<u32>,
    /// Parallel to `nparam_stack`: was the implicit `it` parameter (Ruby 3.4+)
    /// referenced in the block currently being parsed? A block that used it
    /// gains one required parameter under the reserved name `__it__`; a bare
    /// `it` then resolves to it, unless a real local named `it` is in scope
    /// (MRI precedence — see `RubyHost::get_local`).
    it_stack: Vec<bool>,
    /// The bodies of the program's `BEGIN { … }` blocks.
    begin_blocks: Vec<Stmt>,
}

/// The call `alias $new $old` compiles to; no source identifier can spell it.
pub(crate) const ALIAS_GVAR: &str = "alias $";

/// Parse a full program. Inline `rust { ... }` FFI blocks are desugared to
/// `__rust_compile(...)` calls before lexing.
pub fn parse(src: &str) -> Result<Vec<Stmt>, String> {
    let src = crate::rust_ffi::desugar(src);
    let toks = lex(&src)?;
    let mut p = Parser {
        toks,
        pos: 0,
        tmp: 0,
        no_do_block: false,
        no_pattern: false,
        no_rescue_mod: false,
        nparam_stack: Vec::new(),
        it_stack: Vec::new(),
        begin_blocks: Vec::new(),
    };
    let program = p.program()?;
    // `BEGIN { … }` bodies run first, in the order written.
    let mut out = p.begin_blocks;
    out.extend(program);
    Ok(out)
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.pos].kind
    }
    /// Scan an interpolating literal's body, crediting the block being parsed
    /// with any `_1`..`_9` / `it` its interpolations use: `{ "#{_1}" }` and
    /// `{ "#{it}" }` raised NameError because the fragments are parsed apart.
    fn interp(&mut self, raw: &str) -> Result<Vec<StrPart>, String> {
        let (parts, seen) = scan_interp_implicit(raw)?;
        if let Some(top) = self.nparam_stack.last_mut() {
            *top = (*top).max(seen.max_numbered);
        }
        if seen.it {
            if let Some(top) = self.it_stack.last_mut() {
                *top = true;
            }
        }
        Ok(parts)
    }
    fn line(&self) -> u32 {
        self.toks[self.pos].line
    }
    /// Whether whitespace precedes the current token.
    fn cur_space(&self) -> bool {
        self.toks[self.pos].space
    }
    /// Whether the current `-` is immediately followed (no intervening space) by
    /// a numeric literal — Ruby's `tUMINUS_NUM` trigger for `-7.abs` → `(-7).abs`.
    fn neg_num_adjacent(&self) -> bool {
        match self.toks.get(self.pos + 1) {
            Some(t) => !t.space && matches!(t.kind, Tok::Int(_) | Tok::Float(_)),
            None => false,
        }
    }
    fn advance(&mut self) -> Tok {
        let t = self.toks[self.pos].kind.clone();
        if self.pos < self.toks.len() - 1 {
            self.pos += 1;
        }
        t
    }
    fn is_op(&self, s: &str) -> bool {
        matches!(self.peek(), Tok::Op(o) if o == s)
    }
    fn is_kw(&self, s: &str) -> bool {
        matches!(self.peek(), Tok::Keyword(k) if k == s)
    }
    fn eat_op(&mut self, s: &str) -> bool {
        if self.is_op(s) {
            self.advance();
            true
        } else {
            false
        }
    }
    fn eat_kw(&mut self, s: &str) -> bool {
        if self.is_kw(s) {
            self.advance();
            true
        } else {
            false
        }
    }
    fn expect_op(&mut self, s: &str) -> Result<(), String> {
        if self.eat_op(s) {
            Ok(())
        } else {
            Err(format!(
                "line {}: expected '{}', found '{}'",
                self.line(),
                s,
                self.peek()
            ))
        }
    }
    fn expect_kw(&mut self, s: &str) -> Result<(), String> {
        if self.eat_kw(s) {
            Ok(())
        } else {
            Err(format!(
                "line {}: expected '{}', found '{}'",
                self.line(),
                s,
                self.peek()
            ))
        }
    }
    /// Skip statement terminators (newlines / `;`).
    fn skip_terms(&mut self) {
        while matches!(self.peek(), Tok::Newline | Tok::Semicolon) {
            self.advance();
        }
    }
    /// Skip bare newlines only (not `;`). Used inside an open call-arg / param
    /// paren, where a newline is insignificant line continuation (Ruby allows
    /// `foo(\n  a,\n  b\n)` and a multi-line `def`/param list).
    fn skip_nl(&mut self) {
        while matches!(self.peek(), Tok::Newline) {
            self.advance();
        }
    }

    fn program(&mut self) -> Result<Vec<Stmt>, String> {
        let mut stmts = Vec::new();
        self.skip_terms();
        while !matches!(self.peek(), Tok::Eof) {
            let line = self.line();
            let e = self.statement()?;
            stmts.push(Stmt { expr: e, line });
            if !matches!(self.peek(), Tok::Eof) {
                if !matches!(self.peek(), Tok::Newline | Tok::Semicolon) {
                    return Err(format!(
                        "line {}: unexpected '{}'",
                        self.line(),
                        self.peek()
                    ));
                }
                self.skip_terms();
            }
        }
        Ok(stmts)
    }

    /// A body: statements until one of the given block-terminating keywords.
    /// Each statement carries its 1-based source line, so `--dap` can set a
    /// breakpoint on any line inside a method/block/loop body.
    fn body_until(&mut self, terms: &[&str]) -> Result<Vec<Stmt>, String> {
        let mut out = Vec::new();
        self.skip_terms();
        while !matches!(self.peek(), Tok::Eof) {
            if let Tok::Keyword(k) = self.peek() {
                if terms.contains(&k.as_str()) {
                    break;
                }
            }
            let line = self.line();
            let expr = self.statement()?;
            out.push(Stmt { expr, line });
            self.skip_terms();
        }
        Ok(out)
    }

    /// One right-hand-side value of a parallel assignment, allowing a `*expr`
    /// splat (`a, b = *arr`).
    fn multi_value(&mut self) -> Result<Expr, String> {
        if self.eat_op("*") {
            return Ok(Expr::Splat(Box::new(self.ternary()?)));
        }
        let lhs = self.ternary()?;
        // A chained assignment as the RHS: `a, b = c = expr` assigns `expr` to `c`
        // and yields its value for the outer destructure (rack: `_, _, body =
        // response = @app.call(env)`). `==`/`<=`/etc. are consumed by `ternary`,
        // so a bare `=` here is always an assignment.
        if self.is_op("=") {
            self.advance();
            let rhs = self.multi_value()?;
            return Ok(Expr::Assign(Box::new(lhs), Box::new(rhs)));
        }
        // `a, b = cache[k] ||= compute`
        self.assign_tail(lhs)
    }

    /// The target after a `*` in a parallel assignment. A bare `*` with no name
    /// (`first, *, last = arr`, `*, z = arr`) still absorbs the middle elements;
    /// they are bound to a hidden local nothing reads.
    fn splat_target(&mut self) -> Result<Expr, String> {
        if self.is_op(",") || self.is_op("=") || self.is_op(")") {
            self.tmp += 1;
            let hidden = format!("__anonsplat{}__", self.tmp);
            return Ok(Expr::Splat(Box::new(Expr::Var(VarKind::Local, hidden))));
        }
        Ok(Expr::Splat(Box::new(self.ternary()?)))
    }

    /// One target of a parallel assignment: `*rest`, a nested `(a, (b, *c))`
    /// group — kept as an `Expr::Array` of its own targets, which the compiler
    /// destructures from the element in that position — or an ordinary lvalue.
    fn masgn_target(&mut self) -> Result<Expr, String> {
        if self.eat_op("*") {
            return self.splat_target();
        }
        if self.eat_op("(") {
            let mut items = vec![self.masgn_target()?];
            while self.eat_op(",") {
                items.push(self.masgn_target()?);
            }
            self.expect_op(")")?;
            return Ok(Expr::Array(items));
        }
        self.ternary()
    }

    /// A statement that opens with `(` is a nested destructuring group only when
    /// the group parses as targets AND a `,` or `=` follows it: `(a, b), c = …`,
    /// `(a, b) = …`. Anything else — `(x + 1) * 2`, `(a; b)` — rewinds, and the
    /// statement is read as the parenthesized expression it is.
    fn try_leading_group(&mut self) -> Option<Expr> {
        let (pos, tmp) = (self.pos, self.tmp);
        match self.masgn_target() {
            Ok(g @ Expr::Array(_)) if self.is_op(",") || self.is_op("=") => Some(g),
            _ => {
                self.pos = pos;
                self.tmp = tmp;
                None
            }
        }
    }

    /// `BEGIN { … }` (set aside to run before the program) or `END { … }` (an
    /// `at_exit` handler), when one is next.
    fn program_block(&mut self) -> Result<Option<Expr>, String> {
        let opens_block = matches!(self.toks.get(self.pos + 1).map(|t| &t.kind),
            Some(Tok::Op(o)) if o == "{");
        let at_start = match self.peek() {
            Tok::Const(name) if opens_block && name == "BEGIN" => true,
            Tok::Const(name) if opens_block && name == "END" => false,
            _ => return Ok(None),
        };
        self.advance();
        let block = self.maybe_block()?;
        if at_start {
            self.begin_blocks
                .extend(block.into_iter().flat_map(|b| b.body));
            return Ok(Some(Expr::Nil));
        }
        Ok(Some(Expr::Call {
            recv: None,
            name: "at_exit".to_string(),
            args: vec![],
            block,
        }))
    }

    /// A statement is an expression optionally followed by a trailing modifier
    /// (`expr if cond`, `expr while cond`, …).
    fn statement(&mut self) -> Result<Expr, String> {
        if let Some(e) = self.program_block()? {
            return Ok(e);
        }
        // A leading `*` begins a parallel assignment whose first target is a
        // splat (`*x, y = 1, 2, 3` or `*x = 1, 2`); `expr()` cannot start with `*`.
        let leading_splat = self.is_op("*");
        // A leading `(a, b), c = …` group is a nested destructuring target.
        let leading_group = if self.is_op("(") {
            self.try_leading_group()
        } else {
            None
        };
        let grouped = leading_group.is_some();
        let mut e = if leading_splat {
            self.advance();
            self.splat_target()?
        } else if let Some(group) = leading_group {
            group
        } else {
            self.expr()?
        };
        // Parallel assignment is a statement-level form: `a, b = 1, 2`. A comma
        // after a bare lvalue (not consumed by a command call) starts the target
        // list. (Detecting this in `assign()` would misfire on array elements.)
        // `a = 1, 2` / `a = 1, *rest` — several values assigned to ONE target
        // pack into an Array. Only a bare `lhs = v` can be followed by a `,`
        // here, and that was otherwise a parse error.
        if let Expr::Assign(target, first) = &e {
            if !leading_splat && !grouped && self.is_op(",") {
                let mut items = vec![first.as_ref().clone()];
                while self.eat_op(",") {
                    items.push(self.multi_value()?);
                }
                e = Expr::Assign(target.clone(), Box::new(Expr::Array(items)));
            }
        }
        if leading_splat || grouped || self.is_op(",") {
            // A lone group (`(a, b) = …`) IS the target list, not its first
            // element: it destructures the right-hand side itself.
            let mut targets = match e {
                Expr::Array(inner) if grouped && self.is_op("=") => inner,
                e => vec![e],
            };
            while self.eat_op(",") {
                // A trailing comma with no further target (`x, = arr`) is a
                // single-element destructure — bind the first element of the RHS.
                if self.is_op("=") {
                    break;
                }
                targets.push(self.masgn_target()?);
            }
            self.expect_op("=")?;
            // A value may be a `*expr` splat (`a, b = *arr`, `a, b = 1, *rest`).
            let mut values = vec![self.multi_value()?];
            while self.eat_op(",") {
                values.push(self.multi_value()?);
            }
            // `a, b = risky rescue [1, 2]` guards the values, not the assignment.
            if self.eat_kw("rescue") {
                let value = match values.len() {
                    1 if !matches!(values[0], Expr::Splat(_)) => values.remove(0),
                    _ => Expr::Array(values),
                };
                values = vec![Expr::Begin {
                    body: vec![value.into()],
                    rescues: vec![Rescue {
                        classes: vec![],
                        splat: None,
                        body: vec![self.ternary()?.into()],
                    }],
                    ensure: None,
                }];
            }
            e = Expr::MultiAssign { targets, values };
        }
        loop {
            if self.eat_kw("if") {
                let cond = self.expr()?;
                e = Expr::If {
                    cond: Box::new(cond),
                    then: vec![e.into()],
                    elifs: vec![],
                    els: None,
                };
            } else if self.eat_kw("unless") {
                let cond = self.expr()?;
                e = Expr::If {
                    cond: Box::new(Expr::Unary(UnOp::Not, Box::new(cond))),
                    then: vec![e.into()],
                    elifs: vec![],
                    els: None,
                };
            } else if self.eat_kw("while") {
                let cond = self.expr()?;
                // A `while` modifier attached to a `begin … end` is a post-test
                // loop: the body runs once before the condition is first checked.
                e = match do_while_body(e) {
                    Ok(body) => Expr::DoWhile {
                        cond: Box::new(cond),
                        body,
                    },
                    Err(e) => Expr::While {
                        cond: Box::new(cond),
                        body: vec![e.into()],
                    },
                };
            } else if self.eat_kw("until") {
                let cond = self.expr()?;
                e = match do_while_body(e) {
                    Ok(body) => Expr::DoWhile {
                        cond: Box::new(Expr::Unary(UnOp::Not, Box::new(cond))),
                        body,
                    },
                    Err(e) => Expr::While {
                        cond: Box::new(Expr::Unary(UnOp::Not, Box::new(cond))),
                        body: vec![e.into()],
                    },
                };
            } else if self.eat_kw("rescue") {
                // `expr rescue fallback` — a bare rescue catching StandardError.
                let handler = self.expr()?;
                e = Expr::Begin {
                    body: vec![e.into()],
                    rescues: vec![Rescue {
                        classes: vec![],
                        splat: None,
                        body: vec![handler.into()],
                    }],
                    ensure: None,
                };
            } else {
                break;
            }
        }
        Ok(e)
    }

    fn expr(&mut self) -> Result<Expr, String> {
        // `and`/`or`/`not` are the loosest operators in Ruby — looser than
        // assignment — so they wrap the assignment level: `a = b and c` is
        // `(a = b) and c`, and `x or @y += 1` is `x or (@y += 1)`.
        self.low_kw()
    }

    fn assign(&mut self) -> Result<Expr, String> {
        let lhs = self.rescue_mod()?;
        self.assign_tail(lhs)
    }

    /// The `= rhs` / `op= rhs` that may follow an already-parsed left side;
    /// `lhs` itself when no assignment operator follows.
    fn assign_tail(&mut self, lhs: Expr) -> Result<Expr, String> {
        // op-assignment and plain assignment
        if let Tok::Op(o) = self.peek() {
            let o = o.clone();
            let compound = matches!(
                o.as_str(),
                "+=" | "-="
                    | "*="
                    | "/="
                    | "%="
                    | "**="
                    | "|="
                    | "&="
                    | "^="
                    | "<<="
                    | ">>="
                    | "&&="
                    | "||="
            );
            if o == "=" {
                self.advance();
                // `a = *x` / `a = *x, y` — a splatted right-hand side packs into
                // an Array. MRI allows it only as a statement, where nothing else
                // can own the commas, so they are taken here.
                let rhs = if self.is_op("*") {
                    let mut items = vec![self.multi_value()?];
                    while self.eat_op(",") {
                        items.push(self.multi_value()?);
                    }
                    Expr::Array(items)
                } else {
                    self.assign()?
                };
                let make = |t: Expr| Expr::Assign(Box::new(t), Box::new(rhs.clone()));
                return Ok(Self::rebind_assign(lhs, &make));
            } else if compound {
                self.advance();
                let rhs = self.assign()?;
                let op = match o.as_str() {
                    "+=" => BinOp::Add,
                    "-=" => BinOp::Sub,
                    "*=" => BinOp::Mul,
                    "/=" => BinOp::Div,
                    "%=" => BinOp::Mod,
                    "**=" => BinOp::Pow,
                    "|=" => BinOp::BitOr,
                    "&=" => BinOp::BitAnd,
                    "^=" => BinOp::BitXor,
                    "<<=" => BinOp::Shl,
                    ">>=" => BinOp::Shr,
                    "&&=" => BinOp::And,
                    "||=" => BinOp::Or,
                    _ => unreachable!(),
                };
                let make = |t: Expr| {
                    // `X ||= v` / `M::X ||= v` reads the constant only when it is
                    // defined (MRI compiles a `defined?` guard), so an unset one
                    // is assigned instead of raising `NameError`.
                    let is_const = match &t {
                        Expr::Var(VarKind::Const, _) => true,
                        Expr::Call {
                            recv: Some(_),
                            name,
                            args,
                            block: None,
                        } => args.is_empty() && name.starts_with(|c: char| c.is_ascii_uppercase()),
                        _ => false,
                    };
                    let read = if is_const && op == BinOp::Or {
                        Expr::If {
                            cond: Box::new(Expr::Defined(Box::new(t.clone()))),
                            then: vec![t.clone().into()],
                            elifs: vec![],
                            els: None,
                        }
                    } else {
                        t.clone()
                    };
                    let combined = Expr::Binary(op, Box::new(read), Box::new(rhs.clone()));
                    Expr::Assign(Box::new(t), Box::new(combined))
                };
                return Ok(Self::rebind_assign(lhs, &make));
            }
        }
        Ok(lhs)
    }

    /// Bind an assignment (`=` or a compound `+=`/`||=`/…) whose parsed left side
    /// is a `||`/`&&` chain to the rightmost operand, since that chain is not
    /// itself an lvalue: `x || y = z` is `x || (y = z)` and
    /// `x && y ||= z` is `x && (y ||= z)` (assignment is lower precedence than
    /// `||`/`&&` but its target is a restricted lvalue). `make` builds the actual
    /// assignment from the resolved target; a plain lvalue just uses it directly.
    fn rebind_assign<F: Fn(Expr) -> Expr>(lhs: Expr, make: &F) -> Expr {
        match lhs {
            // The assignment binds to the operator's right operand, not the whole
            // expression: `x || y = z` → `x || (y = z)`, and the shovel idiom
            // `arr << x = val` → `arr << (x = val)` (activesupport `groups <<
            // last_group = slice(...)`).
            Expr::Binary(op @ (BinOp::Or | BinOp::And | BinOp::Shl), a, b) => {
                Expr::Binary(op, a, Box::new(Self::rebind_assign(*b, make)))
            }
            // A range whose high bound is itself the assignment target:
            // `a...b += c` is `a...(b += c)` — arel's SqlString collector does
            // `(@bind_index...@bind_index += binds.size)`.
            Expr::Range {
                lo,
                hi: Some(h),
                exclusive,
            } => Expr::Range {
                lo,
                hi: Some(Box::new(Self::rebind_assign(*h, make))),
                exclusive,
            },
            // `a&.b = v` / `a&.b ||= v`: the assignment belongs to the call the
            // safe navigation guards, so neither it nor `v` runs on nil.
            Expr::If {
                cond,
                then,
                elifs,
                els: Some(mut els),
            } if els.len() == 1 && Self::is_safe_nav(&cond) => {
                let call = els.remove(0);
                Expr::If {
                    cond,
                    then,
                    elifs,
                    els: Some(vec![make(call.expr).into()]),
                }
            }
            other => make(other),
        }
    }

    /// Whether `cond` is the nil test `postfix_chain` desugars `a&.b` to.
    fn is_safe_nav(cond: &Expr) -> bool {
        matches!(cond, Expr::Call { recv: Some(r), name, .. } if name == "nil?"
            && matches!(&**r, Expr::Assign(t, _)
                if matches!(&**t, Expr::Var(VarKind::Local, n) if n.starts_with("__safenav"))))
    }

    /// Low-precedence keyword operators `and` / `or` / `not`. `not` binds tighter
    /// than `and`/`or`, so it may lead either operand: `a and not (b)`.
    fn low_kw(&mut self) -> Result<Expr, String> {
        let mut lhs = self.not_operand()?;
        loop {
            if self.eat_kw("and") {
                lhs = Expr::Binary(BinOp::And, Box::new(lhs), Box::new(self.not_operand()?));
            } else if self.eat_kw("or") {
                lhs = Expr::Binary(BinOp::Or, Box::new(lhs), Box::new(self.not_operand()?));
            } else {
                break;
            }
        }
        Ok(lhs)
    }

    /// An `and`/`or` operand, optionally led by `not` (`not x`, `not not x`).
    /// Operands are assignment-level, so `x or y = z` is `x or (y = z)`.
    fn not_operand(&mut self) -> Result<Expr, String> {
        if self.eat_kw("not") {
            return Ok(Expr::Unary(UnOp::Not, Box::new(self.not_operand()?)));
        }
        let e = self.assign()?;
        self.one_line_pattern(e)
    }

    /// One-line pattern matching layered above the assignment level and below
    /// `and`/`or` (matching MRI's `expr : arg keyword_in p_top_expr_body` /
    /// `arg tASSOC p_top_expr_body`). `subj => pattern` binds and raises
    /// `NoMatchingPatternError` on failure (yields nil); `subj in pattern` binds
    /// and yields a boolean. Suppressed inside argument context (`no_pattern`),
    /// where a trailing `=>` is a hash pair, not a rightward assignment.
    fn one_line_pattern(&mut self, subj: Expr) -> Result<Expr, String> {
        if self.no_pattern {
            return Ok(subj);
        }
        // `subj => pattern`: rightward assignment. Desugars to a `case/in` with a
        // single clause and no `else`, so a non-match raises NoMatchingPatternError.
        if self.eat_op("=>") {
            let pattern = self.parse_top_pattern()?;
            return Ok(Expr::CaseIn {
                subject: Box::new(subj),
                clauses: vec![InClause {
                    pattern,
                    guard: None,
                    body: vec![Expr::Nil.into()],
                }],
                els: None,
            });
        }
        // `subj in pattern`: boolean test. A matching clause yields `true`, the
        // `else` yields `false` (and bindings from a partial match persist, as in
        // MRI).
        if self.is_kw("in") {
            self.advance();
            let pattern = self.parse_top_pattern()?;
            return Ok(Expr::CaseIn {
                subject: Box::new(subj),
                clauses: vec![InClause {
                    pattern,
                    guard: None,
                    body: vec![Expr::True.into()],
                }],
                els: Some(vec![Expr::False.into()]),
            });
        }
        Ok(subj)
    }

    /// Modifier `rescue`: `expr rescue fallback` binds tighter than assignment
    /// but looser than the ternary `?:`, so `x = a rescue b` parses as
    /// `x = (a rescue b)`. Left-associative. A `rescue` that begins a fresh line
    /// or statement (preceded by a newline / `;`) is a `begin`/`def` rescue
    /// clause, not a modifier — `eat_kw` never crosses a terminator, so those are
    /// left for the statement-level handler.
    fn rescue_mod(&mut self) -> Result<Expr, String> {
        let mut e = self.ternary()?;
        // In a call-argument context the `rescue` modifier binds looser than the
        // command call, so it is not consumed here (`p x rescue y` is
        // `(p x) rescue y`). Left for the enclosing statement to attach.
        if self.no_rescue_mod {
            return Ok(e);
        }
        while self.eat_kw("rescue") {
            // The fallback may itself assign: `c = load rescue c = :none`.
            let handler = self.ternary()?;
            let handler = self.assign_tail(handler)?;
            e = Expr::Begin {
                body: vec![e.into()],
                rescues: vec![Rescue {
                    classes: vec![],
                    splat: None,
                    body: vec![handler.into()],
                }],
                ensure: None,
            };
        }
        Ok(e)
    }

    fn ternary(&mut self) -> Result<Expr, String> {
        let cond = self.range()?;
        if self.eat_op("?") {
            // Each branch is an `arg`, which includes assignment (MRI:
            // `c ? @g = g : @g`, `c ? 1 : x = 2`).
            let then = self.ternary()?;
            let then = self.assign_tail(then)?;
            self.skip_nl();
            self.expect_op(":")?;
            let els = self.ternary()?;
            let els = self.assign_tail(els)?;
            return Ok(Expr::If {
                cond: Box::new(cond),
                then: vec![then.into()],
                elifs: vec![],
                els: Some(vec![els.into()]),
            });
        }
        Ok(cond)
    }

    fn range(&mut self) -> Result<Expr, String> {
        // Beginless range: `..hi` / `...hi` (no low bound).
        if self.is_op("..") || self.is_op("...") {
            let exclusive = self.is_op("...");
            self.advance();
            let hi = self.binary(0)?;
            return Ok(Expr::Range {
                lo: None,
                hi: Some(Box::new(hi)),
                exclusive,
            });
        }
        let lo = self.binary(0)?;
        if self.is_op("..") || self.is_op("...") {
            let exclusive = self.is_op("...");
            self.advance();
            // Endless range: nothing that could start a bound follows the `..`.
            let hi = if self.range_end_follows() {
                None
            } else {
                Some(Box::new(self.binary(0)?))
            };
            return Ok(Expr::Range {
                lo: Some(Box::new(lo)),
                hi,
                exclusive,
            });
        }
        Ok(lo)
    }

    /// A value/range pattern for `case/in`, parsed so a bare `|` stays the
    /// alternation operator: binding power 6 excludes `|`/`^` (bp 5), so
    /// `in 1 | Integer` is `Value(1) | Const(Integer)`, not `Value(1 | Integer)`.
    fn pattern_value(&mut self) -> Result<Expr, String> {
        if self.is_op("..") || self.is_op("...") {
            let exclusive = self.is_op("...");
            self.advance();
            let hi = self.binary(6)?;
            return Ok(Expr::Range {
                lo: None,
                hi: Some(Box::new(hi)),
                exclusive,
            });
        }
        let lo = self.binary(6)?;
        if self.is_op("..") || self.is_op("...") {
            let exclusive = self.is_op("...");
            self.advance();
            let hi = if self.range_end_follows()
                // In a pattern, a capture `=>` or an alternation `|` also ends
                // an endless range: `in 2.. => n`, `in 1.. | nil`.
                || self.is_op("=>")
                || self.is_op("|")
            {
                None
            } else {
                Some(Box::new(self.binary(6)?))
            };
            return Ok(Expr::Range {
                lo: Some(Box::new(lo)),
                hi,
                exclusive,
            });
        }
        Ok(lo)
    }

    /// Whether the current token ends an endless range (`lo..` with no high
    /// bound) — a closing bracket, separator, terminator, or a block keyword.
    fn range_end_follows(&self) -> bool {
        matches!(self.peek(), Tok::Newline | Tok::Semicolon | Tok::Eof)
            || matches!(self.peek(), Tok::Op(o)
                if matches!(o.as_str(), "]" | ")" | "}" | ","))
            || matches!(self.peek(), Tok::Keyword(k) if Self::closes_expr(k))
    }

    /// Binding power of a binary operator token, or None if not a binary op.
    fn bp(op: &str) -> Option<(u8, BinOp)> {
        Some(match op {
            "||" => (1, BinOp::Or),
            "&&" => (2, BinOp::And),
            "==" | "!=" | "<=>" | "===" | "=~" | "!~" => (3, matchop(op)),
            "<" | "<=" | ">" | ">=" => (4, matchop(op)),
            "|" | "^" => (5, matchop(op)),
            "&" => (6, BinOp::BitAnd),
            "<<" | ">>" => (7, matchop(op)),
            "+" | "-" => (8, matchop(op)),
            "*" | "/" | "%" => (9, matchop(op)),
            _ => return None,
        })
    }

    fn binary(&mut self, min_bp: u8) -> Result<Expr, String> {
        let mut lhs = self.unary()?;
        while let Tok::Op(o) = self.peek() {
            let o = o.clone();
            let Some((bp, op)) = Self::bp(&o) else { break };
            if bp < min_bp {
                break;
            }
            self.advance();
            // left-assoc: next level binds tighter
            let rhs = self.binary(bp + 1)?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn unary(&mut self) -> Result<Expr, String> {
        if self.is_op("-") {
            // Ruby's `tUMINUS_NUM`: a `-` written directly against a numeric
            // literal (no space) fuses into a negative literal that then receives
            // any method call — `-7.abs` is `(-7).abs`, not `-(7.abs)`. A spaced
            // `- 7.abs` keeps the ordinary `-(7.abs)` reading.
            if self.neg_num_adjacent() {
                self.advance(); // consume '-'
                                // `**` binds tighter than the sign, so `-2**2` is `-(2**2)` and
                                // `-2**2.abs` is `-(2 ** 2.abs)`: the minus wraps the whole power
                                // instead of fusing into the literal. Detected by `**` sitting
                                // immediately after the number (before any `.method`).
                if matches!(
                    self.toks.get(self.pos + 1).map(|t| &t.kind),
                    Some(Tok::Op(o)) if o == "**"
                ) {
                    let power = self.pow()?;
                    return Ok(Expr::Unary(UnOp::Neg, Box::new(power)));
                }
                // Otherwise fuse `-N` into a negative literal, then apply the
                // postfix chain and any trailing `**` on top, so `-2.abs**2` is
                // `((-2).abs) ** 2`.
                let lit = self.primary()?;
                let base = Expr::Unary(UnOp::Neg, Box::new(lit));
                let base = self.postfix_chain(base)?;
                if self.eat_op("**") {
                    let exp = self.unary()?;
                    return Ok(Expr::Binary(BinOp::Pow, Box::new(base), Box::new(exp)));
                }
                return Ok(base);
            }
            self.advance(); // consume '-'
            return Ok(Expr::Unary(UnOp::Neg, Box::new(self.unary()?)));
        }
        if self.eat_op("!") {
            return Ok(Expr::Unary(UnOp::Not, Box::new(self.unary()?)));
        }
        if self.eat_op("~") {
            return Ok(Expr::Unary(UnOp::BitNot, Box::new(self.unary()?)));
        }
        if self.eat_op("+") {
            // Unary plus is `+@`: a no-op for numbers, but on a String it returns
            // a mutable (unfrozen) copy when the receiver is frozen — the idiom
            // `buf = +""` for a mutable buffer under `frozen_string_literal: true`.
            let operand = self.unary()?;
            return Ok(Expr::Call {
                recv: Some(Box::new(operand)),
                name: "+@".to_string(),
                args: vec![],
                block: None,
            });
        }
        self.pow()
    }

    fn pow(&mut self) -> Result<Expr, String> {
        let base = self.postfix()?;
        if self.eat_op("**") {
            // right-associative
            let exp = self.unary()?;
            return Ok(Expr::Binary(BinOp::Pow, Box::new(base), Box::new(exp)));
        }
        Ok(base)
    }

    /// Primary followed by any chain of `.method(args){block}`, `[index]`.
    fn postfix(&mut self) -> Result<Expr, String> {
        let e = self.primary()?;
        self.postfix_chain(e)
    }

    /// Apply the postfix chain (`.method(args){block}`, `[index]`, `::Const`) to
    /// an already-parsed base expression.
    fn postfix_chain(&mut self, mut e: Expr) -> Result<Expr, String> {
        loop {
            let safe = self.is_op("&.");
            if self.eat_op(".") || self.eat_op("&.") {
                // `recv.(args)` is sugar for `recv.call(args)` (Proc/Method).
                let name = if self.is_op("(") {
                    "call".to_string()
                } else {
                    self.method_name()?
                };
                let (args, block) = self.dot_call_tail()?;
                if safe {
                    // `a&.b(args)` desugars to `(t = a).nil? ? nil : t.b(args)`,
                    // evaluating the receiver once and skipping the call on nil.
                    self.tmp += 1;
                    let tmp = format!("__safenav{}__", self.tmp);
                    let assign = Expr::Assign(
                        Box::new(Expr::Var(VarKind::Local, tmp.clone())),
                        Box::new(e),
                    );
                    e = Expr::If {
                        cond: Box::new(Expr::Call {
                            recv: Some(Box::new(assign)),
                            name: "nil?".to_string(),
                            args: vec![],
                            block: None,
                        }),
                        then: vec![Expr::Nil.into()],
                        elifs: vec![],
                        els: Some(vec![Expr::Call {
                            recv: Some(Box::new(Expr::Var(VarKind::Local, tmp))),
                            name,
                            args,
                            block,
                        }
                        .into()]),
                    };
                } else {
                    e = Expr::Call {
                        recv: Some(Box::new(e)),
                        name,
                        args,
                        block,
                    };
                }
            } else if self.is_op("[") {
                self.advance();
                // Newlines inside `[ … ]` index args are insignificant (a
                // multi-line index / subscript), like inside a call paren.
                self.skip_nl();
                let mut idx = Vec::new();
                // `D[x: 1]` passes keyword arguments as a call does.
                let mut kwargs = Vec::new();
                let mut kwsplats = Vec::new();
                self.bracketed(|p| {
                    while !p.is_op("]") {
                        p.index_arg_into(&mut idx, &mut kwargs, &mut kwsplats)?;
                        p.skip_nl();
                        if !p.eat_op(",") {
                            break;
                        }
                        p.skip_nl();
                    }
                    Ok(())
                })?;
                Self::push_trailing_kwargs(&mut idx, kwargs, kwsplats);
                self.expect_op("]")?;
                e = Expr::Index(Box::new(e), idx);
            } else if self.is_op("::") && !self.cur_space() {
                // `Foo::Bar` constant access (via Call). A space before `::` means
                // it is not scope resolution but a fresh command argument
                // (`foo ::Bar` → `foo(::Bar)`), so require no preceding space.
                self.advance();
                let name = self.method_name()?;
                // `Foo::bar(args){blk}` / `Foo::bar do…end` is a method call via
                // `::` (equivalent to `Foo.bar(...)`), used for module functions
                // (concurrent-ruby `Concurrent::atomically do…end`). The tail
                // parser yields no args for a bare `Foo::Bar` constant access.
                let (args, block) = self.dot_call_tail()?;
                e = Expr::Call {
                    recv: Some(Box::new(e)),
                    name,
                    args,
                    block,
                };
            } else {
                break;
            }
        }
        Ok(e)
    }

    /// One `[]` index argument, allowing a `*splat` (`Hash[*pairs]`, `a[*idx]`).
    /// One `[…]` index argument: a `key: v` / `"key": v` / `**h` keyword
    /// argument, or a positional one.
    fn index_arg_into(
        &mut self,
        idx: &mut Vec<Expr>,
        kwargs: &mut Vec<(Expr, Expr)>,
        kwsplats: &mut Vec<Expr>,
    ) -> Result<(), String> {
        if self.eat_op("**") {
            kwsplats.push(self.arg()?);
        } else if let Some(key) = self.string_label()? {
            let v = self.arg()?;
            Self::push_kwarg(kwargs, kwsplats, key, v);
        } else if let Some(key) = self.peek_label() {
            self.advance();
            self.advance();
            let v = if self.label_value_omitted() {
                Expr::Var(VarKind::Local, key.clone())
            } else {
                self.arg()?
            };
            Self::push_kwarg(kwargs, kwsplats, Expr::Symbol(key), v);
        } else {
            idx.push(self.index_arg()?);
        }
        Ok(())
    }

    fn index_arg(&mut self) -> Result<Expr, String> {
        if self.eat_op("*") {
            Ok(Expr::Splat(Box::new(self.expr()?)))
        } else {
            self.expr()
        }
    }

    fn method_name(&mut self) -> Result<String, String> {
        match self.advance() {
            Tok::Ident(s) | Tok::Const(s) | Tok::Keyword(s) => Ok(s),
            // Operator method names: `def <=>`, `def +`, `def ==`, `def [](i)`,
            // `def []=(i, v)`, etc.
            Tok::Op(o) if o == "[" => {
                self.expect_op("]")?;
                if self.eat_op("=") {
                    Ok("[]=".to_string())
                } else {
                    Ok("[]".to_string())
                }
            }
            // Unary operator method names `def +@` / `def -@` / `def ~@`. A bare
            // `@` (no name) lexes as an empty `IVar`, so match that after the sign.
            Tok::Op(o)
                if (o == "+" || o == "-" || o == "~")
                    && matches!(self.peek(), Tok::IVar(s) if s.is_empty()) =>
            {
                self.advance(); // the empty `@`
                Ok(format!("{o}@"))
            }
            Tok::Op(o) if is_operator_method(&o) => Ok(o),
            other => Err(format!(
                "line {}: expected method name, found '{}'",
                self.line(),
                other
            )),
        }
    }

    /// Parse the argument list + optional block that follow a method name.
    /// Trailing `key: value` keyword arguments are collected into a single Hash
    /// argument (symbol keys), matching Ruby's implicit keyword hash.
    fn call_tail(&mut self) -> Result<(Vec<Expr>, Option<Block>), String> {
        let mut args = Vec::new();
        let mut amp_block = None;
        let mut kwargs: Vec<(Expr, Expr)> = Vec::new();
        let mut kwsplats: Vec<Expr> = Vec::new();
        if self.eat_op("(") {
            // A newline right after `(`, after each `,`, or before `)` is
            // insignificant inside a call-arg paren (multi-line arg lists). A
            // trailing comma before `)` is allowed.
            self.bracketed(|p| {
                p.skip_nl();
                while !p.is_op(")") {
                    p.arg_or_amp(&mut args, &mut amp_block, &mut kwargs, &mut kwsplats)?;
                    p.skip_nl();
                    if !p.eat_op(",") {
                        break;
                    }
                    p.skip_nl();
                }
                p.expect_op(")")
            })?;
        }
        Self::push_trailing_kwargs(&mut args, kwargs, kwsplats);
        let block = self.maybe_block()?.or(amp_block);
        Ok((args, block))
    }

    /// Like `call_tail`, but also accepts paren-less command arguments on a
    /// dot/`&.` receiver: `obj.meth a, b`, `STDOUT.puts "x"`, `arr.push *xs`,
    /// `render :index, status: 200`. Mirrors the bare command-call path in
    /// `ident_primary`: a `(` with no leading space is a parenthesized call;
    /// otherwise a leading space followed by a token that starts a command
    /// argument collects comma-separated args (kwargs/splats/`&blk` included)
    /// without parens. A `[` with no leading space stays indexing, `= x` stays a
    /// setter, `{ }`/`do` stays a block — all excluded because `starts_command_arg`
    /// rejects `=`/`{`/`do` and the `cur_space` guard rejects a tight `[`/`(`.
    /// Parse the comma-separated arguments of a no-paren command call with `do`
    /// blocks suppressed, so a trailing `do…end` binds to the *command* (the
    /// outermost call) rather than to a call inside an argument. Ruby binds
    /// `do…end` to the leftmost command: `translate AST::Pattern do…end` gives the
    /// block to `translate`, not to the `AST::Pattern` const path. `{}` blocks are
    /// unaffected (they bind to the nearest call, as Ruby does).
    fn command_args_no_do(
        &mut self,
        args: &mut Vec<Expr>,
        amp_block: &mut Option<Block>,
        kwargs: &mut Vec<(Expr, Expr)>,
        kwsplats: &mut Vec<Expr>,
    ) -> Result<(), String> {
        let saved = self.no_do_block;
        self.no_do_block = true;
        let mut r = self.arg_or_amp(args, amp_block, kwargs, kwsplats);
        while r.is_ok() && self.eat_op(",") {
            r = self.arg_or_amp(args, amp_block, kwargs, kwsplats);
        }
        self.no_do_block = saved;
        r
    }

    fn dot_call_tail(&mut self) -> Result<(Vec<Expr>, Option<Block>), String> {
        // `obj.meth(args)` — no space before `(` — parenthesized call.
        if self.is_op("(") && !self.cur_space() {
            return self.call_tail();
        }
        // `obj.meth arg1, arg2` — a space, then a token that starts an argument
        // (a spaced `obj.meth (x)` also lands here, as `obj.meth((x))`, matching
        // the bare command path and MRI).
        if self.cur_space() && self.starts_command_arg() {
            let mut args = Vec::new();
            let mut amp_block = None;
            let mut kwargs: Vec<(Expr, Expr)> = Vec::new();
            let mut kwsplats: Vec<Expr> = Vec::new();
            self.command_args_no_do(&mut args, &mut amp_block, &mut kwargs, &mut kwsplats)?;
            Self::push_trailing_kwargs(&mut args, kwargs, kwsplats);
            let block = self.maybe_block()?.or(amp_block);
            return Ok((args, block));
        }
        // No args (`obj.meth`) or a trailing block (`obj.meth { }` / `do end`).
        self.call_tail()
    }

    /// Record one literal `key: value` call argument. Pairs written before the
    /// first `**splat` form the base hash; one written after it is merged after
    /// the splat, so a later literal key overrides an earlier splat's (and the
    /// reverse), as in source order.
    fn push_kwarg(
        kwargs: &mut Vec<(Expr, Expr)>,
        kwsplats: &mut Vec<Expr>,
        key: Expr,
        value: Expr,
    ) {
        if kwsplats.is_empty() {
            kwargs.push((key, value));
        } else {
            kwsplats.push(Expr::Hash(vec![(key, value)]));
        }
    }

    /// Append the trailing keyword hash to `args`: the literal `key: value` pairs,
    /// then each `**hash` merged in (last-wins), matching Ruby's keyword-splat
    /// semantics.
    fn push_trailing_kwargs(args: &mut Vec<Expr>, kwargs: Vec<(Expr, Expr)>, kwsplats: Vec<Expr>) {
        if kwargs.is_empty() && kwsplats.is_empty() {
            return;
        }
        let literal_pairs = !kwargs.is_empty();
        let mut trailing = Expr::Hash(kwargs);
        for s in kwsplats {
            trailing = Expr::Call {
                recv: Some(Box::new(trailing)),
                name: "merge".into(),
                args: vec![s],
                block: None,
            };
        }
        let kw = Expr::KwArgs(Box::new(trailing));
        // Only `**hash` splats, no literal pair: the hash may be empty, and an
        // empty one passes nothing (MRI: `def f(*a) = a; f(**{})` is `[]`).
        // The spread form lets the runtime drop it.
        args.push(if literal_pairs {
            kw
        } else {
            Expr::Splat(Box::new(kw))
        });
    }

    /// Parse one call argument, recognizing a `key: value` keyword argument, a
    /// `**hash` keyword splat, a `&:sym` block-pass, and a `*expr` splat.
    fn arg_or_amp(
        &mut self,
        args: &mut Vec<Expr>,
        amp_block: &mut Option<Block>,
        kwargs: &mut Vec<(Expr, Expr)>,
        kwsplats: &mut Vec<Expr>,
    ) -> Result<(), String> {
        // `m(...)` — forward the args a `def m(...)` captured: spread its
        // positional rest, its keyword rest, and re-pass its block. Recognized
        // only when `...` is the final argument (next token `)`); `m(...5)`
        // stays a beginless range.
        if self.is_op("...") && matches!(&self.toks[self.pos + 1].kind, Tok::Op(o) if o == ")") {
            self.advance(); // ...
            args.push(Expr::Splat(Box::new(Expr::Var(
                VarKind::Local,
                FWD_REST.into(),
            ))));
            kwsplats.push(Expr::Var(VarKind::Local, FWD_KW.into()));
            // Re-pass the captured block by value: forwarding no block (`__fwd_blk__`
            // is nil) must stay no block, so `block_given?`/`&blk` in the callee are
            // faithful — a wrapper proc would always read as a block present.
            *amp_block = Some(Block {
                params: vec![],
                splat: None,
                body: vec![
                    Expr::BlockPass(Box::new(Expr::Var(VarKind::Local, FWD_BLK.into()))).into(),
                ],
                arity: None,
                line: 0,
            });
            return Ok(());
        }
        // `**hash` — spread a hash as keyword arguments. A bare `**` (next token
        // `)`/`,`) is anonymous keyword-splat forwarding (`yield(*, **)`, Ruby
        // 3.2): re-spread the anonymous `**` param the enclosing def captured.
        if self.is_op("**") {
            self.advance();
            if self.arg_list_ends() {
                kwsplats.push(Expr::Var(VarKind::Local, "**".into()));
            } else {
                kwsplats.push(self.arg()?);
            }
            return Ok(());
        }
        // `"key": value` — a quoted label is a symbol key too.
        if let Some(key) = self.string_label()? {
            {
                let v = self.arg()?;
                Self::push_kwarg(kwargs, kwsplats, key, v);
            }
            return Ok(());
        }
        // `key: value` keyword argument (symbol key). The label may be any
        // reserved word (`f(class: 1, if: 2)`).
        if let Some(key) = self.peek_label() {
            self.advance(); // key
            self.advance(); // :
                            // Ruby 3.1 shorthand: `f(x:)` ≡ `f(x: x)` — omitted value refers to
                            // the local variable / method named after the label.
            let v = if self.label_value_omitted() {
                Expr::Var(VarKind::Local, key.clone())
            } else {
                self.arg()?
            };
            Self::push_kwarg(kwargs, kwsplats, Expr::Symbol(key), v);
            return Ok(());
        }
        // `*expr` — splat the array's elements into the argument list. A bare `*`
        // (`foo(*)`) forwards the anonymous splat parameter.
        if self.is_op("*") {
            self.advance();
            if self.arg_list_ends() {
                args.push(Expr::Splat(Box::new(Expr::Var(VarKind::Local, "*".into()))));
                return Ok(());
            }
            args.push(Expr::Splat(Box::new(self.arg()?)));
            return Ok(());
        }
        if self.is_op("&") {
            self.advance(); // &
                            // A bare `&` (`foo(&)`) forwards the anonymous block param.
            if self.arg_list_ends() {
                *amp_block = Some(Block {
                    params: vec![],
                    splat: None,
                    body: vec![
                        Expr::BlockPass(Box::new(Expr::Var(VarKind::Local, "&".into()))).into(),
                    ],
                    arity: None,
                    line: 0,
                });
                return Ok(());
            }
            // `&:sym` — inline the send as `{ |__blkx__| __blkx__.sym }`.
            if let Tok::Symbol(s) = self.peek().clone() {
                self.advance(); // :sym
                                // `{ |*__symargs__| :sym.to_proc.call(*__symargs__) }` —
                                // `&:sym` is `Symbol#to_proc`, which sends `sym` to its
                                // first argument and forwards the rest (`reduce(&:+)` →
                                // `acc.+(x)`). A lone splat parameter is used so a single
                                // *array* argument is NOT auto-splatted — `[[1,2]].map(&:sum)`
                                // must call `sum` on `[1, 2]`, not on `1` with arg `2`.
                let sym_to_proc = Expr::Call {
                    recv: Some(Box::new(Expr::Symbol(s))),
                    name: "to_proc".into(),
                    args: vec![],
                    block: None,
                };
                let call = Expr::Call {
                    recv: Some(Box::new(sym_to_proc)),
                    name: "call".into(),
                    args: vec![Expr::Splat(Box::new(Expr::Var(
                        VarKind::Local,
                        "__symargs__".into(),
                    )))],
                    block: None,
                };
                *amp_block = Some(Block {
                    params: vec!["__symargs__".into()],
                    splat: Some(0),
                    body: vec![call.into()],
                    arity: None,
                    line: 0,
                });
                return Ok(());
            }
            // `&expr` — block-pass any callable by value (Proc / Method / SymProc,
            // or nil for no block). Passed straight through as the block operand so
            // multi-value yields reach it intact and `&nil` means no block.
            let e = self.arg()?;
            *amp_block = Some(Block {
                params: vec![],
                splat: None,
                body: vec![Expr::BlockPass(Box::new(e)).into()],
                arity: None,
                line: 0,
            });
            return Ok(());
        }
        // `key => value` trailing pair (arbitrary key expr) — collected into the
        // implicit trailing hash alongside any `key: value` pairs.
        let e = self.arg()?;
        if self.is_op("=>") {
            self.advance();
            let v = self.arg()?;
            Self::push_kwarg(kwargs, kwsplats, e, v);
            return Ok(());
        }
        args.push(e);
        Ok(())
    }

    /// An argument allows `key: val` and `key => val` pair sugar (collapsed into
    /// a trailing hash by the caller is out of scope; here we just parse a value).
    /// One-line pattern matching (`in`/`=>`) is disabled here: at the `arg` level a
    /// trailing `=>` is a hash pair, and MRI rejects the pattern forms as bare
    /// arguments. A nested parenthesized group re-enables them.
    fn arg(&mut self) -> Result<Expr, String> {
        let saved_pat = self.no_pattern;
        let saved_resc = self.no_rescue_mod;
        self.no_pattern = true;
        self.no_rescue_mod = true;
        // `not_operand` (leading `not` + assignment level), NOT `expr`: the
        // binary `and`/`or` (in `low_kw`) and the `rescue` modifier bind looser
        // than the command call, so they are excluded from a call argument
        // (`p 1 and puts 2` is `(p 1) and (puts 2)`, an MRI syntax error inside
        // parens). A leading `not` is still a valid argument (`p not true`).
        let e = self.not_operand();
        self.no_pattern = saved_pat;
        self.no_rescue_mod = saved_resc;
        e
    }

    fn maybe_block(&mut self) -> Result<Option<Block>, String> {
        // Inside a loop/case condition a `do` binds to the enclosing keyword, not
        // to a call in the condition — leave it for the loop parser to consume.
        let line = self.line();
        if !self.no_do_block && self.eat_kw("do") {
            let (mut params, splat, preludes, mut arity) = self.block_params()?;
            let track = params.is_empty() && splat.is_none();
            if track {
                self.nparam_stack.push(0);
                self.it_stack.push(false);
            }
            // The block body is a fresh statement context: a nested `do` block is
            // allowed even when this block is itself a no-do command argument
            // (`extend Module.new { define_method(:m) do … end }`).
            let saved_no_do = std::mem::replace(&mut self.no_do_block, false);
            // A `do … rescue … else … ensure … end` block carries an implicit
            // begin (Ruby 2.6+), so parse the rescue tail like a method body.
            let rest = self.body_with_rescue()?;
            self.no_do_block = saved_no_do;
            self.expect_kw("end")?;
            if track {
                let max = self.nparam_stack.pop().unwrap_or(0);
                let used_it = self.it_stack.pop().unwrap_or(false);
                for n in 1..=max {
                    params.push(format!("_{n}"));
                }
                // Numbered params (`_1`, `_2`) are ordinary required params.
                arity.req = max as u16;
                // `it` (Ruby 3.4+) is the block's single implicit parameter. It
                // never combines with `_1..._9` (MRI rejects that outright), so
                // this only applies when no numbered param was seen.
                if used_it && max == 0 {
                    params.push("__it__".to_string());
                    arity.req = 1;
                }
            }
            let body = self.prepend_preludes(preludes, rest);
            return Ok(Some(Block {
                params,
                splat,
                body,
                arity: Some(arity),
                line,
            }));
        }
        if self.is_op("{") {
            self.advance();
            let (mut params, splat, preludes, mut arity) = self.block_params()?;
            let track = params.is_empty() && splat.is_none();
            if track {
                self.nparam_stack.push(0);
                self.it_stack.push(false);
            }
            // Fresh statement context inside the block (see the `do` branch).
            let saved_no_do = std::mem::replace(&mut self.no_do_block, false);
            let mut body = Vec::new();
            self.skip_terms();
            while !self.is_op("}") && !matches!(self.peek(), Tok::Eof) {
                let line = self.line();
                let expr = self.statement()?;
                body.push(Stmt { expr, line });
                self.skip_terms();
            }
            self.no_do_block = saved_no_do;
            self.expect_op("}")?;
            if track {
                let max = self.nparam_stack.pop().unwrap_or(0);
                let used_it = self.it_stack.pop().unwrap_or(false);
                for n in 1..=max {
                    params.push(format!("_{n}"));
                }
                arity.req = max as u16;
                if used_it && max == 0 {
                    params.push("__it__".to_string());
                    arity.req = 1;
                }
            }
            let body = self.prepend_preludes(preludes, body);
            return Ok(Some(Block {
                params,
                splat,
                body,
                arity: Some(arity),
                line,
            }));
        }
        Ok(None)
    }

    /// Prepend the destructuring `preludes` (parallel-assignment unpackings) to
    /// the block `body`, so `(a, b)` parameters are unpacked before the body runs.
    fn prepend_preludes(&self, preludes: Vec<Expr>, body: Vec<Stmt>) -> Vec<Stmt> {
        if preludes.is_empty() {
            return body;
        }
        // An empty body still answers nil, not the last prelude's value.
        let body = if body.is_empty() {
            vec![Stmt::from(Expr::Nil)]
        } else {
            body
        };
        let mut out: Vec<Stmt> = preludes.into_iter().map(Stmt::from).collect();
        out.extend(body);
        out
    }

    /// Parse a block/lambda parameter list, returning the flat parameter names,
    /// the splat index (if any), and a list of "prelude" assignments that
    /// destructure any `(a, b)` parameters into their names. A destructuring
    /// parameter is bound to a fresh temp name and unpacked at the top of the
    /// block body via ordinary parallel assignment (`a, b = __tmp`), so nested
    /// patterns become a sequence of flat assignments.
    fn block_params(&mut self) -> Result<BlockParams, String> {
        let mut acc = ParamAcc::default();
        // `{ || … }` — an EMPTY parameter list, which the lexer hands over as the
        // single `||` operator token. Written out, `proc { || }` is legal Ruby;
        // without this the `||` is parsed as the start of the block BODY and the
        // block fails to parse at all.
        if self.eat_op("||") {
            return Ok(acc.finish());
        }
        if self.eat_op("|") {
            if !self.is_op("|") {
                self.block_param(&mut acc)?;
                while self.eat_op(",") {
                    if self.is_op("|") {
                        // A trailing comma (`|a,|`) makes a lone parameter
                        // auto-splat an Array argument, like `|a, _|`, without
                        // changing the written arity. A hidden surplus parameter
                        // gives the call path the second slot to splat into.
                        if acc.params.len() == 1 && acc.splat.is_none() {
                            acc.params.push("__excess".to_string());
                        }
                        break;
                    }
                    self.block_param(&mut acc)?;
                }
            }
            // Explicit block-locals: `|i; tmp, other|`. The names after the `;`
            // are fresh locals of the block that must not touch same-named locals
            // outside it. A block parameter already has exactly that scope, and
            // one that is never passed an argument starts out nil — so declaring
            // them as trailing positional params gives the right shadowing with
            // no new machinery.
            if matches!(self.peek(), Tok::Semicolon) {
                self.advance();
                self.block_locals(&mut acc, "|")?;
            }
            self.expect_op("|")?;
        }
        // Block keyword params (`|a:, b: default, **rest|`) — the ProcDef carries
        // only positional names, so desugar: capture the trailing keyword Hash into
        // a synthetic positional param and extract each keyword in a prelude.
        Ok(acc.finish())
    }

    /// The `; a, b` tail of a parameter list: explicit block-locals — fresh nil
    /// locals of the block, never bound to an argument (see
    /// `BlockArity::locals`). `close` is the token that ends the list (`|` for
    /// a block, `)` for a lambda).
    fn block_locals(&mut self, acc: &mut ParamAcc, close: &str) -> Result<(), String> {
        while !self.is_op(close) {
            let name = self.ident_name()?;
            acc.arity.locals.push(name);
            if !self.eat_op(",") {
                break;
            }
        }
        Ok(())
    }

    /// The default expression of a keyword block param (`name: <default>`), or
    /// `None` when the param is required (`name:` followed by `,`/`|`/newline).
    /// Parses tighter than bitwise `|` so the block-param list's closing `|` is
    /// not swallowed as an operator.
    fn block_kw_default(&mut self) -> Result<Option<Expr>, String> {
        if self.is_op(",")
            || self.is_op("|")
            || self.is_op(")")
            || matches!(self.peek(), Tok::Newline | Tok::Semicolon)
        {
            Ok(None)
        } else {
            Ok(Some(self.binary(6)?))
        }
    }

    /// Desugar block keyword params. Appends a synthetic `__blockkw` positional
    /// (bound to the trailing Hash argument) and, for each keyword, a prelude that
    /// reads it from that hash (falling back to the default), plus a `**rest`
    /// collector of the unconsumed keys.
    fn desugar_block_kwargs(
        params: &mut Vec<String>,
        preludes: &mut Vec<Expr>,
        kwparams: Vec<(String, Option<Expr>)>,
        kwsplat: Option<String>,
    ) {
        let cap = "__blockkw";
        params.push(cap.to_string());
        let cap_var = || Expr::Var(VarKind::Local, cap.to_string());
        let is_hash = |e: Expr| Expr::Call {
            recv: Some(Box::new(e)),
            name: "is_a?".into(),
            args: vec![Expr::Var(VarKind::Const, "Hash".into())],
            block: None,
        };
        let mut consumed: Vec<Expr> = Vec::new();
        for (kname, default) in &kwparams {
            consumed.push(Expr::Symbol(kname.clone()));
            // name = (__blockkw.is_a?(Hash) && __blockkw.key?(:name)) ? __blockkw[:name] : default
            let has_key = Expr::Binary(
                BinOp::And,
                Box::new(is_hash(cap_var())),
                Box::new(Expr::Call {
                    recv: Some(Box::new(cap_var())),
                    name: "key?".into(),
                    args: vec![Expr::Symbol(kname.clone())],
                    block: None,
                }),
            );
            let fetched = Expr::Index(Box::new(cap_var()), vec![Expr::Symbol(kname.clone())]);
            let value = Expr::If {
                cond: Box::new(has_key),
                then: vec![fetched.into()],
                elifs: Vec::new(),
                els: Some(vec![default.clone().unwrap_or(Expr::Nil).into()]),
            };
            preludes.push(Expr::Assign(
                Box::new(Expr::Var(VarKind::Local, kname.clone())),
                Box::new(value),
            ));
        }
        if let Some(ks) = kwsplat {
            // rest = __blockkw.is_a?(Hash) ? __blockkw.reject { |k, _| [consumed].include?(k) } : {}
            let reject = Expr::Call {
                recv: Some(Box::new(cap_var())),
                name: "reject".into(),
                args: Vec::new(),
                block: Some(Block {
                    params: vec!["__k".into(), "__v".into()],
                    splat: None,
                    body: vec![Expr::Call {
                        recv: Some(Box::new(Expr::Array(consumed))),
                        name: "include?".into(),
                        args: vec![Expr::Var(VarKind::Local, "__k".into())],
                        block: None,
                    }
                    .into()],
                    arity: None,
                    line: 0,
                }),
            };
            let value = Expr::If {
                cond: Box::new(is_hash(cap_var())),
                then: vec![reject.into()],
                elifs: Vec::new(),
                els: Some(vec![Expr::Hash(Vec::new()).into()]),
            };
            preludes.push(Expr::Assign(
                Box::new(Expr::Var(VarKind::Local, ks)),
                Box::new(value),
            ));
        }
    }

    /// One block/lambda parameter: `name`, `*rest` (the splat collects surplus
    /// positional args), or a `(a, b)` destructuring group. Records the splat
    /// index when it sees `*`; a destructuring group pushes a fresh temp name as
    /// the parameter and appends its unpacking assignment(s) to `preludes`.
    fn block_param(&mut self, acc: &mut ParamAcc) -> Result<(), String> {
        if self.is_op("(") {
            let (temp, assigns) = self.destructure_param()?;
            acc.params.push(temp);
            acc.preludes.extend(assigns);
            acc.arity.req += 1;
            return Ok(());
        }
        let is_splat = if self.eat_op("*") {
            acc.splat = Some(acc.params.len());
            // Anonymous splat `->(*) { }` / `{ |*| }` — no binding name.
            if self.is_op(")")
                || self.is_op("|")
                || self.is_op(",")
                || matches!(self.peek(), Tok::Newline | Tok::Semicolon)
            {
                acc.params.push("*".to_string());
                return Ok(());
            }
            true
        } else {
            false
        };
        // `&block` — a block's own block-param captures the block passed to the
        // block, NOT a positional argument. Binding it as a positional param (after
        // a `*splat`) would make it consume the last positional arg — so
        // `{ |*args, &blk| }` called with one Array arg would splat that array and
        // hand its last element to `blk`, corrupting `*args`. This is exactly how
        // stdlib `DelegateClass`'s `define_method(:x=) { |*a, &b| … }` forwarder
        // collapsed an assigned array to its first element. It is recorded as the
        // block capture instead, bound by the caller (nil when no block is passed),
        // keeping it out of positional binding.
        if self.eat_op("&") {
            // Anonymous `{ |&| }` / `->(&) { }` binds nothing.
            acc.arity.blockparam = Some(if self.param_list_continues() {
                ANON_BLOCK_PARAM.to_string()
            } else {
                self.ident_name()?
            });
            return Ok(());
        }
        // `**rest` — a keyword-splat collector (desugared from the trailing hash).
        if self.eat_op("**") {
            if matches!(self.peek(), Tok::Keyword(k) if k == "nil") {
                self.advance();
                acc.kwsplat = Some(NO_KEYWORDS_PARAM.to_string());
                return Ok(());
            }
            // Anonymous `{ |**| }` collects into a name nothing can read.
            acc.kwsplat = Some(if self.param_list_continues() {
                ANON_KWREST_PARAM.to_string()
            } else {
                self.ident_name()?
            });
            return Ok(());
        }
        // A keyword param label may be a reserved word (`|in: 1|`).
        if matches!(self.peek(), Tok::Keyword(_)) && self.label_colon_ahead() {
            let kname = match self.advance() {
                Tok::Keyword(k) => k,
                _ => unreachable!(),
            };
            self.advance(); // the `:`
            let default = self.block_kw_default()?;
            acc.kwparams.push((kname, default));
            return Ok(());
        }
        let name = self.ident_name()?;
        // `name:` / `name: default` — a keyword block param.
        if self.is_op(":") {
            self.advance(); // the `:`
            let default = self.block_kw_default()?;
            acc.kwparams.push((name, default));
            return Ok(());
        }
        // `name = default` — a block-param default. A block binds a missing
        // positional to nil, so apply the default when the bound value is nil
        // (`name = name.nil? ? default : name`); a passed-nil is treated as unset.
        if self.eat_op("=") {
            // Parse tighter than bitwise `|` (bp 5) so the closing `|` of the
            // block-param list is not swallowed as an operator; a complex default
            // must be parenthesized (`|x = (a || b)|`).
            let default = self.binary(6)?;
            let guard = Expr::If {
                cond: Box::new(Expr::Call {
                    recv: Some(Box::new(Expr::Var(VarKind::Local, name.clone()))),
                    name: "nil?".into(),
                    args: vec![],
                    block: None,
                }),
                then: vec![default.into()],
                elifs: Vec::new(),
                els: Some(vec![Expr::Var(VarKind::Local, name.clone()).into()]),
            };
            acc.preludes.push(Expr::Assign(
                Box::new(Expr::Var(VarKind::Local, name.clone())),
                Box::new(guard),
            ));
            acc.arity.opt += 1;
        } else if !is_splat {
            // A named `*rest` is neither required nor optional — it absorbs the
            // surplus — so only a plain positional name counts as required.
            acc.arity.req += 1;
        }
        acc.params.push(name);
        Ok(())
    }

    /// Whether the token after a `*`/`**`/`&` sigil ends the parameter —
    /// `,`, the closing `|` or `)`, or the line — leaving it anonymous.
    fn param_list_continues(&self) -> bool {
        self.is_op(",")
            || self.is_op("|")
            || self.is_op(")")
            || matches!(self.peek(), Tok::Newline | Tok::Semicolon)
    }

    /// Parse a `(a, b, *rest, (c, d))` destructuring group. Returns a fresh temp
    /// name (the actual parameter, which receives the whole array argument) and
    /// the parallel-assignment statements that unpack it — this level first, then
    /// any nested groups, so temps are always filled before they are read.
    fn destructure_param(&mut self) -> Result<(String, Vec<Expr>), String> {
        self.expect_op("(")?;
        let temp = format!("__destructure_{}", self.tmp);
        self.tmp += 1;
        let mut targets: Vec<Expr> = Vec::new();
        let mut nested: Vec<Expr> = Vec::new();
        loop {
            if self.eat_op("*") {
                targets.push(self.splat_target()?);
            } else if self.is_op("(") {
                let (inner_temp, inner_assigns) = self.destructure_param()?;
                targets.push(Expr::Var(VarKind::Local, inner_temp));
                nested.extend(inner_assigns);
            } else {
                targets.push(Expr::Var(VarKind::Local, self.ident_name()?));
            }
            if !self.eat_op(",") {
                break;
            }
        }
        self.expect_op(")")?;
        let mut out = vec![Expr::MultiAssign {
            targets,
            values: vec![Expr::Var(VarKind::Local, temp.clone())],
        }];
        out.extend(nested);
        Ok((temp, out))
    }

    /// True when the token *after* the current one is a bare label colon `:`
    /// (as in `key: value`), not `::` or an operator symbol.
    fn label_colon_ahead(&self) -> bool {
        matches!(self.toks.get(self.pos + 1).map(|t| &t.kind),
                 Some(Tok::Op(o)) if o == ":")
    }

    /// A `name:` label — an identifier or any reserved word (`class:`, `if:`)
    /// immediately followed by `:`. Ruby allows every keyword as a keyword-arg /
    /// hash-key label, disambiguated from the keyword itself by the trailing `:`.
    /// Returns the label name without consuming tokens; `None` if not at a label.
    fn peek_label(&self) -> Option<String> {
        if !self.label_colon_ahead() {
            return None;
        }
        match self.peek() {
            // A capitalized label (`{ Ruby: 5 }`, `foo(Type: x)`) lexes as a
            // Const but is a symbol-key label, not a constant reference.
            Tok::Ident(s) | Tok::Keyword(s) | Tok::Const(s) => Some(s.clone()),
            _ => None,
        }
    }

    fn ident_name(&mut self) -> Result<String, String> {
        match self.advance() {
            Tok::Ident(s) => Ok(s),
            other => Err(format!(
                "line {}: expected identifier, found '{}'",
                self.line(),
                other
            )),
        }
    }

    fn primary(&mut self) -> Result<Expr, String> {
        match self.peek().clone() {
            Tok::Int(n) => {
                self.advance();
                Ok(Expr::Int(n))
            }
            Tok::Float(x) => {
                self.advance();
                Ok(Expr::Float(x))
            }
            Tok::Str(s, dq) => {
                self.advance();
                let mut parts = if dq {
                    self.interp(&s)?
                } else {
                    vec![StrPart::Lit(s)]
                };
                // Adjacent string literals concatenate at parse time
                // (`"a" "b"` → `"ab"`, including `\`-newline continuation) — a
                // common idiom for long strings (activesupport deprecation text).
                while let Tok::Str(s2, dq2) = self.peek().clone() {
                    self.advance();
                    let more = if dq2 {
                        self.interp(&s2)?
                    } else {
                        vec![StrPart::Lit(s2)]
                    };
                    parts.extend(more);
                }
                Ok(Expr::Str(parts))
            }
            Tok::Regex(pat, flags) => {
                self.advance();
                // The compiler scans a regexp's interpolations itself; only the
                // implicit block parameters they name are recorded here (an
                // unscannable body is reported by the compiler, not twice).
                if pat.contains("#{") {
                    let _ = self.interp(&pat);
                }
                Ok(Expr::Regex(pat, flags))
            }
            Tok::Symbol(s) => {
                self.advance();
                Ok(Expr::Symbol(s))
            }
            Tok::DSymbol(s) => {
                self.advance();
                let parts = self.interp(&s)?;
                Ok(Expr::Call {
                    recv: Some(Box::new(Expr::Str(parts))),
                    name: "to_sym".to_string(),
                    args: vec![],
                    block: None,
                })
            }
            Tok::IVar(s) => {
                self.advance();
                Ok(Expr::Var(VarKind::Instance, s))
            }
            Tok::CVar(s) => {
                self.advance();
                Ok(Expr::Var(VarKind::Class, s))
            }
            Tok::GVar(s) => {
                self.advance();
                Ok(Expr::Var(VarKind::Global, s))
            }
            Tok::Const(s) => {
                self.advance();
                // Const(args) is a call (e.g. Integer(x)); otherwise a const ref.
                if self.is_op("(") {
                    let (args, block) = self.call_tail()?;
                    Ok(Expr::Call {
                        recv: None,
                        name: s,
                        args,
                        block,
                    })
                } else if matches!(
                    s.as_str(),
                    "Array" | "Integer" | "Float" | "String" | "Hash" | "Rational" | "Complex"
                ) && self.cur_space()
                    && self.starts_command_arg()
                    || (self.cur_space() && matches!(self.peek(), Tok::Str(..)))
                {
                    // A capitalized Kernel conversion method called command-style
                    // without parens (`Array options[:x]`, `Integer str`): a call,
                    // not a constant read (rack-protection: `Array options[:except]`).
                    // A String can only follow any other constant as its argument
                    // (mkmf: `MAIN_DOES_NOTHING "t"`).
                    let mut args = Vec::new();
                    let mut amp_block = None;
                    let mut kwargs: Vec<(Expr, Expr)> = Vec::new();
                    let mut kwsplats: Vec<Expr> = Vec::new();
                    self.command_args_no_do(&mut args, &mut amp_block, &mut kwargs, &mut kwsplats)?;
                    Self::push_trailing_kwargs(&mut args, kwargs, kwsplats);
                    let block = self.maybe_block()?.or(amp_block);
                    Ok(Expr::Call {
                        recv: None,
                        name: s,
                        args,
                        block,
                    })
                } else {
                    Ok(Expr::Var(VarKind::Const, s))
                }
            }
            Tok::Op(ref o) if o == "(" => {
                self.advance();
                self.skip_terms();
                // A parenthesized group takes a full statement (so a trailing
                // modifier works: `(expr if cond)`), and may hold a `;`/newline-
                // separated sequence (`(a = 1; b = 2)`) that evaluates to its last
                // expression. A group is a fresh expression context, so one-line
                // pattern matching is re-enabled even inside an argument.
                let saved = self.no_pattern;
                let saved_resc = self.no_rescue_mod;
                self.no_pattern = false;
                self.no_rescue_mod = false;
                let mut stmts: Vec<Stmt> = Vec::new();
                self.bracketed(|p| {
                    while !p.is_op(")") {
                        stmts.push(p.statement()?.into());
                        p.skip_terms();
                    }
                    Ok(())
                })?;
                self.no_pattern = saved;
                self.no_rescue_mod = saved_resc;
                self.expect_op(")")?;
                if stmts.len() == 1 {
                    Ok(stmts.pop().unwrap().expr)
                } else if stmts.is_empty() {
                    Ok(Expr::Nil)
                } else {
                    Ok(Expr::Begin {
                        body: stmts,
                        rescues: Vec::new(),
                        ensure: None,
                    })
                }
            }
            Tok::Op(ref o) if o == "[" => self.array_lit(),
            Tok::Op(ref o) if o == "->" => self.lambda_lit(),
            Tok::Op(ref o) if o == "{" => self.hash_lit(),
            Tok::Op(ref o) if o == "::" => {
                self.advance();
                let s = match self.advance() {
                    Tok::Const(s) => s,
                    other => {
                        return Err(format!(
                            "line {}: expected constant, found '{}'",
                            self.line(),
                            other
                        ))
                    }
                };
                // A leading `::` forces top-level scope resolution — mark it so the
                // compiler ignores the lexical nesting (`::Logger` inside a class
                // also named `Logger` must be the top-level one).
                Ok(Expr::Var(VarKind::Const, format!("::{s}")))
            }
            Tok::Keyword(k) => self.keyword_primary(&k),
            Tok::Ident(name) => {
                self.advance();
                self.ident_primary(name)
            }
            other => Err(format!("line {}: unexpected '{}'", self.line(), other)),
        }
    }

    /// A bare identifier: a local var read, a paren call, or a command
    /// (paren-less) call.
    fn ident_primary(&mut self, name: String) -> Result<Expr, String> {
        // `defined?(expr)` / `defined? expr` — describe the operand without
        // evaluating it. Parenthesized form takes any expression; the bare form
        // takes a single postfix operand (`defined? @x`, `defined? Foo.bar`).
        if name == "defined?" {
            let operand = if self.is_op("(") {
                self.advance();
                let e = self.expr()?;
                self.expect_op(")")?;
                e
            } else {
                self.postfix()?
            };
            return Ok(Expr::Defined(Box::new(operand)));
        }
        // `foo(x)` — no space before `(` — is a parenthesized call.
        if self.is_op("(") && !self.cur_space() {
            let (args, block) = self.call_tail()?;
            return Ok(Expr::Call {
                recv: None,
                name,
                args,
                block,
            });
        }
        // command call: a space, then a token that starts an argument
        // (`puts x`, `puts (a).b`, `greet name: "x"`).
        if self.cur_space() && self.starts_command_arg() {
            let mut args = Vec::new();
            let mut amp_block = None;
            let mut kwargs: Vec<(Expr, Expr)> = Vec::new();
            let mut kwsplats: Vec<Expr> = Vec::new();
            self.command_args_no_do(&mut args, &mut amp_block, &mut kwargs, &mut kwsplats)?;
            Self::push_trailing_kwargs(&mut args, kwargs, kwsplats);
            let block = self.maybe_block()?.or(amp_block);
            return Ok(Expr::Call {
                recv: None,
                name,
                args,
                block,
            });
        }
        // a trailing block with no args (`foo { ... }` / `foo do ... end`)
        if self.is_op("{") || self.is_kw("do") {
            let block = self.maybe_block()?;
            return Ok(Expr::Call {
                recv: None,
                name,
                args: vec![],
                block,
            });
        }
        // A bare `_1`..`_9` in a block with no explicit params is an implicit
        // numbered parameter — record the highest one seen so the block
        // synthesizes params `_1.._max` when it closes.
        // A bare `it` in a block with no explicit params is the implicit single
        // parameter (Ruby 3.4+). Recorded here; the block synthesizes `__it__`
        // when it closes.
        if name == "it" {
            if let Some(top) = self.it_stack.last_mut() {
                *top = true;
            }
        }
        if let Some(top) = self.nparam_stack.last_mut() {
            if let Some(rest) = name.strip_prefix('_') {
                if rest.len() == 1 {
                    if let Some(d) = rest.chars().next().and_then(|c| c.to_digit(10)) {
                        if (1..=9).contains(&d) {
                            *top = (*top).max(d);
                        }
                    }
                }
            }
        }
        Ok(Expr::Var(VarKind::Local, name))
    }

    /// Does the current token unambiguously start a command-call argument?
    /// Conservative: literals, strings, symbols, sigil vars, `[`, constants, and
    /// the keywords nil/true/false. Excludes operators (so `x - 1` stays binary).
    fn starts_command_arg(&self) -> bool {
        match self.peek() {
            Tok::Int(_)
            | Tok::Float(_)
            | Tok::Str(_, _)
            | Tok::Regex(_, _)
            | Tok::Symbol(_)
            | Tok::DSymbol(_)
            | Tok::IVar(_)
            | Tok::CVar(_)
            | Tok::GVar(_)
            | Tok::Const(_)
            | Tok::Ident(_) => true,
            Tok::Keyword(k) => {
                // `def`/`defined?` are expressions (a `def` returns the method
                // name symbol), so they can be a command argument:
                // `silence_redefinition_of_method def name; … end` — a pattern
                // activesupport/Rails use pervasively. (`if`/`unless`/`while`/
                // `until` are excluded: after a command they read as modifiers.)
                // `yield` is an expression and is never a modifier or a binary
                // operator, so `p yield` / `puts yield` is unambiguously a
                // command call on its value. Without it the argument was dropped
                // and the call printed nothing at all.
                // `case`/`begin` blocks and `super` are values too, never
                // modifiers: MRI parses `puts case x when 1 then "a" end`,
                // `p begin 1 end` and `p super` as one-argument commands, where
                // they used to be a syntax error (case/begin) or a dropped
                // argument that printed nothing (super).
                matches!(
                    k.as_str(),
                    "nil"
                        | "true"
                        | "false"
                        | "self"
                        | "not"
                        | "def"
                        | "defined?"
                        | "yield"
                        | "case"
                        | "begin"
                        | "super"
                )
            }
            // A tight unary sign (`puts -7` — space before `-`, none after) is a
            // command argument; a spaced `x - 7` stays a binary operator (the
            // caller only reaches here when a space already precedes the token).
            Tok::Op(o) if o == "-" || o == "+" => {
                !self.toks.get(self.pos + 1).map(|t| t.space).unwrap_or(true)
            }
            // A tight `*args` / `**opts` / `&blk` (space before, none after) is a
            // splat/block-pass command argument, not a binary operator.
            Tok::Op(o) if o == "*" || o == "**" || o == "&" => {
                !self.toks.get(self.pos + 1).map(|t| t.space).unwrap_or(true)
            }
            // A lambda literal (`p ->(x){ x }`), an array/paren group, a
            // top-level constant (`foo ::Bar`), or a unary `!expr`/`~expr`
            // (`link_to_if !condition, …, &block`) all begin a command argument.
            // `!`/`~` are only unary, so they unambiguously start an argument.
            Tok::Op(o) => o == "[" || o == "(" || o == "->" || o == "::" || o == "!" || o == "~",
            _ => false,
        }
    }

    fn keyword_primary(&mut self, k: &str) -> Result<Expr, String> {
        match k {
            "nil" => {
                self.advance();
                Ok(Expr::Nil)
            }
            "true" => {
                self.advance();
                Ok(Expr::True)
            }
            "false" => {
                self.advance();
                Ok(Expr::False)
            }
            "self" => {
                self.advance();
                Ok(Expr::SelfExpr)
            }
            "if" => self.if_expr(false),
            "unless" => self.if_expr(true),
            "while" => self.while_expr(false),
            "until" => self.while_expr(true),
            "for" => self.for_expr(),
            "case" => self.case_expr(),
            "def" => self.def_expr(),
            "class" => self.class_expr(),
            "module" => self.module_expr(),
            "alias" => self.alias_expr(),
            "undef" => self.undef_expr(),
            "return" => {
                self.advance();
                Ok(Expr::Return(self.opt_value()?))
            }
            "break" => {
                self.advance();
                Ok(Expr::Break(self.opt_value()?))
            }
            "next" => {
                self.advance();
                Ok(Expr::Next(self.opt_value()?))
            }
            "retry" => {
                self.advance();
                Ok(Expr::Retry)
            }
            "redo" => {
                self.advance();
                Ok(Expr::Redo)
            }
            "yield" => {
                self.advance();
                let (args, _) = if self.is_op("(") && !self.cur_space() {
                    self.call_tail()?
                } else if self.cur_space() && self.starts_command_arg() {
                    (self.bare_args()?, None)
                } else {
                    (vec![], None)
                };
                Ok(Expr::Yield(args))
            }
            "super" => {
                self.advance();
                // `super` (no parens) forwards the current args; `super(...)` /
                // `super a, b` passes explicit args. A trailing `{ }` / `do…end`
                // block passes a new block (`super { … }` — not forwarded).
                let is_block_next = self.is_op("{") || self.is_kw("do");
                let (args, block) = if self.is_op("(") {
                    let (args, blk) = self.call_tail()?;
                    (Some(args), blk)
                } else if self.cur_space() && !is_block_next && self.starts_command_arg() {
                    // Command-style `super a, b, *rest, k: v, &blk` — parse via the
                    // full arg parser so splats, keyword args, and a `&block` pass
                    // are handled (concurrent-ruby: `super a, b, args, &task`).
                    let mut args = Vec::new();
                    let mut amp_block = None;
                    let mut kwargs: Vec<(Expr, Expr)> = Vec::new();
                    let mut kwsplats: Vec<Expr> = Vec::new();
                    self.arg_or_amp(&mut args, &mut amp_block, &mut kwargs, &mut kwsplats)?;
                    while self.eat_op(",") {
                        self.arg_or_amp(&mut args, &mut amp_block, &mut kwargs, &mut kwsplats)?;
                    }
                    Self::push_trailing_kwargs(&mut args, kwargs, kwsplats);
                    let block = self.maybe_block()?.or(amp_block);
                    (Some(args), block)
                } else {
                    (None, self.maybe_block()?)
                };
                Ok(Expr::Super { args, block })
            }
            "begin" => {
                self.advance();
                let body = self.body_until(&["rescue", "else", "ensure", "end"])?;
                let (rescues, els, ensure) = self.rescue_tail()?;
                self.expect_kw("end")?;
                Ok(self.begin_expr(body, rescues, els, ensure))
            }
            other => Err(format!(
                "line {}: unexpected keyword '{}'",
                self.line(),
                other
            )),
        }
    }

    fn opt_value(&mut self) -> Result<Option<Box<Expr>>, String> {
        if self.arg_list_ends()
            || self.is_op(":")
            || self.is_kw("if")
            || self.is_kw("unless")
            || self.is_kw("while")
            || self.is_kw("until")
        {
            Ok(None)
        } else {
            // `return a, b, c` / `break x, y` / `return *list` yields an Array
            // of the values; `return k: v` a Hash.
            let mut items = self.bare_args()?;
            Ok(Some(Box::new(match items.pop() {
                Some(Expr::KwArgs(h)) if items.is_empty() => *h,
                Some(only) if items.is_empty() && !matches!(only, Expr::Splat(_)) => only,
                Some(Expr::KwArgs(h)) => {
                    items.push(*h);
                    Expr::Array(items)
                }
                last => {
                    items.extend(last);
                    Expr::Array(items)
                }
            })))
        }
    }

    /// The unparenthesized argument list of `yield` / `return` / `break` /
    /// `next`, keyword arguments collected last.
    fn bare_args(&mut self) -> Result<Vec<Expr>, String> {
        let (mut args, mut amp) = (Vec::new(), None);
        let (mut kwargs, mut kwsplats) = (Vec::new(), Vec::new());
        self.arg_or_amp(&mut args, &mut amp, &mut kwargs, &mut kwsplats)?;
        while self.eat_op(",") {
            self.arg_or_amp(&mut args, &mut amp, &mut kwargs, &mut kwsplats)?;
        }
        Self::push_trailing_kwargs(&mut args, kwargs, kwsplats);
        Ok(args)
    }

    fn if_expr(&mut self, negate: bool) -> Result<Expr, String> {
        self.advance(); // if/unless
        let mut cond = self.expr()?;
        if negate {
            cond = Expr::Unary(UnOp::Not, Box::new(cond));
        }
        self.eat_then();
        self.eat_op(":");
        let then = self.body_until(&["elsif", "else", "end"])?;
        let mut elifs = Vec::new();
        while self.eat_kw("elsif") {
            let c = self.expr()?;
            self.eat_then();
            let b = self.body_until(&["elsif", "else", "end"])?;
            elifs.push((c, b));
        }
        let els = if self.eat_kw("else") {
            Some(self.body_until(&["end"])?)
        } else {
            None
        };
        self.expect_kw("end")?;
        Ok(Expr::If {
            cond: Box::new(cond),
            then,
            elifs,
            els,
        })
    }

    /// Parse an expression that is a loop/case condition: a trailing `do` binds
    /// to the enclosing keyword, so suppress do-block grabbing for this expr only.
    fn cond_expr(&mut self) -> Result<Expr, String> {
        let saved = self.no_do_block;
        self.no_do_block = true;
        let e = self.expr();
        self.no_do_block = saved;
        e
    }

    fn while_expr(&mut self, negate: bool) -> Result<Expr, String> {
        self.advance();
        let mut cond = self.cond_expr()?;
        if negate {
            cond = Expr::Unary(UnOp::Not, Box::new(cond));
        }
        self.eat_kw("do");
        let body = self.body_until(&["end"])?;
        self.expect_kw("end")?;
        Ok(Expr::While {
            cond: Box::new(cond),
            body,
        })
    }

    fn for_expr(&mut self) -> Result<Expr, String> {
        self.advance();
        let mut targets = vec![self.masgn_target()?];
        while self.eat_op(",") {
            targets.push(self.masgn_target()?);
        }
        self.expect_kw("in")?;
        let iter = self.cond_expr()?;
        self.eat_kw("do");
        let mut body = self.body_until(&["end"])?;
        self.expect_kw("end")?;
        // `for k, v in pairs` iterates one element at a time and destructures it
        // into the listed names, which — like a single loop variable — live in
        // the enclosing scope. Bind the element to a hidden name and prepend the
        // parallel assignment; `for`'s body-local pre-declaration then covers
        // `k`/`v` the same way it covers any other body local.
        let var = match targets.as_slice() {
            [Expr::Var(VarKind::Local, name)] => name.clone(),
            _ => {
                self.tmp += 1;
                let hidden = format!("__forelem{}__", self.tmp);
                let elem = Expr::Var(VarKind::Local, hidden.clone());
                // `for @x in …` assigns the element whole; several targets
                // destructure it.
                let bind = if targets.len() == 1 && !matches!(targets[0], Expr::Array(_)) {
                    Expr::Assign(Box::new(targets.remove(0)), Box::new(elem))
                } else {
                    Expr::MultiAssign {
                        targets,
                        values: vec![elem],
                    }
                };
                body.insert(0, Stmt::from(bind));
                hidden
            }
        };
        Ok(Expr::For {
            var,
            iter: Box::new(iter),
            body,
        })
    }

    fn case_expr(&mut self) -> Result<Expr, String> {
        self.advance();
        // Subject-less `case` (`case; when cond1; …; when cond2; …; end`) is a
        // multi-way `if`: each `when` condition is tested for truthiness, not
        // `subject === label`. A terminator or `when` right after `case` means no
        // subject; desugar the whole thing to an if/elsif chain.
        if matches!(self.peek(), Tok::Newline | Tok::Semicolon) || self.is_kw("when") {
            self.skip_terms();
            return self.case_when_as_if();
        }
        let subject = self.expr()?;
        self.skip_terms();
        // `case/in` (pattern matching) is chosen by the first clause keyword.
        if self.is_kw("in") {
            return self.case_in(subject);
        }
        let mut whens = Vec::new();
        while self.eat_kw("when") {
            let mut labels = vec![self.when_label()?];
            while self.eat_op(",") {
                labels.push(self.when_label()?);
            }
            self.eat_then();
            let body = self.body_until(&["when", "else", "end"])?;
            whens.push((labels, body));
        }
        let els = if self.eat_kw("else") {
            Some(self.body_until(&["end"])?)
        } else {
            None
        };
        self.expect_kw("end")?;
        Ok(Expr::Case {
            subject: Box::new(subject),
            whens,
            els,
        })
    }

    /// A single `when` label. A leading `*` splats an array of candidates
    /// (`when *close`): each element is tested with `===` against the subject.
    fn when_label(&mut self) -> Result<Expr, String> {
        if self.eat_op("*") {
            return Ok(Expr::Splat(Box::new(self.expr()?)));
        }
        self.expr()
    }

    /// Subject-less `case` → an `if`/`elsif` chain. Each `when a, b` clause tests
    /// `a || b` for truthiness; the optional `else` is the final branch.
    fn case_when_as_if(&mut self) -> Result<Expr, String> {
        let mut clauses: Vec<(Expr, Vec<Stmt>)> = Vec::new();
        while self.eat_kw("when") {
            let mut cond = self.expr()?;
            while self.eat_op(",") {
                cond = Expr::Binary(BinOp::Or, Box::new(cond), Box::new(self.expr()?));
            }
            self.eat_then();
            let body = self.body_until(&["when", "else", "end"])?;
            clauses.push((cond, body));
        }
        let els = if self.eat_kw("else") {
            Some(self.body_until(&["end"])?)
        } else {
            None
        };
        self.expect_kw("end")?;
        if clauses.is_empty() {
            // `case; else …; end` with no `when` — just the else body (or nil).
            let then = els.unwrap_or_else(|| vec![Expr::Nil.into()]);
            return Ok(Expr::If {
                cond: Box::new(Expr::True),
                then,
                elifs: Vec::new(),
                els: None,
            });
        }
        let (cond, then) = clauses.remove(0);
        Ok(Expr::If {
            cond: Box::new(cond),
            then,
            elifs: clauses,
            els,
        })
    }

    /// `case subj; in pattern [if/unless guard]; body; … [else …] end`.
    fn case_in(&mut self, subject: Expr) -> Result<Expr, String> {
        let mut clauses = Vec::new();
        while self.eat_kw("in") {
            let pattern = self.parse_top_pattern()?;
            let guard = if self.eat_kw("if") {
                Some(self.expr()?)
            } else if self.eat_kw("unless") {
                Some(Expr::Unary(UnOp::Not, Box::new(self.expr()?)))
            } else {
                None
            };
            self.eat_then();
            let body = self.body_until(&["in", "else", "end"])?;
            clauses.push(InClause {
                pattern,
                guard,
                body,
            });
        }
        let els = if self.eat_kw("else") {
            Some(self.body_until(&["end"])?)
        } else {
            None
        };
        self.expect_kw("end")?;
        Ok(Expr::CaseIn {
            subject: Box::new(subject),
            clauses,
            els,
        })
    }

    /// `alias new_name old_name` — desugars to `alias_method(:new, :old)`.
    fn alias_expr(&mut self) -> Result<Expr, String> {
        self.advance(); // alias
                        // `alias $new $old` — both names share one global variable.
        if let Tok::GVar(new) = self.peek().clone() {
            self.advance();
            let old = match self.advance() {
                Tok::GVar(old) => old,
                other => {
                    return Err(format!(
                        "line {}: bad global alias target '{other}'",
                        self.line()
                    ))
                }
            };
            return Ok(Expr::Call {
                recv: None,
                name: ALIAS_GVAR.to_string(),
                args: vec![Expr::Symbol(new), Expr::Symbol(old)],
                block: None,
            });
        }
        let new_name = self.alias_name()?;
        let old_name = self.alias_name()?;
        Ok(Expr::Call {
            recv: None,
            name: "alias_method".to_string(),
            args: vec![Expr::Symbol(new_name), Expr::Symbol(old_name)],
            block: None,
        })
    }

    /// `undef a, :b, ==` — desugars to `undef_method(:a, :b, :==)`.
    fn undef_expr(&mut self) -> Result<Expr, String> {
        self.advance(); // undef
        let mut args = vec![Expr::Symbol(self.alias_name()?)];
        while self.eat_op(",") {
            args.push(Expr::Symbol(self.alias_name()?));
        }
        Ok(Expr::Call {
            recv: None,
            name: "undef_method".to_string(),
            args,
            block: None,
        })
    }

    /// A method name in an `alias` clause: a bareword, a `:symbol`, or an operator.
    fn alias_name(&mut self) -> Result<String, String> {
        match self.advance() {
            Tok::Ident(s) | Tok::Const(s) => {
                // A setter name (`foo=`): a glued `=` is part of the method name.
                if self.is_op("=") && !self.cur_space() {
                    self.advance();
                    Ok(format!("{s}="))
                } else {
                    Ok(s)
                }
            }
            Tok::Symbol(s) => Ok(s),
            // A keyword-named method (`alias increment next`, `def next`).
            Tok::Keyword(k) => Ok(k),
            // `[]` / `[]=` operator method names (`alias store []=`).
            Tok::Op(o) if o == "[" => {
                self.expect_op("]")?;
                if self.eat_op("=") {
                    Ok("[]=".to_string())
                } else {
                    Ok("[]".to_string())
                }
            }
            Tok::Op(o) => Ok(o),
            other => Err(format!("line {}: bad alias name '{other}'", self.line())),
        }
    }

    /// A pattern where the brackets of an array or hash pattern may be left out
    /// (`in Integer, x`, `in a, *rest`, `in name:, age: Integer`).
    fn parse_top_pattern(&mut self) -> Result<Pattern, String> {
        if self.starts_hash_pattern() {
            let (pairs, rest) = self.parse_hash_pattern("")?;
            return Ok(Pattern::Hash(pairs, rest));
        }
        let first = self.parse_pattern()?;
        if !self.is_op(",") && !matches!(first, Pattern::Splat(_)) {
            return Ok(first);
        }
        let mut elems = vec![first];
        while self.eat_op(",") {
            // `in a,` matches any longer array too: `in a, *`.
            if self.pattern_ends("") {
                elems.push(Pattern::Splat(None));
                break;
            }
            elems.push(self.parse_pattern()?);
        }
        Ok(Pattern::Array(elems))
    }

    /// Whether a hash pattern's first key (`key:`, `"key":`, `**rest`) is next.
    fn starts_hash_pattern(&self) -> bool {
        self.peek_label().is_some()
            || self.is_op("**")
            || (matches!(self.peek(), Tok::Str(..)) && self.label_colon_ahead())
    }

    /// Whether the pattern list delimited by `close` — `""` when it has no
    /// brackets — ends here.
    fn pattern_ends(&self, close: &str) -> bool {
        if close.is_empty() {
            self.arg_list_ends() || self.is_kw("if") || self.is_kw("unless")
        } else {
            self.is_op(close)
        }
    }

    /// A full pattern: alternatives joined by `|`, with an optional `=> name`
    /// binding of the whole match.
    fn parse_pattern(&mut self) -> Result<Pattern, String> {
        // Alternation binds tighter than a trailing `=> name`, so `A | B => n`
        // captures the whole alternative. A branch may not itself contain a
        // binding (MRI: "variable capture in alternative pattern").
        let mut alts = vec![self.parse_pattern_primary()?];
        while self.eat_op("|") {
            alts.push(self.parse_pattern_primary()?);
        }
        let mut p = if alts.len() == 1 {
            alts.pop().unwrap()
        } else {
            if alts.iter().any(Self::pattern_captures) {
                return Err(format!(
                    "line {}: variable capture in alternative pattern",
                    self.line()
                ));
            }
            Pattern::Or(alts)
        };
        // A trailing `=> name` (chainable) binds the whole pattern.
        while self.eat_op("=>") {
            p = Pattern::As(Box::new(p), self.ident_name()?);
        }
        Ok(p)
    }

    /// Whether a pattern binds any variable — used to reject captures inside an
    /// alternation branch, which MRI forbids.
    fn pattern_captures(p: &Pattern) -> bool {
        match p {
            Pattern::Bind(n) => n != "_",
            Pattern::As(..) | Pattern::Splat(Some(_)) => true,
            Pattern::Splat(None) | Pattern::Value(_) | Pattern::Pin(_) => false,
            Pattern::Const(_, None) => false,
            Pattern::Const(_, Some(inner)) => Self::pattern_captures(inner),
            Pattern::Array(elems) | Pattern::Or(elems) => elems.iter().any(Self::pattern_captures),
            Pattern::Hash(pairs, rest) => {
                matches!(rest, HashRest::Splat(Some(_)))
                    || pairs.iter().any(|(_, sub)| match sub {
                        None => true,
                        Some(p) => Self::pattern_captures(p),
                    })
            }
        }
    }

    fn parse_pattern_primary(&mut self) -> Result<Pattern, String> {
        match self.peek().clone() {
            Tok::Op(o) if o == "[" => {
                self.advance();
                let elems = self.parse_array_pattern("]")?;
                self.expect_op("]")?;
                Ok(Pattern::Array(elems))
            }
            Tok::Op(o) if o == "{" => {
                self.advance();
                let (pairs, rest) = self.parse_hash_pattern("}")?;
                self.expect_op("}")?;
                Ok(Pattern::Hash(pairs, rest))
            }
            Tok::Op(o) if o == "^" => {
                self.advance();
                Ok(Pattern::Pin(self.primary()?))
            }
            Tok::Op(o) if o == "*" => {
                self.advance();
                let name = match self.peek().clone() {
                    Tok::Ident(n) => {
                        self.advance();
                        Some(n)
                    }
                    _ => None,
                };
                Ok(Pattern::Splat(name))
            }
            Tok::Op(o) if o == "(" => {
                self.advance();
                self.skip_nl();
                let p = self.parse_pattern()?;
                self.skip_nl();
                self.expect_op(")")?;
                Ok(p)
            }
            Tok::Const(_) | Tok::Op(_) if self.is_const_start() => {
                let at = self.pos;
                let name = self.const_path("constant")?;
                // `in MIN..MAX` is a range between constants.
                if self.is_op("..") || self.is_op("...") {
                    self.pos = at;
                    return Ok(Pattern::Value(self.pattern_value()?));
                }
                // `Const[...]` / `Const(...)` deconstruction: an array pattern,
                // or a hash pattern when it opens with a `key:` label or `**`
                // (`in Point(x:, y: 2)`).
                let close = if self.eat_op("[") {
                    "]"
                } else if self.eat_op("(") {
                    ")"
                } else {
                    return Ok(Pattern::Const(name, None));
                };
                self.skip_terms();
                let inner = if self.starts_hash_pattern() {
                    let (pairs, rest) = self.parse_hash_pattern(close)?;
                    Pattern::Hash(pairs, rest)
                } else {
                    Pattern::Array(self.parse_array_pattern(close)?)
                };
                self.expect_op(close)?;
                Ok(Pattern::Const(name, Some(Box::new(inner))))
            }
            Tok::Ident(n) => {
                self.advance();
                Ok(Pattern::Bind(n))
            }
            // Everything else is a literal / range value matched with `===`.
            _ => Ok(Pattern::Value(self.pattern_value()?)),
        }
    }

    /// Comma-separated patterns until `close`.
    fn parse_array_pattern(&mut self, close: &str) -> Result<Vec<Pattern>, String> {
        let mut elems = Vec::new();
        self.skip_terms();
        if !self.is_op(close) {
            elems.push(self.parse_pattern()?);
            while self.eat_op(",") {
                self.skip_terms();
                // `[a,]` matches any longer array too: `[a, *]`.
                if self.is_op(close) {
                    elems.push(Pattern::Splat(None));
                    break;
                }
                elems.push(self.parse_pattern()?);
            }
        }
        self.skip_terms();
        Ok(elems)
    }

    /// `key:`, `key: subpattern`, and a trailing `**rest`/`**nil`, until
    /// `close` (`}`, or the `)`/`]` of a `Const(...)` deconstruction).
    #[allow(clippy::type_complexity)]
    fn parse_hash_pattern(
        &mut self,
        close: &str,
    ) -> Result<(Vec<(String, Option<Pattern>)>, HashRest), String> {
        let mut pairs = Vec::new();
        let mut rest = HashRest::None;
        if !close.is_empty() {
            self.skip_terms();
        }
        while !self.pattern_ends(close) {
            if self.eat_op("**") {
                // `**nil` forbids other keys; `**` / `**name` allows them.
                if self.is_kw("nil") {
                    self.advance();
                    rest = HashRest::Nil;
                } else if let Tok::Ident(n) = self.peek().clone() {
                    self.advance();
                    rest = HashRest::Splat(Some(n));
                } else {
                    rest = HashRest::Splat(None);
                }
            } else {
                let key = match self.advance() {
                    Tok::Ident(k) | Tok::Const(k) | Tok::Keyword(k) => k,
                    Tok::Symbol(k) | Tok::Str(k, _) => k,
                    other => {
                        return Err(format!(
                            "line {}: bad hash pattern key '{other}'",
                            self.line()
                        ))
                    }
                };
                self.expect_op(":")?;
                // `key:` shorthand binds `key`; otherwise a subpattern follows.
                let sub = if self.is_op(",")
                    || self.pattern_ends(close)
                    || matches!(self.peek(), Tok::Newline)
                {
                    None
                } else {
                    Some(self.parse_pattern()?)
                };
                pairs.push((key, sub));
            }
            if !close.is_empty() {
                self.skip_terms();
            }
            if !self.eat_op(",") {
                break;
            }
            self.skip_nl();
        }
        Ok((pairs, rest))
    }

    /// Whether a constant path (`A`, `A::B`, `::A`) is next.
    fn is_const_start(&self) -> bool {
        matches!(self.peek(), Tok::Const(_)) || self.is_op("::")
    }

    fn class_expr(&mut self) -> Result<Expr, String> {
        self.advance(); // class
                        // `class << self … end` / `class << obj … end` — a singleton-class body
                        // (`<<` lexes as the left-shift op here: the char after it is a space,
                        // not a heredoc marker). `self` yields `recv == None`; any other receiver
                        // (an identifier or constant) is captured for runtime singleton defs.
        if self.is_op("<<") {
            self.advance(); // <<
            let recv = if self.is_kw("self") {
                self.advance();
                None
            } else {
                Some(Box::new(self.expr()?))
            };
            let body = self.body_until(&["end"])?;
            self.expect_kw("end")?;
            return Ok(Expr::SingletonClass { recv, body });
        }
        // The class name may be a `::`-qualified constant path (the compact
        // form `class A::B::C`). `const_path` joins the segments into
        // `"A::B::C"`; the compiler stores the class under that qualified key.
        let name = self.const_path("class name")?;
        // The superclass may be a plain constant path (`class D < Foo::Base`) or a
        // full expression (`class C < Struct.new(:a, :b)`); parse it as a postfix
        // expression and discriminate by whether it is a pure constant reference.
        let superclass_expr = if self.eat_op("<") {
            Some(self.postfix()?)
        } else {
            None
        };
        let body = self.body_until(&["end"])?;
        self.expect_kw("end")?;
        match superclass_expr {
            None => Ok(Expr::Class {
                name,
                superclass: None,
                body,
            }),
            Some(e) => match Self::const_ref_path(&e) {
                // A constant-path superclass: the ordinary named-superclass form.
                Some(sup) => Ok(Expr::Class {
                    name,
                    superclass: Some(sup),
                    body,
                }),
                // An expression superclass. A constructor call (`Struct.new(...)`,
                // `Data.define(...)`, `Class.new(Base)`) takes the class body as its
                // own definition block. Any other expression (`Migration[8.1]`,
                // `some_method`) yields an EXISTING class to subclass, so wrap it in
                // `Class.new(<expr>) do BODY end` — otherwise the body would be lost.
                None => {
                    let is_ctor = matches!(
                        &e,
                        Expr::Call { name: cn, .. } if cn == "new" || cn == "define"
                    );
                    let block = Block {
                        params: Vec::new(),
                        splat: None,
                        body,
                        arity: None,
                        line: 0,
                    };
                    let call = match e {
                        Expr::Call {
                            recv,
                            name: cn,
                            args,
                            ..
                        } if is_ctor => Expr::Call {
                            recv,
                            name: cn,
                            args,
                            block: Some(block),
                        },
                        other => Expr::Call {
                            recv: Some(Box::new(Expr::Var(VarKind::Const, "Class".into()))),
                            name: "new".into(),
                            args: vec![other],
                            block: Some(block),
                        },
                    };
                    Ok(Expr::Assign(
                        Box::new(Expr::Var(VarKind::Const, name)),
                        Box::new(call),
                    ))
                }
            },
        }
    }

    /// The written constant path of `e` if it is a pure constant reference
    /// (`Foo`, `A::B::C`), else `None` — used to tell a named superclass apart
    /// from an expression superclass.
    fn const_ref_path(e: &Expr) -> Option<String> {
        match e {
            // Strip a leading `::` marker (top-level scope): rubylang's constants
            // are effectively flat, so `::StandardError` is just `StandardError`.
            Expr::Var(VarKind::Const, name) => {
                Some(name.strip_prefix("::").unwrap_or(name).to_string())
            }
            Expr::Call {
                recv: Some(r),
                name,
                args,
                block: None,
            } if args.is_empty() && name.chars().next().is_some_and(|c| c.is_uppercase()) => {
                Some(format!("{}::{}", Self::const_ref_path(r)?, name))
            }
            _ => None,
        }
    }

    fn module_expr(&mut self) -> Result<Expr, String> {
        self.advance(); // module
                        // Like a class name, a module name may be a `::`-qualified path
                        // (`module A::B`); the compiler stores it under the qualified key.
        let name = self.const_path("module name")?;
        let body = self.body_until(&["end"])?;
        self.expect_kw("end")?;
        Ok(Expr::Module { name, body })
    }

    /// Parse a `::`-qualified constant path (`A`, `A::B`, `A::B::C`) and return
    /// it joined with `::`. Used for class/module names and superclasses, where
    /// the whole path names one entity rather than a runtime const lookup.
    fn const_path(&mut self, what: &str) -> Result<String, String> {
        // A leading `::` is top-level scope resolution (`::Hash`); rubylang's
        // constants are effectively top-level, so consume it and use the name.
        self.eat_op("::");
        let mut path = match self.advance() {
            Tok::Const(s) => s,
            other => {
                return Err(format!(
                    "line {}: expected {what}, found '{}'",
                    self.line(),
                    other
                ))
            }
        };
        while self.is_op("::") {
            self.advance(); // ::
            match self.advance() {
                Tok::Const(s) => {
                    path.push_str("::");
                    path.push_str(&s);
                }
                other => {
                    return Err(format!(
                        "line {}: expected {what} segment after '::', found '{}'",
                        self.line(),
                        other
                    ))
                }
            }
        }
        Ok(path)
    }

    /// Parse the `rescue …` clauses and optional `ensure …` after a body.
    #[allow(clippy::type_complexity)]
    fn rescue_tail(
        &mut self,
    ) -> Result<(Vec<Rescue>, Option<Vec<Stmt>>, Option<Vec<Stmt>>), String> {
        let mut rescues = Vec::new();
        while self.eat_kw("rescue") {
            let mut classes = Vec::new();
            // The entries evaluated at match time: `*error_classes`, and any
            // that is not a plain constant (`rescue klass`, `rescue errors[:x]`).
            let mut runtime = Vec::new();
            // optional list of exception class names, each possibly namespaced
            // (`rescue Foo::Bar => e`) or top-level-scoped (`rescue ::NameError`)
            // — stored under its qualified name.
            while !self.is_op("=>")
                && !self.is_kw("then")
                && !matches!(self.peek(), Tok::Newline | Tok::Semicolon)
            {
                if self.eat_op("*") {
                    runtime.push(Expr::Splat(Box::new(self.ternary()?)));
                } else {
                    let e = self.ternary()?;
                    match Self::const_ref_path(&e) {
                        Some(path) => classes.push(path),
                        None => runtime.push(e),
                    }
                }
                if !self.eat_op(",") {
                    break;
                }
            }
            let splat = (!runtime.is_empty()).then_some(Expr::Array(runtime));
            // `=> target` is an ASSIGNMENT of the exception being handled (`$!`)
            // to any assignable: a variable of the ENCLOSING scope (a local
            // survives the `begin`), an attribute or an element.
            let target = if self.eat_op("=>") {
                Some(self.postfix()?)
            } else {
                None
            };
            self.eat_then();
            let mut body = self.body_until(&["rescue", "else", "ensure", "end"])?;
            if let Some(t) = target {
                let bang = Expr::Var(VarKind::Global, "!".into());
                body.insert(0, Stmt::from(Expr::Assign(Box::new(t), Box::new(bang))));
            }
            rescues.push(Rescue {
                classes,
                splat,
                body,
            });
        }
        // `else` (after all rescues, before ensure) runs when the body raised no
        // exception. Returned to the caller, which appends it to the begin body.
        if rescues.is_empty() && self.is_kw("else") {
            return Err(format!(
                "line {}: else without rescue is useless",
                self.line()
            ));
        }
        let els = if self.eat_kw("else") {
            Some(self.body_until(&["ensure", "end"])?)
        } else {
            None
        };
        let ensure = if self.eat_kw("ensure") {
            Some(self.body_until(&["end"])?)
        } else {
            None
        };
        Ok((rescues, els, ensure))
    }

    fn def_expr(&mut self) -> Result<Expr, String> {
        self.advance();
        // A receiver-qualified def: `def self.name` (class method), or
        // `def obj.name` / `def Klass.name` (a singleton method on that object /
        // class). Recognized when the token after the receiver is a `.`.
        let dot_next = self
            .toks
            .get(self.pos + 1)
            .is_some_and(|t| matches!(&t.kind, Tok::Op(o) if o == "." || o == "::"));
        let mut singleton = false;
        let mut singleton_recv: Option<Box<Expr>> = None;
        // `def (expr).name` — a singleton method on the value of any expression.
        if self.is_op("(") {
            self.advance();
            self.skip_nl();
            let recv = self.expr()?;
            self.skip_nl();
            self.expect_op(")")?;
            if !self.eat_op("::") {
                self.expect_op(".")?;
            }
            singleton_recv = Some(Box::new(recv));
        } else if dot_next {
            match self.peek().clone() {
                Tok::Keyword(k) if k == "self" => {
                    self.advance(); // self
                    self.advance(); // .
                    singleton = true;
                }
                Tok::Ident(s) => {
                    self.advance(); // receiver identifier
                    self.advance(); // .
                    singleton_recv = Some(Box::new(Expr::Var(VarKind::Local, s)));
                }
                Tok::Const(s) => {
                    self.advance(); // receiver constant
                    self.advance(); // .
                    singleton_recv = Some(Box::new(Expr::Var(VarKind::Const, s)));
                }
                Tok::GVar(s) => {
                    self.advance();
                    self.advance();
                    singleton_recv = Some(Box::new(Expr::Var(VarKind::Global, s)));
                }
                // `def @ivar.m` / `def @@cvar.m` — a singleton method on the object
                // held by an ivar/cvar (sinatra: `def @@eats_errors.flush(*) end`).
                Tok::IVar(s) => {
                    self.advance();
                    self.advance();
                    singleton_recv = Some(Box::new(Expr::Var(VarKind::Instance, s)));
                }
                Tok::CVar(s) => {
                    self.advance();
                    self.advance();
                    singleton_recv = Some(Box::new(Expr::Var(VarKind::Class, s)));
                }
                _ => {}
            }
        }
        let mut name = self.method_name()?;
        // Setter method name: `def name=(v)` / `def self.name=(v)`. The `=` must be
        // adjacent (no space) to distinguish from an endless def `def name = expr`.
        // Only a plain identifier base takes a setter `=` (operator names like `==`,
        // `[]` are already fully formed by `method_name`).
        if self.is_op("=")
            && !self.cur_space()
            && name
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_')
        {
            self.advance();
            name.push('=');
        }
        let mut preludes = Vec::new();
        let mut params = Vec::new();
        if self.eat_op("(") {
            // Multi-line param lists: newlines inside the paren are insignificant.
            self.skip_nl();
            if !self.is_op(")") {
                self.push_param(&mut params, &mut preludes)?;
                self.skip_nl();
                while self.eat_op(",") {
                    self.skip_nl();
                    if self.is_op(")") {
                        break;
                    }
                    self.push_param(&mut params, &mut preludes)?;
                    self.skip_nl();
                }
            }
            self.expect_op(")")?;
        } else if !matches!(self.peek(), Tok::Newline | Tok::Semicolon) && !self.is_op("=") {
            // paren-less params (but `def name = expr` is an endless def, not a param)
            self.push_param(&mut params, &mut preludes)?;
            while self.eat_op(",") {
                self.push_param(&mut params, &mut preludes)?;
            }
        }
        // The def body (and an endless def's expression) is a fresh statement
        // context: do-blocks are allowed even when the `def` is itself a no-do
        // command argument (`private def foo; bar do … end; end` — activesupport
        // and concurrent-ruby use this pervasively).
        let saved_no_do = std::mem::replace(&mut self.no_do_block, false);
        // Endless method definition (Ruby 3+): `def name(params) = expression`.
        // The body is a single expression and there is no `end`.
        if self.eat_op("=") {
            let line = self.line();
            // A setter (`x=`, `[]=`) cannot be endless; the comparison
            // operators that merely end in `=` can (parse.y `endless_method_name`).
            if name.ends_with('=') && !matches!(name.as_str(), "==" | "!=" | "<=" | ">=" | "===") {
                return Err(format!(
                    "line {line}: invalid method name; a setter method cannot be defined in an endless method definition"
                ));
            }
            let expr = self.statement()?;
            self.no_do_block = saved_no_do;
            return Ok(Expr::Def {
                name,
                params,
                body: self.prepend_preludes(preludes, vec![Stmt { expr, line }]),
                singleton,
                singleton_recv,
            });
        }
        let body = self.body_with_rescue()?;
        self.expect_kw("end")?;
        self.no_do_block = saved_no_do;
        let body = self.prepend_preludes(preludes, body);
        Ok(Expr::Def {
            name,
            params,
            body,
            singleton,
            singleton_recv,
        })
    }

    /// A method body that may carry a bare `rescue`/`ensure` (implicit `begin`),
    /// stopping at `end`. If any rescue/ensure clause is present, the body is
    /// wrapped in a `Begin` node.
    fn body_with_rescue(&mut self) -> Result<Vec<Stmt>, String> {
        let body = self.body_until(&["rescue", "else", "ensure", "end"])?;
        let (rescues, els, ensure) = self.rescue_tail()?;
        if rescues.is_empty() && ensure.is_none() {
            Ok(body)
        } else {
            Ok(vec![self.begin_expr(body, rescues, els, ensure).into()])
        }
    }

    /// A `begin` with its clauses. An `else` body runs once the main body has
    /// finished without raising, OUTSIDE the reach of the rescues but inside
    /// `ensure`, and its value is the whole expression's. It lowers to
    ///
    /// ```text
    /// begin
    ///   ok = false
    ///   value = begin; BODY; ok = true; rescue …; end
    ///   ok ? ELSE : value
    /// ensure … end
    /// ```
    fn begin_expr(
        &mut self,
        mut body: Vec<Stmt>,
        rescues: Vec<Rescue>,
        els: Option<Vec<Stmt>>,
        ensure: Option<Vec<Stmt>>,
    ) -> Expr {
        let Some(els) = els.filter(|_| !rescues.is_empty()) else {
            return Expr::Begin {
                body,
                rescues,
                ensure,
            };
        };
        self.tmp += 1;
        let var = |what: &str| Expr::Var(VarKind::Local, format!("__else_{what}{}__", self.tmp));
        let set =
            |target: Expr, value: Expr| Stmt::from(Expr::Assign(Box::new(target), Box::new(value)));
        body.push(set(var("ok"), Expr::True));
        let guarded = Expr::Begin {
            body,
            rescues,
            ensure: None,
        };
        Expr::Begin {
            body: vec![
                set(var("ok"), Expr::False),
                set(var("value"), guarded),
                Expr::If {
                    cond: Box::new(var("ok")),
                    then: els,
                    elifs: vec![],
                    els: Some(vec![var("value").into()]),
                }
                .into(),
            ],
            rescues: vec![],
            ensure,
        }
    }

    /// Parse one parameter into `params`. Ruby 3's `...` forwarding parameter
    /// (`def m(...)`) expands to the three anonymous collectors a matching
    /// `m(...)` call forwards: a positional rest, a keyword rest, and a block.
    fn push_param(
        &mut self,
        params: &mut Vec<Param>,
        preludes: &mut Vec<Expr>,
    ) -> Result<(), String> {
        // `def f((a, b), c)` — a destructuring group binds one positional
        // argument to a fresh temp and unpacks it at the top of the body, the
        // same desugaring a block's `|(a, b)|` gets.
        if self.is_op("(") {
            let (temp, assigns) = self.destructure_param()?;
            preludes.extend(assigns);
            params.push(Param {
                name: temp,
                default: None,
                splat: false,
                keyword: false,
                kwsplat: false,
                block: false,
            });
            return Ok(());
        }
        if self.eat_op("...") {
            params.push(Param {
                name: FWD_REST.into(),
                default: None,
                splat: true,
                keyword: false,
                kwsplat: false,
                block: false,
            });
            params.push(Param {
                name: FWD_KW.into(),
                default: None,
                splat: false,
                keyword: false,
                kwsplat: true,
                block: false,
            });
            params.push(Param {
                name: FWD_BLK.into(),
                default: None,
                splat: false,
                keyword: false,
                kwsplat: false,
                block: true,
            });
            return Ok(());
        }
        params.push(self.param()?);
        Ok(())
    }

    fn param(&mut self) -> Result<Param, String> {
        // `&blk` — capture the passed block as a Proc. A bare `&` is an anonymous
        // block (`def f(&)`, Ruby 3.1) that forwards the block; give it a
        // synthetic non-colliding name.
        if self.eat_op("&") {
            let name = if self.is_op(")")
                || self.is_op(",")
                || matches!(self.peek(), Tok::Newline | Tok::Semicolon)
            {
                "&".to_string()
            } else {
                self.ident_name()?
            };
            return Ok(Param {
                name,
                default: None,
                splat: false,
                keyword: false,
                kwsplat: false,
                block: true,
            });
        }
        // `**opts` — a keyword-splat collector. A bare `**` is an anonymous
        // keyword splat (`def f(**)`); give it a synthetic non-colliding name.
        if self.eat_op("**") {
            let name = if self.is_op(")")
                || self.is_op(",")
                || matches!(self.peek(), Tok::Newline | Tok::Semicolon)
            {
                "**".to_string()
            } else if matches!(self.peek(), Tok::Keyword(k) if k == "nil") {
                // `**nil`: the method accepts no keyword arguments at all.
                self.advance();
                NO_KEYWORDS_PARAM.to_string()
            } else {
                self.ident_name()?
            };
            return Ok(Param {
                name,
                default: None,
                splat: false,
                keyword: false,
                kwsplat: true,
                block: false,
            });
        }
        let splat = self.eat_op("*");
        // Anonymous splat `def f(*)` — collects surplus positional args with no
        // binding. Give it a synthetic name that can never collide with a real
        // identifier so downstream compilation still records the splat position.
        if splat
            && (self.is_op(")")
                || self.is_op(",")
                || matches!(self.peek(), Tok::Newline | Tok::Semicolon))
        {
            return Ok(Param {
                name: "*".to_string(),
                default: None,
                splat: true,
                keyword: false,
                kwsplat: false,
                block: false,
            });
        }
        // A keyword parameter's label may be any reserved word (`def f(class: 1)`,
        // `def f(in:)`), recognized when a keyword is immediately followed by `:`.
        // The `:` is left in place for the keyword-parameter check below.
        let name = if !splat && matches!(self.peek(), Tok::Keyword(_)) && self.label_colon_ahead() {
            match self.advance() {
                Tok::Keyword(k) => k,
                _ => unreachable!(),
            }
        } else {
            self.ident_name()?
        };
        // Keyword parameter: `name:` (required) or `name: default`.
        if !splat && self.is_op(":") {
            self.advance();
            let default = if self.is_op(",")
                || self.is_op(")")
                || matches!(self.peek(), Tok::Newline | Tok::Semicolon)
            {
                None
            } else {
                Some(self.ternary()?)
            };
            return Ok(Param {
                name,
                default,
                splat: false,
                keyword: true,
                kwsplat: false,
                block: false,
            });
        }
        let default = if !splat && self.eat_op("=") {
            // `def f(state = _ = nil)`
            let value = self.ternary()?;
            Some(self.assign_tail(value)?)
        } else {
            None
        };
        Ok(Param {
            name,
            default,
            splat,
            keyword: false,
            kwsplat: false,
            block: false,
        })
    }

    /// `->(params) { body }` / `-> { body }` / `->(x) do … end` — a lambda.
    fn lambda_lit(&mut self) -> Result<Expr, String> {
        let line = self.line();
        self.expect_op("->")?;
        let mut acc = ParamAcc::default();
        let mut had_parens = false;
        if self.eat_op("(") {
            had_parens = true;
            if !self.is_op(")") {
                self.block_param(&mut acc)?;
                while self.eat_op(",") {
                    self.block_param(&mut acc)?;
                }
            }
            // `->(x; tmp) { … }` — explicit block-locals, as in `{ |x; tmp| }`.
            if matches!(self.peek(), Tok::Semicolon) {
                self.advance();
                self.block_locals(&mut acc, ")")?;
            }
            self.expect_op(")")?;
        } else {
            // `-> v { … }` / `->v{ … }` / `-> a, b { … }` — parameters without
            // parentheses, terminated by the `{`/`do` body.
            while matches!(self.peek(), Tok::Ident(_))
                || self.peek_label().is_some()
                || ["*", "**", "&", "("].iter().any(|o| self.is_op(o))
            {
                had_parens = true;
                self.block_param(&mut acc)?;
                if !self.eat_op(",") {
                    break;
                }
            }
        }
        let (params, splat, preludes, arity) = acc.finish();
        // The body is a `{ … }` or `do … end` block. A lambda's `do…end` is
        // unambiguously its own body, so re-enable `do` here even inside a
        // no-paren command arg (`set :x, ->() do … end`), where surrounding arg
        // parsing suppresses `do`.
        let saved_no_do = self.no_do_block;
        self.no_do_block = false;
        let block = self.maybe_block()?;
        self.no_do_block = saved_no_do;
        let block = block.ok_or_else(|| format!("line {}: lambda without a body", self.line()))?;
        // Params from the `->()` header win (with its destructuring preludes
        // prepended to the body); if there were none, adopt the block's own
        // `{ |x| }` params/splat/body verbatim.
        if had_parens {
            let body = self.prepend_preludes(preludes, block.body);
            Ok(Expr::Lambda(Block {
                params,
                splat,
                body,
                arity: Some(arity),
                line,
            }))
        } else {
            Ok(Expr::Lambda(block))
        }
    }

    fn array_lit(&mut self) -> Result<Expr, String> {
        self.expect_op("[")?;
        self.skip_terms();
        let mut items = Vec::new();
        // Array elements are `arg`-level, so one-line pattern matching (`in`/`=>`)
        // is not consumed here (it belongs to `expr`).
        // Trailing `key: v` / `k => v` / `**h` pairs make one Hash element
        // (`[1, a: 2]` is `[1, {a: 2}]`).
        let mut amp = None;
        let (mut kwargs, mut kwsplats) = (Vec::new(), Vec::new());
        self.bracketed(|p| {
            while !p.is_op("]") {
                p.arg_or_amp(&mut items, &mut amp, &mut kwargs, &mut kwsplats)?;
                p.skip_terms();
                if !p.eat_op(",") {
                    break;
                }
                p.skip_terms();
            }
            p.expect_op("]")
        })?;
        Self::push_trailing_kwargs(&mut items, kwargs, kwsplats);
        // The pairs are an element here, not keyword arguments.
        if let Some(last) = items.pop() {
            items.push(match last {
                Expr::KwArgs(h) => *h,
                Expr::Splat(kw) if matches!(*kw, Expr::KwArgs(_)) => match *kw {
                    Expr::KwArgs(h) => *h,
                    _ => unreachable!(),
                },
                other => other,
            });
        }
        Ok(Expr::Array(items))
    }

    fn hash_lit(&mut self) -> Result<Expr, String> {
        self.expect_op("{")?;
        self.skip_terms();
        // Build left-to-right. A `**expr` double-splat merges `expr`'s pairs in at
        // its position (`{a: 1, **h, b: 2}` → `{a:1}.merge(h).merge({b:2})`), so
        // later keys override earlier ones exactly as Ruby specifies.
        let mut chain: Option<Expr> = None;
        let mut pairs: Vec<(Expr, Expr)> = Vec::new();
        let merge = |chain: Option<Expr>, next: Expr| -> Expr {
            match chain {
                Some(prev) => Expr::Call {
                    recv: Some(Box::new(prev)),
                    name: "merge".into(),
                    args: vec![next],
                    block: None,
                },
                None => next,
            }
        };
        self.bracketed(|p| {
            while !p.is_op("}") {
                if p.eat_op("**") {
                    if !pairs.is_empty() {
                        chain = Some(merge(chain.take(), Expr::Hash(std::mem::take(&mut pairs))));
                    }
                    // `{**}` spreads the anonymous `**` parameter.
                    let splat = if p.arg_list_ends() {
                        Expr::Var(VarKind::Local, "**".into())
                    } else {
                        p.arg()?
                    };
                    // Start from an empty hash so `{**h}` copies rather than aliasing h.
                    let base = chain.take().unwrap_or_else(|| Expr::Hash(Vec::new()));
                    chain = Some(merge(Some(base), splat));
                } else {
                    pairs.push(p.hash_pair()?);
                }
                p.skip_terms();
                if !p.eat_op(",") {
                    break;
                }
                p.skip_terms();
            }
            p.skip_terms();
            p.expect_op("}")
        })?;
        if !pairs.is_empty() || chain.is_none() {
            chain = Some(merge(chain.take(), Expr::Hash(pairs)));
        }
        Ok(chain.unwrap_or_else(|| Expr::Hash(Vec::new())))
    }

    /// A quoted label — `"key": v`, `'key': v`, `"k#{i}": v` — which is a Symbol
    /// key, recognized by a `:` written directly against the closing quote.
    /// Only asked where a label may stand (a hash key, a call argument), so a
    /// ternary's `c ? "a" : b` never reaches it.
    fn string_label(&mut self) -> Result<Option<Expr>, String> {
        let Tok::Str(s, dq) = self.peek().clone() else {
            return Ok(None);
        };
        let colon = self.toks.get(self.pos + 1);
        if !colon.is_some_and(|t| !t.space && matches!(&t.kind, Tok::Op(o) if o == ":")) {
            return Ok(None);
        }
        self.advance();
        self.advance();
        let parts = if dq {
            self.interp(&s)?
        } else {
            vec![StrPart::Lit(s)]
        };
        // A literal label spelling bytes that are not UTF-8 is refused while
        // parsing, as MRI refuses `:"\xff"`.
        if !parts.iter().any(|p| matches!(p, StrPart::Interp(_)))
            && parts.iter().any(|p| matches!(p, StrPart::Bytes(_)))
        {
            return Err(format!("invalid symbol at line {}", self.line()));
        }
        if parts.iter().all(|p| matches!(p, StrPart::Lit(_))) {
            let name: String = parts
                .into_iter()
                .map(|p| match p {
                    StrPart::Lit(l) => l,
                    _ => unreachable!(),
                })
                .collect();
            return Ok(Some(Expr::Symbol(name)));
        }
        Ok(Some(Expr::Call {
            recv: Some(Box::new(Expr::Str(parts))),
            name: "to_sym".to_string(),
            args: vec![],
            block: None,
        }))
    }

    fn hash_pair(&mut self) -> Result<(Expr, Expr), String> {
        // `label: value` → symbol key; `key => value` → arbitrary key.
        // The label may be any reserved word (`{if: 1, class: 2}`).
        // Hash keys and values are `arg`-level: a `=>` here is the pair separator,
        // never a rightward-assignment pattern, so parse at arg level (`no_pattern`).
        if let Some(name) = self.peek_label() {
            self.advance();
            self.advance();
            let v = if self.label_value_omitted() {
                Expr::Var(VarKind::Local, name.clone())
            } else {
                self.arg()?
            };
            return Ok((Expr::Symbol(name), v));
        }
        if let Some(key) = self.string_label()? {
            return Ok((key, self.arg()?));
        }
        let k = self.arg()?;
        self.expect_op("=>")?;
        let v = self.arg()?;
        Ok((k, v))
    }

    /// True when a `label:` is immediately followed by a token that ends the pair
    /// — Ruby 3.1 value-omitted shorthand (`{x:}`, `f(x:)`), where the value is
    /// the local variable / method named after the label.
    fn label_value_omitted(&self) -> bool {
        self.arg_list_ends()
    }

    /// Whether the current token cannot begin an argument, so the sigil or label
    /// before it stands alone: `f(*)`, `f(x:, &)`, `super a:, b:` before `end`.
    fn arg_list_ends(&self) -> bool {
        match self.peek() {
            Tok::Newline | Tok::Semicolon | Tok::Eof => true,
            Tok::Op(o) => matches!(o.as_str(), "," | "}" | ")" | "]"),
            Tok::Keyword(k) => Self::closes_expr(k),
            _ => false,
        }
    }

    /// Whether keyword `k` can only follow a finished expression.
    fn closes_expr(k: &str) -> bool {
        matches!(
            k,
            "then"
                | "do"
                | "end"
                | "else"
                | "elsif"
                | "when"
                | "in"
                | "rescue"
                | "ensure"
                | "and"
                | "or"
        )
    }

    /// Run `f` as a bracketed context, where a `do` block binds to the nearest
    /// call again: `foo (bar.map do |x| … end)`.
    fn bracketed<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        let saved = std::mem::replace(&mut self.no_do_block, false);
        let r = f(self);
        self.no_do_block = saved;
        r
    }

    /// Consume an optional `then`, which may stand on a line of its own.
    fn eat_then(&mut self) {
        let at = self.pos;
        self.skip_nl();
        if !self.eat_kw("then") {
            self.pos = at;
        }
    }
}

/// A `while`/`until` modifier on a `begin … end` block is a post-test loop.
/// Returns `Ok(body)` — the loop body to run once before each condition check —
/// when `e` is a `begin … end`; otherwise returns the expression unchanged as
/// `Err(e)` so the caller falls back to an ordinary pre-test `while`.
///
/// A plain `begin … end` (no `rescue`/`ensure`) unwraps to its statement list.
/// A `begin … rescue/ensure … end` is kept whole as a single body statement so
/// its exception handling still fires each iteration.
// The `Err` payload is the caller's own expression handed back untouched, not
// an error value — nothing propagates it with `?` and nothing stores it, so its
// size costs a single move on the fallback path.
#[allow(clippy::result_large_err)]
fn do_while_body(e: Expr) -> Result<Vec<Stmt>, Expr> {
    match e {
        Expr::Begin {
            body,
            rescues,
            ensure,
        } if rescues.is_empty() && ensure.is_none() => Ok(body),
        e @ Expr::Begin { .. } => Ok(vec![e.into()]),
        other => Err(other),
    }
}

/// Map a comparison/bit operator string to its `BinOp`.
/// Operator tokens that may be used as method names in a `def`.
fn is_operator_method(op: &str) -> bool {
    matches!(
        op,
        "+" | "-"
            | "*"
            | "/"
            | "%"
            | "**"
            | "=="
            | "!="
            | "<"
            | ">"
            | "<="
            | ">="
            | "<=>"
            | "==="
            | "<<"
            | ">>"
            | "&"
            | "|"
            | "^"
            | "~"
            | "=~"
            | "!~"
            | "!"
            | "-@"
            | "+@"
            | "~@"
            | "`"
    )
}

fn matchop(op: &str) -> BinOp {
    match op {
        "==" => BinOp::Eq,
        "!=" => BinOp::Ne,
        "<=>" => BinOp::Cmp,
        "=~" => BinOp::Match,
        "!~" => BinOp::NMatch,
        "===" => BinOp::CaseEq,
        "<" => BinOp::Lt,
        "<=" => BinOp::Le,
        ">" => BinOp::Gt,
        ">=" => BinOp::Ge,
        "+" => BinOp::Add,
        "-" => BinOp::Sub,
        "*" => BinOp::Mul,
        "/" => BinOp::Div,
        "%" => BinOp::Mod,
        "|" => BinOp::BitOr,
        "^" => BinOp::BitXor,
        "&" => BinOp::BitAnd,
        "<<" => BinOp::Shl,
        ">>" => BinOp::Shr,
        _ => unreachable!("not a binary op: {op}"),
    }
}

/// Scan an interpolating REGEXP body for `#{ … }`, decoding the common
/// backslash escapes in the literal segments but leaving `\1`..`\7` alone: in a
/// pattern those are backreferences, not octal bytes.
pub(crate) fn scan_interp(raw: &str) -> Result<Vec<StrPart>, String> {
    scan_interp_full(raw, false).map(|(parts, _)| parts)
}

/// The implicit block parameters an interpolation references outside any block
/// of its own: the highest `_1`..`_9`, and whether `it` appears.
#[derive(Default, Clone, Copy)]
struct ImplicitParams {
    max_numbered: u32,
    it: bool,
}

/// Parse one interpolated fragment with a pseudo block frame open, so a bare
/// `_1`/`it` inside it is recorded rather than lost: `{ "#{_1}" }` must give the
/// ENCLOSING block its parameter, exactly as `{ _1.to_s }` does. A fresh parser
/// is used per fragment, so the frame is the only channel back to the block
/// being parsed around the string.
fn parse_interp_fragment(src: &str) -> Result<(Vec<Stmt>, ImplicitParams), String> {
    let src = crate::rust_ffi::desugar(src);
    let toks = lex(&src)?;
    let mut p = Parser {
        toks,
        pos: 0,
        tmp: 0,
        no_do_block: false,
        no_pattern: false,
        no_rescue_mod: false,
        nparam_stack: vec![0],
        it_stack: vec![false],
        begin_blocks: Vec::new(),
    };
    let stmts = p.program()?;
    let seen = ImplicitParams {
        max_numbered: p.nparam_stack.first().copied().unwrap_or(0),
        it: p.it_stack.first().copied().unwrap_or(false),
    };
    Ok((stmts, seen))
}

/// A double-quoted body with no interpolation, its escapes decoded exactly as
/// a string literal's (the lexer's non-interpolating `:"…"` symbols). `None`
/// when the escapes spell bytes that are not UTF-8: MRI refuses such a symbol
/// literal at parse time (`invalid symbol`).
pub(crate) fn decode_dquote_body(raw: &str) -> Option<String> {
    let mut no_interp = |_: &str| -> Result<Vec<Stmt>, String> { Ok(Vec::new()) };
    match scan_interp_with(raw, &mut no_interp, true) {
        Ok(parts) => parts
            .into_iter()
            .map(|p| match p {
                StrPart::Lit(s) => Some(s),
                StrPart::Bytes(_) => None,
                StrPart::Interp(_) => Some(String::new()),
            })
            .collect(),
        Err(_) => Some(raw.to_string()),
    }
}

/// Scan a double-quoted STRING body (every string escape decoded), also
/// answering the implicit parameters its interpolations reference (see
/// [`parse_interp_fragment`]).
fn scan_interp_implicit(raw: &str) -> Result<(Vec<StrPart>, ImplicitParams), String> {
    scan_interp_full(raw, true)
}

fn scan_interp_full(raw: &str, string: bool) -> Result<(Vec<StrPart>, ImplicitParams), String> {
    let mut seen = ImplicitParams::default();
    let mut parse = |src: &str| -> Result<Vec<Stmt>, String> {
        let (stmts, s) = parse_interp_fragment(src)?;
        seen.max_numbered = seen.max_numbered.max(s.max_numbered);
        seen.it |= s.it;
        Ok(stmts)
    };
    let parts = scan_interp_with(raw, &mut parse, string)?;
    Ok((parts, seen))
}

fn scan_interp_with(
    raw: &str,
    parse: &mut dyn FnMut(&str) -> Result<Vec<Stmt>, String>,
    string: bool,
) -> Result<Vec<StrPart>, String> {
    let b = raw.as_bytes();
    let mut i = 0;
    let mut parts = Vec::new();
    let mut lit = String::new();
    // The bytes of a run of `\xHH` / `\NNN` escapes in a string literal. MRI
    // builds the literal from bytes, so a run spelling UTF-8 (`"\xE3\x81\x82"`)
    // is that one character, and one that does not stays bytes.
    let mut bytes: Vec<u8> = Vec::new();
    while i < b.len() {
        let byte_escape = string
            && b[i] == b'\\'
            && match b.get(i + 1) {
                Some(d) if (b'0'..=b'7').contains(d) => true,
                Some(b'x') => b.get(i + 2).is_some_and(u8::is_ascii_hexdigit),
                _ => false,
            };
        if !byte_escape {
            flush_escaped_bytes(&mut lit, &mut bytes, &mut parts);
        }
        if b[i] == b'\\' && i + 1 < b.len() {
            let n = b[i + 1];
            // `\NNN` — one to three octal digits → a byte (`"\101"` is `"A"`).
            if string && (b'0'..=b'7').contains(&n) {
                let mut j = i + 1;
                let mut val = 0u32;
                while j < b.len() && j < i + 4 && (b'0'..=b'7').contains(&b[j]) {
                    val = val * 8 + u32::from(b[j] - b'0');
                    j += 1;
                }
                bytes.push((val & 0xff) as u8);
                i = j;
                continue;
            }
            match n {
                b'n' => lit.push('\n'),
                b't' => lit.push('\t'),
                b'r' => lit.push('\r'),
                b'0' => lit.push('\0'),
                b'e' => lit.push('\x1b'),
                b'a' => lit.push('\x07'),
                b'b' => lit.push('\x08'),
                b'f' => lit.push('\x0c'),
                b'v' => lit.push('\x0b'),
                b's' => lit.push(' '),
                b'\\' => lit.push('\\'),
                b'"' => lit.push('"'),
                b'#' => lit.push('#'),
                // `\xHH` — one or two hex digits → a byte.
                b'x' => {
                    let mut j = i + 2;
                    let mut val = 0u32;
                    let mut count = 0;
                    while j < b.len() && count < 2 && (b[j] as char).is_ascii_hexdigit() {
                        val = val * 16 + (b[j] as char).to_digit(16).unwrap();
                        j += 1;
                        count += 1;
                    }
                    if count > 0 {
                        if string {
                            bytes.push(val as u8);
                        } else {
                            lit.push(char::from_u32(val).unwrap_or('\u{fffd}'));
                        }
                        i = j;
                        continue;
                    }
                    lit.push('x');
                }
                // `\uHHHH` or `\u{H...}` — a Unicode codepoint.
                b'u' => {
                    let mut j = i + 2;
                    let mut val = 0u32;
                    if b.get(j) == Some(&b'{') {
                        j += 1;
                        while j < b.len() && (b[j] as char).is_ascii_hexdigit() {
                            val = val * 16 + (b[j] as char).to_digit(16).unwrap();
                            j += 1;
                        }
                        if b.get(j) == Some(&b'}') {
                            j += 1;
                        }
                    } else {
                        let mut count = 0;
                        while j < b.len() && count < 4 && (b[j] as char).is_ascii_hexdigit() {
                            val = val * 16 + (b[j] as char).to_digit(16).unwrap();
                            j += 1;
                            count += 1;
                        }
                    }
                    lit.push(char::from_u32(val).unwrap_or('\u{fffd}'));
                    i = j;
                    continue;
                }
                // A string literal (not a regexp, whose escapes the regex
                // engine reads) also decodes the rest of MRI's escapes.
                // Backslash-newline joins the lines.
                b'\n' if string => {}
                // `\cx` / `\C-x` — the control character (`\c?` is DEL).
                b'c' | b'C' if string => {
                    let at = if n == b'c' { i + 2 } else { i + 3 };
                    let ok = n == b'c' || b.get(i + 2) == Some(&b'-');
                    match b.get(at) {
                        Some(&c) if ok && c.is_ascii() => {
                            lit.push(if c == b'?' {
                                '\x7f'
                            } else {
                                char::from(c & 0x9f)
                            });
                            i = at + 1;
                            continue;
                        }
                        _ => lit.push(n as char),
                    }
                }
                // Any other escaped character is itself (`"\q"` is `"q"`).
                _ if string => {
                    let ch = raw[i + 1..].chars().next().unwrap_or('\\');
                    lit.push(ch);
                    i += 1 + ch.len_utf8();
                    continue;
                }
                other => {
                    lit.push('\\');
                    lit.push(other as char);
                }
            }
            i += 2;
            continue;
        }
        // `#@ivar` / `#@@cvar` / `#$gvar` — MRI's sigil shorthand for the
        // equivalent `#{…}`. Anything else after the sigil leaves `#` literal.
        if b[i] == b'#' {
            if let Some(len) = sigil_interp_len(b, i) {
                if !lit.is_empty() {
                    parts.push(StrPart::Lit(std::mem::take(&mut lit)));
                }
                let stmts = parse(&raw[i + 1..i + len])?;
                let e = stmts
                    .into_iter()
                    .last()
                    .map(|s| s.expr)
                    .unwrap_or(Expr::Str(vec![StrPart::Lit(String::new())]));
                parts.push(StrPart::Interp(Box::new(e)));
                i += len;
                continue;
            }
        }
        if b[i] == b'#' && i + 1 < b.len() && b[i + 1] == b'{' {
            if !lit.is_empty() {
                parts.push(StrPart::Lit(std::mem::take(&mut lit)));
            }
            let end = crate::lexer::interpolation_end(b, i + 2)
                .ok_or("unterminated #{ } interpolation")?;
            let mut stmts = parse(&raw[i + 2..end - 1])?;
            // `#{a; b}` runs both and answers the last.
            let e = match stmts.len() {
                0 => Expr::Str(vec![StrPart::Lit(String::new())]),
                1 => stmts.remove(0).expr,
                _ => Expr::Begin {
                    body: stmts,
                    rescues: Vec::new(),
                    ensure: None,
                },
            };
            parts.push(StrPart::Interp(Box::new(e)));
            i = end;
            continue;
        }
        let clen = utf8_len(b[i]);
        lit.push_str(&raw[i..i + clen]);
        i += clen;
    }
    flush_escaped_bytes(&mut lit, &mut bytes, &mut parts);
    if !lit.is_empty() || parts.is_empty() {
        parts.push(StrPart::Lit(lit));
    }
    Ok(parts)
}

/// Settle a run of escaped bytes: the stretches that are UTF-8 join the text as
/// their characters, the bytes that are not become a [`StrPart::Bytes`] (after
/// the text so far), merged with a `Bytes` part right before it.
fn flush_escaped_bytes(lit: &mut String, bytes: &mut Vec<u8>, parts: &mut Vec<StrPart>) {
    for chunk in bytes.utf8_chunks() {
        lit.push_str(chunk.valid());
        if chunk.invalid().is_empty() {
            continue;
        }
        if !lit.is_empty() {
            parts.push(StrPart::Lit(std::mem::take(lit)));
        }
        match parts.last_mut() {
            Some(StrPart::Bytes(prev)) => prev.extend_from_slice(chunk.invalid()),
            _ => parts.push(StrPart::Bytes(chunk.invalid().to_vec())),
        }
    }
    bytes.clear();
}

/// Whether a double-quoted body carries a `#@ivar` / `#@@cvar` / `#$gvar`
/// shorthand interpolation. The lexer uses this to route a `:"…"` symbol
/// through the interpolating scan even without a `#{`.
pub fn has_sigil_interp(raw: &str) -> bool {
    let b = raw.as_bytes();
    (0..b.len()).any(|i| b[i] == b'#' && sigil_interp_len(b, i).is_some())
}

/// The punctuation that can follow `$` in a global name (`$!`, `$~`, `$&`, …) —
/// MRI's `global_name_punct` table (parse.y).
const GLOBAL_NAME_PUNCT: &[u8] = b"~*$?!@/\\;,.=:<>\"&`'+0";

/// Length (from the `#`) of a `#@ivar` / `#@@cvar` / `#$gvar` shorthand
/// interpolation starting at `b[at]`, or `None` when what follows the sigil is
/// not a variable name — MRI then leaves the `#` as a literal character. Ported
/// from `parser_peek_variable_name` (parse.y).
fn sigil_interp_len(b: &[u8], at: usize) -> Option<usize> {
    let mut j = at + 1;
    match b.get(j)? {
        b'$' => {
            j += 1;
            match b.get(j)? {
                // `$-x` — a one-character option global. MRI still requires a
                // name character after the dash, so `#$-0` stays literal.
                b'-' => {
                    let c = *b.get(j + 1)?;
                    return (c == b'_' || c.is_ascii_alphabetic() || c >= 0x80)
                        .then_some(j + 2 - at);
                }
                c if GLOBAL_NAME_PUNCT.contains(c) => return Some(j + 1 - at),
                c if c.is_ascii_digit() => {
                    while j < b.len() && b[j].is_ascii_digit() {
                        j += 1;
                    }
                    return Some(j - at);
                }
                _ => {}
            }
        }
        b'@' => {
            j += 1;
            if b.get(j) == Some(&b'@') {
                j += 1;
            }
        }
        _ => return None,
    }
    // A name body: ASCII letter/underscore, or any non-ASCII byte.
    match b.get(j) {
        Some(c) if *c == b'_' || c.is_ascii_alphabetic() || *c >= 0x80 => {}
        _ => return None,
    }
    while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_' || b[j] >= 0x80) {
        j += 1;
    }
    Some(j - at)
}

fn utf8_len(b: u8) -> usize {
    match b {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        _ => 4,
    }
}
