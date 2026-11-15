//! The repository's two benchmarks as a static library for the iOS app in `../PQBench`.
//! See `build.rs` for how the benchmark files are brought in. Output goes to stdout.

#[path = "../../../benches/common/mod.rs"]
mod common;

mod issuance_revocation {
    include!(concat!(env!("OUT_DIR"), "/issuance_revocation.rs"));
}

mod showing {
    include!(concat!(env!("OUT_DIR"), "/showing.rs"));
}

/// Keeps the calling thread busy for `seconds`, so the first timed section runs on a performance
/// core at full clock. `cargo bench` gets this from Cargo's own work just before it starts the
/// benchmark; an app that has been idle does not, and the first section (about 14 ms) then runs
/// on a slow core.
#[unsafe(no_mangle)]
pub extern "C" fn pq_bench_warm_up(seconds: f64) {
    let start = std::time::Instant::now();
    let mut x = 1u64;
    while start.elapsed().as_secs_f64() < seconds {
        for _ in 0..100_000 {
            x = std::hint::black_box(
                x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407),
            );
        }
    }
}

/// Same as `cargo bench --bench issuance_revocation`.
#[unsafe(no_mangle)]
pub extern "C" fn pq_bench_issuance_revocation() {
    issuance_revocation::main();
}

/// Same as `cargo bench --bench showing`.
#[unsafe(no_mangle)]
pub extern "C" fn pq_bench_showing() {
    showing::main();
}
