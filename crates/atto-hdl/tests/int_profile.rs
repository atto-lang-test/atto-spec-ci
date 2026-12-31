//! The `int` profile: signed 64-bit `int`, `bool`, and several functions per
//! file. Proofs over all inputs, against real tools, are in `circt.rs`.

use atto_hdl::int_hir::{EvalError, Value};
use atto_hdl::{compile, compile_int, parse_int, Emit};

const CORE_TYPES: &str = include_str!("../../../core/types.atto");
const EDGES: [i128; 9] = [
    i64::MIN as i128,
    i64::MIN as i128 + 1,
    -4294967296,
    -1,
    0,
    1,
    4294967296,
    i64::MAX as i128 - 1,
    i64::MAX as i128,
];

fn code(source: &str) -> &'static str {
    let error = parse_int(source).expect_err(source);
    for emit in [Emit::SystemVerilog, Emit::Mlir] {
        assert!(compile_int(source, emit).is_err());
    }
    error.code
}

fn eval(source: &str, args: &[Value]) -> Result<Value, EvalError> {
    parse_int(source).expect(source).functions()[0].evaluate(args)
}

#[test]
fn core_types_matches_exact_integer_ranges() {
    let library = parse_int(CORE_TYPES).unwrap();
    assert_eq!(library.functions().len(), 13);
    let call = |name: &str, args: &[Value]| library.function(name).unwrap().evaluate(args);
    for (name, value) in [
        ("int_value_bits", 64),
        ("bool_value_bits", 1),
        ("byte_value_bits", 8),
        ("int_min_value", i64::MIN),
        ("int_max_value", i64::MAX),
    ] {
        assert_eq!(call(name, &[]), Ok(Value::Int(value)), "{name}");
    }
    let two = |bits: u32| 1i128 << bits;
    for (name, low, high) in [
        ("fits_i8", -two(7), two(7) - 1),
        ("fits_i16", -two(15), two(15) - 1),
        ("fits_i32", -two(31), two(31) - 1),
        ("fits_i64", -two(63), two(63) - 1),
        ("fits_u8", 0, two(8) - 1),
        ("fits_u16", 0, two(16) - 1),
        ("fits_u32", 0, two(32) - 1),
        ("fits_u64", 0, two(64) - 1),
    ] {
        let near = [low - 1, low, low + 1, high - 1, high, high + 1];
        for v in near.into_iter().chain(EDGES) {
            let Ok(input) = i64::try_from(v) else {
                continue;
            };
            let expected = Value::Bool(low <= v && v <= high);
            assert_eq!(
                call(name, &[Value::Int(input)]),
                Ok(expected),
                "{name}({v})"
            );
        }
    }
}

#[test]
fn arithmetic_faults_exactly_when_the_result_leaves_i64() {
    for (op, exact) in [
        ("+", (|a, b| a + b) as fn(i128, i128) -> i128),
        ("-", |a, b| a - b),
    ] {
        let source = format!("fnc f(int a, int b): int {{ return a {op} b; }}");
        for a in EDGES {
            for b in EDGES {
                let args = [Value::Int(a as i64), Value::Int(b as i64)];
                let expected = i64::try_from(exact(a, b))
                    .map(Value::Int)
                    .map_err(|_| EvalError::Fault);
                assert_eq!(eval(&source, &args), expected, "{a} {op} {b}");
            }
        }
    }
    let negate = "fnc f(int a): int { return -a; }";
    assert_eq!(eval(negate, &[Value::Int(7)]), Ok(Value::Int(-7)));
    let min = [Value::Int(i64::MIN)];
    assert_eq!(eval(negate, &min), Err(EvalError::Fault));
}

#[test]
fn logic_short_circuits_past_a_fault() {
    let max = [Value::Int(i64::MAX)];
    for (source, expected) in [
        ("a < 9 && a + 1 > 0", Ok(Value::Bool(false))),
        ("a > 9 && a + 1 > 0", Err(EvalError::Fault)),
        ("a > 9 || a + 1 > 0", Ok(Value::Bool(true))),
        ("a < 9 or a + 1 > 0", Err(EvalError::Fault)),
        ("a + 1 > 0 and false", Err(EvalError::Fault)),
    ] {
        let source = format!("fnc f(int a): bool {{ return {source}; }}");
        assert_eq!(eval(&source, &max), expected, "{source}");
    }
}

#[test]
fn precedence_and_spellings() {
    let b = Value::Bool;
    for (expr, expected) in [
        ("true || false && false", true),
        ("(true || false) && false", false),
        ("!false && false", false),
        ("!(false && false)", true),
        ("1 + 2 == 3 && 5 - 2 - 1 == 2", true),
        ("- 3 < -2", true),
        ("-9223372036854775808 == -9223372036854775807 - 1", true),
        ("true != false == true", false),
    ] {
        let source = format!("fnc f(): bool {{ return {expr}; }}");
        if expr == "true != false == true" {
            assert_eq!(code(&source), "HDL_SYNTAX", "comparisons do not chain");
            continue;
        }
        assert_eq!(eval(&source, &[]), Ok(b(expected)), "{expr}");
    }
    let canonical = compile_int(
        "fnc f(int a, bool b) -> bool { return a > 1 && !b; }",
        Emit::SystemVerilog,
    );
    for source in [
        "pub fnc f(a: int, b: bool): bool { ^ a > 1 and !b; }",
        "fnc f(i64 a, bool b): bool { return (a > 1) && (!b); }",
        "fnc f(int64 a, b: bool) -> bool { return a > 1 && !b; }",
    ] {
        assert_eq!(compile_int(source, Emit::SystemVerilog), canonical);
    }
}

#[test]
fn unsupported_or_ill_typed_source_is_rejected() {
    for (expected, source) in [
        ("HDL_SYNTAX", ""),
        ("HDL_SYNTAX", "use namespace n;"),
        (
            "HDL_NAMESPACE_DUPLICATE",
            "use namespace a; use namespace b; fnc f(): int { return 1; }",
        ),
        (
            "HDL_NAMESPACE_DUPLICATE",
            "use namespace a; fnc f(): int { return 1; } use namespace b;",
        ),
        (
            "HDL_NAMESPACE_HEADER_ORDER",
            "fnc f(): int { return 1; } use namespace b;",
        ),
        (
            "HDL_DUPLICATE",
            "fnc f(): int { return 1; } fnc f(): int { return 2; }",
        ),
        ("HDL_DUPLICATE", "fnc f(int a, bool a): int { return 1; }"),
        ("HDL_TYPE", "fnc f(): void { return 7; }"),
        ("HDL_TYPE", "fnc f(u8 a): int { return 1; }"),
        ("HDL_RETURN_TYPE", "fnc f(): bool { return 1; }"),
        ("HDL_RETURN_TYPE", "fnc f(bool a): int { return a; }"),
        ("HDL_MISMATCH", "fnc f(int a): bool { return !a; }"),
        ("HDL_MISMATCH", "fnc f(int a): bool { return a && true; }"),
        ("HDL_MISMATCH", "fnc f(int a): bool { return true || a; }"),
        ("HDL_MISMATCH", "fnc f(bool a): int { return a + 1; }"),
        ("HDL_MISMATCH", "fnc f(bool a): int { return -a; }"),
        ("HDL_MISMATCH", "fnc f(bool a): bool { return a < true; }"),
        (
            "HDL_MISMATCH",
            "fnc f(bool a, int b): bool { return a == b; }",
        ),
        (
            "HDL_LITERAL_RANGE",
            "fnc f(): int { return 9223372036854775808; }",
        ),
        (
            "HDL_LITERAL_RANGE",
            "fnc f(): int { return -9223372036854775809; }",
        ),
        ("HDL_LITERAL_RANGE", "fnc f(): int { return 007; }"),
        (
            "HDL_CONSTANT_OVERFLOW",
            "fnc f(): int { return 9223372036854775807 + 1; }",
        ),
        (
            "HDL_CONSTANT_OVERFLOW",
            "fnc f(): int { return -(-9223372036854775808); }",
        ),
        ("HDL_UNBOUND", "fnc f(): int { return a; }"),
        (
            "HDL_CALL_UNSUPPORTED",
            "fnc g(): int { return 1; } fnc f(): int { return g(); }",
        ),
        ("HDL_RESERVED", "fnc module(): int { return 1; }"),
        ("HDL_IDENT", "fnc f(int true): int { return 1; }"),
        ("HDL_TOKEN", "fnc f(int a): int { return a * 2; }"),
        ("HDL_SYNTAX", "fnc f(int a): bool { return a <-1; }"),
        ("HDL_SYNTAX", "fnc f(int a): int { return a & 1; }"),
        ("HDL_SYNTAX", "fnc f(int a): int { return a; return a; }"),
        ("HDL_EXECUTION_DOMAIN", "fnc f(int gpu): int { return 1; }"),
        ("HDL_SYNTAX", "fnc f(): int { return 1;"),
    ] {
        assert_eq!(code(source), expected, "{source}");
    }
}

#[test]
fn hostile_nesting_is_bounded() {
    let f = |body: String| format!("fnc f(int a): int {{ return {body}; }}");
    assert_eq!(code(&f("(".repeat(4000))), "HDL_DEPTH");
    assert_eq!(code(&f(format!("{}a", "- ".repeat(4000)))), "HDL_DEPTH");
    assert_eq!(code(&f(format!("a{}", " + a".repeat(400)))), "HDL_DEPTH");
    assert_eq!(
        code(&f(format!("a{}", " + a".repeat(1500)))),
        "HDL_EXPR_LIMIT"
    );
    parse_int(&f(format!("a{}", " + a".repeat(60)))).unwrap();
}

#[test]
fn a_fault_port_appears_only_where_arithmetic_can_overflow() {
    let core = compile_int(CORE_TYPES, Emit::SystemVerilog).unwrap();
    assert_eq!(core.matches("endmodule").count(), 13);
    assert!(!core.contains("    output logic out_fault"));
    let source = "fnc f(int a): int { return a + 1; }";
    assert_eq!(
        compile_int(source, Emit::SystemVerilog).unwrap(),
        "// Generated from EXPERIMENTAL AttoLang hardware subset (int profile)\n\
         // int is signed 64-bit and bool is one bit\n\
         // Checked arithmetic: on overflow out_fault is 1 and out_result is 0\n\
         \n\
         module ores_f(\n\
         \x20   input logic signed [63:0] in_a,\n\
         \x20   output logic signed [63:0] out_result,\n\
         \x20   output logic out_fault\n\
         );\n\
         \x20   wire signed [64:0] t_0 = in_a + 64'sh0000000000000001;\n\
         \x20   wire signed [63:0] v_0 = t_0[63:0];\n\
         \x20   assign out_fault = (t_0[64] ^ t_0[63]);\n\
         \x20   assign out_result = out_fault ? 64'sd0 : v_0;\n\
         endmodule\n"
    );
}

/// The profiles stay separate: neither one silently accepts the other's source.
#[test]
fn profiles_do_not_overlap() {
    let scalar = "fnc f(u8 a, u8 b): u8 { return a + b; }";
    compile(scalar, Emit::SystemVerilog).unwrap();
    assert_eq!(code(scalar), "HDL_TYPE");
    let error = compile(CORE_TYPES, Emit::SystemVerilog).unwrap_err();
    assert_eq!(error.code, "HDL_TOKEN");
}
