use atto_hdl::{compile, hir::EvalError, parse, Emit};

#[test]
fn ordered_equal_width_selection() {
    let source = "pub fnc pick(u8 x): u8 { return (unless x neq 0 then x, 41; elif x neq 7 then x; x + 1 else 2, 88; fi) + 1; }";
    let module = parse(source).unwrap();
    for x in 0..=255 {
        let expected = match x {
            0 => Ok(42),
            7 => Ok(89),
            254.. => Err(EvalError::Fault),
            _ => Ok(x + 2),
        };
        assert_eq!(module.evaluate(&[x]), expected);
    }
    let mlir = compile(source, Emit::Mlir).unwrap();
    // Two for the value, two for the fault of the selected arm, one to zero
    // the result on a fault.
    assert_eq!(mlir.matches("comb.mux").count(), 5);
    assert_eq!(mlir.matches("comb.icmp eq").count(), 2);
    for expr in [
        "if x eq x then x else missing; 0 fi",
        "if x eq x then 1, else x fi",
        "if x eq x then x else x + y; 0 fi",
        "if x eq x then x else 2; noisy(x); 0 fi",
        "if x then x else 0 fi",
        "if x eq 0 then x fi",
        "if x eq 0 then 42 else noisy(x) fi",
        "if x eq x then x else y fi",
        "if x eq y then x else x fi",
    ] {
        assert!(parse(&format!(
            "pub fnc bad(u8 x, u16 y): u8 {{ return {expr}; }}"
        ))
        .is_err());
    }
}
