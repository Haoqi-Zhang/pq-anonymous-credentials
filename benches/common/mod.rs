//! Helpers shared by the benchmarks.

/// Prints the machine and build the numbers come from.
pub fn print_environment() {
    let simd: Vec<&str> = [
        ("avx512f", cfg!(target_feature = "avx512f")),
        ("avx2", cfg!(target_feature = "avx2")),
        ("neon", cfg!(target_feature = "neon")),
    ]
    .into_iter()
    .filter(|(_, on)| *on)
    .map(|(name, _)| name)
    .collect();
    let simd = if simd.is_empty() {
        "none (scalar code)".to_string()
    } else {
        simd.join(" ")
    };

    println!("Environment");
    println!("  cpu      {}", cpu_model());
    println!(
        "  target   {}-{}",
        std::env::consts::ARCH,
        std::env::consts::OS
    );
    println!("  simd     {simd}");
    println!("  threads  1 (Plonky3 `parallel` off)");
    println!();
}

/// CPU model from `/proc/cpuinfo`, where it exists.
fn cpu_model() -> String {
    std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|info| {
            info.lines()
                .find(|l| l.starts_with("model name") || l.starts_with("Hardware"))
                .and_then(|l| l.split(':').nth(1))
                .map(|m| m.trim().to_string())
        })
        .unwrap_or_else(|| "unknown, record it by hand".to_string())
}
