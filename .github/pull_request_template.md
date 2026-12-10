## Summary

What changes, and why. Keep it to the problem and the result.

## Type of change

- [ ] Bug fix
- [ ] New feature
- [ ] Documentation
- [ ] Refactor or performance
- [ ] Build, CI or packaging

## How it was tested

- Compositor and version:
- Distribution and session (native or nested):
- Command:
- Result:

CI cannot test a compositor. If the change touches capture, the selector,
window detection or the editor, state which compositor you used. "Compiles" is
not a functional test.

## Checklist

- [ ] `cargo fmt --all --check`
- [ ] `cargo clippy --all-targets` (no new warnings)
- [ ] `cargo test --all`
- [ ] `cargo build --all --release`
- [ ] Docs updated when behaviour or requirements changed
- [ ] `THIRD_PARTY_LICENSES.html` regenerated if `Cargo.lock` changed
- [ ] No personal data, credentials or client names in screenshots or logs
- [ ] Public behaviour changes are reflected in `CHANGELOG.md`

## Screenshots or recording

For editor or selector changes, include a capture. Use a neutral demo
environment; do not show real notifications, tokens or private files.

## Related issues

Closes #
