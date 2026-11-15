//! Merkle tree of depth `TREE_DEPTH` whose leaves start out equal to one default value.
//! Only nodes that differ from the default are stored.

use std::collections::HashMap;

use crate::hash::Hasher;
use crate::params::{Digest, NUM_LEAVES, TREE_DEPTH};

/// Siblings from the leaf level up to the level below the root.
pub type Path = [Digest; TREE_DEPTH];

#[derive(Clone, Debug)]
pub struct MerkleTree {
    hasher: Hasher,
    /// `defaults[l]` is the root of a height-`l` subtree whose leaves are all default.
    defaults: [Digest; TREE_DEPTH + 1],
    /// `nodes[l]` maps an index at height `l` to its value, if it differs from the default.
    nodes: Vec<HashMap<u32, Digest>>,
}

impl MerkleTree {
    /// `MT.Create`: a tree with every leaf equal to `default_leaf`.
    pub fn create(hasher: Hasher, default_leaf: Digest) -> Self {
        let mut defaults = [default_leaf; TREE_DEPTH + 1];
        for l in 0..TREE_DEPTH {
            defaults[l + 1] = hasher.compress(&defaults[l], &defaults[l]);
        }
        Self {
            hasher,
            defaults,
            nodes: vec![HashMap::new(); TREE_DEPTH + 1],
        }
    }

    pub fn root(&self) -> Digest {
        self.node(TREE_DEPTH, 0)
    }

    pub fn leaf(&self, index: u32) -> Digest {
        check_index(index);
        self.node(0, index)
    }

    /// `MT.Update`: sets one leaf and recomputes its path to the root.
    pub fn update(&mut self, index: u32, leaf: Digest) {
        check_index(index);
        let mut idx = index;
        let mut cur = leaf;
        for l in 0..TREE_DEPTH {
            self.set_node(l, idx, cur);
            let sibling = self.node(l, idx ^ 1);
            cur = if idx & 1 == 0 {
                self.hasher.compress(&cur, &sibling)
            } else {
                self.hasher.compress(&sibling, &cur)
            };
            idx >>= 1;
        }
        self.set_node(TREE_DEPTH, 0, cur);
    }

    /// `MT.Auth`: the authentication path of one leaf.
    pub fn auth(&self, index: u32) -> Path {
        check_index(index);
        core::array::from_fn(|l| self.node(l, (index >> l) ^ 1))
    }

    fn node(&self, level: usize, index: u32) -> Digest {
        self.nodes[level]
            .get(&index)
            .copied()
            .unwrap_or(self.defaults[level])
    }

    fn set_node(&mut self, level: usize, index: u32, value: Digest) {
        if value == self.defaults[level] {
            self.nodes[level].remove(&index);
        } else {
            self.nodes[level].insert(index, value);
        }
    }
}

/// `MT.Verify`: checks that `leaf` sits at `index` under `root`.
pub fn verify(hasher: &Hasher, root: &Digest, index: u32, leaf: &Digest, path: &Path) -> bool {
    if u64::from(index) >= NUM_LEAVES {
        return false;
    }
    let mut cur = *leaf;
    for (l, sibling) in path.iter().enumerate() {
        cur = if (index >> l) & 1 == 0 {
            hasher.compress(&cur, sibling)
        } else {
            hasher.compress(sibling, &cur)
        };
    }
    cur == *root
}

fn check_index(index: u32) {
    assert!(u64::from(index) < NUM_LEAVES, "leaf index out of range");
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3_field::PrimeCharacteristicRing;

    use crate::params::{Domain, F};

    fn digest(seed: u32) -> Digest {
        core::array::from_fn(|i| F::from_u32(seed * 16 + i as u32))
    }

    fn empty_tree() -> (Hasher, MerkleTree) {
        let hasher = Hasher::new();
        let tree = MerkleTree::create(hasher.clone(), hasher.constant(Domain::Empty));
        (hasher, tree)
    }

    #[test]
    fn empty_root_is_folded_default() {
        let (hasher, tree) = empty_tree();
        let mut expected = hasher.constant(Domain::Empty);
        for _ in 0..TREE_DEPTH {
            expected = hasher.compress(&expected, &expected);
        }
        assert_eq!(tree.root(), expected);
    }

    #[test]
    fn every_written_leaf_verifies() {
        let (hasher, mut tree) = empty_tree();
        let indices = [0, 1, 2, 5, 1000, (NUM_LEAVES - 1) as u32];
        for (k, &i) in indices.iter().enumerate() {
            tree.update(i, digest(k as u32 + 1));
        }
        let root = tree.root();
        for (k, &i) in indices.iter().enumerate() {
            assert_eq!(tree.leaf(i), digest(k as u32 + 1));
            assert!(verify(
                &hasher,
                &root,
                i,
                &digest(k as u32 + 1),
                &tree.auth(i)
            ));
        }
        let untouched = 3;
        assert!(verify(
            &hasher,
            &root,
            untouched,
            &tree.leaf(untouched),
            &tree.auth(untouched)
        ));
    }

    #[test]
    fn verify_rejects_wrong_inputs() {
        let (hasher, mut tree) = empty_tree();
        tree.update(4, digest(1));
        tree.update(5, digest(2));
        let root = tree.root();
        let path = tree.auth(4);
        assert!(verify(&hasher, &root, 4, &digest(1), &path));
        assert!(!verify(&hasher, &root, 4, &digest(2), &path));
        assert!(!verify(&hasher, &root, 5, &digest(1), &path));
        let mut bad_path = path;
        bad_path[TREE_DEPTH - 1] = digest(9);
        assert!(!verify(&hasher, &root, 4, &digest(1), &bad_path));
        assert!(!verify(
            &hasher,
            &root,
            NUM_LEAVES as u32,
            &digest(1),
            &path
        ));
    }

    #[test]
    fn restoring_default_restores_root() {
        let (_, mut tree) = empty_tree();
        let empty_root = tree.root();
        let default_leaf = tree.leaf(7);
        tree.update(7, digest(1));
        assert_ne!(tree.root(), empty_root);
        tree.update(7, default_leaf);
        assert_eq!(tree.root(), empty_root);
        assert!(tree.nodes.iter().all(HashMap::is_empty));
    }
}
