//! Showing relations. Each one is a single AIR holding both the credential constraints and its
//! predicate φ.

pub mod age;
pub mod baseline;
pub mod child_or_elder;
pub mod consent_age;
pub mod membership;
#[cfg(test)]
pub(crate) mod testing;

pub use age::AgeRelation;
pub use baseline::BaselineRelation;
pub use child_or_elder::ChildOrElderRelation;
pub use consent_age::ConsentAgeRelation;
pub use membership::MembershipRelation;
use p3_matrix::dense::RowMajorMatrix;

use crate::merkle::Path;
use crate::params::{Attributes, CTX_LEN, DIGEST_LEN, F, Randomness, Usk};
use crate::stark::StarkAir;

/// Public values shared by every relation: `rt_cred || rt_rev || ctx`. φ's parameters follow.
pub const FIXED_PUBLIC_LEN: usize = 2 * DIGEST_LEN + CTX_LEN;

/// `w = (r, usk, m, aux, ctr, p_cred, p_rev)`.
#[derive(Clone, Debug)]
pub struct Witness<A> {
    pub r: Randomness,
    pub usk: Usk,
    pub m: Attributes,
    pub aux: A,
    pub ctr: u32,
    pub p_cred: Path,
    pub p_rev: Path,
}

/// A showing relation `R_φ`.
pub trait Relation: StarkAir {
    /// The user's auxiliary input `aux` to φ; `()` when φ needs none.
    type Aux: Clone;

    /// φ(m, aux), evaluated outside the circuit.
    fn holds(&self, m: &Attributes, aux: &Self::Aux) -> bool;

    /// Public parameters of φ.
    fn params(&self) -> Vec<F>;

    /// The full trace for `w`.
    fn trace(&self, w: &Witness<Self::Aux>) -> RowMajorMatrix<F>;
}
