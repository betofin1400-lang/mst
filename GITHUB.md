# GitHub repository settings

**Planned, not applied.** The repository does not exist on GitHub yet and there
is no remote. This file records the configuration to apply when publication is
authorized; it is not a script and nothing here has been executed against
GitHub.

## Repository

| Setting | Value |
|---|---|
| Owner | `betofin1400-lang` (personal account; no organization) |
| Name | `mst` |
| Visibility | Public |
| Default branch | `main` |
| Description | Wayland screenshot tool: capture a region, a window or every monitor, annotate it and export to the clipboard or PNG. Written in Rust. |
| License | MIT |
| Topics | `rust`, `wayland`, `screenshot`, `screenshot-tool`, `screen-capture`, `annotation`, `egui`, `wlr-screencopy`, `wlr-layer-shell`, `linux`, `niri`, `hyprland`, `mango`, `umbriel` |

## Publication status and branches

The public history is a single root commit prepared from the final tree and is
published as `main`. The pre-publication refs are kept in the maintainer's local
clone for traceability and **must not be pushed**. There is no `dev` integration
branch in the public project: the flow is `main` plus short-lived `feat/*`,
`fix/*` and `docs/*` branches. No historical branch is published.

## Branch protection

Two repository rulesets, both targeting `refs/heads/main`. They mirror the ones
used in OmniClip.

### `main-checks`

- Required status check: **`fmt + clippy + test + build`** (the CI job name).
- `strict_required_status_checks_policy: false` (a PR does not need to be rebased
  on every push to `main`).
- Block force pushes (`non_fast_forward`).
- Block branch deletion (`deletion`).
- **No bypass actors**: CI cannot be skipped, not even by the owner.

### `main-pr-review`

- Require a pull request before merging.
- Required approvals: **1**.
- Dismiss stale approvals when new commits are pushed.
- Require all review threads to be resolved.
- Allowed merge methods: merge, squash and rebase.
- Bypass actor: **`betofin1400-lang` only**, with `bypass_mode: pull_request`.
  The owner can merge their own PR without a second reviewer, but cannot bypass
  the `main-checks` ruleset or push directly to `main`.

## CI

`.github/workflows/ci.yml` runs on pushes to `main` and on every pull request:

- `permissions: contents: read` at workflow level. No write token, no secrets.
- `actions/checkout@v4`
- `dtolnay/rust-toolchain@stable` with `rustfmt` and `clippy`
- `Swatinem/rust-cache@v2`
- `cargo fmt --all --check`
- `cargo clippy --all-targets` (warnings are visible, not fatal)
- `cargo test --all`
- `cargo build --all --release`

The job name is the required check context. If it is renamed, update the
`main-checks` ruleset at the same time.

CI has no Wayland compositor. A green run proves formatting, unit tests and a
release build; it does **not** prove capture, selection or editor behaviour on a
compositor. That evidence belongs in the PR description.

## Security

- Enable **Settings → Code security → Private vulnerability reporting** so
  `SECURITY.md` has a private channel. The `config.yml` contact link points to the
  policy until the advisory form is active.
- Enable Dependabot alerts for the repository. Do not enable automatic version
  updates until the dependency churn is understood.
- Enable secret scanning and push protection if GitHub offers them for the
  account; they are free for public repositories.
- Keep `GITHUB_TOKEN` read-only (the workflow already does).
- Do not add repository secrets. MST has no network, release or deployment step
  that needs one.

## Issue and PR templates

Prepared in `.github/`:

- `ISSUE_TEMPLATE/bug_report.yml`
- `ISSUE_TEMPLATE/feature_request.yml`
- `ISSUE_TEMPLATE/compositor_compatibility.yml`
- `ISSUE_TEMPLATE/documentation.yml`
- `ISSUE_TEMPLATE/question.yml`
- `ISSUE_TEMPLATE/config.yml`
- `pull_request_template.md`

`config.yml` disables blank issues and points to `SUPPORT.md` and `SECURITY.md`.

## Labels

Create these before publishing so the templates and roadmap references resolve:

| Label | Use |
|---|---|
| `bug` | Something does not work as documented |
| `enhancement` | New capability or behaviour change |
| `compatibility` | Compositor reports and support |
| `documentation` | Docs, screenshots, wording |
| `question` | Usage questions that are not a bug or a feature |
| `good first issue` | Closed scope, acceptance criteria written |
| `help wanted` | Defined, but needs context or a decision |
| `needs reproduction` | Waiting for steps, logs or a compositor |
| `packaging` | AUR, Flathub, Nix |
| `ci` | Workflow, toolchain, release automation |
| `blocked` | Waiting on a decision or another change |
| `duplicate`, `wontfix` | Standard closure reasons |

## Discussions

Not enabled initially. The issue templates already cover bugs, features,
compositor reports and documentation, and a single channel avoids splitting
reports. If usage questions outgrow `SUPPORT.md`, enable Discussions with
**Q&A**, **Compositor reports**, **Show your setup** and **Ideas**; keep
announcements in releases.

## First release

Not before the repository is public and `main` is protected.

1. Tag `v0.1.0` from a green `main`.
2. Create a GitHub release with the source tarball, `THIRD_PARTY_NOTICES.md`,
   `THIRD_PARTY_LICENSES.html` and the license bundle produced by
   `scripts/empaquetar-licencias.sh`.
3. Attach `SHA256SUMS` for the source archive and the license bundle.
4. Do not attach a binary until there is a reproducible packaging story. The
   first candidate is AUR, then Flathub if there is demand.

## AUR (future)

No PKGBUILD is written yet. A future `mst` (source) or `mst-bin` package needs:

- `pkgname=mst`, `pkgver` matching a tag, `pkgrel=1`, `arch=('x86_64')`.
- `url` pointing at the public repository.
- `license=('MIT')`.
- `depends=('wayland' 'libxkbcommon')`.
- `makedepends=('cargo' 'rust')`.
- `source=("$pkgname-$pkgver.tar.gz::$url/archive/refs/tags/v$pkgver.tar.gz")`
  and a real `sha256sums`.
- `build()`: `cargo build --release --locked`.
- `package()`: install `target/release/mst` and the license files
  (`LICENSE`, `THIRD_PARTY_NOTICES.md`, `THIRD_PARTY_LICENSES.html`,
  `mst-editor/assets/OFL.txt`, `third_party/fonts/*.txt`).

The binary is self-contained except for the Wayland and xkbcommon system
libraries. The clipboard helper is the same executable re-executed with a hidden
flag, so no second binary is installed.

## Ownership

The repository belongs to the personal account only. Do not transfer it to an
organization, add corporate maintainers or publish it under the work identity.
