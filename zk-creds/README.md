# zk-creds show benchmarks

Reproduction of the "Simple Possession" and "Expiry" rows of Table 1 in the zk-creds paper (IEEE S&P 2023).

## Setup

| | |
|---|---|
| zkcreds-rs | commit 197e46f70e95fe16e73ddb917b187a106742d037 |
| linkg16 | rev a405a8501c9fa1b69f6ec1c9e39fb6885dc74233 |
| toolchain | rustc 1.95.0 stable (59807616e 2026-04-14) |
| build | `cargo bench`, RUSTFLAGS="-C target-cpu=native", default features |
| CPU | Intel Core Ultra 7 265, 20 physical cores (8 P + 12 E), no hyper-threading |
| OS | Linux 6.6 under WSL2, 20 CPUs and 15 GiB RAM visible |
| threads | parallel: rayon default (20 threads); single: RAYON_NUM_THREADS=1 |
| criterion | 0.3.6, default settings (100 samples) |
| date | 2026-12-23 |

## Changes

1. `Cargo.toml`: linkg16 URL from ssh to https, same rev.
2. `benches/bench.rs`: `bench_passport` and the `com_scaling` items removed from the group.
3. 2^30 run only: `LOG2_NUM_LEAVES` 31 -> 30 in `benches/empty.rs` and `benches/microbenches/simple_expiry.rs` (tree height 24 -> 23, still 2^8 trees).

1 and 2 are in `patches/build_and_bench_group.patch`, 3 is in `patches/capacity_2p30.patch`. The repository has no lockfile; the one used is `patches/Cargo.lock`.

## Notes

- The `asm` feature has no effect here: ark-ff 0.3 enables its assembly only on nightly compilers. All numbers use the portable Rust field arithmetic.
- Proof sizes are from `proof_sizes.csv`, which records only the linkage proof. The monolithic proof is not recorded; the paper gives 192 B.
- Tree circuit: 28783 variables at height 24, 27565 at height 23, FFT domain 2^16 for both, so 2^31 and 2^30 cost nearly the same.

## Results

The bold rows are ShowCred (full) in Table 1, as sums of the medians and of the means.

### 2^31, parallel (default)

| item | median ms [95% CI] | mean ms [95% CI] | proof size (B) |
|---|---|---|---|
| Empty show: proving tree | 493.58 [491.35, 495.86] | 491.92 [486.68, 496.33] | - |
| Empty show: proving forest | 19.83 [19.45, 20.12] | 20.42 [19.94, 20.98] | - |
| Empty show: proving linkage | 4.29 [4.28, 4.31] | 4.32 [4.29, 4.37] | 744 |
| Empty show: verifying linkage | 3.05 [3.04, 3.07] | 3.07 [3.05, 3.08] | - |
| Empty show: proving monolithic | 507.71 [505.02, 512.10] | 510.17 [507.51, 512.88] | - |
| Empty show: verifying monolithic | 1.03 [1.03, 1.04] | 1.04 [1.04, 1.05] | - |
| **Empty show: tree + forest + linkage** | **517.70** | **516.66** | 744 |
| Expiry show: proving tree | 491.07 [487.37, 492.93] | 488.65 [484.01, 492.68] | - |
| Expiry show: proving forest | 19.19 [18.77, 20.31] | 24.31 [21.95, 27.30] | - |
| Expiry show: proving expiry | 34.34 [33.94, 34.71] | 35.00 [34.40, 35.88] | - |
| Expiry show: proving linkage | 6.36 [6.34, 6.41] | 6.42 [6.37, 6.48] | 1064 |
| Expiry show: verifying linkage | 4.49 [4.48, 4.51] | 4.53 [4.50, 4.56] | - |
| Expiry show: proving monolithic | 507.51 [502.92, 512.80] | 508.60 [505.77, 511.44] | - |
| Expiry show: verifying monolithic | 1.05 [1.05, 1.05] | 1.06 [1.05, 1.07] | - |
| **Expiry show: tree + forest + expiry + linkage** | **550.96** | **554.38** | 1064 |

### 2^31, single thread

| item | median ms [95% CI] | mean ms [95% CI] | proof size (B) |
|---|---|---|---|
| Empty show: proving tree | 1498.87 [1489.57, 1504.23] | 1498.60 [1494.29, 1502.97] | - |
| Empty show: proving forest | 81.66 [81.45, 81.87] | 81.84 [81.61, 82.07] | - |
| Empty show: proving linkage | 4.37 [4.35, 4.40] | 4.38 [4.36, 4.40] | 744 |
| Empty show: verifying linkage | 3.83 [3.81, 3.84] | 3.86 [3.83, 3.90] | - |
| Empty show: proving monolithic | 1525.15 [1521.71, 1529.70] | 1524.53 [1520.25, 1528.87] | - |
| Empty show: verifying monolithic | 1.50 [1.49, 1.50] | 1.50 [1.49, 1.51] | - |
| **Empty show: tree + forest + linkage** | **1584.90** | **1584.81** | 744 |
| Expiry show: proving tree | 1511.20 [1501.92, 1516.51] | 1512.07 [1499.66, 1524.34] | - |
| Expiry show: proving forest | 82.08 [81.83, 82.55] | 83.62 [83.00, 84.26] | - |
| Expiry show: proving expiry | 181.83 [181.07, 182.66] | 181.47 [179.68, 183.26] | - |
| Expiry show: proving linkage | 5.96 [5.90, 6.08] | 6.05 [6.00, 6.11] | 1064 |
| Expiry show: verifying linkage | 5.65 [5.63, 5.67] | 5.65 [5.64, 5.66] | - |
| Expiry show: proving monolithic | 1549.18 [1539.10, 1557.00] | 1554.78 [1542.26, 1567.13] | - |
| Expiry show: verifying monolithic | 1.47 [1.46, 1.47] | 1.48 [1.47, 1.49] | - |
| **Expiry show: tree + forest + expiry + linkage** | **1781.07** | **1783.21** | 1064 |

### 2^30, single thread

| item | median ms [95% CI] | mean ms [95% CI] | proof size (B) |
|---|---|---|---|
| Empty show: proving tree | 1490.51 [1482.65, 1499.49] | 1499.02 [1487.18, 1511.01] | - |
| Empty show: proving forest | 84.90 [83.86, 85.49] | 84.63 [84.24, 85.02] | - |
| Empty show: proving linkage | 4.36 [4.34, 4.39] | 4.38 [4.36, 4.40] | 744 |
| Empty show: verifying linkage | 3.83 [3.82, 3.85] | 3.86 [3.83, 3.91] | - |
| Empty show: proving monolithic | 1527.17 [1519.54, 1534.80] | 1531.14 [1524.34, 1538.56] | - |
| Empty show: verifying monolithic | 1.50 [1.49, 1.52] | 1.50 [1.49, 1.51] | - |
| **Empty show: tree + forest + linkage** | **1579.77** | **1588.02** | 744 |
| Expiry show: proving tree | 1478.73 [1470.32, 1488.52] | 1482.15 [1475.84, 1488.77] | - |
| Expiry show: proving forest | 77.58 [77.14, 78.08] | 77.78 [77.36, 78.33] | - |
| Expiry show: proving expiry | 183.23 [182.47, 184.05] | 183.70 [183.09, 184.33] | - |
| Expiry show: proving linkage | 6.47 [6.45, 6.50] | 6.49 [6.47, 6.52] | 1064 |
| Expiry show: verifying linkage | 5.70 [5.68, 5.73] | 5.70 [5.68, 5.73] | - |
| Expiry show: proving monolithic | 1518.87 [1512.60, 1525.25] | 1521.84 [1516.37, 1527.55] | - |
| Expiry show: verifying monolithic | 1.47 [1.46, 1.47] | 1.47 [1.46, 1.47] | - |
| **Expiry show: tree + forest + expiry + linkage** | **1746.01** | **1750.13** | 1064 |

Paper, Table 1 (2^31, i9-11900KB, 8 cores, medians): Simple Possession 465 ms full, 450 ms monolithic, 3 ms verify, 744 B; Expiry 526 ms full, 461 ms monolithic, 5 ms verify, 1064 B.

## Prebuilt binaries

`bin/bench_2p31` and `bin/bench_2p30` (x86_64 Linux) are the two benches built as above, with debug info stripped and local paths remapped. `target-cpu=native` ties them to CPUs like the one listed. Each writes `proof_sizes.csv` and `target/criterion/` to the current directory:

```
RAYON_NUM_THREADS=1 ./bench_2p30 --bench '^(Empty|Expiry) show: '
```

## Rerun

```
git clone https://github.com/rozbb/zkcreds-rs
cd zkcreds-rs
git checkout 197e46f70e95fe16e73ddb917b187a106742d037
git apply ../patches/build_and_bench_group.patch
cp ../patches/Cargo.lock .
cd ..
cp -r zkcreds-rs zkcreds-rs-2p30
(cd zkcreds-rs-2p30 && git apply ../patches/capacity_2p30.patch)

# in each of the two trees
RUSTFLAGS="-C target-cpu=native" cargo bench --locked --bench bench --no-run

./run.sh zkcreds-rs <result name> default
./run.sh zkcreds-rs <result name> 1
./run.sh zkcreds-rs-2p30 <result name> 1
python3 summarize.py
```

`run.sh` does not overwrite an existing result; `summarize.py` reads `parallel_2p31`, `single_2p31` and `single_2p30`.
