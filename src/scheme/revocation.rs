//! Revoke.

use super::bb::PubRa;
use super::setup::PublicParams;

/// Sets leaf `rh` of the revocation tree to `Z0_rev`.
pub fn revoke(pp: &PublicParams, pub_ra: &mut PubRa, rh: u32) {
    pub_ra.set_leaf(rh, pp.z0_rev);
}
