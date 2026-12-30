// Checks grammar/grammar.ebnf against examples taken from the spec text.
// Every row names the document that decides it. These rows test the grammar
// only; they are not compiler evidence for any backend.
import assert from "node:assert/strict";
import test from "node:test";
import {Grammar} from "../tools/grammar-recognizer.mjs";

const grammar = Grammar.load();
const accept = (production, ...sources) => {
  for (const s of sources) assert.ok(grammar.accepts(production, s), `${production} must accept: ${s}`);
};
const reject = (production, ...sources) => {
  for (const s of sources) assert.ok(!grammar.accepts(production, s), `${production} must reject: ${s}`);
};

test("bitwise operators, shifts and comparisons nest in the normative order", () => {
  // language/bitwise-and-stream-operators-v1.md, spec/16. A production that
  // derives the operator as its own top level fixes where it binds.
  accept("shift", "1 + 2 <<< 3", "8 >>> 1 + 1", "-8 ashr 1"); // BW-009: (1 + 2) <<< 3
  reject("additive", "2 <<< 3", "1 + 2 <<< 3");
  accept("comparison", "a <<< 1 < b");
  accept("bit_and", "a & b eq c"); // a & (b eq c)
  reject("equality", "a & b eq c");
  accept("bit_xor", "a ^^ b & c");
  reject("bit_and", "a ^^ b");
  accept("bit_or", "a | b ^^ c");
  reject("bit_xor", "a | b");
  accept("logical_and", "a | b && c");
  reject("additive", "a & b", "a | b");
  accept("set_expr", "set x ashr= 1", "set x ^^= 3");
});

test("^^ is integer XOR and there is no infix Boolean xor", () => {
  accept("bit_xor", "12 ^^ 10");
  accept("expression", "Xor(a, b)", "a || b && c", "a or b and c");
  reject("expression", "a xor b", "12 ^ 10");
});

test("ranges bind below logical_or and do not chain", () => {
  // spec/23-range-iteration-and-value-blocks.md
  accept("range_expr", "a + 1..n", "1..=80", "a or b..c");
  reject("logical_or", "1..5");
  reject("expression", "1..3..5");
  accept("for_stmt", "for id in 1..1024 { visit(id); }");
});

test("conditional statements and values", () => {
  // spec/27-value-conditionals-and-do-if.md, spec/ifnot-unless.md
  accept("statement",
    "if ready { act(); } else { retry(); }",
    "if complete { break; }",
    "ifnot ready { retry(); }",
    "do nb { work(); }", // decisions/2026-12-22-suspension.md
    "unless should_stop { process_next(); }",
    "if true do break; fi",
    "ifnot true do break; fi",
    "unless false do break; fi",
    "do if ready then process(); else retry(); fi",
    "do ifnot ready then start_worker(); else notify_ready(); fi",
    "if first do process(); elif second do retry(); else do report(); fi");
  reject("statement",
    "if ready { act(); } fi",
    "if ready { act(); } else { retry(); } fi",
    "if ready do act();",
    "if ready { act(); } else retry(); fi");
  accept("expression",
    "if ready then 200 else 500 fi",
    "unless ready then 5 else 6 fi",
    "if x > 10 then const int twice = x * 2; twice + 1; elif x > 0 then x else 0 fi");
  reject("expression", "if ready then 7 fi");
});

test("ternary", () => {
  // spec/27-conditional-expression-modes.md
  accept("expression",
    "ready ? 200 : 500",
    "ready ? { return 200; } : { ^ 500; }",
    "a ? 1 : b ? 2 : 3");
  accept("statement", "return ready ? 1 : 2;", "val int w = ready ? 200 : 500;");
  reject("expression", "ready ? 200", "ready ? 200 :");
});

test("default belongs to switch, not to match", () => {
  // spec/01-source-and-syntax.md, language/typed-match-switch-arms-v1.md
  accept("expression",
    "match<int> x over on 1 -> 10, on _ -> 20 end",
    "switch<int> r over case Err(e) : int -> -3, case Ok(v) : int -> v + 1, default : int -> 0, end",
    "switch<int> r over on 1 -> 1, default -> 0 end");
  reject("expression",
    "match<int> x over on 1 -> 10, default -> 20 end",
    "match<int> x over on 1 -> 10, on default -> 20 end",
    "match<int> x over case 1 -> 10 end");
});

test("statement match arms close with end or braces", () => {
  // language/match-arm-delimiters-v1.md
  accept("statement",
    "match value over on 1 -> process(p); end on _ -> fallback(); end end",
    "do match value over on 1 -> { process(p); } on _ -> fallback(); end end",
    "do match value over on 1 -> { } on _ -> end end");
  reject("statement", "match value over on 1 -> process_one(); on _ -> fallback(); end");
});

test("set <- is the only simple reassignment", () => {
  // spec/27-optional-and-named-arguments.md, language/math-mutation-named-shapes-v1.md
  accept("statement",
    "set x <- x + 1;", "set self.f <- v;", "set x += 2;", "set x++;", "set --x;",
    "let y = set x++;", "let mut y = set x <- 20;",
    "set! x = 8;", // OBSERVED older spelling
    "m.set(k, v);");
  accept("expression",
    "foo(set x <- 4, x)", "foo(b: set x <- 10, a: set x += 2)", "foo(a: set x++, b: x)", "foo(x = 4, y: 8)");
  reject("statement", "set x = 4;", "set self.f = v;", "foo(set x = 4, x);", "let y = set x = 4;");
});

test("callable intrinsics have no identity of their own", () => {
  // language/explicit-invocation-v1.md
  accept("expression",
    "sub::ref", "ops.reflect::ref", "obj.arity::ref", "clock::do!", "foo::curry!", "f::arity!",
    "sub::partial(19, $)", "first::compose(twice)::and_then(ops.reflect)", "Colors::red");
  accept("statement", "f::do a, b;", "foo::partial ::, 5;", "inc::compose twice;", "foo 4, 5, 8;");
  reject("expression",
    "f::arity::ref", "sub::signature::ref", "sub::partial::ref", "f::compose::curry!",
    "f::ref!", "f::ref()", "foo::arity", "foo::signature");
  reject("statement", "f::do a, b", "f::ref x;", "f::compose::call::do! g;");
});

test("failure clauses pair their delimiters and allow one result position", () => {
  // language/checked-throws-annotation-v1.md
  const body = "{ return parse_config(read_file(path)); }";
  accept("function_decl",
    `pub fnc load_config(string path) -> Config throws IOError, ParseError raises RecoveryError ${body}`,
    `pub fnc load_config(string path) throws IOError, ParseError raises RecoveryError -> Config ${body}`,
    `pub fnc load_config(string path): Config throws(IOError) panics() ${body}`,
    `@Throws(IOError, ParseError) @Raises(RecoveryError) pub fnc load_config(string path) -> Config ${body}`);
  reject("function_decl",
    `pub fnc load_config(string path) -> Config throws(IOError ${body}`,
    `pub fnc load_config(string path) -> Config raises IOError) ${body}`,
    `pub fnc load_config(string path) -> Config throws IOError -> Config ${body}`,
    `pub fnc load_config(string path) throws IOError -> Config raises RecoveryError ${body}`);
});

test("integer literals may use single digit separators", () => {
  // spec/16-lexical-and-grammar-reference.md
  assert.deepEqual(grammar.tokenize("1_000").tokens.map((t) => t.kind), ["int"]);
  accept("expression", "1_000 + 42");
  reject("expression", "0x2A", "1_", "1__0");
  const literal = JSON.stringify(grammar.productions.get("integer_literal"));
  assert.ok(literal.includes('"_"'), "the integer_literal production itself admits the separator");
});

test("ownership operators at call sites", () => {
  // language/implicit-argument-borrow-v1.md
  accept("expression", "inspect(borrow! foo)", "adjust(borrow! mut foo)", "consume(take! foo)", "f(copy!! x)");
  accept("function_decl", "fnc adjust(mut Foo f): void { return; }", "fnc inspect(borrow! Foo f): int { return 1; }",
    "fnc identity(take! Foo owned): Foo { return owned; }");
});
