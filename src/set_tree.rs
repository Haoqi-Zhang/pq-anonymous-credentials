//! Merkle tree of depth `SET_DEPTH` over a public set, for membership proofs in φ. Separate
//! from the issuance and revocation trees.
//!
//! Element `k` of the set is leaf `k`, `H_set(x_k)`; the other leaves are the empty set leaf.

use std::collections::HashMap;

use p3_field::PrimeField32;

use crate::hash::Hasher;
use crate::params::{Digest, Domain, F, SET_DEPTH};

/// Siblings from the leaf level up to the level below the root.
pub type SetPath = [Digest; SET_DEPTH];

/// `aux` of a membership proof: the leaf index of the value and its path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetOpening {
    pub index: u32,
    pub path: SetPath,
}

#[derive(Clone, Debug)]
pub struct SetTree {
    /// `levels[l]` holds the nodes at height `l` that have an element below them.
    levels: Vec<Vec<Digest>>,
    /// `defaults[l]` is the root of a height-`l` subtree of empty leaves.
    defaults: [Digest; SET_DEPTH + 1],
    positions: HashMap<u32, u32>,
}

impl SetTree {
    /// Builds the tree over `elements`, which must be distinct and below p.
    pub fn new(hasher: &Hasher, elements: &[u32]) -> Self {
        assert!(elements.len() <= 1 << SET_DEPTH, "set too large");
        let mut positions = HashMap::new();
        for (k, &x) in elements.iter().enumerate() {
            assert!(x < F::ORDER_U32, "element out of range");
            assert!(positions.insert(x, k as u32).is_none(), "duplicate element");
        }

        let mut defaults = [hasher.constant(Domain::SetEmpty); SET_DEPTH + 1];
        for l in 0..SET_DEPTH {
            defaults[l + 1] = hasher.compress(&defaults[l], &defaults[l]);
        }
        let mut levels = vec![
            elements
                .iter()
                .map(|&x| hasher.h_set(F::new(x)))
                .collect::<Vec<_>>(),
        ];
        for l in 0..SET_DEPTH {
            let above = levels[l]
                .chunks(2)
                .map(|pair| hasher.compress(&pair[0], pair.get(1).unwrap_or(&defaults[l])))
                .collect();
            levels.push(above);
        }
        Self {
            levels,
            defaults,
            positions,
        }
    }

    pub fn root(&self) -> Digest {
        self.node(SET_DEPTH, 0)
    }

    /// The opening of `x`, or `None` if `x` is not in the set.
    pub fn open(&self, x: u32) -> Option<SetOpening> {
        let &index = self.positions.get(&x)?;
        Some(SetOpening {
            index,
            path: core::array::from_fn(|l| self.node(l, (index >> l) ^ 1)),
        })
    }

    fn node(&self, level: usize, index: u32) -> Digest {
        self.levels[level]
            .get(index as usize)
            .copied()
            .unwrap_or(self.defaults[level])
    }
}

/// Whether `x` sits at `opening.index` under `root`.
pub fn verify(hasher: &Hasher, root: &Digest, x: F, opening: &SetOpening) -> bool {
    if opening.index >= 1 << SET_DEPTH {
        return false;
    }
    let mut cur = hasher.h_set(x);
    for (l, sibling) in opening.path.iter().enumerate() {
        cur = if (opening.index >> l) & 1 == 0 {
            hasher.compress(&cur, sibling)
        } else {
            hasher.compress(sibling, &cur)
        };
    }
    cur == *root
}

#[cfg(test)]
mod tests {
    use p3_field::PrimeCharacteristicRing;

    use super::*;

    /// GeoNames IDs of Brisbane, Berlin and Paris.
    const SET: [u32; 3] = [2174003, 2950159, 2988507];
    /// Sydney.
    const OUTSIDE: u32 = 2147714;

    #[test]
    fn root_hashes_the_elements_with_empty_subtrees() {
        let hasher = Hasher::new();
        let leaf = |x| hasher.h_set(F::new(x));
        // empty[l]: root of a height-l subtree of empty leaves.
        let mut empty = vec![hasher.constant(Domain::SetEmpty)];
        for l in 0..SET_DEPTH {
            empty.push(hasher.compress(&empty[l], &empty[l]));
        }
        let mut node = hasher.compress(
            &hasher.compress(&leaf(SET[0]), &leaf(SET[1])),
            &hasher.compress(&leaf(SET[2]), &empty[0]),
        );
        for e in &empty[2..SET_DEPTH] {
            node = hasher.compress(&node, e);
        }
        assert_eq!(SetTree::new(&hasher, &SET).root(), node);
    }

    #[test]
    fn members_open_and_verify() {
        let hasher = Hasher::new();
        let tree = SetTree::new(&hasher, &SET);
        for (k, &x) in SET.iter().enumerate() {
            let opening = tree.open(x).unwrap();
            assert_eq!(opening.index, k as u32);
            assert!(verify(&hasher, &tree.root(), F::new(x), &opening));
        }
    }

    #[test]
    fn non_members_fail() {
        let hasher = Hasher::new();
        let tree = SetTree::new(&hasher, &SET);
        assert!(tree.open(OUTSIDE).is_none());
        let opening = tree.open(SET[0]).unwrap();
        assert!(!verify(&hasher, &tree.root(), F::new(OUTSIDE), &opening));
        let shifted = SetOpening {
            index: opening.index + 1,
            ..opening.clone()
        };
        assert!(!verify(&hasher, &tree.root(), F::new(SET[0]), &shifted));
        let other = SetTree::new(&hasher, &[OUTSIDE]);
        let other_opening = other.open(OUTSIDE).unwrap();
        assert!(!verify(
            &hasher,
            &tree.root(),
            F::new(OUTSIDE),
            &other_opening
        ));
    }

    #[test]
    fn empty_leaf_is_not_a_member_leaf() {
        let hasher = Hasher::new();
        assert_ne!(hasher.constant(Domain::SetEmpty), hasher.h_set(F::ZERO));
    }

    #[test]
    #[should_panic(expected = "duplicate element")]
    fn duplicates_are_rejected() {
        SetTree::new(&Hasher::new(), &[SET[0], SET[0]]);
    }
}
