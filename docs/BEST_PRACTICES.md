# Rust Best Practices

A condensed, verified reference that accompanies the **Red Belt · Best Practices** lessons (25–32). Lessons can only teach what fits in a single `rustc --test` file. This page covers the rest: workspace lints, Cargo profiles, CI, and dependency hygiene.

> Adapted from the [Rust Engineering Best Practices gist](https://gist.github.com/auser/c3161f55a8393faa8af5ddda68c6befa) as of December 2026, with the corrections listed in [Errata](#errata-vs-the-source-gist). The source may have changed since. Every config snippet on this page was checked with Rust 1.100 / Clippy 0.1.100; newer toolchains may behave differently.

---

## 1. Types and API design

| Rule | Lesson |
| :--- | :--- |
| Newtypes for IDs, units, and validated values. Validate once in the constructor (`Port::new`, `TryFrom`) | 25 |
| Enums instead of `bool` flags and sentinel values (`Delivery::AtLeastOnce`, not `true`) | 25 |
| Take `&str`, `&[T]`, `&Path` (not `&String`, `&Vec<T>`, `&PathBuf`). Return `Cow` when you only sometimes allocate | 26 |
| `as_*` is a cheap view, `to_*` may allocate, `into_*` consumes `self` | 26 |
| Type-state (`Post<Draft>` → `Post<Reviewed>`) for a *few* strictly ordered states; runtime enums for dynamic state | 30 |
| Start private; widen to `pub(crate)` / `pub` only for a real consumer | 16 |

Also worth adopting (not covered by a lesson):
- `#[must_use]` on functions whose result is the whole point (builders, `fn is_*`, pure computations).
- `#[non_exhaustive]` on public enums and structs you expect to grow, so adding a variant isn't a breaking change.
- Derive the common traits (`Debug`, `Clone`, `PartialEq`, `Eq`, `Hash`, `Default`) where they make sense. Every public type should at least implement `Debug`.

## 2. Errors and panics

- Libraries return **typed error enums**. Implement `Display` (lowercase, no trailing period, don't repeat the cause) and `Error::source()` (lesson 27).
- `thiserror` for library error types; `anyhow` / `eyre` only at the binary boundary.
- No `unwrap()` / `expect()` on anything caller-controlled. Malformed input, I/O failures, and full buffers are **errors, not panics**.
- Panic only for broken internal invariants, and document it under `# Panics`.

## 3. Trust boundaries and arithmetic

- Offsets and lengths from outside: `checked_add` + `slice::get` (lesson 28).
- Choose overflow semantics deliberately: `checked_*` (untrusted sizes), `saturating_*` (counters), `wrapping_*` (hashes, sequence numbers).
- Use `T::try_from(x)` instead of `x as T`, because `as` silently truncates.
- `overflow-checks` is **off** in release by default. Never rely on the debug-only panic as your contract.

## 4. Assertions

- Validate caller input with `if` + `return Err(..)` in **all** builds.
- `debug_assert!` is only for internal invariants your release-active code already established (lesson 29).
- No side effects inside assertions: `debug_assert!(cursor.advance())` stops advancing in release.
- A `debug_assert!` is **never** the safety proof for `unsafe` (lesson 32).

## 5. Allocation and bounded work

- Hot paths: borrow inputs, write into **caller-owned buffers**, return a count or range (lesson 29).
- Every queue, retry loop, recursion depth, and spawn rate has an explicit bound. Hitting it returns a typed error and never silently grows, drops, or overwrites (lesson 31).
- Prefer bounded channels (`sync_channel`, `tokio::sync::mpsc::channel(n)`) for anything fed by the outside world.
- `Vec::with_capacity` + reuse (`clear()`, not re-create) for steady-state allocation-free loops.
- Prove "no allocation" with a test (counting allocator, see [§9](#9-allocation-counting-test)), not by reading the code.

## 6. `unsafe`

- `#![forbid(unsafe_code)]` in crates that don't need it (or `deny`, see [Errata](#errata-vs-the-source-gist)).
- A **safe** `fn` must be sound for every input. Otherwise make it `unsafe fn` with a `# Safety` section (lessons 24, 32).
- Every `unsafe {}` block gets a `// SAFETY:` comment (`clippy::undocumented_unsafe_blocks`).
- On edition 2024 (or with `unsafe_op_in_unsafe_fn`), operations inside an `unsafe fn` still need an explicit `unsafe {}` block.
- Run `cargo +nightly miri test` on crates with unsafe code.
- FFI: since Rust 1.81, a panic escaping an `extern "C"` function **aborts the process**. Use `extern "C-unwind"` if unwinding across the boundary is intended; otherwise catch it with `std::panic::catch_unwind` at the boundary.

## 7. Concurrency

- Don't reach for `Arc<Mutex<T>>` by default. Prefer one owner + message passing, immutable sharing, or `std::thread::scope` for borrowed data.
- Never hold a `std::sync::Mutex` guard across `.await` (`clippy::await_holding_lock`).
- Never block the async runtime: use `spawn_blocking` for CPU-heavy or blocking I/O work.
- Bound concurrency: max workers, queue capacity, backpressure, and cancellation behavior.

---

## 8. Workspace lints (verified)

`Cargo.toml` (workspace root):

```toml
[workspace.lints.rust]
unsafe_code = "deny"          # not "forbid": test-only code may need a local #[allow]
unused_must_use = "deny"
missing_docs = "warn"         # becomes an error under `-D warnings`. Opt in deliberately.

[workspace.lints.clippy]
all = { level = "deny", priority = -1 }
pedantic = { level = "warn", priority = -1 }   # also an error under `-D warnings`. Tune it per codebase.
dbg_macro = "deny"
todo = "deny"
unimplemented = "deny"
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
undocumented_unsafe_blocks = "deny"
```

Each member crate:

```toml
[lints]
workspace = true
```

`clippy.toml`. Without these, the three `deny` lints above also fire inside `#[test]` functions:

```toml
allow-unwrap-in-tests = true
allow-expect-in-tests = true
allow-panic-in-tests = true
```

Suppressing a lint: use `#[expect(lint, reason = "...")]` (Rust ≥ 1.81) at the narrowest scope, never at workspace scope for one call site.

### Optional: allocation guardrails for strict `no_std` crates

Put this `clippy.toml` in the **strict crate's own directory** (e.g. `crates/core/clippy.toml`), not the workspace root. `disallowed_macros` / `disallowed_types` belong to `clippy::style`, so with `all = "deny"` a root-level config would ban `Vec` and `vec![]` in every crate and test. Clippy uses the nearest `clippy.toml`, so repeat the `allow-*-in-tests` keys in it.

```toml
# crates/core/clippy.toml
disallowed-types = [
  { path = "std::vec::Vec", reason = "use caller-owned slices", allow-invalid = true },
  { path = "std::string::String", reason = "borrow text or use fixed-capacity storage", allow-invalid = true },
  { path = "std::boxed::Box", reason = "heap allocation is forbidden here", allow-invalid = true },
]
disallowed-macros = [
  { path = "std::format", reason = "write into a caller-owned sink", allow-invalid = true },
  { path = "std::vec", reason = "use arrays or slices", allow-invalid = true },
]
```

```rust
#![no_std]
#![deny(clippy::disallowed_macros, clippy::disallowed_types)]
```

This is a guardrail, not a proof: it can't see allocation inside dependencies, trait objects, or callbacks.

## 9. Allocation-counting test

An integration test (`tests/no_alloc.rs`) is its own crate, so it inherits the workspace lints. That's why it needs the local `allow` (and why `unsafe_code` above is `deny`, not `forbid`). The counter is **thread-local**, so allocations from the test harness or other threads aren't counted:

```rust
#![allow(unsafe_code, reason = "GlobalAlloc is an unsafe trait; test-only")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct CountingAllocator;

thread_local! {
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: every method forwards to `System`, which upholds the `GlobalAlloc` contract.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCS.try_with(|c| c.set(c.get() + 1));
        // SAFETY: forwarded unchanged to the system allocator.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` was allocated by `System` with this `layout`.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

#[test]
fn hot_path_does_not_allocate() {
    let input = [1u32, 2, 3, 4];
    let mut out = [0u32; 4];                 // set up fixtures *before* the baseline
    let before = ALLOCS.with(Cell::get);
    let result = my_crate::retain_even(&input, &mut out);
    assert_eq!(ALLOCS.with(Cell::get) - before, 0);
    assert_eq!(result, Ok(2));
}
```

A passing test only proves the inputs it exercised. Pair it with capacity, malformed-input, and boundary tests.

## 10. Cargo profiles

```toml
[profile.release]
overflow-checks = true        # optional: trade a little speed for loud failures

[profile.release-assertions]  # optimized code with debug_assert! still active
inherits = "release"
debug-assertions = true
overflow-checks = true
```

Pick LTO, `codegen-units`, `panic = "abort"`, and `strip` based on measurements, not by copying them between projects.

## 11. CI baseline

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo test --workspace --doc --locked
cargo test --workspace --profile release-assertions --locked
```

Add as the project grows:

| Tool | Catches |
| :--- | :--- |
| `cargo audit` / `cargo deny check` | vulnerable, yanked, or wrongly licensed dependencies |
| `cargo +nightly miri test` | undefined behavior in `unsafe` code |
| `cargo hack check --feature-powerset` | broken feature combinations |
| `cargo semver-checks` | accidental breaking changes in a published library |
| `cargo nextest run` | faster, isolated test runs |
| `proptest` / `cargo fuzz` | edge cases in parsers and decoders |
| `loom` | ordering bugs in custom concurrency primitives |
| `cargo machete` | unused dependencies |

If `--all-features` is an invalid combination, test an explicit feature matrix instead of skipping feature coverage.

## 12. Dependencies

- Commit `Cargo.lock` for applications and workspaces.
- Set `default-features = false` and enable only what you use, then audit the **resolved** graph, since features unify across the workspace.
- Treat `build.rs` and proc-macro crates as supply-chain code.
- Don't add a dependency for a trivial helper.
- If you promise an MSRV, set `rust-version` in `Cargo.toml` and test it in CI.

## 13. Documentation and comments

- Comments explain **why** (invariants, trade-offs, spec references), not what the syntax does.
- Public items document `# Errors`, `# Panics`, `# Safety`, and allocation behavior where relevant.
- Public examples should be doc tests, so they keep compiling.
- `TODO(#123): ...` links to an issue; no anonymous TODOs.

---

## Errata vs. the source gist

Checked with Rust 1.100.1 / Clippy 0.1.100 in the RustDojo image:

| # | Gist | Problem | Fix used here |
| :--- | :--- | :--- | :--- |
| 1 | §12.2 `unsafe_code = "forbid"` + §13.5 counting allocator | The allocator test fails to compile (5 errors). `forbid` can't be overridden by `#[allow]` | `unsafe_code = "deny"` + local `#![allow(unsafe_code, reason = ...)]` |
| 2 | §4.2 "tests may use `unwrap`" + §12.2 `unwrap_used`/`expect_used`/`panic = "deny"` | The lints fire inside `#[test]` | `allow-{unwrap,expect,panic}-in-tests = true` in `clippy.toml` |
| 3 | §2.7 `use core::fmt::{self, Write as _};` | Unused import → fails the gist's own `-D warnings` CI | `use core::fmt;` |
| 4 | §10.5 FFI unwinding | Since Rust 1.81, a panic out of `extern "C"` aborts | Mention `extern "C-unwind"` / `catch_unwind` |
| 5 | §12.2 `pedantic`/`missing_docs = "warn"` + §12.1 `-D warnings` | Both become hard errors, contradicting "don't enable broad lints blindly" | Called out explicitly in §8 |
| 6 | §5.1 `debug_assert_eq!(range.end - range.start, n)` | The assertion itself can underflow | Assert `start <= end` first, or use `checked_sub` |
| 7 | §13.5 global atomic counters | Allocations from other threads leak into the count | Thread-local counter (§9) |
| 8 | §12.4 `disallowed-*` in a root `clippy.toml` | With `clippy::all = "deny"` it bans `Vec`/`vec![]` in **every** crate, not just the strict one | Per-crate `clippy.toml` (§8) |

## References

- [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/)
- [Clippy lint list](https://rust-lang.github.io/rust-clippy/master/) and [configuration](https://doc.rust-lang.org/clippy/configuration.html)
- [Cargo profiles](https://doc.rust-lang.org/cargo/reference/profiles.html) and [`[lints]`](https://doc.rust-lang.org/cargo/reference/manifest.html#the-lints-section)
- [The Rustonomicon](https://doc.rust-lang.org/nomicon/) (`unsafe` and FFI)
- [Apollo GraphQL Rust best practices](https://github.com/apollographql/rust-best-practices)
