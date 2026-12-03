<div align="center">

# RustDojo

**Self-hosted, interactive Rust workbench — White Belt to Black Belt.**

[![Rust 2021](https://img.shields.io/badge/Rust-2021-e04826?style=flat-square&logo=rust&logoColor=white)](#)
[![Docker](https://img.shields.io/badge/Docker-Self--Hosted-18181b?style=flat-square&logo=docker&logoColor=white)](#quick-start)
[![Lessons](https://img.shields.io/badge/33_Lessons-8_Belts-2b7a4b?style=flat-square)](#curriculum)
[![License: MIT](https://img.shields.io/badge/License-MIT-d4a038?style=flat-square)](LICENSE)

<br />

<img src="docs/preview.png" alt="RustDojo Workbench" width="100%" />

</div>

---

## Quick Start

No local `rustc` or `cargo` needed on your host — everything compiles inside the container.

```bash
git clone https://github.com/leviantech/rustdojo.git
cd rustdojo
docker compose up --build -d
```

Open **http://localhost:3000**.

---

## What's Inside

- **33 Step-by-Step Lessons** across 8 belts — from the Rust mental model and scalar types to lifetimes, `dyn Trait`, `Box`/`Rc`/`RefCell`, `mpsc` channels, `Arc<Mutex<T>>`, `macro_rules!`, and `unsafe`, finishing with production best practices (typed errors, checked arithmetic, allocation-free APIs, type-state, sound `unsafe`).
- **Live Clippy & `rustc` Linter** — real-time inline squiggles and diagnostics via `clippy-driver --emit=metadata`.
- **Run & Auto-Test** — execute `main()` or verify solutions with `rustc --test` and `stdout` checks.
- **Scratchpad** — free-play Rust editor outside the curriculum.
- **6 UI Styles × Dark/Light** — `Brutal` (default), `Swiss`, `Retro`, `Terminal`, `Nordic`, `Kyoto`, with resizable split panes and `Cmd/Ctrl + K` Quick Jump.

---

## Curriculum

| Belt | Lessons |
| :--- | :--- |
| **White** | `00` The Rust Mental Model · `01` Hello RustDojo · `02` Variables & Mutability · `03` Scalar Data Types · `04` Tuples & Arrays |
| **Yellow** | `05` Functions & Expressions · `06` Control Flow & Loops |
| **Green** | `07` Ownership Basics · `08` Borrowing & References · `09` String Slices |
| **Blue** | `10` Structs & Methods · `11` Enums & Pattern Matching · `12` `Option` & `Result` · `13` `if let` & `let-else` |
| **Purple** | `14` `Vec` & `HashMap` · `15` Generics & Traits · `16` Modules & Visibility |
| **Brown** | `17` Closures & Iterators · `18` Error Propagation (`?`) · `19` Lifetimes (`'a`) · `20` Trait Objects (`dyn Trait`) |
| **Black** | `21` Smart Pointers (`Box`, `Rc`, `RefCell`) · `22` Threads & `mpsc` Channels · `23` `Arc<Mutex<T>>` · `24` Macros & `unsafe` |
| **Red · Best Practices** | `25` Make Invalid States Unrepresentable · `26` Borrow, Don't Clone · `27` Typed Errors & `source()` · `28` Checked Arithmetic · `29` Caller-Owned Buffers & `debug_assert!` · `30` Type-State · `31` Bounded Capacity · `32` Sound `unsafe` |

The Red Belt is backed by [`docs/BEST_PRACTICES.md`](docs/BEST_PRACTICES.md): workspace lints, Cargo profiles, and CI baseline that don't fit into single-file lessons.

---

## Shortcuts & Customization

| Shortcut | Action |
| :--- | :--- |
| `Cmd / Ctrl` + `Enter` | Check Solution (Curriculum) or Run (Scratchpad) |
| `Cmd / Ctrl` + `K` | Quick Jump to any belt or lesson |
| `Tab` / `Shift + Tab` | Indent / Dedent (4 spaces) |

Lessons are defined in [`lessons/curriculum.json`](lessons/curriculum.json) (`test_mode: "unit"` or `"stdout"`). Edit the JSON and run `docker compose up --build -d` to apply changes.

---

## Self-Hosting & Security

[`docker-compose.yml`](docker-compose.yml) runs as a non-root user (`rustdojo`) with `read_only: true`, `no-new-privileges`, `tmpfs /tmp`, execution timeouts, and CPU/RAM limits.

If exposing publicly (e.g. on Proxmox or a VPS), deploy inside an isolated **KVM VM** (not shared-kernel LXC), block outbound RFC1918/LAN traffic at the firewall, and sit behind a reverse proxy or tunnel with rate limiting.

---

## Updates

The backend checks GitHub once a day and shows a badge in the top bar when either of these is newer than what you're running:

- **App:** the latest [GitHub Release](https://github.com/leviantech/rustdojo/releases) vs. the backend's `Cargo.toml` version.
- **Curriculum:** the `version` field of `lessons/curriculum.json` on `main` vs. your local copy.

It only notifies and never downloads or applies anything, because lesson `test_code` is compiled and run on your server. To update:

```bash
git pull && docker compose up --build -d
```

| Env var | Default | Purpose |
| :--- | :--- | :--- |
| `RUSTDOJO_UPDATE_CHECK` | `true` | `false` turns the check off. No outbound requests are made at all. |
| `RUSTDOJO_UPDATE_REPO` | `leviantech/rustdojo` | Point at your fork (`owner/name`). |
| `RUSTDOJO_UPDATE_BRANCH` | `main` | Branch to read `curriculum.json` from. |

The check makes two anonymous `GET` requests (to `api.github.com` and `raw.githubusercontent.com`) and sends no usage data. Status is available at `/api/updates`. If you block outbound traffic as recommended above, either allow those two hosts or set `RUSTDOJO_UPDATE_CHECK=false`.

**Maintainers:** bump `"version"` in `curriculum.json` whenever lessons change, and tag releases as `vX.Y.Z` matching `backend/Cargo.toml`.

---

## Disclaimer

RustDojo is a personal learning project, not an official Rust resource. Some lessons and docs were drafted with AI assistance; I verify them by working through them myself as I learn. Lessons and docs were written and checked against **Rust 1.100** (December 2026), and may drift as Rust, Clippy, and the linked sources change. When in doubt, trust the official docs: [The Rust Book](https://doc.rust-lang.org/book/), the [standard library docs](https://doc.rust-lang.org/std/), and the [Clippy lint list](https://rust-lang.github.io/rust-clippy/master/).

Found something outdated or wrong? Please [open an issue](https://github.com/leviantech/rustdojo/issues).

---

## License

[MIT](LICENSE) © 2026 leviantech
