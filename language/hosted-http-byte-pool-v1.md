# Hosted HTTP/1.1 byte response and bounded origin pool v1

**Status: proposed additive target for review.** This specifies the byte-stream
and explicit pooling surface left open by
[hosted asynchronous std.http](hosted-async-http-fs-v1.md). The initial
executable profile is plain HTTP/1.1 bodyless GET to an explicitly granted
numeric loopback origin. Existing TLS, DNS and redirect contracts are separate.

## Source surface

```atto
import namespace http as client from std.http;

pub susp fnc main(): int {
  val configured = client.configure_pool("http://127.0.0.1:18081",
    8, 32, 5000, 60000, 10000);
  if configured.is_err() do return 2; fi
  val response = await client.request("GET", "http://127.0.0.1:18081/blob",
    Array.of(Tuple.of("Accept-Encoding", "identity")));
  val body = response.take_body();
  val chunk = await body.read_chunk(8192);
  await body.close();
  await response.close();
  return chunk.size;
}
```

The explicit namespace import resolves the hosted built-in selector.
`configure_pool(String origin, int max_connections, int max_waiters, int
idle_ms, int max_age_ms, int timeout_ms) -> Result<void, Error>` is an
ordinary checked root operation before the first request. It atomically
installs one immutable per-origin policy, opens no socket, rejects invalid
bounds or duplicate configuration and does not grant network authority.

`request(String method, String url, Array<(String,String)> headers)` is
a suspending ordinary throwing operation returning an owned `HttpResponse`.
It does not follow redirects or automatically retry. A valid non-success
status is a response. Header tuples are validated before I/O with checked
ownership of the request data during suspension; the provider protects
authority, framing and hop-by-hop header fields.

A response exposes its actual final `status`.
`header_values(String name) -> Array<String>` returns an owned,
case-insensitive-name, ordered snapshot retaining duplicates. The response
owns its body until the one successful `take_body() -> HttpBodyStream`
transition. A second extraction fails with a typed consumed-body error.
`await stream.read_chunk(int maximum) -> Array<int>` requires a positive
maximum at most 8192 in this bounded profile; each integer is an exact
unsigned byte 0 through 255. An empty array indicates verified EOF only.
No UTF-8 decode, normalization or decompression occurs in this byte path.
Both stream and response have suspending idempotent `close()` operations.
Closing an unextracted response retires its body lease; after extraction the
response closes its metadata and the moved stream retains sole body
authority. Closing an incomplete body discards the connection; a completed
body may release a clean reusable lease. Old capabilities must not act on
a new connection incarnation.

A binary downstream `HttpExchange.respond_bytes(status, media, bytes)`
uses the existing checked exchange and exact integer-byte sequence.
The provider must validate bytes and own or synchronously copy a bounded
body before the caller may suspend; no writable loan to caller storage
escapes the call. Failure after commitment aborts the exchange without
inventing a successful complete response.

## Pool and admission

- The root policy is per exact origin and tenant. Connections have exclusive,
  generation-fenced leases, and at most the configured total live connections
  (leased, opening or idle). A pending connection attempt reserves a slot;
  failed opening releases exactly that reservation.
- Bound queued admissions by `max_waiters`. Full admission returns a typed
  ordinary resource-limit failure before allocating another waiter. Waiting
  is FIFO within the origin. Deadline or cancellation removes the waiter
  and reserves no later connection.
- A request timeout spans admission and all transport operations. Idle and
  connection age use a monotonic clock; time or generation expiry is checked
  before reuse. Expired idle leases close, and expired leased connections
  retire when returned. Revocation retires affected entries.
- Reuse requires verified complete framing and no transport failure,
  cancellation, connection-close instruction, unexplained extra bytes or
  stale generation. EOF-delimited bodies are not reusable. An unexpected
  stale socket fails that request without retry.
- Timers and readiness use the root VM carrier scheduler. Network connect,
  read and write park the owning continuation when needed. There is no
  dedicated reactor/mailman thread or per-connection blocking worker.
  Stop/cancel physically retires active operations and socket leases before
  actor/tenant authority is released.

## Framing and capabilities

The narrow profile accepts explicitly granted numeric loopback HTTP authority.
Unsupported schemes or authorities fail before socket admission. Trusted
launcher grants distinguish `--allow-net-listen=HOST:PORT` and
`--allow-net-connect=HOST:PORT`. A listening grant does not authorize outbound
connects. Verify connect authority before socket creation and on lease
checkout, including pooled sockets; revocation prevents later reuse. The
established scoped Spin listener spelling may remain a compatibility alias
for listen only.

Validate HTTP/1.1 request/response grammar and finite header count/byte limits
before publishing metadata. Reject ambiguous framing (conflicting or duplicate
content lengths, unsupported transfer encodings, simultaneous length and
transfer encoding); enforce exact length or verified chunked terminator and
trailers with bounded buffers. Premature EOF of a declared length or chunked
body is a typed transport failure. Never reuse a connection whose remaining
framing is ambiguous. Enforce independent bounded total body/metadata work
and checked resource quotas. Source can enforce a smaller logical limit before
downstream commitment. Application-specific route, status-acceptance and media
policy belong in guest code.

Ordinary recoverable admission/I/O/framing failures belong to the existing
typed `Error` subclasses and may be observed through `trap! await`.
Cancellation, panic and security traps preserve their existing effects and
structured-retirement contracts.

## Executed conformance obligations

Require actual compiled native source, real numeric loopback sockets and
explicit grants. Cover duplicate-preserving headers, exact binary and empty
bodies, single extraction, close/cancel, response timeout, missing connect
permission with zero origin accepts, valid length and chunked framing,
ambiguous/truncated responses, stale socket handling without retry, actual
connection reuse and idle retirement, bounded opening/waiting and physical
drain. Record exact compiler, specification, demo and provider identities and
carrier counts. Model/reference evidence supports the contract; execution
requires actual compiled guests.
