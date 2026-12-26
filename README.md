# MuseRunner

An endless runner for Android where [Crush](https://github.com/nixpt/crush-ast)
decides the game and [noonoo](https://github.com/nixpt/noonoo) paints it.

- A tiny Crush program runs on the embedded Crush VM at startup and
  generates the obstacle spawn pattern (seeded LCG).
- Every frame, the scene is generated as HTML/CSS and painted through
  noonoo-engine; the Rust host rasterizes the paint commands onto the
  Android surface. Touch is host-side (noonoo-events has no touch yet).
- Levels with palette shifts, walker/bat enemies, shield/magnet/slow-mo
  powerups, coin combo multiplier, persistent best score, pause,
  countdown, how-to-play panel.

## Build

Needs the Android NDK, SDK platform 34, JDK 17, and cargo-apk. Crush and
noonoo are path dependencies (see `Cargo.toml`); point them at local
checkouts. Release builds must be 16KB page-aligned for Android 17:

```sh
RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384" cargo apk build --release
```

Release signing is not configured in this repo: add a
`[package.metadata.android.signing.release]` block to `Cargo.toml`
pointing at your own keystore before a release build (cargo-apk
refuses to sign a release APK without one). Debug builds
(`cargo apk build`) are signed with the standard debug keystore.

Audio is currently skipped: cpal/AAudio initialization kills the app on
Android 17 / One UI 9, even from a spawned thread. The tone synth code
remains in `src/lib.rs`, disabled.

MIT OR Apache-2.0.

## Versioning

Semver, starting at 0.15.0. Every merged PR bumps the patch version
(0.15.1, 0.15.2, ...); features may bump minor.
