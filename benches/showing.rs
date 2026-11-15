//! Timing of CredShow and CredVerify and the presentation size, one row per relation.
//!
//! Run with `cargo bench --bench showing`.
//!
//! Build notes. Plonky3 picks its SIMD code at compile time, so `.cargo/config.toml` builds host
//! targets with `-C target-cpu=native`. On x86 compile on the machine that runs the benchmark.
//! aarch64 always has NEON, so binaries cross-compiled for phones are fine; never use
//! `target-cpu=native` when cross-compiling. All benchmarks are single-threaded on every device:
//! Plonky3's `parallel` feature stays off. The environment is printed before the results.

mod common;

use std::hint::black_box;
use std::time::{Duration, Instant};

use benchmark_of_manuscript::air::credential::HEIGHT;
use benchmark_of_manuscript::attributes::{
    ADULT_CUTOFF, CHILD_CUTOFF, ELDER_CUTOFF, SAMPLE_USERS, consent_table,
};
use benchmark_of_manuscript::relations::{
    AgeRelation, BaselineRelation, ChildOrElderRelation, ConsentAgeRelation, MembershipRelation,
    Relation,
};
use benchmark_of_manuscript::scheme::{
    PublicParams, cred_show, cred_verify, gen_pol, issue, issuer_setup, ra_setup, setup, user_setup,
};
use benchmark_of_manuscript::set_tree::SetTree;
use benchmark_of_manuscript::stark::{fri_parameters, security_bits};
use rand::SeedableRng;
use rand::rngs::StdRng;

const RUNS: usize = 100;
const WARMUP_RUNS: usize = 2;

fn main() {
    let pp = setup();
    let mut rng = StdRng::seed_from_u64(0);

    common::print_environment();
    let fri = fri_parameters(());
    println!("STARK");
    println!(
        "  FRI      blowup 2^{}, {} queries, arity 2^{}, PoW batch {} / query {} bits",
        fri.log_blowup,
        fri.num_queries,
        fri.max_log_arity,
        fri.batch_proof_of_work_bits,
        fri.query_proof_of_work_bits
    );
    println!("  trace    {HEIGHT} rows");
    println!();

    println!("Showing ({RUNS} runs after {WARMUP_RUNS} warm-up, mean ± sd)");
    println!(
        "  {:<16}  {:>20}  {:>20}  {:>10}  {:>11}  {:>6}  {:>7}",
        "relation",
        "CredShow (ms)",
        "CredVerify (ms)",
        "size (KB)",
        "conj. bits",
        "proven",
        "columns"
    );
    bench_relation(&pp, &mut rng, "baseline", BaselineRelation::new(&pp), ());
    bench_relation(
        &pp,
        &mut rng,
        "age",
        AgeRelation::new(&pp, ADULT_CUTOFF),
        (),
    );
    bench_relation(
        &pp,
        &mut rng,
        "child_or_elder",
        ChildOrElderRelation::new(&pp, CHILD_CUTOFF, ELDER_CUTOFF),
        (),
    );
    bench_relation(
        &pp,
        &mut rng,
        "consent_age",
        ConsentAgeRelation::new(&pp, &consent_table()),
        (),
    );
    // The cities of the sample users, built outside the timed part. The cost depends only on
    // SET_DEPTH, not on the set.
    let cities: Vec<u32> = SAMPLE_USERS.iter().map(|p| p.resident_city).collect();
    let cities = SetTree::new(&pp.hasher, &cities);
    bench_relation(
        &pp,
        &mut rng,
        "membership",
        MembershipRelation::new(&pp, cities.root()),
        cities.open(SAMPLE_USERS[0].resident_city).unwrap(),
    );
}

/// Issues a credential to the first sample user that satisfies φ, then shows and verifies it.
fn bench_relation<R: Relation>(
    pp: &PublicParams,
    rng: &mut StdRng,
    name: &str,
    phi: R,
    aux: R::Aux,
) {
    let m = SAMPLE_USERS
        .iter()
        .map(|user| user.encode())
        .find(|m| phi.holds(m, &aux))
        .expect("no sample user satisfies φ");
    let mut pub_i = issuer_setup(pp);
    let pub_ra = ra_setup(pp);
    let (usk, upk) = user_setup(pp, rng);
    let cred = issue(pp, &mut pub_i, &upk, &m, rng).unwrap();
    let (phi, ctx) = gen_pol(phi, rng);

    let (mut show, mut verify, mut size) = (vec![], vec![], vec![]);
    for run in 0..WARMUP_RUNS + RUNS {
        let t = Instant::now();
        let pi = cred_show(pp, &pub_i, &pub_ra, &phi, &ctx, &usk, &m, &cred, &aux).unwrap();
        let t_show = t.elapsed();

        let t = Instant::now();
        let ok = black_box(cred_verify(pp, &pub_i, &pub_ra, &phi, &ctx, &pi));
        let t_verify = t.elapsed();
        assert!(ok, "{name}: verification failed");

        if run >= WARMUP_RUNS {
            show.push(t_show);
            verify.push(t_verify);
            size.push(postcard::to_allocvec(&pi).unwrap().len());
        }
    }

    let (show_mean, show_sd) = mean_sd(&show);
    let (verify_mean, verify_sd) = mean_sd(&verify);
    let size_kb = size.iter().sum::<usize>() as f64 / size.len() as f64 / 1024.0;
    let (conjectured, proven) = security_bits(&phi, HEIGHT.ilog2() as usize);
    let columns = phi.width();
    println!(
        "  {name:<16}  {show_mean:>10.2} ± {show_sd:>7.2}  {verify_mean:>10.2} ± {verify_sd:>7.2}  {size_kb:>10.2}  {conjectured:>11}  {proven:>6}  {columns:>7}"
    );
}

/// Mean and sample standard deviation, in milliseconds.
fn mean_sd(times: &[Duration]) -> (f64, f64) {
    let xs: Vec<f64> = times.iter().map(|t| t.as_secs_f64() * 1e3).collect();
    let n = xs.len() as f64;
    let mean = xs.iter().sum::<f64>() / n;
    let var = xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    (mean, var.sqrt())
}
