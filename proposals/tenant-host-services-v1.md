# Host services and files for a TenantVM v1

**Status: PROPOSED.** Nothing here is decided by the language owner. It writes
down how the shared TenantVM runtime lets a tenant reach something outside
itself, with files as the first case. It adds no syntax. It gives no permission
to run untrusted code: every backend still refuses that.

## Why

An actor in a [TenantVM](../spec/tenant-vm-terminology.md) can compute, keep
state and send messages to actors of the same TenantVM. It has no system calls,
so it cannot read a file. [Host permissions v1](../language/host-permissions-v1.md)
says what a host may allow. It does not say how the request gets out.

## A service is an actor that the host runs

The guest declares an actor for its requests. The host starts it as a
**service**: messages to it go to threads of the host and never to guest code.

```atto
define class ReadText as
  pub val int id;
  pub val String path;
end
```

1. There is no new way out of the sandbox. A request is an ordinary message,
   with the checks and limits of any message.
2. **Nothing is reachable by default.** A service exists only if the host starts
   it, and an actor can use it only after the host, or an actor that has it,
   gave it the `ActorRef`.
3. A service belongs to one TenantVM and ends with it. The host can also stop
   it alone. Later requests then reach nobody, and are not answered.
4. The host sees the kind and the number of the actor that asked, as the runtime
   knows them and not as the guest claims them.
5. The answer is a message to that actor. It takes the place of the request, so
   a full mailbox cannot refuse it. It is lost if the actor is gone, if it is
   larger than a message may be, or if it is larger than the request while the
   mail of the whole tenant is at its limit.
6. A turn that fails sends no request, because mail is committed with the state
   ([chapter 18](../spec/18-runtime-guarantees.md#commit)). A request that was
   sent is not taken back if a later turn fails.
7. The host chooses whether a service handles one request at a time, in the
   order in which they came, or several at once. Files are one at a time.

The actor does not wait inside its turn. It handles other messages until the
answer comes, so an answer carries the `id` of its request.

## Files

| Message | Answer |
| --- | --- |
| `ReadText { id: int, path: String }` | `FileAnswer { id: int, outcome: Result<String, E> }` with the text |
| `WriteText { id: int, path: String, text: String }` | the same, with an empty text |

`E` is a `String`, or an enum with these names of `FsErrorKind` from
[`std.fs`](../language/hosted-async-http-fs-v1.md): `not_found`,
`permission_denied`, `invalid_path`, `not_file`, `invalid_utf8`,
`resource_limit`, `io_error`.

- The host names one root folder. A path is relative to it. An empty path, an
  absolute one, and one with `.`, `..` or an empty part are `invalid_path`.
- A symbolic link, another file system and a file with a second hard link are
  `permission_denied`. The kernel finds the links and other file systems while
  it opens the path, so a path cannot be changed after it was checked.
- A write replaces the whole file or changes nothing. It can make a file, but
  not a folder.
- The permissions are the six ceilings of host permissions v1: host, artifact,
  launch, TenantVM, actor and lending. All have to allow an operation, and a
  deny in any of them wins.
- A grant limits how many bytes may be written in all.

### A deny and the spelling of a name

Some file systems find `private/key.txt` also as `Private/KEY.txt`. A deny that
compares bytes can be got around there. So:

- A deny ignores the case of ASCII letters on every system. An allow does not.
- macOS also finds a file under other Unicode spellings of its name. There a
  deny has to be ASCII, and while one applies, every path that is not ASCII is
  refused.
- Known gap: a Linux folder that ignores the case of letters outside ASCII is not
  recognized. A deny with such letters can be got around in such a folder.

## The command line

The commands that run one guest take the flags of host permissions v1. Without
`--files` there is no service, whatever is allowed:

```sh
atto-tenant-run --kind 1 --files 0 --allow-read=in --allow-write=out copier.atto \
  'init:[{"ActorRef": 0}]' '{"from": "in/a.txt", "to": "out/a.txt"}'
```

Here `{"ActorRef": 0}` is a place in a list of actors that the host gives with
the JSON. Only a host can write it, and only for its own message. A value that
comes from a guest still cannot be shown as JSON if it holds an `ActorRef`.

## Open: how a program asks

A program outside a TenantVM writes `await fs.read_text(path)`. Inside one it
has to declare the actor and the messages above by hand.

| Choice | Result |
| --- | --- |
| **A. `std.fs` compiles to these messages inside a TenantVM** (proposed) | One program runs in both places. The compiler has to support `await` on an answer there first |
| B. Programs for a TenantVM use the messages | Works today. A program has to be written for one or the other |

A is the goal, and the messages stay below it. Until a compiler can do A, it
refuses `std.fs` in such a program, by name.

## Limits

A text travels in one message. So it is limited to 1 MiB, to the message size of
the tenant, and to the scratch memory the guest was built with. There is no
listing, deleting, or making of folders. Network, time and environment are not
covered. They can be services in the same way.

## What exists

| Part | Where | State |
| --- | --- | --- |
| Services | atto-source.llvm #2850 | merged |
| Files | atto-source.llvm #2856 | draft |
| Hosts | atto-source.cranelift #1323, .net #1446, .java #4248, .graal #68 | drafts |

There is no conformance fixture, and nobody outside has reviewed the security.

## Test plan

1. Each of the six ceilings is narrowed in turn, for reading and for writing,
   and the operation fails with `permission_denied`.
2. `..`, links, hard links, other file systems and, where the file system
   allows them, other spellings of a denied name never reach a file.
3. A tenant that was not told about the service cannot use it, and one that
   makes up its number reaches only actors of its own TenantVM.
4. Two writes to one file end with the second one.
5. A tenant that is killed while the host works on its request ends cleanly.
