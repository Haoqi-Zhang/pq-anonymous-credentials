# pq-anonymous-credentials

A Rust implementation and benchmarks of a post-quantum anonymous credential scheme that supports revocation and arbitrary predicates over hidden attributes, built on Plonky3. This code accompanies the paper "Hash-Based Post-Quantum Anonymous Credentials for Arbitrary Predicates with Efficient Revocation".

**This code is a research prototype. It has been reviewed by the authors but has not been independently audited, and it is NOT intended for production use.**

## Overview

- Field: BabyBear, with challenges from its degree-5 extension.
- Hash: Poseidon2 of width 16 with 8-element digests, for the user key, the leaves, both trees and the STARK itself.
- Trees: an issuance tree and a revocation tree of depth 30, room for 2^30 credentials.
- Proof system: Plonky3 uni-stark with hiding FRI. Trace of 128 rows, blowup 2^3, 37 queries, arity 2^2, proof of work of 10 bits (batching) and 16 bits (queries); 123 bits of conjectured and 71 bits of proven security.
- Attributes: eight field elements modeled on the EUDI person identification data.

Each predicate is one AIR together with the credential constraints:

| Relation | Policy in the paper | Statement about the hidden attributes |
|---|---|---|
| `baseline` | $\phi_0$ | none: the credential is valid and not revoked |
| `age` | $\phi_1$ | `birth_date <= cutoff` |
| `child_or_elder` | $\phi_2$ | `birth_date >= child_cutoff` or `birth_date <= elder_cutoff` |
| `consent_age` | $\phi_3$ | the user has reached the digital consent age of her nationality |
| `membership` | $\phi_4$ | `resident_city` is in a public set, given by a Merkle root |

## Layout

| Path | Content |
|---|---|
| `src/params.rs` | every fixed size of the scheme |
| `src/hash.rs`, `src/merkle.rs`, `src/set_tree.rs` | Poseidon2 hash functions, the issuance and revocation trees, the tree over a public set |
| `src/scheme/` | setup, issuance, revocation, showing and verification, and the bulletin board |
| `src/air/`, `src/relations/` | the credential constraints and the five relations |
| `src/stark.rs` | STARK configuration and security estimate |
| `src/attributes.rs` | attribute layout and sample users |
| `tests/` | end-to-end tests through the public API |
| `benches/` | the two benchmarks |
| `results/` | full benchmark output of each device |
| `ios/` | app that runs the benchmarks on an iPhone, see `ios/README.md` |
| `zk-creds/` | measurements of zk-creds on the desktop, see `zk-creds/README.md` |

## Build and run

Rust 1.95.0. Plonky3 is fetched by Cargo at commit `0d803737b681774186cd283b1fd2d8e493655c82` (2026-10-26), pinned in `Cargo.toml`.

```sh
cargo test --release                      # 102 tests
cargo bench --bench showing               # CredShow, CredVerify and the presentation size
cargo bench --bench issuance_revocation   # issuance and revocation, single and in batches
```

All benchmarks are single-threaded. Plonky3 picks its SIMD code at compile time, so `.cargo/config.toml` builds host targets with `-C target-cpu=native`; on x86, compile on the machine that runs the benchmark.

### Android

Cross-compile with the Android NDK (r29 was used):

```sh
rustup target add aarch64-linux-android
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=<ndk>/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android35-clang \
    cargo bench --no-run --target aarch64-linux-android
```

Copy the `showing-*` and `issuance_revocation-*` executables from `target/aarch64-linux-android/release/deps/` to the phone with `adb` and run them there, pinned to one big core with `taskset`.

### iPhone

See `ios/README.md`.

## Results

| Device | CPU | System | Build |
|---|---|---|---|
| Desktop: Dell Pro Max Tower T2 | Intel Core Ultra 7 265 | Linux under WSL2 | `target-cpu=native` (AVX2) |
| Laptop: MacBook Pro (14-inch, 2024) | Apple M4 | macOS 15.7.9 | `target-cpu=native` (NEON) |
| iPhone 16 Pro Max | Apple A18 Pro | iOS 27.2.1 | default aarch64 (NEON), run in the app in `ios/` |
| Honor 200 | Snapdragon 7 Gen 3 | Android 16 | default aarch64 (NEON), pinned to the prime core |

The tables give means. Standard deviations, run conditions and the full batch tables are in `results/<device>.txt`.

### Showing

100 runs after 2 warm-up. Times in ms; sizes in KB, averaged over the four devices.

| Relation | Show: Desktop | Laptop | iPhone | Honor 200 | Verify: Desktop | Laptop | iPhone | Honor 200 | Size |
|---|---|---|---|---|---|---|---|---|---|
| `baseline` | 28.95 | 31.59 | 40.84 | 112.12 | 7.19 | 5.20 | 5.95 | 14.39 | 115.30 |
| `age` | 30.92 | 34.60 | 40.00 | 114.94 | 7.37 | 5.21 | 5.84 | 14.43 | 115.91 |
| `child_or_elder` | 30.94 | 34.29 | 39.01 | 113.28 | 7.32 | 5.23 | 5.84 | 14.47 | 116.16 |
| `consent_age` | 30.82 | 34.42 | 40.23 | 120.57 | 7.25 | 5.25 | 5.85 | 14.54 | 116.64 |
| `membership` | 29.70 | 34.18 | 39.58 | 120.70 | 7.24 | 5.24 | 5.92 | 14.57 | 117.18 |

### Issuance and revocation

Single credential, 100 runs after 5 warm-up. Times in µs.

| Step | Desktop | Laptop | iPhone | Honor 200 |
|---|---|---|---|---|
| CredReq (user) | 1.45 | 1.89 | 1.86 | 4.33 |
| CredGrant (issuer) | 15.80 | 21.22 | 21.02 | 46.86 |
| Issuance total | 17.24 | 23.12 | 22.88 | 51.19 |
| Revoke (RA) | 14.29 | 18.90 | 19.09 | 43.02 |

Batches of 2^10 to 2^20 credentials, 10 runs per size. Time per credential in µs, lowest and highest over the eleven sizes.

| | Desktop | Laptop | iPhone | Honor 200 |
|---|---|---|---|---|
| Issue | 17.46–19.09 | 21.60–22.46 | 21.58–26.55 | 49.27–56.49 |
| Revoke | 14.66–16.24 | 18.07–19.02 | 18.08–22.30 | 41.23–47.79 |
