# Decision 2027-01-01 — How the native actor image may grow

**Status:** Normative from 2027-01-01. The language owner was asked whether to accept the
rules proposed for S-81, with a recommendation to accept them, and told the agent to go
ahead. The owner can change them. Resolves the first part of S-81.

## Rules

They cover the image of an int-only actor and its
[interface files](../proposals/actor-image-interface-v1.md).

1. The descriptor stays at eight words and a field at five.
2. Anything new gets its own exported table. Its first word is its size in bytes. A host
   that does not know the table ignores it.
3. If ignoring an addition would change what the actor does, the image also sets a new flag
   bit, and a host refuses an image with a flag it does not know.
4. A new flag reaches hosts first and compilers second.
5. A new key in an interface file needs a new `profile` or `format` value.

## Why

Hosts read a fixed number of words and compare the interface files whole. Any change to
either would otherwise need a second version, and every host would have to support both.

## Still open

- Whether the polyglot host keeps the suffix `.attoabi` for its own, different JSON.
- What an `.attoi` file contains, and whether it is text.
