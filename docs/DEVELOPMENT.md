# Development Guide — OpenU60 International

This guide covers building, testing, and iterating on every component in the OpenU60 International fork without breaking compatibility with upstream [`Yakultt-t/openu60`](https://github.com/Yakultt-t/openu60).

## Repository Components

| Path | Technology | Target | Notes |
|---|---|---|---|
| `zte-agent/` | Rust (`edition = 2021`) | `aarch64-unknown-linux-musl` | Router HTTP/QUIC/IMS/SMS daemon; embeds `web-admin` |
| `screen/` | Rust | `aarch64-unknown-linux-musl` | Linux framebuffer/DRM touchscreen UI + desktop `screen-preview` |
| `web-admin/` | React 18, TypeScript, Vite | Static HTML (`zte-agent/web-dist/index.html`) | Embedded single-file admin SPA |
| `desktop/openu60-installer/` | Rust (standalone `[workspace]`) | Windows x86/x64, macOS arm64, Linux x64 | Host ADB installer & diagnostics tool |
| `desktop/U60Toolkit/` | SwiftUI (`project.yml` / XcodeGen) | macOS 15.0+ | GUI wrapper over `Resources/payload/u60.sh` |
| `desktop/ufi-plugin/` | Vanilla JS + shell | Router UFI-TOOLS UI | Uses `scripts/u60/device/openu60-netinstall.sh` |
| `locales/` | JSON (`en-US`, `pl-PL`, `zh-CN`) | Shared across components | Central translation catalogs |

## Prerequisites

- **Rust**: toolchain matching `rust-toolchain` / stable + `aarch64-unknown-linux-musl` target (for router binaries) and `cargo-zigbuild` when cross-compiling from macOS/Linux.
- **Node.js & npm/pnpm**: Node 20+ for building `web-admin/`.
- **Python 3**: used by [`scripts/ci/check_i18n.py`](../scripts/ci/check_i18n.py).

## Common Build & Verification Commands

### 1. Validate Localization Catalogs

Run on every change to `locales/`:

```sh
python3 scripts/ci/check_i18n.py
```

Verifies UTF-8 JSON validity, exact key parity across `en-US`, `pl-PL`, and `zh-CN`, non-empty strings, and `{placeholder}` consistency.

### 2. Build & Type-Check `web-admin`

```sh
cd web-admin
npm ci          # or: pnpm install --frozen-lockfile
npm run build   # runs `tsc --noEmit && vite build`, writes ../zte-agent/web-dist/index.html
```

During local development against a connected router or tunnel:

```sh
cd web-admin
npm run dev
```

### 3. Build & Test Rust Crates

> **Note**: Build `web-admin` first so `zte-agent/build.rs` can embed an up-to-date `zte-agent/web-dist/index.html`.

```sh
# Workspace unit tests on host (agent i18n, update version parser, screen i18n)
cargo test --workspace

# Desktop installer unit tests (i18n, diagnostics summary parser)
cd desktop/openu60-installer
cargo test

# Render touchscreen preview screenshots locally (no ZTE router needed)
cargo run -p openu60-screen --bin screen-preview -- --lang pl-PL
```

### 4. Cross-Compile Router Binaries (`aarch64-unknown-linux-musl`)

On macOS / Linux with `cargo-zigbuild`:

```sh
# Ensure web-admin is built first
(cd web-admin && npm run build)

# Set fork version and channel metadata
export OPENU60_CHANNEL=intl
export OPENU60_VERSION=0.2.22-r1
export OPENU60_UPSTREAM_BASE=0.2.22
export OPENU60_BUILD=2401

cargo zigbuild --release --target aarch64-unknown-linux-musl -p zte-agent
cargo zigbuild --release --target aarch64-unknown-linux-musl -p openu60-screen --bin openu60-screen
```

### 5. Build Standalone Desktop Installer

After building `zte-agent` and `openu60-screen` for `aarch64-unknown-linux-musl`:

```sh
cd desktop/openu60-installer
# Optionally point OPENU60_PAYLOAD to a directory with zte-agent, openu60-screen, *.sh
cargo build --release --locked
```

## Coding Rules for Upstream Compatibility

1. **Do not reformat untouched upstream files**: never run `cargo fmt --all` or prettier globally; keep diffs surgical.
2. **Keep business logic intact**: route localized strings through `i18n` helpers rather than duplicating upstream state machines or modem/AT logic.
3. **Never alter stock ZTE firmware touchpoints**: keep `zte_topsw_daemon` barriers, partition layouts, ADB activation steps, and modem/VoLTE protocols identical to upstream.
4. **No secrets in git**: never commit admin passwords, APNs `.p8` keys, or private signing keys.
