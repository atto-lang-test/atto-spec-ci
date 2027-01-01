# Interface files of a native int actor v1

Status: **PROPOSED**. Version 1 describes what two compilers already write; see [Evidence](#evidence). Version 2 is a proposal that no compiler implements.
Applies the names from [generated header profiles](../language/header-ratification-v1.md) to actors. The actor image itself belongs to [chapter 27, section 3](../spec/27-actor-heaps-stacks-and-hot-upgrade.md).

## Problem

A host that loads a compiled actor sees numbers and hashes. It cannot show a field's name, and it cannot know whether the actor ever replies. Someone planning an upgrade has the same problem without the source. Both compilers therefore write two text files next to the image, but until now their format was stated only in code comments and in the documents of each repository.

## Scope

An actor has these files exactly when it has a v1 native actor image:

- the program defines one actor, which receives `ActorMail<int>`;
- every field is an `int`;
- the actor does not suspend and is not isolated.

A compiler refuses anything else by name and writes no file. A file that left something out would read as if the actor did not have it.

Neither file is authority. Nothing in them proves which image is running, and the 64-bit IDs are not collision resistant.

## Common rules

- The text is UTF-8 JSON with the exact line breaks and key order shown here, no other white space, and one newline at the end. Two compilers must write the same bytes for the same source.
- Every name is an ASCII identifier, so nothing needs escaping.
- An ID is the FNV-1a-64 hash of the quoted text, written as 16 lowercase hexadecimal digits.
- A reader that does not know the `profile` or `format` value refuses the file. It does not guess.

## `.attoabi`: the compiled image

For a host that loads the image. Profile `atto-actor-image-int-v1`:

```json
{"profile":"atto-actor-image-int-v1","actor":"Quiet","abi":"cdecl","flags":0,
"state_schema_id":"675f1dfa69a656eb","protocol_id":"0f4c29a431c5d7b1","control_id":"4f9280029729cf0c",
"symbols":{"descriptor":"atto_actor_Quiet_abi_v1","fields":"atto_actor_Quiet_fields_v1","migrations":null,"init":"oreslang_actor_Quiet_init","on_message":"oreslang_actor_Quiet_on_message"},
"message_type":"int64","result_type":"int64","replies":false,
"fields":[
{"name":"last","name_id":"0456d2ad905847d9","type":"int64","mutable":true,"upgrade_value":0}
],
"migrations":[]}
```

| Key | Meaning |
| --- | --- |
| `state_schema_id` | hash of `atto.actor.state.v1\|<Actor>\|`, then `<index>:<field>:int:<mut or let>\|` for each field |
| `protocol_id` | hash of `atto.actor.protocol.v1\|<Actor>\|on_message(int)->void` |
| `control_id` | hash of `atto.actor.control.v1\|parent=runtime-root\|child=<Actor>\|emits=ready,stopped,panic\|accepts=init,stop\|restart=new-incarnation` |
| `symbols` | the exported names. `migrations` is `null` if the actor has no migration block |
| `replies` | whether the source contains `self.send`. If it is `false`, the handler's result is a filler 0 and not a reply |
| `fields` | the state in heap order. Field `i` is at byte `8 * i`. `name_id` is the hash of the name |
| `upgrade_value` | what a derived upgrade gives this field when it is new. `null` if there is no such value, because `on_start` or a computed initializer sets it |
| `migrations` | one `{"direction":"upgrade","fields":["total","count"]}` per block, or `"downgrade"`, in the order the code reads them, one per line |

A host checks every value it can against the loaded image and refuses the file if one differs. It cannot check `replies`, because a v1 image does not record it.

`protocol_id` does not depend on `replies`. A new version that stops replying is therefore still compatible by ID, and a host has to compare `replies` itself.

## `.attoi`: the actor

For a sender, or for someone planning an upgrade. Format `atto-actor-interface-int-v1`:

```json
{"format":"atto-actor-interface-int-v1","actor":"Ledger","receives":["int"],"replies":["int"],"may_panic":true,
"state":[
{"name":"seen","type":"int","mutable":true,"upgrade_value":-7},
{"name":"step","type":"int","mutable":false,"upgrade_value":10},
{"name":"total","type":"int","mutable":true,"upgrade_value":null}
],
"upgrades_from":[["amount"],["count","total"]],"downgrades_to":[["count","total"]],
"not_covered":["package_identity","message_names","supervision"],
"messages_sha256":"9144378d85a141e6c37a2ac38d0fc400d922855f64580684afac6bee94b058bc",
"state_sha256":"137870ff95bc2ec842f5c0cc9437428a34c538bbefeaf5e6d57d7d5582f88401"}
```

- Order that no reader may rely on is sorted away: `state` by name, each header by name, then the headers.
- `replies` is `[]` for an actor that never sends.
- `messages_sha256` is the SHA-256 of `atto-actor-interface-int-v1:messages`, a zero byte, and the first line with its newline. `state_sha256` uses `:state` and the lines from `"state"` to `"downgrades_to"`. A change inside a handler moves neither.
- `not_covered` lists what the file does not say.

Whether `.attoi` is text at all is still open for the language as a whole ([module interfaces](native-module-interfaces-v1.md)). This file records what exists. It does not decide that question.

## Other formats with the same suffix

These also end in `.attoabi` and describe something else: the functions of a library unit (`"profile":"atto-header-module-scalar-v1"`), and a running actor of the polyglot host (`"attoabi":1` with `"profile":"language-host"`). `profile` tells them apart, so every format with this suffix must have one.

## Version 2 (proposal)

An existing host compares the whole v1 file, and reads exactly eight words of the image's descriptor. Nothing can be added to v1 without breaking it. Version 2 would be a new profile, `atto-actor-image-int-v2`, with two changes:

1. **The image records `replies`.** A host can then check it like every other value.
2. **The descriptor records its own length**, and a host refuses an image shorter than the words it reads. Later additions then need no new version.

Hosts keep loading v1 images. An upgrade between a v1 and a v2 image stays allowed, because the three IDs do not change.

**Not proposed: message names.** An actor that receives `ActorMail<int>` has no message name in its source, so a compiler has nothing to write. Names belong to actors that receive an enum, which do not have a v1 image.

### To decide

- Is version 2 worth a second format for int-only actors, or should these two changes wait for the image of general actors?

## Evidence

- Writers: atto-source.llvm [#2742](https://github.com/atto-lang/atto-source.llvm/pull/2742) (merge `1b13c5fe`) and atto-source.cranelift [#1257](https://github.com/atto-lang/atto-source.cranelift/pull/1257) (merge `e8b24bad`). Both test against the same reviewed files, from which the two examples above are copied.
- Reader: atto-polyglot-actors [#9](https://github.com/atto-lang/atto-polyglot-actors/pull/9) (merge `7c4e0e1d`).
- Cross-compiler runs on Linux x86-64, with actors of each compiler upgraded to code of the other: [LLVM workflow](https://github.com/atto-lang-test/atto-source.llvm-ci/actions/runs/53074344274), [Cranelift workflow](https://github.com/atto-lang-test/atto-source.cranelift-ci/actions/runs/53074345150).
