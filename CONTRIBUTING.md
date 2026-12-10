# Contributing to MST

Thanks for taking the time. This document explains how to set up the environment,
propose a change, and what a PR is expected to pass.

If something here does not work on your machine, **that is a bug too**: report it.

## Before you start

- Read [ARCHITECTURE.md](ARCHITECTURE.md): the flow is capture → select → edit →
  export, and most changes touch one stage.
- Usage questions: [SUPPORT.md](SUPPORT.md). Vulnerabilities:
  [SECURITY.md](SECURITY.md), never a public issue.
- Large changes are discussed in an issue first. A big PR without context is hard
  to review and more likely to be closed.

## Requirements

Same as for development (see [DEVELOPMENT.md](DEVELOPMENT.md)): Rust 1.85+,
Linux with Wayland, `libxkbcommon`, `libwayland` and a C compiler.

## Clone and build

```bash
git clone <repository-url>
cd mst
cargo build --release
```

The repository is not public yet; the URL will be filled in when it is.

## Run the tests

```bash
cargo test --all
cargo fmt --all --check
cargo clippy --all-targets
```

Tests are pure logic and need no compositor. A green run does **not** mean your
change works on Wayland. If your change touches capture, the selector or output
detection, say in the PR which compositor you tested on.

## Reproducing a bug

1. Reproduce it on `main`.
2. Note the exact command, the compositor and version, the distribution, and
   whether it is native or nested Wayland.
3. Say which capture mode was used (`-r`, `-w`, `-f`) and whether `--auto` was on.
4. For editor bugs, describe the tool and the steps; a screenshot helps.
5. For clipboard bugs, note whether the process exited before pasting.

MST has no log levels. Its messages go to `stderr` prefixed with `[MST]`; paste
the relevant lines, not the whole session.

## Branches

`main` is the only long-lived branch and the source of truth. Work happens in a
short-lived branch created from `main`, and returns through a pull request.

| Branch | Purpose |
|---|---|
| `main` | **Stable and publishable.** Protected; only receives merges through a PR with green CI. |
| `feat/<name>` | A feature, PR against `main`. |
| `fix/<name>` | A bug fix, PR against `main`. |
| `docs/<name>` | Documentation only, PR against `main`. |

```bash
git switch main
git switch -c feat/capture-delay-indicator
```

One branch, one purpose. Do not commit directly to `main`.

## Commit convention

Format: `type(scope): imperative summary`.

```
feat(editor): snap the crop rectangle to output edges
fix(cli): do not overwrite an existing --save file
docs: document the clipboard helper
refactor(core): split compositor probing from geometry parsing
```

- Lowercase summary, no trailing period, imperative mood.
- The body explains **why**, not what.
- Do not mix formatting with behaviour in the same commit.
- No AI co-author trailers. Authorship belongs to the person who signs the commit.

## Prepare the Pull Request

Before opening it:

1. `cargo fmt --all` — CI checks formatting.
2. `cargo clippy --all-targets` — do not add new warnings without a reason.
3. `cargo test --all` — everything green.
4. Rebase on `main`, no upstream merges inside your branch.

In the description, include:

- The problem and how to reproduce it before the change.
- What you did and what you discarded.
- How you tested it: compositor, version, exact command.
- If it affects files on disk or the clipboard, state it explicitly.
- Screenshots or a GIF for editor changes.

## What a contribution must pass

CI runs on every PR:

| Check | Command |
|---|---|
| Format | `cargo fmt --all --check` |
| Lints | `cargo clippy --all-targets` |
| Tests | `cargo test --all` |
| Build | `cargo build --all --release` |

CI does not test any compositor. Integration evidence belongs in the PR
description.

## Licenses and provenance

- MST is MIT. By contributing, you agree your work is distributed under that
  license.
- **Do not include code, fonts, icons or images from other projects without a
  compatible license and its attribution.** If unsure, ask first.
- If you add a dependency, explain why and check its license.
- If you change `Cargo.lock`, regenerate `THIRD_PARTY_LICENSES.html` (see
  [DEVELOPMENT.md](DEVELOPMENT.md#licenses)) and include the change.
- Do not send screenshots containing personal data, tokens or client names.

## Code style

- Comments and UI strings are in **Spanish**, like the rest of the project.
- Identifiers in English where the domain asks for it (Wayland, egui).
- No `unwrap()` on paths that can fail because of the environment (missing
  compositor, no IPC, file deleted). In tests it is fine.
- The editor works in image coordinates. Keep it that way: zoom and pan must not
  change the result.
- If you touch capture, test with at least one rotated or scaled output if you can.

## Review

- A PR needs green CI and maintainer review.
- A change of approach may be requested. It is not a judgement on your work.
- A PR with no activity for a long time may be closed. Reopen it when you can
  continue; the work is not lost.

## Code of Conduct

By participating you accept the [Code of Conduct](CODE_OF_CONDUCT.md).
