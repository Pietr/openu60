# Fork Release Process — OpenU60 International

OpenU60 International publishes independent community releases under [`Pietr/openu60/releases`](https://github.com/Pietr/openu60/releases) with distinct version numbers, Git tags, and manifests so they never collide with upstream [`Yakultt-t/openu60`](https://github.com/Yakultt-t/openu60) releases.

## 1. Versioning & Tag Convention

- **Display Version**: `OpenU60 International <upstream_major.minor.patch>-r<revision>`
  - Example: `OpenU60 International 0.2.22-r1`
  - Subsequent localization/fork fix on same upstream base: `OpenU60 International 0.2.22-r2`
  - After syncing upstream to `0.2.23`: `OpenU60 International 0.2.23-r1`
- **Git Release Tag**: `intl-v<upstream_version>-r<revision>`
  - Example: `intl-v0.2.22-r1`
  - (Upstream uses `installer-v0.2.22` and `router-update`; this prefix cleanly separates fork tags.)
- **Monotonic Internal Build Integer**: derived as `(major * 1000000 + minor * 10000 + patch * 100 + revision)` or explicit numeric `BUILD` passed at compile time (`OPENU60_BUILD`), while runtime comparisons use full numeric semver+revision comparison (`SemVer + rN`).

## 2. Automated Release Workflow (`fork-release.yml`)

The workflow [`.github/workflows/fork-release.yml`](../.github/workflows/fork-release.yml) runs **only via manual trigger (`workflow_dispatch`)** after code has been reviewed and merged to `main`. It never flashes routers or publishes untested artifacts automatically.

### Workflow Inputs

- `upstream_version` (e.g. `0.2.22`)
- `fork_revision` (e.g. `1` -> creates tag `intl-v0.2.22-r1`)
- `release_notes` (optional changelog summary)
- `update_router_channel` (`true`/`false` — optionally updates the fixed `router-update` release assets used by OTA)

### Pipeline Gates

1. Checks out `main` and resolves `upstream_sha` from `sync/upstream-main`.
2. **Localization Validation**: runs `python3 scripts/ci/check_i18n.py`.
3. **Web Panel Build**: compiles `web-admin` (`tsc --noEmit && npm run build`) into `zte-agent/web-dist/index.html`.
4. **Workspace Tests**: runs `cargo test --workspace` and `cargo test` in `desktop/openu60-installer/`.
5. **Binary Builds**:
   - Cross-compiles `zte-agent` (with `OPENU60_CHANNEL=intl`, `OPENU60_FORK_REPO=Pietr/openu60`) and `openu60-screen` for `aarch64-unknown-linux-musl`.
   - Builds `openu60-installer` for Windows (`x86_64` / `i686` PE), Linux (`x86_64-unknown-linux-musl`), and macOS (`aarch64-apple-darwin` + `mac_zip.sh` archive when running on macOS runner, or cross-target installers).
6. **Checksums & Manifest**:
   - Computes `SHA256SUMS` for all release binaries and scripts.
   - Generates fork `manifest.json` (`version`, `upstream_base`, `upstream_sha`, `build_date`, `channels.intl[]` with SHA-256 and exact byte sizes).
7. **Release Notes Generation**: automatically populates:
   - Fork version & tag
   - Upstream base version & exact upstream commit SHA
   - UTC build date
   - Supported hardware (`ZTE U60 Pro / MU5250`, hardware `MU5250_HW1.0`) & firmware (`STD_PL_MU5250V1.0.0B02`)
   - Localization status & changelog
   - Upgrade steps & SHA-256 table
   - **Unofficial Community Distribution notice** & MIT license attribution.

## 3. Running a Local Release Build Verification

To dry-run the release verification checks locally without publishing to GitHub:

```sh
python3 scripts/ci/check_i18n.py
(cd web-admin && npm ci && npm run build)
cargo test --workspace --locked
(cd desktop/openu60-installer && cargo test --locked)
```

To build with explicit fork metadata:

```sh
OPENU60_CHANNEL=intl \
OPENU60_VERSION=0.2.22-r1 \
OPENU60_UPSTREAM_BASE=0.2.22 \
OPENU60_FORK_REPO=Pietr/openu60 \
OPENU60_BUILD=202201 \
cargo build --release -p zte-agent
```
