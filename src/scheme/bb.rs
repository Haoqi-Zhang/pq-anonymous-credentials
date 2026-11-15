//! The bulletin board BB = (pub_I, pub_RA). Anyone can read it; only issuance and revocation
//! in this module can write it.

use crate::merkle::{MerkleTree, Path};
use crate::params::{Digest, NUM_LEAVES};

/// `pub_I = (rt_cred, T_cred)`.
#[derive(Clone, Debug)]
pub struct PubIssuer {
    tree: MerkleTree,
    /// The first empty slot of the issuance tree.
    next_ctr: u32,
}

impl PubIssuer {
    pub(super) fn new(tree: MerkleTree) -> Self {
        Self { tree, next_ctr: 0 }
    }

    pub fn root(&self) -> Digest {
        self.tree.root()
    }

    pub fn path(&self, ctr: u32) -> Path {
        self.tree.auth(ctr)
    }

    pub fn leaf(&self, ctr: u32) -> Digest {
        self.tree.leaf(ctr)
    }

    /// Number of credentials issued so far.
    pub fn num_issued(&self) -> u32 {
        self.next_ctr
    }

    /// Writes `leaf` into the first empty slot and returns its index, or `None` if the tree is
    /// full.
    pub(super) fn append(&mut self, leaf: Digest) -> Option<u32> {
        if u64::from(self.next_ctr) >= NUM_LEAVES {
            return None;
        }
        let ctr = self.next_ctr;
        self.tree.update(ctr, leaf);
        self.next_ctr += 1;
        Some(ctr)
    }
}

/// `pub_RA = (rt_rev, T_rev)`.
#[derive(Clone, Debug)]
pub struct PubRa {
    tree: MerkleTree,
}

impl PubRa {
    pub(super) fn new(tree: MerkleTree) -> Self {
        Self { tree }
    }

    pub fn root(&self) -> Digest {
        self.tree.root()
    }

    pub fn path(&self, ctr: u32) -> Path {
        self.tree.auth(ctr)
    }

    pub fn leaf(&self, ctr: u32) -> Digest {
        self.tree.leaf(ctr)
    }

    pub(super) fn set_leaf(&mut self, ctr: u32, leaf: Digest) {
        self.tree.update(ctr, leaf);
    }
}
