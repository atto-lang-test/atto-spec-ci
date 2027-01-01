# Generic enums: writing and inferring the type arguments of a variant

Status: **PROPOSED** (2027-01-01). The language owner has not decided it.

## Motivation

The [grammar](../grammar/grammar.ebnf) already lets an enum have type
parameters, and [functors and nested ADTs](../spec/23-functors-and-nested-adts.md)
builds on them. No text says how a program makes a value of one. `Option` and
`Result` do not answer it, because their constructors are built in.

## Source

```atto
define enum Poll<T> {
    Ready { value: T },
    Pending
}

fnc or_else<T>(Poll<T> poll, T other): T {
    return match poll over on Ready { value } -> value, on Pending -> other end;
}

val a = Poll<int>.Ready { value: 7 };      // written
let Poll<int> b = Poll.Pending;            // from the expected type
val c = Poll.Ready { value: 7 };           // from the fields: Poll<int>
// val d = Poll.Pending;                   // rejected: nothing says what T is
```

## What is already decided

- `define enum Name<T>` is in the grammar. Its type arguments follow the
  [binding rules](../spec/02-types-and-patterns.md#named-generic-type-parameters-and-specialization-v1-target)
  of every other generic declaration: by position, by name, then defaults.
- Construction needs qualification "unless its expected enum type is
  unambiguous" ([typed enum patterns](../spec/27-typed-enum-pattern-aliases.md)).
- Inference may use known argument types and an unambiguous expected type
  ([generic callables](../language/generic-callables-v1.md#binding-and-inference)).

## What this proposes

1. **Written form.** The type arguments follow the enum name, before the dot:
   `Poll<int>.Ready { value: 7 }`, `Poll<int>.Pending`. They are not written
   after the variant.
2. **Inferred form.** In `Poll.Ready { value: e }`, an expected type that is a
   `Poll` decides every parameter. The fields are then checked against it and
   never change it. Without an expected type, the field values decide.
3. **Defaults** apply only to a parameter that neither says anything about.
4. **Nothing else counts as evidence.** A later use of the variable does not. A
   parameter that stays unknown is an error, which names the parameter.
5. **Patterns** may name the enum without type arguments, `on Poll.Ready { value }`.
   The matched value already has one concrete type.
6. **Identity.** `Poll<int>` and `Poll<bool>` are different types. Two enums with
   the same name in different files stay different, also as type arguments.

Grammar, added to the primary expressions:

```ebnf
variant_owner = named_type [ "<" type_arg { "," type_arg } ">" ] ;
variant_value = variant_owner "." identifier [ variant_arguments ] ;
```

A `.` directly after the closing `>` cannot continue a comparison, so
`a < b` keeps its meaning.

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
| `define enum Two<T, T> { A }` | a parameter is declared twice |

## Not proposed here

- A variant without its enum name, such as `let Poll<int> p = Ready { value: 1 };`.
- Enums that contain themselves, such as `Tree<T>`. They need a rule for who owns
  the nested value.
- Methods of enums, and derived `map`.

## Formatter

The formatter keeps the form that was written. It must not add or remove type
arguments.

## Evidence

One compiler, atto-source.cranelift, has an implementation in review. Its pull
request lists the commit and the programs that were run. No other backend has
been tested with these programs.
