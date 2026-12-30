# Checked String scalar snapshots and owned array replacement (v1 proposal)

**Status: proposed portable target.** The shared Atto standard-library text conversion and strict JSON sources already require a Unicode scalar snapshot. This proposal records the companion checked conversion and array replacement contracts used by the native CLI candidates; it does not amend the existing Unicode/ownership decisions or certify a backend from parser acceptance.

## String scalar operations

```atto
val source = "café 😀";
val points = source.codepoints();
val Result<String, Error> decoded = String.from_codepoints(borrow! points);
```

`String.codepoints()` creates a fresh, owned `Array<int>` of Unicode scalar values in source order. It is an allocator-facing operation. It does not return UTF-8 bytes, UTF-16 code units, grapheme clusters, or a loan into the String's storage. A valid input containing an astral scalar contributes exactly one element. Embedded U+0000 is a valid scalar and is preserved. No normalization, replacement characters, case mapping, or locale-dependent transformation is implicit. An invalid host String representation must fail at its trusted admission/conversion boundary; it must not expose a lone surrogate as successful portable text.

`String.from_codepoints(borrow! Array<int> points) -> Result<String, Error>` accepts only Unicode scalars in `0..=0x10FFFF`, excluding `0xD800..=0xDFFF`. It validates the input and the representable encoded length before committing an owned UTF-8 String. Empty input returns the empty String. Invalid scalar inputs return an ordinary checked Error; a backend may add a stable diagnostic subtype, but cannot silently substitute U+FFFD, truncate, reinterpret signed elements as bytes, or return a successful empty result. A checked resource failure or fatal allocator outcome follows the existing allocation policy. The borrowed scalar array remains valid and unchanged after either ordinary outcome.

Conversion must obey the existing region, ownership, allocation and effect contracts. Neither operation implies host GC or reflection. AOT code may call a trusted bounded codec operating on the verified scalar and String representations, without exposing raw memory addresses as guest values.

## Checked replacement of an owned array slot

For an owned mutable `Array<T>`, `array.set(index, value)` replaces exactly one existing element. It does not grow the array, append, or shift subsequent slots. `index` uses the existing checked array index semantics; an invalid index fails before writing any slot. The checker enforces exclusive receiver access and the formal's existing copy/take policy. For a move-only value, the explicit source move is `array.set(index, take! value)`.

The replacement transfers the admitted new value into the array's owning region and retires the previous owned payload exactly once. Any failure after argument evaluation must clean already-transferred temporaries through the existing abort/unwind rules; it must not leak or partially overwrite an old slot. No live borrow or read projection into the replaced slot may escape the operation's permitted lifetime. Failed bounds or ownership proof cannot manufacture a dangling alias. Repeated replacement of a bounded ring must reclaim retired payload bytes rather than retaining an unbounded append-only history.

## Acceptance and evidence

Use the same actual guest source for empty and mixed ASCII/multibyte/astral/NUL round trips, invalid scalar integers (negative, surrogates, above Unicode), independent mutable scalar snapshots, valid fixed-size owned-array replacement and repeated eviction, plus checked bounds/overlapping-borrow negatives. Execute source-compiled AOT artifacts, preserve region and allocation accounting, and verify sanitizer coverage for native profiles. No source-free model or successful typecheck substitutes for guest execution. Tests must retain exact source, compiler and runtime commits and executable identities; each backend reports its own status.

The CLI's `atto-common-source` `std/json_text_object` module uses these operations for strict bounded JSON text-object parsing and serialization. Its application cache owns a fixed-size `Array<LogEntry>` and uses checked replacement for circular eviction. Actual Cranelift, LLVM and .NET NativeAOT source fixtures have exercised valid round trips, JSON surrogate rejection, ownership-safe snapshots and bounded log-window eviction; exact cross-backend source-primitive negatives remain part of the executable conformance gate.
