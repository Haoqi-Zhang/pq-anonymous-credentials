//! Fixed parameters of the scheme.
//!
//! The rest of the crate takes every size from this file, so a value changed here changes
//! everywhere.

use p3_baby_bear::BabyBear;
use p3_field::PrimeField32;

/// Field that holds every value in the scheme.
pub type F = BabyBear;

// ---------------------------------------------------------------------------
// Poseidon2 shape
// ---------------------------------------------------------------------------

/// Width of the Poseidon2 permutation.
pub const WIDTH: usize = 16;

/// Number of input elements the sponge absorbs per permutation call.
pub const RATE: usize = 8;

/// The state elements that input never overwrites. The domain-separation tag goes here.
pub const CAPACITY: usize = WIDTH - RATE;

/// Number of elements in every digest: upk, leaves, Merkle nodes and roots.
///
/// 8 elements are about 247 bits, which gives about 124-bit collision resistance. That is the
/// same level as the Merkle trees and FRI inside the STARK.
pub const DIGEST_LEN: usize = 8;

// ---------------------------------------------------------------------------
// Sizes of the scheme's values
// ---------------------------------------------------------------------------

/// Number of elements in a user secret key.
pub const USK_LEN: usize = 8;

/// Number of elements in a user public key, `upk = H_key(usk)`.
pub const UPK_LEN: usize = DIGEST_LEN;

/// Number of elements in the randomness `r` the user picks at issuance.
///
/// `r` keeps the public leaf from revealing `(upk, m)`, so it needs at least lambda bits of
/// entropy.
pub const R_LEN: usize = 8;

/// Number of attributes, one field element each: given name, family name and six others.
pub const NUM_ATTRS: usize = 8;

/// Number of elements in the showing context `ctx` chosen by the verifier.
pub const CTX_LEN: usize = 8;

/// Input length of `H_key`: `usk`.
pub const KEY_INPUT_LEN: usize = USK_LEN;

/// Input length of `H_leaf`: `upk || m || r`.
pub const LEAF_INPUT_LEN: usize = UPK_LEN + NUM_ATTRS + R_LEN;

pub type Digest = [F; DIGEST_LEN];
pub type Usk = [F; USK_LEN];
pub type Upk = [F; UPK_LEN];
pub type Randomness = [F; R_LEN];
pub type Attributes = [F; NUM_ATTRS];
pub type Ctx = [F; CTX_LEN];

// ---------------------------------------------------------------------------
// Merkle trees
// ---------------------------------------------------------------------------

/// Depth of both the issuance tree and the revocation tree.
pub const TREE_DEPTH: usize = 30;

/// Number of leaves in each tree. The leaf index `ctr` is also the revocation handle.
pub const NUM_LEAVES: u64 = 1 << TREE_DEPTH;

// ---------------------------------------------------------------------------
// Membership sets
// ---------------------------------------------------------------------------

/// Depth of the Merkle tree over a public set of GeoNames IDs in φ, room for 2^25 elements.
/// Separate from the two trees above.
pub const SET_DEPTH: usize = 25;

// ---------------------------------------------------------------------------
// Permutation counts
// ---------------------------------------------------------------------------

/// Permutation calls for `H_key`.
pub const KEY_HASH_PERMS: usize = KEY_INPUT_LEN.div_ceil(RATE);

/// Permutation calls for `H_leaf`.
pub const LEAF_HASH_PERMS: usize = LEAF_INPUT_LEN.div_ceil(RATE);

/// Permutation calls in one showing: `H_key`, `H_leaf`, and one 2-to-1 compression per level of
/// each of the two trees.
pub const SHOW_PERMS: usize = KEY_HASH_PERMS + LEAF_HASH_PERMS + 2 * TREE_DEPTH;

// ---------------------------------------------------------------------------
// Domain separation
// ---------------------------------------------------------------------------

/// Purpose of a sponge call. Its tag is written into the first capacity element of the initial
/// state, which makes each purpose behave as an independent hash function.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum Domain {
    /// `upk = H_key(usk)`.
    Key = 1,
    /// `leaf = H_leaf(upk, m, r)`.
    Leaf = 2,
    /// `Z0_cred`, the empty leaf of the issuance tree.
    Empty = 3,
    /// `V`, the valid leaf of the revocation tree.
    Valid = 4,
    /// `Z0_rev`, the revoked leaf of the revocation tree.
    Revoked = 5,
    /// `H_set(x)`, the leaf of element `x` in a set tree.
    SetLeaf = 6,
    /// The empty leaf of a set tree.
    SetEmpty = 7,
}

impl Domain {
    pub const ALL: [Self; 7] = [
        Self::Key,
        Self::Leaf,
        Self::Empty,
        Self::Valid,
        Self::Revoked,
        Self::SetLeaf,
        Self::SetEmpty,
    ];

    /// The tag as a field element.
    pub const fn tag(self) -> F {
        F::new(self as u32)
    }
}

// ---------------------------------------------------------------------------
// Compile-time checks
// ---------------------------------------------------------------------------

const _: () = {
    // H_key and H_leaf read the digest out of the rate part of the state.
    assert!(DIGEST_LEN <= RATE);
    // A 2-to-1 compression puts both children into one state.
    assert!(2 * DIGEST_LEN == WIDTH);
    // The tag needs one capacity element.
    assert!(CAPACITY >= 1);
    // The secret key carries at least as much entropy as a digest.
    assert!(USK_LEN >= DIGEST_LEN);
    // Every leaf index is below p, so it fits in one field element and its bits are unique.
    assert!(NUM_LEAVES < <F as PrimeField32>::ORDER_U32 as u64);
    // Set leaf indices fit in a u32.
    assert!(SET_DEPTH < 32);
};

#[cfg(test)]
mod tests {
    use super::*;
    use p3_field::PrimeCharacteristicRing;

    #[test]
    fn permutation_counts() {
        assert_eq!(LEAF_INPUT_LEN, 24);
        assert_eq!(KEY_HASH_PERMS, 1);
        assert_eq!(LEAF_HASH_PERMS, 3);
        assert_eq!(SHOW_PERMS, 64);
        assert!(SHOW_PERMS.is_power_of_two());
    }

    #[test]
    fn tags_are_nonzero_and_distinct() {
        for (i, a) in Domain::ALL.iter().enumerate() {
            assert_ne!(a.tag(), F::ZERO);
            for b in &Domain::ALL[i + 1..] {
                assert_ne!(a.tag(), b.tag());
            }
        }
    }
}
