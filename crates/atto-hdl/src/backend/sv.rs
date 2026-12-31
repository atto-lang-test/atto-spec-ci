//! SystemVerilog back end. Output is byte-identical to `emitSystemVerilog`
//! in `src/compiler.mjs` for the scalar profile, so the existing Icarus and
//! Yosys evidence applies unchanged.

use crate::hir::{Expr, Module};
use std::fmt::Write;

pub fn emit(m: &Module) -> String {
    if m.body.may_fault() {
        return emit_checked(m);
    }
    let mut ports: Vec<String> = m
        .inputs
        .iter()
        .map(|p| format!("    input logic [{}:0] in_{}", p.width - 1, p.name))
        .collect();
    ports.push(format!(
        "    output logic [{}:0] out_result",
        m.result_width - 1
    ));
    let mut out = String::new();
    out.push_str("// Generated from EXPERIMENTAL Oreslang hardware subset\n");
    out.push_str("// Unsigned arithmetic wraps at output width\n");
    let _ = write!(out, "module ores_{}(\n{}\n);\n", m.name, ports.join(",\n"));
    let _ = write!(
        out,
        "    assign out_result = {};\nendmodule\n",
        render(&m.body)
    );
    out
}

/// Each checked operation gets a wire one bit wider than its operands, whose
/// top bit is the carry or borrow. Only a selected mux arm can fault.
fn emit_checked(m: &Module) -> String {
    let mut out = String::from(
        "// Generated from EXPERIMENTAL Oreslang hardware subset\n\
         // Checked unsigned arithmetic: on overflow out_fault is 1 and out_result is 0\n",
    );
    let _ = writeln!(out, "module ores_{}(", m.name);
    for p in &m.inputs {
        let _ = writeln!(out, "    input logic [{}:0] in_{},", p.width - 1, p.name);
    }
    let _ = write!(
        out,
        "    output logic [{}:0] out_result,\n    output logic out_fault\n);\n",
        m.result_width - 1
    );
    let mut wires = Vec::new();
    let (value, fault) = lower(&m.body, &mut wires);
    for wire in wires {
        out.push_str(&wire);
    }
    let _ = write!(
        out,
        "    assign out_fault = {};\n    assign out_result = out_fault ? {}'d0 : {};\nendmodule\n",
        fault.expect("a checked module has a fault condition"),
        m.result_width,
        value
    );
    out
}

fn either<const N: usize>(faults: [Option<String>; N]) -> Option<String> {
    faults
        .into_iter()
        .flatten()
        .reduce(|a, b| format!("({} | {})", a, b))
}

/// Returns the value and the condition under which computing it faults.
fn lower(e: &Expr, wires: &mut Vec<String>) -> (String, Option<String>) {
    match e {
        Expr::Input { .. } | Expr::Literal { .. } => (render(e), None),
        Expr::Mux {
            lhs, rhs, yes, no, ..
        } => {
            let (a, fa) = lower(lhs, wires);
            let (b, fb) = lower(rhs, wires);
            let (y, fy) = lower(yes, wires);
            let (n, fnn) = lower(no, wires);
            let cond = format!("({} == {})", a, b);
            let arm = (fy.is_some() || fnn.is_some()).then(|| {
                let or_zero = |f: Option<String>| f.unwrap_or_else(|| "1'b0".into());
                format!("({} ? {} : {})", cond, or_zero(fy), or_zero(fnn))
            });
            (format!("({} ? {} : {})", cond, y, n), either([fa, fb, arm]))
        }
        Expr::Binary {
            op,
            lhs,
            rhs,
            width,
        } => {
            let (a, fa) = lower(lhs, wires);
            let (b, fb) = lower(rhs, wires);
            if !op.is_checked() {
                return (format!("({} {} {})", a, op.symbol(), b), either([fa, fb]));
            }
            let t = format!("t_{}", wires.len());
            wires.push(format!(
                "    wire [{}:0] {} = {{1'b0, {}}} {} {{1'b0, {}}};\n",
                width,
                t,
                a,
                op.symbol(),
                b
            ));
            (
                format!("{}[{}:0]", t, width - 1),
                either([fa, fb, Some(format!("{}[{}]", t, width))]),
            )
        }
    }
}

fn render(e: &Expr) -> String {
    match e {
        Expr::Input { name, .. } => format!("in_{}", name),
        Expr::Literal { value, width } => format!("{}'d{}", width, value),
        Expr::Mux {
            lhs, rhs, yes, no, ..
        } => format!(
            "(({} == {}) ? {} : {})",
            render(lhs),
            render(rhs),
            render(yes),
            render(no)
        ),
        Expr::Binary { op, lhs, rhs, .. } => {
            format!("({} {} {})", render(lhs), op.symbol(), render(rhs))
        }
    }
}
