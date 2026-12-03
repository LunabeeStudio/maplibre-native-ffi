# Conventions — Generic

> Convention module · language-agnostic fallback for any language without its
> own pack (Rust, Go, Python, C#, Java, Dart, …). Read by the verifier, written
> against by the implementer. Replace or extend with the project's real
> conventions.

## Toggles

```yaml
public_doc: true # document every public API surface
comment_discipline: true # comments only explain non-obvious "why"
match_surrounding_style: true
```

## Review checklist

1. **Public documentation** (`public_doc`) — every public/exported symbol
   documented in language-idiomatic doc format.
2. **Comment discipline** (`comment_discipline`) — no comment restate code; only
   non-obvious _why_.
3. **Idiomatic** — code read like surrounding codebase: match naming, structure,
   patterns. Use language standard idioms, not patterns ported from other
   language.
4. **Match surrounding style** (`match_surrounding_style`) — naming, formatting,
   error handling, file layout follow existing files in same module.
5. **Errors** — handle and surface errors; no silent swallow.
6. **Testing** — tests live where project keep them, named clear. Fakes over
   mocks except at true external boundaries.
7. **Concurrency** — language's structured concurrency; no fire-and-forget work,
   no shared mutable state without synchronization.
8. **UI testability** — interactive UI elements carry stable identifier
   (accessibility id, test tag, `data-testid`); runtime checks target them, not
   coordinates or copy.
9. **YAGNI · SOLID · DRY** — no speculative generality (YAGNI); one
   responsibility per unit, depend on abstractions, small composable pieces
   (SOLID); no duplicated logic — factor it, reuse what exists (DRY).

## Architecture (review category: architecture)

- **Group by feature/domain, not by type.** No global buckets holding whole
  codebase.
- **No flat tree.** Folders get sub-folders as grow; no pile files at root.
- **Coherent module boundaries**, dependencies point one direction, no cycles.
- Mirror source structure in tests.

## Build proof

Implementer must show project build and tests pass before report done —
project's documented command, else its build tool's standard tasks.

## Project rules — maplibre-native-ffi

Upstream's rules come first; this module only fills gaps. Before judging a
binding change, read:

- `AGENTS.md` → _Priorities_, _Tests_: bindings are low level and mirror the C
  API and each other. Safety first, then similarity, then language idioms. No
  convenience API unless the language's safety or ergonomics need one. No
  validation native code already does. Prerelease: breaking change over
  compatibility shim.
- `docs/src/content/docs/development/guidelines.mdx`: binding API and
  documentation rules.
- Generated code (`mise run bindings:generate`) is never hand-edited: change the
  generator or the C headers.
- Tests cover only what the binding adds (runtime, generated code, platform
  integration). Native behavior is tested in mln-rs.
- Fork-only paths for fork-only files (`CLAUDE.md` → _Conventions on this
  branch_).
