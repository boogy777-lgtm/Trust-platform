# Diagnostic position indexing

## Mechanism

Large sets of diagnostics repeatedly converted byte offsets to LSP positions by
scanning the source from its beginning. Each syntax diagnostic then converted
both positions back to byte offsets for a snippet and scanned preceding lines
again for a syntax hint. For D diagnostics in N source bytes, those lookups could
perform O(D * N) work independently of parsing and semantic analysis.

`PositionIndex` borrows the source and records line starts and non-ASCII scalar
starts in two vectors. One diagnostic collection constructs one index and reuses
it for syntax, semantic and related ranges, reverse offsets and line access.
Construction is O(N); offset lookups use binary search. Snippets borrow slices
instead of allocating an intermediate string. Hint construction and the remaining
analysis still depend on their own inputs; this is not a complexity bound for the
entire language server.

Each stored entry is two `u32` values (8 bytes). Entry count is the number of LF
characters plus one, together with the number of non-ASCII scalars; vector growth
can retain spare capacity. The index lives only for that collection and adds no
global cache or owned copy of the complete source.

The existing helpers count columns in Unicode scalar values. This change preserves
that behavior, including offsets inside a multi-byte scalar, CRLF, EOF and
out-of-range position handling. It does not change the server's position-encoding
contract. Single-use navigation and code-action helpers remain unchanged.

## Validation

Executed on Linux x86_64 with Rust 1.100.1, dev/test builds, incremental compilation
and debug information disabled for Trust:

| Check | Result |
|---|---|
| New position-index tests | 3 passed |
| Existing diagnostic tests selected by `diagnostic` | 26 passed; 1 performance-budget test remained ignored |
| Diagnostic specification drift test | 1 passed |
| `trust-lsp` binary build with the lockfile | passed |
| Rust formatting and whitespace checks | passed |
| `trust-lsp` all-target Clippy | passed with the existing Logos duplicated-attribute lint exception |

The new tests compare the old and new conversions over bounded fixtures, including
all byte offsets within multi-byte characters, invalid positions, reversed ranges,
CRLF, isolated CR, terminal LF, emoji, combining marks and 128 mixed source lines.
They also compare line slices directly with `str::lines()`. Existing diagnostic
tests retain their message, range, hint and snapshot assertions.

Representative commands (with `CARGO_INCREMENTAL=0`,
`CARGO_PROFILE_DEV_DEBUG=0` and `CARGO_PROFILE_TEST_DEBUG=0`):

```sh
cargo test -p trust-lsp --lib position_index --locked
cargo test -p trust-lsp diagnostic --locked
cargo build -p trust-lsp --bin trust-lsp --locked
cargo fmt -p trust-lsp -- --check
cargo clippy -p trust-lsp --all-targets --locked -- -D warnings -A clippy::duplicated_attributes
```

The Clippy exception is command-local for pre-existing Logos attributes; no source
allowance or repository lint-policy change was added.

## Application observation and limits

A bounded local application probe used three privately supplied ST fragments and
the same application executable before and after this change. With the preceding
ACTION-recovery fix already present, the earlier Trust executable completed two
files and exceeded the application's readiness deadline for a 72,806-byte body
without a POU header. The new executable completed all three in sequential and
batch modes, retaining one Trust process per run and reaping it on shutdown.

The completed run retained 689, 5,310 and 9,471 diagnostics for the three files;
the first two counts match the preceding run. Persisted diagnostic rows matched
exactly between sequential and batch execution, including their ordering. Source
bytes were unchanged. Private sources and their identifiers are not committed.

These are debug-build functional observations, not a release performance benchmark
or a Windows result. They do not prove a global memory bound or reproduce the
reported 10–20 GB process size. The parser and symbol model are unchanged:
headerless bodies and methods outside a recognized owner still do not acquire
invented declarations or ownership.
