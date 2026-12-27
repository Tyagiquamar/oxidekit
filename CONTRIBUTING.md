# Contributing to OxideKit

Thank you for contributing to OxideKit.

## Guidelines

1. Keep pure computation independent from GPUI. New utilities belong in pure crates with unit tests before GUI wiring.
2. Never add silent network requests, telemetry, advertisements, or mandatory accounts.
3. Document lossiness and precision limitations whenever converting between data formats.
4. Keep sensitive inputs out of persisted history by default.
5. Do not invent cryptographic algorithms; rely on audited RustCrypto / BLAKE3 crates.
6. Keep commits focused and run checks before opening a PR:

```bash
cargo fmt --check
cargo clippy --workspace --all-targets
cargo test -p oxidekit-core -p oxidekit-json -p oxidekit-encoding -p oxidekit-regex -p oxidekit-diff -p oxidekit-crypto -p oxidekit-generators -p oxidekit-data -p oxidekit-network -p oxidekit-graph -p oxidekit-storage
```

## Windows Build Note

Upstream GPUI recommends MSVC Build Tools (`x86_64-pc-windows-msvc`). GNU builds (`x86_64-pc-windows-gnu` via MSYS2 UCRT64) also work when `GPUI_FXC_PATH` points to `fxc.exe` from the Windows 10/11 SDK.

## Licensing

Contributions are dual-licensed under `MIT OR Apache-2.0`.
