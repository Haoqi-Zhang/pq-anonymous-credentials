//! The zkSTARK instantiating the zkSNARK of the scheme: uni-stark with hiding FRI over BabyBear.

use p3_air::{Air, DebugConstraintBuilder};
use p3_baby_bear::default_babybear_poseidon2_16;
use p3_challenger::DuplexChallenger;
use p3_commit::ExtensionMmcs;
use p3_dft::Radix2DitParallel;
use p3_field::coset::TwoAdicMultiplicativeCoset;
use p3_field::extension::BinomialExtensionField;
use p3_field::{BasedVectorSpace, Field, PrimeCharacteristicRing, PrimeField32};
use p3_fri::{FriParameters, HidingFriPcs};
use p3_matrix::dense::RowMajorMatrix;
use p3_merkle_tree::MerkleTreeHidingMmcs;
use p3_symmetric::{PaddingFreeSponge, TruncatedPermutation};
use p3_uni_stark::{
    AirLayout, ConjecturedSecurity, OpeningShape, Proof, ProvenSecurity, QuotientAir, StarkConfig,
    StarkSecurityParams, SymbolicAirBuilder, VerifierConstraintFolder,
};
use rand::SeedableRng;
use rand::rngs::{StdRng, SysRng};

use crate::hash::Perm;
use crate::params::{DIGEST_LEN, F, RATE, WIDTH};

/// Quintic extension, about 155 bits.
pub type Challenge = BinomialExtensionField<F, 5>;

/// Salt elements per Merkle leaf of a hiding commitment.
const SALT_ELEMS: usize = 5;

/// Random codewords mixed into the FRI batch; at least the extension degree.
const NUM_RANDOM_CODEWORDS: usize = 5;

type MerkleHash = PaddingFreeSponge<Perm, WIDTH, RATE, DIGEST_LEN>;
type MerkleCompress = TruncatedPermutation<Perm, 2, DIGEST_LEN, WIDTH>;
type ValMmcs = MerkleTreeHidingMmcs<
    <F as Field>::Packing,
    <F as Field>::Packing,
    MerkleHash,
    MerkleCompress,
    StdRng,
    2,
    DIGEST_LEN,
    SALT_ELEMS,
>;
type ChallengeMmcs = ExtensionMmcs<F, Challenge, ValMmcs>;
type Dft = Radix2DitParallel<F>;
type Pcs = HidingFriPcs<F, Dft, ValMmcs, ChallengeMmcs, StdRng>;
type Challenger = DuplexChallenger<F, Perm, WIDTH, RATE>;

/// `pp_SNARK`.
pub type ZkStarkCfg = StarkConfig<Pcs, Challenge, Challenger>;

/// A presentation `pi`.
pub type Presentation = Proof<ZkStarkCfg>;

/// The bounds uni-stark's `prove` and `verify` and the security estimate put on an AIR.
pub trait StarkAir:
    QuotientAir<ZkStarkCfg>
    + Air<SymbolicAirBuilder<F>>
    + Air<SymbolicAirBuilder<F, Challenge>>
    + for<'a> Air<VerifierConstraintFolder<'a, ZkStarkCfg>>
    + for<'a> Air<DebugConstraintBuilder<'a, F>>
{
}

impl<A> StarkAir for A where
    A: QuotientAir<ZkStarkCfg>
        + Air<SymbolicAirBuilder<F>>
        + Air<SymbolicAirBuilder<F, Challenge>>
        + for<'a> Air<VerifierConstraintFolder<'a, ZkStarkCfg>>
        + for<'a> Air<DebugConstraintBuilder<'a, F>>
{
}

/// FRI parameters of `pp_SNARK`. The trace height must be at least `2 * (5 * 2 + num_queries)`
/// for hiding FRI.
///
/// Parameters target conjectured security; proven security is reported but is not the target.
pub fn fri_parameters<M>(mmcs: M) -> FriParameters<M> {
    FriParameters {
        log_blowup: 3,
        log_final_poly_len: 0,
        max_log_arity: 2,
        // The fewest queries that keep conjectured 123 bits (the digest's cap); proven 71 bits.
        num_queries: 37,
        batch_proof_of_work_bits: 10,
        commit_proof_of_work_bits: 0,
        query_proof_of_work_bits: 16,
        mmcs,
    }
}

pub fn zk_stark_config() -> ZkStarkCfg {
    let perm = default_babybear_poseidon2_16();
    let val_mmcs = ValMmcs::new(
        MerkleHash::new(perm.clone()),
        MerkleCompress::new(perm.clone()),
        0,
        os_rng(),
    );
    let challenge_mmcs = ChallengeMmcs::new(val_mmcs.clone());
    let pcs = Pcs::new(
        Dft::default(),
        val_mmcs,
        fri_parameters(challenge_mmcs),
        NUM_RANDOM_CODEWORDS,
        os_rng(),
    );
    ZkStarkCfg::new(pcs, Challenger::new(perm))
}

/// `(conjectured, proven)` security bits of proving `air` over `2^log_height` rows, from
/// Plonky3's estimator.
pub fn security_bits<A: StarkAir>(air: &A, log_height: usize) -> (usize, usize) {
    let fri = fri_parameters(());
    let field_bits = <Challenge as BasedVectorSpace<F>>::DIMENSION * F::bits();
    let digest_bits = DIGEST_LEN as f64 * f64::from(F::ORDER_U32).log2();
    let params = StarkSecurityParams::from_air::<F, Challenge, _>(
        fri.security_regime(),
        air,
        AirLayout::from_air::<F>(air),
        TwoAdicMultiplicativeCoset::new(F::ONE, log_height).unwrap(),
        field_bits,
        (digest_bits / 2.0) as usize,
        2,
        OpeningShape::Hiding {
            num_random_codewords: NUM_RANDOM_CODEWORDS,
        },
        fri.grinding_sites(),
    );
    // Hiding doubles the committed trace.
    let degree_bits = log_height + 1;
    (
        ConjecturedSecurity::compute_from_params(&params, degree_bits).security_bits,
        ProvenSecurity::compute_from_proof(degree_bits, &params).security_bits(),
    )
}

/// Panics if proving fails, which only happens on a bug in the AIR, the trace or the config.
pub fn prove<A: StarkAir>(
    config: &ZkStarkCfg,
    air: &A,
    trace: RowMajorMatrix<F>,
    public_values: &[F],
) -> Presentation {
    p3_uni_stark::prove(config, air, trace, public_values).expect("proving failed")
}

pub fn verify<A: StarkAir>(
    config: &ZkStarkCfg,
    air: &A,
    proof: &Presentation,
    public_values: &[F],
) -> bool {
    p3_uni_stark::verify(config, air, proof, public_values).is_ok()
}

fn os_rng() -> StdRng {
    StdRng::try_from_rng(&mut SysRng).expect("no OS randomness")
}

#[cfg(test)]
mod tests {
    use p3_air::{AirBuilder, BaseAir, WindowAccess};
    use p3_field::PrimeCharacteristicRing;

    use super::*;

    /// `x_0 = 0, x_{i+1} = x_i + 1`, with one public value that no constraint reads.
    struct Counter;

    impl<T> BaseAir<T> for Counter {
        fn width(&self) -> usize {
            1
        }

        fn num_public_values(&self) -> usize {
            1
        }
    }

    impl<AB: AirBuilder> Air<AB> for Counter {
        fn eval(&self, builder: &mut AB) {
            let main = builder.main();
            let (local, next) = (main.current_slice()[0], main.next_slice()[0]);
            builder.when_first_row().assert_zero(local);
            builder
                .when_transition()
                .assert_eq(next, local + AB::Expr::ONE);
        }
    }

    fn counter_trace(height: usize) -> RowMajorMatrix<F> {
        RowMajorMatrix::new_col((0..height as u32).map(F::new).collect())
    }

    #[test]
    fn unconstrained_public_value_is_bound() {
        let config = zk_stark_config();
        let proof = prove(&config, &Counter, counter_trace(256), &[F::new(7)]);
        assert!(verify(&config, &Counter, &proof, &[F::new(7)]));
        assert!(!verify(&config, &Counter, &proof, &[F::new(8)]));
    }

    #[test]
    fn hiding_budget_needs_128_rows() {
        let config = zk_stark_config();
        let pv = [F::new(7)];
        assert!(p3_uni_stark::prove(&config, &Counter, counter_trace(64), &pv).is_err());
        assert!(p3_uni_stark::prove(&config, &Counter, counter_trace(128), &pv).is_ok());
    }
}
