# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

There has been no public release yet. Everything below is unreleased.

## [Unreleased]

### Added
- `LICENSE` (MIT), the SIL Open Font License text next to the embedded Noto
  fonts, and `THIRD_PARTY_NOTICES.md`.
- CI workflow: format, clippy, tests and release build.
- Documentation for contributors: architecture, development, contributing, code
  of conduct, security, support, roadmap and this changelog.
- Spanish README kept as `README.es.md`.
- Reproducible dependency license inventory (`THIRD_PARTY_LICENSES.html`) with a
  fixed `about.toml`, an index in `about.hbs` and `scripts/empaquetar-licencias.sh`
  that refuses to build an artifact without its notices.
- License texts for the fonts that egui embeds indirectly
  (`third_party/fonts/`: Ubuntu Font Licence 1.0, OFL 1.1 and MIT) and the
  IJG statement and grim-rs attribution in `THIRD_PARTY_NOTICES.md`.
- Real screenshots in `assets/screenshots/`: the editor with annotations, the
  frozen region selector and a full desktop capture across two 4K outputs.
- Issue forms (bug, feature, compositor compatibility, documentation) and a pull
  request template in `.github/`.
- `GITHUB.md` with the planned description, topics, rulesets, labels, security
  settings, release process and AUR requirements.
- Packaging notes in `DEVELOPMENT.md`; no package or tag is produced yet.

### Changed
- Editor `app_id` is now `io.github.betofin1400.mst.editor`, following the
  AppStream/Flatpak convention for GitHub-hosted projects.
- Removed the deprecated `authors` field from `Cargo.toml`.
- Workspace metadata: `rust-version = "1.85"`, inherited `license` and
  descriptions for the three crates.
- CI runs with `permissions: contents: read`; the workflow has no write access.
- README, ARCHITECTURE, SUPPORT and ROADMAP now share the real detection order
  (Umbriel, Mango, Niri, Hyprland, Sway) and the tested/pending distinction.
  The compatibility table says "Tested manually", not "Tested", to make clear
  that there are no automated compositor tests.
- `CONTRIBUTING.md` describes the public flow (`main` plus short-lived
  `feat/*`, `fix/*` and `docs/*`) instead of a `dev` integration branch.
- README and README.es now include the screenshots and a Contributing section.

### Fixed
- `about.toml` used the old cargo-about schema and could not generate the
  inventory. It now uses root keys, a Linux target and the accepted license list.
- Seven `f32` literals relied on the `f64 → f32` fallback that the compiler
  announces as a future hard error. They are now typed explicitly with the same
  value.
- The instance lock file is opened with `truncate(false)` to make the intent
  explicit: it must not be truncated while another process holds it.

### Notes
- This is the first public snapshot of MST; there is no tagged release yet.
- Known limitation: `mst -f` uses the layout's bounding box, so with outputs of
  different heights the area below the shorter output is transparent in the PNG.
