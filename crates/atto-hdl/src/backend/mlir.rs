//! CIRCT back end: textual MLIR in the `hw` and `comb` dialects.
//!
//! Port names match the SystemVerilog back end (`in_<name>`, `out_result`)
//! and the module keeps the `ores_` prefix, so Verilog exported by CIRCT can
//! be checked against the existing RTL with the same Yosys miter and
//! testbenches. Run it through a pinned CIRCT, for example:
//!
//! ```text
//! circt-opt design.mlir --export-verilog -o /dev/null > design.sv
//! ```
//!
//! No CIRCT library is linked: the compiler only writes text, and the CIRCT
//! version used to lower it is part of the evidence record.

use crate::hir::{BinOp, Expr, Module};
use std::fmt::Write;

pub fn emit(m: &Module) -> String {
    let mut out = String::new();
    out.push_str(
        "// Generated from EXPERIMENTAL AttoLang hardware subset (CIRCT hw/comb dialects)\n",
    );
    let checked = m.body.may_fault();
    out.push_str(if checked {
        "// Checked unsigned arithmetic: on overflow out_fault is 1 and out_result is 0\n"
    } else {
        "// Unsigned arithmetic wraps at output width\n"
    });
    let mut ports: Vec<String> = m
        .inputs
        .iter()
        .map(|p| format!("in %in_{} : i{}", p.name, p.width))
        .collect();
    ports.push(format!("out out_result : i{}", m.result_width));
    if checked {
        ports.push("out out_fault : i1".into());
    }
    let _ = writeln!(out, "hw.module @ores_{}({}) {{", m.name, ports.join(", "));
    let mut body = Body {
        out: &mut out,
        next: 0,
    };
    let w = m.result_width;
    match body.value(&m.body) {
        (value, None) => {
            let _ = writeln!(out, "  hw.output {} : i{}", value, w);
        }
        (value, Some(fault)) => {
            let zero = body.op(format!("hw.constant {}", constant(0, w)));
            let gated = body.op(format!("comb.mux {}, {}, {} : i{}", fault, zero, value, w));
            let _ = writeln!(out, "  hw.output {}, {} : i{}, i1", gated, fault, w);
        }
    }
    out.push_str("}\n");
    out
}

struct Body<'a> {
    out: &'a mut String,
    next: usize,
}

impl Body<'_> {
    /// Emit one operation and return its new SSA value.
    fn op(&mut self, text: String) -> String {
        let name = format!("%{}", self.next);
        self.next += 1;
        let _ = writeln!(self.out, "  {} = {}", name, text);
        name
    }

    fn either(&mut self, a: Option<String>, b: Option<String>) -> Option<String> {
        match (a, b) {
            (Some(a), Some(b)) => Some(self.op(format!("comb.or {}, {} : i1", a, b))),
            (a, b) => a.or(b),
        }
    }

    /// Emit operations for `e` in post-order. Returns its value and, if it can
    /// fault, an `i1` that is set when computing it overflows.
    fn value(&mut self, e: &Expr) -> (String, Option<String>) {
        match e {
            Expr::Input { name, .. } => (format!("%in_{}", name), None),
            Expr::Literal { value, width } => (
                self.op(format!("hw.constant {}", constant(*value, *width))),
                None,
            ),
            Expr::Mux {
                lhs,
                rhs,
                yes,
                no,
                width,
            } => {
                let (a, fa) = self.value(lhs);
                let (b, fb) = self.value(rhs);
                let pred = self.op(format!("comb.icmp eq {}, {} : i{}", a, b, lhs.width()));
                let (y, fy) = self.value(yes);
                let (n, fnn) = self.value(no);
                let v = self.op(format!("comb.mux {}, {}, {} : i{}", pred, y, n, width));
                // Only the selected arm can fault.
                let arm = if fy.is_none() && fnn.is_none() {
                    None
                } else {
                    let fy = fy.unwrap_or_else(|| self.op("hw.constant false".into()));
                    let fnn = fnn.unwrap_or_else(|| self.op("hw.constant false".into()));
                    Some(self.op(format!("comb.mux {}, {}, {} : i1", pred, fy, fnn)))
                };
                let operands = self.either(fa, fb);
                (v, self.either(operands, arm))
            }
            Expr::Binary {
                op,
                lhs,
                rhs,
                width,
            } => {
                let (a, fa) = self.value(lhs);
                let (b, fb) = self.value(rhs);
                let operands = self.either(fa, fb);
                let name = mnemonic(*op);
                if !op.is_checked() {
                    let v = self.op(format!("comb.{} {}, {} : i{}", name, a, b, width));
                    return (v, operands);
                }
                // One extra bit holds the carry or borrow.
                let zero = self.op("hw.constant false".into());
                let a = self.op(format!("comb.concat {}, {} : i1, i{}", zero, a, width));
                let b = self.op(format!("comb.concat {}, {} : i1, i{}", zero, b, width));
                let wide = width + 1;
                let t = self.op(format!("comb.{} {}, {} : i{}", name, a, b, wide));
                let v = self.op(format!(
                    "comb.extract {} from 0 : (i{}) -> i{}",
                    t, wide, width
                ));
                let f = self.op(format!(
                    "comb.extract {} from {} : (i{}) -> i1",
                    t, width, wide
                ));
                (v, self.either(operands, Some(f)))
            }
        }
    }
}

fn mnemonic(op: BinOp) -> &'static str {
    match op {
        BinOp::Add | BinOp::WrappingAdd => "add",
        BinOp::Sub | BinOp::WrappingSub => "sub",
        BinOp::And => "and",
        BinOp::Or => "or",
        BinOp::Xor => "xor",
    }
}

/// `hw.constant` operand in CIRCT's canonical form: `true`/`false` for i1,
/// otherwise the signed (two's complement) decimal value of the bits.
fn constant(value: u64, width: u32) -> String {
    if width == 1 {
        return if value == 1 {
            "true".into()
        } else {
            "false".into()
        };
    }
    let signed = if width < 64 && value >= 1u64 << (width - 1) {
        value as i128 - (1i128 << width)
    } else if width == 64 {
        value as i64 as i128
    } else {
        value as i128
    };
    format!("{} : i{}", signed, width)
}

#[cfg(test)]
mod tests {
    use super::constant;

    #[test]
    fn constants_use_canonical_signed_form() {
        assert_eq!(constant(0, 1), "false");
        assert_eq!(constant(1, 1), "true");
        assert_eq!(constant(5, 8), "5 : i8");
        assert_eq!(constant(127, 8), "127 : i8");
        assert_eq!(constant(128, 8), "-128 : i8");
        assert_eq!(constant(255, 8), "-1 : i8");
        assert_eq!(constant(u64::MAX, 64), "-1 : i64");
        assert_eq!(constant(i64::MAX as u64, 64), "9223372036854775807 : i64");
    }
}
