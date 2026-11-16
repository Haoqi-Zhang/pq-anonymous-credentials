//! Timing of issuance and revocation, for one credential at a time and in batches.
//!
//! Run with `cargo bench --bench issuance_revocation`.
//! The build notes in `showing.rs` apply here too.

mod common;

use std::hint::black_box;
use std::time::{Duration, Instant};

use benchmark_of_manuscript::params::{Attributes, Upk};
use benchmark_of_manuscript::scheme::{
    PublicParams, cred_grant, cred_req_finish, cred_req_start, issue, issuer_setup, ra_setup,
    revoke, setup, user_setup,
};
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

const SINGLE_RUNS: usize = 100;
const SINGLE_WARMUP_RUNS: usize = 5;
/// n = 2^10, 2^11, ..., 2^20.
const BATCH_SIZES: [usize; 11] = [
    1 << 10,
    1 << 11,
    1 << 12,
    1 << 13,
    1 << 14,
    1 << 15,
    1 << 16,
    1 << 17,
    1 << 18,
    1 << 19,
    1 << 20,
];
const BATCH_RUNS: usize = 10;

fn main() {
    common::print_environment();
    let pp = setup();
    let mut rng = StdRng::seed_from_u64(0);
    single(&pp, &mut rng);
    batch(&pp, &mut rng);
}

fn new_user(pp: &PublicParams, rng: &mut StdRng) -> (Upk, Attributes) {
    let (_, upk) = user_setup(pp, rng);
    let m = core::array::from_fn(|_| rng.random());
    (upk, m)
}

/// Issues one credential and revokes it, `SINGLE_RUNS` times on the same board.
fn single(pp: &PublicParams, rng: &mut StdRng) {
    let mut pub_i = issuer_setup(pp);
    let mut pub_ra = ra_setup(pp);
    let (mut user, mut issuer, mut total, mut ra) = (vec![], vec![], vec![], vec![]);

    for run in 0..SINGLE_WARMUP_RUNS + SINGLE_RUNS {
        let (upk, m) = new_user(pp, rng);

        let t = Instant::now();
        let r = cred_req_start(rng);
        let t_start = t.elapsed();

        let t = Instant::now();
        let ctr = cred_grant(pp, &mut pub_i, &upk, &m, &r).unwrap();
        let t_grant = t.elapsed();

        let t = Instant::now();
        let cred = black_box(cred_req_finish(pp, &pub_i, &upk, &m, r, ctr).unwrap());
        let t_finish = t.elapsed();

        let t = Instant::now();
        revoke(pp, &mut pub_ra, cred.ctr);
        let t_revoke = t.elapsed();

        if run >= SINGLE_WARMUP_RUNS {
            user.push(t_start + t_finish);
            issuer.push(t_grant);
            total.push(t_start + t_grant + t_finish);
            ra.push(t_revoke);
        }
    }
    black_box((&pub_i, &pub_ra));

    println!(
        "Single credential ({SINGLE_RUNS} runs after {SINGLE_WARMUP_RUNS} warm-up, mean ± sd)"
    );
    for (name, times) in [
        ("CredReq (user)", &user),
        ("CredGrant (issuer)", &issuer),
        ("Issuance total", &total),
        ("Revoke (RA)", &ra),
    ] {
        let (mean, sd) = mean_sd_micros(times);
        println!("  {name:<20} {mean:>9.2} ± {sd:>6.2} µs");
    }
    println!();
}

/// For each batch size n: issues n credentials, then revokes all n, on fresh boards,
/// `BATCH_RUNS` times.
fn batch(pp: &PublicParams, rng: &mut StdRng) {
    println!("Batch ({BATCH_RUNS} runs per size, mean ± sd)");
    println!(
        "  {:>8}  {:>22}  {:>12}  {:>22}  {:>12}",
        "n", "issue all (ms)", "per cred µs", "revoke all (ms)", "per cred µs"
    );

    for &n in &BATCH_SIZES {
        let users: Vec<_> = (0..n).map(|_| new_user(pp, rng)).collect();
        let (mut issue_times, mut revoke_times) = (vec![], vec![]);

        for _ in 0..BATCH_RUNS {
            let mut pub_i = issuer_setup(pp);
            let mut pub_ra = ra_setup(pp);
            let mut creds = Vec::with_capacity(n);

            let t = Instant::now();
            for (upk, m) in &users {
                creds.push(issue(pp, &mut pub_i, upk, m, rng).unwrap());
            }
            issue_times.push(t.elapsed());

            let t = Instant::now();
            for cred in &creds {
                revoke(pp, &mut pub_ra, cred.ctr);
            }
            revoke_times.push(t.elapsed());

            black_box((&pub_i, &pub_ra));
        }

        let (issue_mean, issue_sd) = mean_sd_micros(&issue_times);
        let (revoke_mean, revoke_sd) = mean_sd_micros(&revoke_times);
        println!(
            "  {n:>8}  {:>12.2} ± {:>7.2}  {:>12.2}  {:>12.2} ± {:>7.2}  {:>12.2}",
            issue_mean / 1e3,
            issue_sd / 1e3,
            issue_mean / n as f64,
            revoke_mean / 1e3,
            revoke_sd / 1e3,
            revoke_mean / n as f64,
        );
    }
}

/// Mean and sample standard deviation, in microseconds.
fn mean_sd_micros(times: &[Duration]) -> (f64, f64) {
    let xs: Vec<f64> = times.iter().map(|t| t.as_secs_f64() * 1e6).collect();
    let n = xs.len() as f64;
    let mean = xs.iter().sum::<f64>() / n;
    let var = xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    (mean, var.sqrt())
}
