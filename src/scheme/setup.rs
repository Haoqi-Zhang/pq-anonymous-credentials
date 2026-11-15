//! Setup, IssuerSetup, RASetup and UserSetup.

use rand::{Rng, RngExt};

use super::bb::{PubIssuer, PubRa};
use crate::hash::Hasher;
use crate::merkle::MerkleTree;
use crate::params::{Digest, Domain, Upk, Usk};
use crate::stark::{ZkStarkCfg, zk_stark_config};

/// The runtime part of `pp`. The fixed sizes, the tree depth and the tags are in `params`.
#[derive(Clone, Debug)]
pub struct PublicParams {
    pub hasher: Hasher,
    /// Empty leaf of the issuance tree.
    pub z0_cred: Digest,
    /// Valid leaf of the revocation tree.
    pub v: Digest,
    /// Revoked leaf of the revocation tree.
    pub z0_rev: Digest,
    /// `pp_SNARK`.
    pub stark: ZkStarkCfg,
}

pub fn setup() -> PublicParams {
    let hasher = Hasher::new();
    PublicParams {
        z0_cred: hasher.constant(Domain::Empty),
        v: hasher.constant(Domain::Valid),
        z0_rev: hasher.constant(Domain::Revoked),
        hasher,
        stark: zk_stark_config(),
    }
}

/// An issuance tree with every leaf equal to `Z0_cred`.
pub fn issuer_setup(pp: &PublicParams) -> PubIssuer {
    PubIssuer::new(MerkleTree::create(pp.hasher.clone(), pp.z0_cred))
}

/// A revocation tree with every leaf equal to `V`.
pub fn ra_setup(pp: &PublicParams) -> PubRa {
    PubRa::new(MerkleTree::create(pp.hasher.clone(), pp.v))
}

/// Samples `usk` uniformly and returns `(usk, H_key(usk))`.
pub fn user_setup<R: Rng + ?Sized>(pp: &PublicParams, rng: &mut R) -> (Usk, Upk) {
    let usk: Usk = core::array::from_fn(|_| rng.random());
    let upk = pp.hasher.h_key(&usk);
    (usk, upk)
}
