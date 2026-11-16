# benchmark_of_manuscript

## Plonky3

Built against Plonky3 commit `0d803737b681774186cd283b1fd2d8e493655c82` (2026-10-26), pinned in
`Cargo.toml`.

## Results

Desktop: Dell Pro Max Power T2, Intel Core Ultra 7 265, WSL2. rustc 1.95.0,
`-C target-cpu=native` (AVX2), release profile, single-threaded. Full output in
`results/desktop.txt`.

### Showing

100 runs after 2 warm-up, mean ± sd. 128 trace rows; FRI blowup 2^3, 37 queries, arity 2^2,
PoW batch 10 / query 16 bits.

| Relation | CredShow (ms) | CredVerify (ms) | Size (KB) | Conj. bits | Proven bits | Columns |
|---|---|---|---|---|---|---|
| baseline (φ = true) | 28.95 ± 5.40 | 7.19 ± 0.31 | 115.42 | 123 | 71 | 309 |
| age | 30.92 ± 6.95 | 7.37 ± 1.16 | 116.00 | 123 | 71 | 312 |
| child_or_elder | 30.94 ± 5.70 | 7.32 ± 0.17 | 116.08 | 123 | 71 | 313 |
| consent_age | 30.82 ± 6.60 | 7.25 ± 0.15 | 116.73 | 123 | 71 | 316 |
| membership | 29.70 ± 5.70 | 7.24 ± 0.18 | 117.17 | 123 | 71 | 319 |

### Issuance and revocation

Single credential, 100 runs after 5 warm-up, mean ± sd.

| Step | Time (µs) |
|---|---|
| CredReq (user) | 1.45 ± 0.02 |
| CredGrant (issuer) | 15.80 ± 1.63 |
| Issuance total | 17.24 ± 1.63 |
| Revoke (RA) | 14.29 ± 1.16 |

Batch, 10 runs per size, mean ± sd.

| n | Issue all (ms) | Per credential (µs) | Revoke all (ms) | Per credential (µs) |
|---|---|---|---|---|
| 2^10 | 18.00 ± 0.45 | 17.58 | 15.02 ± 0.41 | 14.67 |
| 2^11 | 35.76 ± 0.61 | 17.46 | 30.20 ± 0.43 | 14.75 |
| 2^12 | 72.35 ± 0.74 | 17.66 | 60.12 ± 0.47 | 14.68 |
| 2^13 | 144.28 ± 0.95 | 17.61 | 120.08 ± 0.46 | 14.66 |
| 2^14 | 295.24 ± 2.98 | 18.02 | 247.54 ± 1.97 | 15.11 |
| 2^15 | 611.92 ± 11.54 | 18.67 | 513.27 ± 12.04 | 15.66 |
| 2^16 | 1246.96 ± 55.98 | 19.03 | 1037.99 ± 50.83 | 15.84 |
| 2^17 | 2499.01 ± 100.63 | 19.07 | 2081.41 ± 71.30 | 15.88 |
| 2^18 | 4913.63 ± 150.25 | 18.74 | 4109.47 ± 129.26 | 15.68 |
| 2^19 | 9906.47 ± 261.65 | 18.90 | 8280.58 ± 258.04 | 15.79 |
| 2^20 | 20017.64 ± 350.63 | 19.09 | 17024.17 ± 633.55 | 16.24 |
