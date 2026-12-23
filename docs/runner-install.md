# Installing the runner in a repository

The runner is installed through mise from the GitHub release, with the checksums in the lock file and the build provenance attestation enforced.

Run every command on this page from the **repository root**, in a terminal, with `mise` installed and on the `PATH` (follow [mise's install guide](https://mise.jdx.dev/getting-started.html) if `mise --version` does not print a version). Replace `VERSION` with the release you picked, for example `0.5.1` ([adopting.md](adopting.md#choosing-a-version)).

## `mise.toml`

Create `mise.toml` at the repository root if it does not exist, and add this to it before adopting the scaffold. The first render writes the same settings into the owned `.mise.toml`, which wins a conflict, so the duplicate may be removed from `mise.toml` afterwards.

```toml
[settings]
lockfile = true
locked_verify_provenance = true
lockfile_platforms = ["linux-x64", "linux-arm64", "macos-arm64"]

[tools]
"github:pantheon-org/pantheon-scaffold" = "VERSION"
```

Then run `mise lock` and `mise install --locked`, still in the repository root, and check it worked: `mise x -- pantheon-scaffold --version` prints `VERSION`. `mise install --locked` fails when a checksum does not match or an attestation does not verify; read the failing line rather than installing again without `--locked`. A CI job runs `mise install --locked`, so a tampered checksum or a missing attestation fails the install there too.

## Supported platforms

The runner is built for `linux-x64`, `linux-arm64` and `macos-arm64` (glibc Linux). Releases also carry a `windows-x64` build (`pantheon-scaffold-windows-x64.exe`), which the lock below does not name unless the repository opts in ("Installing on Windows"). There is no binary for Intel Macs or musl Linux such as Alpine.

**Always set `lockfile_platforms` as above.** Without it mise locks every platform it knows. For a platform the release has no runner for it picks whatever asset it can, and for this release that is the package zip, so an Intel Mac or Windows machine would be handed a file that is not a runner. For musl Linux it picks the glibc binary. Found on the published v0.1.1: the lock for `macos-x64` and `windows-x64` named `pantheon-scaffold@0.1.1.zip`, and the `linux-*-musl` entries named the glibc builds.

## Installing on Windows

Windows is opt-in, because a repository's CI runs on Linux and only a developer's own machine is Windows. Opting in adds `windows-x64` to the locked platforms, so that `mise install --locked` on a Windows machine installs the runner and the tools that have a Windows build.

1. In the scaffold config (`.scaffold/config.pkl`), inside `options { ... }`, add the line `windows = true`. The repository must pin a runner release that carries `pantheon-scaffold-windows-x64.exe` (see the release's assets); an older runner fails the lock check below.
2. Run `mise x -- pantheon-scaffold upgrade NEWVERSION` (or `render scaffold.pkl`, then `mise lock`), as in [adopting.md](adopting.md#upgrading). The owned `.mise.toml` now ends its platform list with `"windows-x64"`, and `mise.lock` gains a `windows-x64` entry for the runner.
3. Check it worked: `mise x -- pantheon-scaffold check` exits 0, and `grep windows-x64 mise.lock` prints the runner's entry, whose `url` ends in `pantheon-scaffold-windows-x64.exe`.

If `upgrade` stops with "mise lock recorded the wrong runner", the lock named something other than the `.exe` for `windows-x64`: the pinned runner predates the Windows build, so move to a release that carries it. If `upgrade` prints "mise.lock has no windows-x64 asset for TOOL", that tool has no Windows build: a Windows machine cannot install it through this lock, so install it there by hand, or remove `windows = true` and run `render` again to go back to the three default platforms.

## What guards this

- `pantheon-scaffold upgrade` checks the runner's lock entries after `mise lock`. A platform the runner is not built for, or the wrong asset for one it is, fails the upgrade and puts the pins and the lock file back, with the setting to add (see [runner-upgrade.md](runner-upgrade.md)).
- The release pipeline's `verify-release` job installs the published release as a consumer with exactly this setting, and checks that the lock names only the three runner binaries (see [release-process.md](release-process.md)).
- The `.mise.toml` that the package owns for a repository carries the setting (the tooling layer, [tooling-layer.md](tooling-layer.md)). `mise.toml` is the repository's own file.
