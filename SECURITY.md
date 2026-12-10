# Security

MST captures the screen and writes images to disk. Screenshots can contain
sensitive information, so this document explains what counts as a vulnerability,
how to report it, and what protections the project actually has.

## Reporting

**Do not open a public issue with vulnerability details.**

1. Use the repository's **Security → Report a vulnerability** tab, if available.
2. If it is not available, open an issue saying only "I need a private channel to
   report a security issue", **without details**, and a channel will be enabled.

No security email address is published on purpose: an unmonitored mailbox gives a
false sense of coverage.

Include: version or commit, compositor and distribution, exact command, impact,
and any proof of concept. If the screenshot itself is sensitive, do not attach it.

## Scope

Considered vulnerabilities:

- Writing outside the requested path, or to a path the user did not choose.
- Following a symbolic link to overwrite an unrelated file.
- Leaking screenshot content to another user or process beyond the Wayland
  clipboard.
- Executing commands with untrusted data.
- A dependency vulnerability that affects the binary.
- A crafted image or compositor response causing memory corruption.

Not considered vulnerabilities:

- The clipboard being readable by other applications: that is how the Wayland
  clipboard works.
- A process running as your user reading files you can read.
- Filling the disk with screenshots.
- The absence of encryption at rest.

## Supported versions

Only the latest `main` receives fixes. The project is at `0.1.x`; there are no
maintenance branches.

## Current protections

- **No network.** No telemetry, no update checks, no outbound calls.
- **No temporary files.** Screenshots live in memory. The only file MST creates
  on its own is the lock file `$XDG_RUNTIME_DIR/mst.lock` (empty, for the
  single-instance check).
- **Clipboard through a pipe.** The image is passed to a helper process over
  stdin; it never touches disk.
- **Fixed external commands.** MST runs `niri`, `umbriel`, `hyprctl`, `swaymsg`
  and `mmsg` with constant arguments, and re-executes its own binary for the
  clipboard helper. No shell, no user-controlled argument interpolation.
- **No privileged operation.** Everything runs as the invoking user; no setuid,
  no daemon, no service.

## Known limitations

These are real; know them before using MST on sensitive screens:

1. **`--save` overwrites without prompting.** The CLI uses `std::fs::write`,
   which truncates an existing file. There is no confirmation and no automatic
   suffix. If you point it at an important file, it is replaced.
2. **The fallback name can collide.** With neither `-c` nor `-s`, the file is
   `mst_YYYYmmdd_HHMMSS.png` in the current directory. Two captures in the same
   second overwrite each other.
3. **Saved files use the process umask.** Typically `0644`, so other local users
   may read them if the destination directory is world-readable. MST does not
   change the mode of the file you asked it to write.
4. **The selection overlay assumes output scale = 1.** On fractional-scaled
   outputs the crop can be off. That is a correctness bug, not a security one, but
   it means the saved image may include more than you selected.
5. **The lock file falls back to the temp directory.** If `XDG_RUNTIME_DIR` is
   not set, `mst.lock` lives in `/tmp`, where another local user could create it
   first and hold the lock. The impact is a denial of the GUI, not data exposure.
6. **No sandbox.** MST inherits your session and filesystem permissions.

## User guidance

- Write captures to a directory only you can read, or set a restrictive umask
  (`umask 077`) before running MST.
- Do not use `--save` with a path that already exists unless you mean to replace
  it.
- Treat a screenshot as sensitive as what was on screen: notifications, tokens,
  private messages.
- Review captures before sharing them.
