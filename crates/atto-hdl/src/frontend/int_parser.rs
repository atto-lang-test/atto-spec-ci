//! Parser for the `int` profile: one or more functions over `int` and `bool`,
//! each with a single returned expression. The JavaScript reference has no
//! such profile, so nothing here affects parity.

use super::lexer::{Token, EOF};
use super::parser::{is_ident, rtl_ident};
use crate::error::{fail, Fail};
use crate::hir::MAX_EXPR_DEPTH;
use crate::int_hir::{ArithOp, CmpOp, Expr, Function, Library, LogicOp, Param, Ty, Value};

const MAX_PARAMS: usize = 16;
const MAX_EXPR_NODES: usize = 1024;
/// Words that are part of the expression or type grammar, never names.
const KEYWORDS: &[&str] = &[
    "true",
    "false",
    "and",
    "or",
    "int",
    "i64",
    "int64",
    "bool",
    "void",
    "return",
    "fnc",
    "pub",
    "use",
    "namespace",
];

struct Parser<'a> {
    ts: &'a [Token],
    i: usize,
    params: Vec<Param>,
    nodes: usize,
}

pub(crate) fn parse_library(ts: &[Token]) -> Result<Library, Fail> {
    let mut p = Parser {
        ts,
        i: 0,
        params: Vec::new(),
        nodes: 0,
    };
    let has_namespace = p.is("use");
    if has_namespace {
        p.take();
        p.expect("namespace")?;
        p.ident()?;
        p.expect(";")?;
    }
    let mut functions: Vec<Function> = Vec::new();
    loop {
        if p.is("use") || p.is("namespace") {
            return fail(
                if has_namespace {
                    "HDL_NAMESPACE_DUPLICATE"
                } else {
                    "HDL_NAMESPACE_HEADER_ORDER"
                },
                p.peek().at,
                "namespace header must occur once before all declarations",
            );
        }
        if p.is(EOF) && !functions.is_empty() {
            return Ok(Library { functions });
        }
        let at = p.peek().at;
        let f = p.function()?;
        if functions.iter().any(|g| g.name == f.name) {
            return fail("HDL_DUPLICATE", at, format!("duplicate fnc {}", f.name));
        }
        functions.push(f);
    }
}

impl<'a> Parser<'a> {
    fn peek(&self) -> &'a Token {
        &self.ts[self.i]
    }
    fn is(&self, v: &str) -> bool {
        self.peek().value == v
    }
    fn take(&mut self) -> &'a Token {
        let t = &self.ts[self.i];
        // `<eof>` is never consumed past the end.
        if self.i + 1 < self.ts.len() {
            self.i += 1;
        }
        t
    }
    fn eat(&mut self, v: &str) -> bool {
        let hit = self.is(v);
        if hit {
            self.take();
        }
        hit
    }
    fn expect(&mut self, want: &str) -> Result<(), Fail> {
        let t = self.take();
        if t.value != want {
            let detail = format!("expected {}, got {}", want, t.value);
            return fail("HDL_SYNTAX", t.at, detail);
        }
        Ok(())
    }
    fn ident(&mut self) -> Result<String, Fail> {
        let t = self.take();
        if !is_ident(&t.value) || KEYWORDS.contains(&t.value.as_str()) {
            return fail("HDL_IDENT", t.at, "expected identifier");
        }
        if !rtl_ident(&t.value) {
            return fail("HDL_RESERVED", t.at, "identifier reserved by RTL backend");
        }
        Ok(t.value.clone())
    }
    fn ty(&mut self) -> Result<Ty, Fail> {
        let t = self.take();
        match t.value.as_str() {
            "int" | "i64" | "int64" => Ok(Ty::Int),
            "bool" => Ok(Ty::Bool),
            other => {
                let detail = format!("the int profile supports int and bool, got {}", other);
                fail("HDL_TYPE", t.at, detail)
            }
        }
    }

    fn function(&mut self) -> Result<Function, Fail> {
        self.eat("pub");
        self.expect("fnc")?;
        let name = self.ident()?;
        self.params.clear();
        self.nodes = 0;
        self.expect("(")?;
        if !self.is(")") {
            loop {
                self.param()?;
                if !self.eat(",") {
                    break;
                }
            }
        }
        self.expect(")")?;
        if !self.eat("->") {
            self.expect(":")?;
        }
        let returns = self.ty()?;
        self.expect("{")?;
        if !self.eat("^") {
            self.expect("return")?;
        }
        let at = self.peek().at;
        let body = self.expression(0)?;
        self.expect(";")?;
        self.expect("}")?;
        if body.ty() != returns {
            let detail = format!("fnc {} returns {}", name, spell(returns));
            return fail("HDL_RETURN_TYPE", at, detail);
        }
        if body.depth() > MAX_EXPR_DEPTH {
            return fail("HDL_DEPTH", at, "constructed expression AST depth limit");
        }
        Ok(Function {
            name,
            params: std::mem::take(&mut self.params),
            body,
        })
    }

    /// `int value` or `value: int`.
    fn param(&mut self) -> Result<(), Fail> {
        let at = self.peek().at;
        if self.params.len() >= MAX_PARAMS {
            return fail("HDL_PARAMS_LIMIT", at, "at most 16 inputs");
        }
        let name_first = self.ts.get(self.i + 1).is_some_and(|t| t.value == ":");
        let (name, ty) = if name_first {
            let name = self.ident()?;
            self.expect(":")?;
            (name, self.ty()?)
        } else {
            let ty = self.ty()?;
            (self.ident()?, ty)
        };
        if self.params.iter().any(|p| p.name == name) {
            let detail = format!("duplicate parameter {}", name);
            return fail("HDL_DUPLICATE", at, detail);
        }
        self.params.push(Param { name, ty });
        Ok(())
    }

    // Precedence, loosest to tightest: `||`, `&&`, comparison, `+ -`, unary.
    fn expression(&mut self, d: usize) -> Result<Expr, Fail> {
        self.logic(d, LogicOp::Or, &["||", "or"], |p, d| {
            p.logic(d, LogicOp::And, &["&&", "and"], Self::comparison)
        })
    }

    fn logic(
        &mut self,
        d: usize,
        op: LogicOp,
        spellings: &[&str],
        next: impl Fn(&mut Self, usize) -> Result<Expr, Fail>,
    ) -> Result<Expr, Fail> {
        let mut a = next(self, d)?;
        while spellings.contains(&self.peek().value.as_str()) {
            let at = self.take().at;
            let b = next(self, d)?;
            self.require(&a, Ty::Bool, at)?;
            self.require(&b, Ty::Bool, at)?;
            self.count_node(at)?;
            a = Expr::Logic {
                op,
                lhs: Box::new(a),
                rhs: Box::new(b),
            };
        }
        Ok(a)
    }

    /// Comparisons do not chain: `a < b < c` is a syntax error.
    fn comparison(&mut self, d: usize) -> Result<Expr, Fail> {
        let a = self.additive(d)?;
        let op = match self.peek().value.as_str() {
            "==" => CmpOp::Eq,
            "!=" => CmpOp::Ne,
            "<" => CmpOp::Lt,
            "<=" => CmpOp::Le,
            ">" => CmpOp::Gt,
            ">=" => CmpOp::Ge,
            _ => return Ok(a),
        };
        let at = self.take().at;
        let b = self.additive(d)?;
        let equality = matches!(op, CmpOp::Eq | CmpOp::Ne);
        self.require(&a, if equality { a.ty() } else { Ty::Int }, at)?;
        self.require(&b, a.ty(), at)?;
        self.count_node(at)?;
        Ok(Expr::Compare {
            op,
            lhs: Box::new(a),
            rhs: Box::new(b),
        })
    }

    fn additive(&mut self, d: usize) -> Result<Expr, Fail> {
        let mut a = self.unary(d)?;
        loop {
            let op = match self.peek().value.as_str() {
                "+" => ArithOp::Add,
                "-" => ArithOp::Sub,
                _ => return Ok(a),
            };
            let at = self.take().at;
            let b = self.unary(d)?;
            a = self.arith(op, a, b, at)?;
        }
    }

    /// Constant operands are computed here, so a constant overflow is a
    /// compile error instead of a circuit that always faults.
    fn arith(&mut self, op: ArithOp, a: Expr, b: Expr, at: usize) -> Result<Expr, Fail> {
        self.require(&a, Ty::Int, at)?;
        self.require(&b, Ty::Int, at)?;
        self.count_node(at)?;
        if let (Expr::Const(Value::Int(x)), Expr::Const(Value::Int(y))) = (&a, &b) {
            return match op.apply(*x, *y) {
                Some(v) => Ok(Expr::Const(Value::Int(v))),
                None => fail("HDL_CONSTANT_OVERFLOW", at, "constant exceeds signed i64"),
            };
        }
        Ok(Expr::Arith {
            op,
            lhs: Box::new(a),
            rhs: Box::new(b),
        })
    }

    fn unary(&mut self, d: usize) -> Result<Expr, Fail> {
        let t = self.peek();
        if d >= MAX_EXPR_DEPTH {
            return fail("HDL_DEPTH", t.at, "expression nesting limit");
        }
        if self.eat("!") {
            let e = self.unary(d + 1)?;
            self.require(&e, Ty::Bool, t.at)?;
            self.count_node(t.at)?;
            return Ok(Expr::Not(Box::new(e)));
        }
        if self.eat("-") {
            // The sign belongs to the literal, so the minimum is expressible.
            if self.peek().value.starts_with(|c: char| c.is_ascii_digit()) {
                return self.literal(true);
            }
            let e = self.unary(d + 1)?;
            return self.arith(ArithOp::Sub, Expr::Const(Value::Int(0)), e, t.at);
        }
        self.primary(d)
    }

    fn primary(&mut self, d: usize) -> Result<Expr, Fail> {
        if self.peek().value.starts_with(|c: char| c.is_ascii_digit()) {
            return self.literal(false);
        }
        let t = self.take();
        self.count_node(t.at)?;
        match t.value.as_str() {
            "(" => {
                let e = self.expression(d + 1)?;
                self.expect(")")?;
                return Ok(e);
            }
            "true" => return Ok(Expr::Const(Value::Bool(true))),
            "false" => return Ok(Expr::Const(Value::Bool(false))),
            _ => {}
        }
        if is_ident(&t.value) && (self.is("(") || self.is(".")) {
            return fail(
                "HDL_CALL_UNSUPPORTED",
                t.at,
                "calls between functions have no RTL lowering yet",
            );
        }
        match self.params.iter().find(|p| p.name == t.value) {
            Some(p) => Ok(Expr::Input {
                name: p.name.clone(),
                ty: p.ty,
            }),
            None => {
                let detail = format!("undeclared or unsupported expression {}", t.value);
                fail("HDL_UNBOUND", t.at, detail)
            }
        }
    }

    fn literal(&mut self, negative: bool) -> Result<Expr, Fail> {
        let t = self.take();
        self.count_node(t.at)?;
        if t.value.len() > 1 && t.value.starts_with('0') {
            return fail("HDL_LITERAL_RANGE", t.at, "noncanonical decimal literal");
        }
        let text = format!("{}{}", if negative { "-" } else { "" }, t.value);
        match text.parse() {
            Ok(v) => Ok(Expr::Const(Value::Int(v))),
            Err(_) => fail("HDL_LITERAL_RANGE", t.at, "literal exceeds signed i64"),
        }
    }

    fn require(&self, e: &Expr, want: Ty, at: usize) -> Result<(), Fail> {
        if e.ty() != want {
            let detail = format!("expected {}, got {}", spell(want), spell(e.ty()));
            return fail("HDL_MISMATCH", at, detail);
        }
        Ok(())
    }

    fn count_node(&mut self, at: usize) -> Result<(), Fail> {
        self.nodes += 1;
        if self.nodes > MAX_EXPR_NODES {
            return fail("HDL_EXPR_LIMIT", at, "expression too complex");
        }
        Ok(())
    }
}

fn spell(ty: Ty) -> &'static str {
    match ty {
        Ty::Int => "int",
        Ty::Bool => "bool",
    }
}
