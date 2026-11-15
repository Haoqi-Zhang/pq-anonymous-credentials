//! Poseidon2 hash functions of the scheme.

use p3_baby_bear::{Poseidon2BabyBear, default_babybear_poseidon2_16};
use p3_field::PrimeCharacteristicRing;
use p3_symmetric::{Permutation, PseudoCompressionFunction, TruncatedPermutation};

use crate::params::{
    Attributes, DIGEST_LEN, Digest, Domain, F, LEAF_INPUT_LEN, NUM_ATTRS, RATE, Randomness,
    UPK_LEN, Upk, Usk, WIDTH,
};

pub type Perm = Poseidon2BabyBear<WIDTH>;
type Compress = TruncatedPermutation<Perm, 2, DIGEST_LEN, WIDTH>;

/// All hashing in the scheme: `H_key`, `H_leaf`, the 2-to-1 compression and the constants.
#[derive(Clone, Debug)]
pub struct Hasher {
    perm: Perm,
    compress: Compress,
}

impl Default for Hasher {
    fn default() -> Self {
        Self::new()
    }
}

impl Hasher {
    /// Poseidon2-16 with Plonky3's default BabyBear round constants.
    pub fn new() -> Self {
        let perm = default_babybear_poseidon2_16();
        Self {
            compress: Compress::new(perm.clone()),
            perm,
        }
    }

    /// `upk = H_key(usk)`.
    pub fn h_key(&self, usk: &Usk) -> Upk {
        self.sponge(Domain::Key, usk)
    }

    /// `leaf = H_leaf(upk, m, r)`.
    pub fn h_leaf(&self, upk: &Upk, m: &Attributes, r: &Randomness) -> Digest {
        let mut input = [F::ZERO; LEAF_INPUT_LEN];
        input[..UPK_LEN].copy_from_slice(upk);
        input[UPK_LEN..UPK_LEN + NUM_ATTRS].copy_from_slice(m);
        input[UPK_LEN + NUM_ATTRS..].copy_from_slice(r);
        self.sponge(Domain::Leaf, &input)
    }

    /// `H_set(x)`, the leaf of `x` in a set tree.
    pub fn h_set(&self, x: F) -> Digest {
        self.sponge(Domain::SetLeaf, &[x])
    }

    /// Merkle node from its two children: the first 8 elements of `P(left || right)`.
    pub fn compress(&self, left: &Digest, right: &Digest) -> Digest {
        self.compress.compress([*left, *right])
    }

    /// `Z0_cred`, `V`, `Z0_rev` or the empty set leaf: one permutation of the state that holds
    /// only the tag.
    pub fn constant(&self, domain: Domain) -> Digest {
        assert!(matches!(
            domain,
            Domain::Empty | Domain::Valid | Domain::Revoked | Domain::SetEmpty
        ));
        self.sponge(domain, &[])
    }

    fn sponge(&self, domain: Domain, input: &[F]) -> Digest {
        self.sponge_with_tag(domain.tag(), input)
    }

    /// Overwrite-mode sponge whose initial state holds `tag` in the first capacity element.
    /// It always applies at least one permutation.
    fn sponge_with_tag(&self, tag: F, input: &[F]) -> Digest {
        let mut state = [F::ZERO; WIDTH];
        state[RATE] = tag;
        if input.is_empty() {
            self.perm.permute_mut(&mut state);
        }
        for block in input.chunks(RATE) {
            state[..block.len()].copy_from_slice(block);
            self.perm.permute_mut(&mut state);
        }
        state[..DIGEST_LEN].try_into().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3_symmetric::{CryptographicHasher, PaddingFreeSponge};

    fn sample_input(len: usize) -> Vec<F> {
        (1..=len as u32).map(F::from_u32).collect()
    }

    #[test]
    fn zero_tag_sponge_matches_plonky3() {
        let hasher = Hasher::new();
        let reference = PaddingFreeSponge::<Perm, WIDTH, RATE, DIGEST_LEN>::new(
            default_babybear_poseidon2_16(),
        );
        for len in [1, 7, 8, 9, 16, 24] {
            let input = sample_input(len);
            assert_eq!(
                hasher.sponge_with_tag(F::ZERO, &input),
                reference.hash_slice(&input)
            );
        }
    }

    #[test]
    fn tag_changes_output() {
        let hasher = Hasher::new();
        let input = sample_input(LEAF_INPUT_LEN);
        assert_ne!(
            hasher.sponge(Domain::Key, &input),
            hasher.sponge(Domain::Leaf, &input)
        );
    }

    #[test]
    fn constants_are_distinct() {
        let hasher = Hasher::new();
        let z0_cred = hasher.constant(Domain::Empty);
        let v = hasher.constant(Domain::Valid);
        let z0_rev = hasher.constant(Domain::Revoked);
        assert_ne!(z0_cred, v);
        assert_ne!(z0_cred, z0_rev);
        assert_ne!(v, z0_rev);
    }

    #[test]
    fn compress_is_truncated_permutation() {
        let hasher = Hasher::new();
        let left: Digest = sample_input(DIGEST_LEN).try_into().unwrap();
        let right: Digest = core::array::from_fn(|i| F::from_u32(100 + i as u32));
        let mut state = [F::ZERO; WIDTH];
        state[..DIGEST_LEN].copy_from_slice(&left);
        state[DIGEST_LEN..].copy_from_slice(&right);
        hasher.perm.permute_mut(&mut state);
        assert_eq!(hasher.compress(&left, &right), state[..DIGEST_LEN]);
        assert_ne!(
            hasher.compress(&left, &right),
            hasher.compress(&right, &left)
        );
    }
}
