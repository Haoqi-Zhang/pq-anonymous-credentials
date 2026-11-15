//! The issuance protocol between CredReq (user) and CredGrant (issuer).
//!
//! Message flow: the user sends `r`, the issuer returns `ctr`.

use rand::{Rng, RngExt};

use super::bb::PubIssuer;
use super::setup::PublicParams;
use crate::params::{Attributes, Randomness, Upk};

/// `cred = (r, ctr)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Credential {
    pub r: Randomness,
    pub ctr: u32,
}

/// User, first step: samples `r`.
pub fn cred_req_start<R: Rng + ?Sized>(rng: &mut R) -> Randomness {
    core::array::from_fn(|_| rng.random())
}

/// Issuer: writes `H_leaf(upk, m, r)` into the first empty slot and returns `ctr`, which is
/// also the revocation handle `rh`. Returns `None` if the tree is full.
pub fn cred_grant(
    pp: &PublicParams,
    pub_i: &mut PubIssuer,
    upk: &Upk,
    m: &Attributes,
    r: &Randomness,
) -> Option<u32> {
    let leaf = pp.hasher.h_leaf(upk, m, r);
    pub_i.append(leaf)
}

/// User, last step: checks that slot `ctr` on the board holds its leaf and returns the
/// credential, or `None` if it does not.
pub fn cred_req_finish(
    pp: &PublicParams,
    pub_i: &PubIssuer,
    upk: &Upk,
    m: &Attributes,
    r: Randomness,
    ctr: u32,
) -> Option<Credential> {
    let leaf = pp.hasher.h_leaf(upk, m, &r);
    (ctr < pub_i.num_issued() && pub_i.leaf(ctr) == leaf).then_some(Credential { r, ctr })
}

/// Runs the whole protocol. Returns the user's credential; `cred.ctr` is the issuer's `rh`.
pub fn issue<R: Rng + ?Sized>(
    pp: &PublicParams,
    pub_i: &mut PubIssuer,
    upk: &Upk,
    m: &Attributes,
    rng: &mut R,
) -> Option<Credential> {
    let r = cred_req_start(rng);
    let ctr = cred_grant(pp, pub_i, upk, m, &r)?;
    cred_req_finish(pp, pub_i, upk, m, r, ctr)
}
