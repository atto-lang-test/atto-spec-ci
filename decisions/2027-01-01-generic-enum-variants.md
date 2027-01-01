# Decision 2027-01-01: type arguments of a generic enum's variant

**Status:** Draft. The language owner decided on 2027-01-01 that
`Poll<int>.Ready` is valid, that an expected type decides the type arguments, and
that there is a second way to write them, and suggested `with` for it. The exact
form in rule 2 waits for the owner's confirmation.

## Why

The [grammar](../grammar/grammar.ebnf) already lets an enum have type
parameters, and [functors and nested ADTs](../spec/23-functors-and-nested-adts.md)
builds on them. No text said how a program makes a value of one. `Option` and
`Result` do not answer it, because their constructors are built in.

## Source

```atto
define enum Poll<T> {
    Ready { value: T },
    Pending
}
define enum Either<L, R> {
    Left { value: L },
    Right { value: R }
}

fnc or_else<T>(Poll<T> poll, T other): T {
    return match poll over on Ready { value } -> value, on Pending -> other end;
}

val a = Poll<int>.Ready { value: 7 };      // written after the enum
val e = Poll.Pending with {T=int};         // written in a clause
val f = Either.Left { value: 7 } with {R=String}; // one written, L from the field
let Poll<int> b = Poll.Pending;            // from the expected type
val c = Poll.Ready { value: 7 };           // from the fields: Poll<int>
// val d = Poll.Pending;                   // rejected: nothing says what T is
```

## What was already decided

- `define enum Name<T>` is in the grammar. Its type arguments follow the
  [binding rules](../spec/02-types-and-patterns.md#named-generic-type-parameters-and-specialization-v1-target)
  of every other generic declaration: by position, by name, then defaults.
- Construction needs qualification "unless its expected enum type is
  unambiguous" ([typed enum patterns](../spec/27-typed-enum-pattern-aliases.md)).
- Inference may use known argument types and an unambiguous expected type
  ([generic callables](../language/generic-callables-v1.md#binding-and-inference)).

## Rule

1. **After the enum.** `Poll<int>.Ready { value: 7 }`, `Poll<int>.Pending`.
2. **In a clause.** `Poll.Pending with {T=int}`,
   `Poll.Ready { value: 7 } with {T=int}`. The clause names type parameters of the
   enum, in any order. Both forms mean the same and give the same type. Writing
   both at once is an error.
3. **Left out.** Both forms may leave type arguments out. An expected type that is a `Poll` decides what is not written. The fields
   are then checked against it and never change it. Without an expected type, the
   field values decide.
4. **Defaults** apply only to a parameter that neither says anything about.
5. **Nothing else counts as evidence.** A later use of the variable does not. A
   parameter that stays unknown is an error, which names the parameter.
6. **Patterns** may name the enum without type arguments, `on Poll.Ready { value }`.
   The matched value already has one concrete type.
7. **Identity.** `Poll<int>` and `Poll<bool>` are different types. Two enums with
   the same name in different files stay different, also as type arguments.

The grammar productions are `generic_variant` and `variant_with`.

## The clause

It is the compile-time clause that literals already have, `[1, 2, 3] with {type=int}`
([parametric bundles](../language/parametric-bundles-inference-v1.md)), with the
names of the enum's own type parameters. It evaluates nothing.

- **It is not a copy-update.** `=` gives a type argument. `:` gives a field of a
  copy, as in `value with {age: 31}`
  ([copy-update](../language/with-copy-update-v1.md)).
- **It follows only a variant.** After a call, `with { name = "w"; }` holds options,
  as for [`thread.create`](../spec/30-native-threads.md). A generic call keeps
  `f<int>(x)`.
- **It binds like the copy-update,** to the value before it:
  `a eq Poll.Pending with {T=int}` compares `a` with the whole variant.

## Other languages

| Language | Type arguments of a variant |
| --- | --- |
| Scala 3 | After a case with fields, `Poll.Ready[Int](7)`: a case [copies the type parameters](https://docs.scala-lang.org/scala3/reference/enums/desugarEnums.html) of its enum |
| Pony | After the name that is made, [`Foo[U32]`](https://tutorial.ponylang.io/generics/index.html) |
| Gleam | Never at the value; only as an annotation, [`Option(Int)`](https://tour.gleam.run/everything/) |

Gleam's way is the expected type of rule 3. Scala's, `Poll.Ready<int>`, was tried
and not taken: it looks almost like the first form, and a `<` after a value is
easily read as a comparison.

## Ownership, actors and upgrades

- A concrete copy follows the payload rules of an enum that is not generic.
  Being generic grants no copying, sharing or sending.
- `Poll<int>` is plain data exactly when the same enum written with `int` is, so
  the [actor rule](../decisions/2026-12-31-plain-data-enums-in-actors.md) applies
  to each copy.
- The name of a copy in an actor contract MUST be made from declared names and
  type arguments. It must not depend on file order or on other imports.
  Otherwise an unrelated import makes a hot upgrade refuse an unchanged actor.

## Rejected programs

| Program | Reason |
| --- | --- |
| `val d = Poll.Pending;` | `T` is unknown |
| `let Poll<int> p = Poll.Ready { value: "a" };` | the field does not have the expected type |
| `let Poll<int> p = Poll<bool>.Pending;` | different types |
| `Poll<int, int>.Pending` | too many type arguments |
| `Poll<int>.Pending with {T=int}` | written twice |
| `identity(42) with {T=int}` | the clause follows only a variant |
| `Either.Left { value: 7 } with {R=bool}` where `Either<int, int>` is expected | different types |
| `define enum Two<T, T> { A }` | a parameter is declared twice |

## Not decided here

- A variant without its enum name, such as `let Poll<int> p = Ready { value: 1 };`.
- Enums that contain themselves, such as `Tree<T>`. They need a rule for who owns
  the nested value.
- Methods of enums, and derived `map`.

## Formatter

The formatter keeps the form that was written. It must not add, move or remove
type arguments.

## Support

| Backend | State |
| --- | --- |
| Cranelift | After the enum: merged ([#1302](https://github.com/atto-lang/atto-source.cranelift/pull/1302)). The clause: in review ([#1307](https://github.com/atto-lang/atto-source.cranelift/pull/1307)) |
| LLVM, Java, Graal, .NET, rs | Not checked for this decision |
