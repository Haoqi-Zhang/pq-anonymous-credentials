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
| CredReq (user) | 1.60 ± 0.02 |
| CredGrant (issuer) | 17.56 ± 1.71 |
| Issuance total | 19.15 ± 1.71 |
| Revoke (RA) | 16.17 ± 4.55 |

Batch, 10 runs per size, mean ± sd.

| n | Issue all (ms) | Per credential (µs) | Revoke all (ms) | Per credential (µs) |
|---|---|---|---|---|
| 1000 | 19.50 ± 0.32 | 19.50 | 16.28 ± 0.45 | 16.28 |
| 10000 | 196.44 ± 5.39 | 19.64 | 163.27 ± 3.97 | 16.33 |
| 100000 | 1960.36 ± 13.04 | 19.60 | 1651.17 ± 28.69 | 16.51 |
