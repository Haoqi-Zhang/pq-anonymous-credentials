# iPhone benchmark

iOS runs only signed apps, so the two benchmarks run inside a small app.

- `bench-ffi/` is a static library holding `benches/issuance_revocation.rs` and
  `benches/showing.rs`. `build.rs` copies them with three edits so they compile as modules:
  the `//!` header is dropped, `mod common;` becomes `use crate::common;`, and `fn main` becomes
  `pub fn main`. The timed code is unchanged. Rust 1.95.0, the repository's release profile, the
  default `aarch64-apple-ios` target CPU (NEON, no `target-cpu=native`), single-threaded.
  `Cargo.lock` is the repository's lockfile plus this package, so every dependency version is
  the same.
- `PQBench/` is a SwiftUI app. **Run** waits 5 s, keeps one thread busy for 2 s, then runs
  `issuance_revocation` and `showing` one after the other on that thread, with QoS
  `userInteractive` (iOS cannot pin a thread to a core). The 2 s busy loop brings the core to
  full clock first: `cargo bench` gets this from Cargo's own work just before the benchmark
  starts, while an idle app does not, and the single-credential section (about 14 ms) would
  then run on a slow core. On a Mac, the wrapped benchmark gave 35.8 µs for Issuance total
  without the busy loop and 20.1 µs with it; `cargo bench` gave 20.8 µs. It keeps the screen on and samples the thermal state about once a second. The output
  is shown on screen and saved to `Documents/run-<UTC time>/output.txt`; run conditions go to
  `meta.txt` beside it. The scheme launches the app without the debugger.

## Run

1. Xcode → **Settings → Accounts**: add an Apple ID (a free one works; the app then expires
   after 7 days). Create `PQBench/Local.xcconfig` with `DEVELOPMENT_TEAM = <team ID>`. If the
   bundle identifier is taken, add `PRODUCT_BUNDLE_IDENTIFIER = <another one>`.
2. iPhone: **Settings → Privacy & Security → Developer Mode** on (the phone restarts). Connect
   it by cable and tap **Trust**.
3. Open `PQBench.xcodeproj`, pick the iPhone as the run destination, then **Product → Run**.
   The Rust library is built first. On the first launch, allow the developer in
   **Settings → General → VPN & Device Management**.
4. Plug the phone in, turn off Low Power Mode, close other apps, open **PQ Bench**, tap **Run**
   and put the phone down.
5. Copy the results to the Mac:

   ```sh
   xcrun devicectl device copy from --device <device> --domain-type appDataContainer \
       --domain-identifier <bundle identifier> --source Documents --destination <folder>
   ```
