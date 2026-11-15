//! GenPol, CredShow and CredVerify.

use rand::{Rng, RngExt};

use super::bb::{PubIssuer, PubRa};
use super::issuance::Credential;
use super::setup::PublicParams;
use crate::params::{Attributes, Ctx, F, Usk};
use crate::relations::{FIXED_PUBLIC_LEN, Relation, Witness};
use crate::stark::{self, Presentation};

/// Pairs the verifier's φ with a fresh context.
pub fn gen_pol<R: Relation, G: Rng + ?Sized>(phi: R, rng: &mut G) -> (R, Ctx) {
    (phi, core::array::from_fn(|_| rng.random()))
}

/// Returns `None` if φ(m, aux) fails, or the credential is not on the board or is revoked.
#[allow(clippy::too_many_arguments)]
pub fn cred_show<R: Relation>(
    pp: &PublicParams,
    pub_i: &PubIssuer,
    pub_ra: &PubRa,
    phi: &R,
    ctx: &Ctx,
    usk: &Usk,
    m: &Attributes,
    cred: &Credential,
    aux: &R::Aux,
) -> Option<Presentation> {
    let ctr = cred.ctr;
    let leaf = pp.hasher.h_leaf(&pp.hasher.h_key(usk), m, &cred.r);

    // φ(m, aux) holds and the credential is on the board and not revoked.
    let valid = phi.holds(m, aux)
        && ctr < pub_i.num_issued()
        && pub_i.leaf(ctr) == leaf
        && pub_ra.leaf(ctr) == pp.v;
    if !valid {
        return None;
    }

    let w = Witness {
        r: cred.r,
        usk: *usk,
        m: *m,
        aux: aux.clone(),
        ctr,
        p_cred: pub_i.path(ctr),
        p_rev: pub_ra.path(ctr),
    };
    let x = statement(pub_i, pub_ra, phi, ctx);
    Some(stark::prove(&pp.stark, phi, phi.trace(&w), &x))
}

pub fn cred_verify<R: Relation>(
    pp: &PublicParams,
    pub_i: &PubIssuer,
    pub_ra: &PubRa,
    phi: &R,
    ctx: &Ctx,
    pi: &Presentation,
) -> bool {
    stark::verify(&pp.stark, phi, pi, &statement(pub_i, pub_ra, phi, ctx))
}

/// Public values of `x = (φ, ctx, rt_cred, rt_rev)`: `rt_cred || rt_rev || ctx || params(φ)`.
fn statement<R: Relation>(pub_i: &PubIssuer, pub_ra: &PubRa, phi: &R, ctx: &Ctx) -> Vec<F> {
    let params = phi.params();
    let mut x = Vec::with_capacity(FIXED_PUBLIC_LEN + params.len());
    x.extend(pub_i.root());
    x.extend(pub_ra.root());
    x.extend(ctx);
    x.extend(params);
    debug_assert_eq!(x.len(), phi.num_public_values());
    x
}
