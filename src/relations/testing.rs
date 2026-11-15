//! Helpers for the constraint-level tests.

use std::panic::{AssertUnwindSafe, catch_unwind};

use p3_air::{Air, DebugConstraintBuilder, check_all_constraints, check_constraints};
use p3_field::PrimeCharacteristicRing;
use p3_matrix::dense::RowMajorMatrix;
use rand::SeedableRng;
use rand::rngs::StdRng;

use super::Witness;
use crate::attributes::Person;
use crate::params::{Attributes, CTX_LEN, F, Usk};
use crate::scheme::{
    Credential, PubIssuer, PubRa, PublicParams, issue, issuer_setup, ra_setup, setup, user_setup,
};
use crate::stark::StarkAir;

pub struct Board {
    pub pp: PublicParams,
    pub pub_i: PubIssuer,
    pub pub_ra: PubRa,
    pub users: Vec<(Usk, Attributes, Credential)>,
}

/// Issues one credential per person, in order.
pub fn board(people: &[Person]) -> Board {
    let mut rng = StdRng::seed_from_u64(3);
    let pp = setup();
    let mut pub_i = issuer_setup(&pp);
    let pub_ra = ra_setup(&pp);
    let users = people
        .iter()
        .map(|p| {
            let (usk, upk) = user_setup(&pp, &mut rng);
            let m = p.encode();
            let cred = issue(&pp, &mut pub_i, &upk, &m, &mut rng).unwrap();
            (usk, m, cred)
        })
        .collect();
    Board {
        pp,
        pub_i,
        pub_ra,
        users,
    }
}

/// The witness of the `k`-th user, with no `aux`.
pub fn witness(b: &Board, k: usize) -> Witness<()> {
    witness_with(b, k, ())
}

/// The witness of the `k`-th user with `aux`.
pub fn witness_with<A>(b: &Board, k: usize, aux: A) -> Witness<A> {
    let (usk, m, cred) = &b.users[k];
    Witness {
        r: cred.r,
        usk: *usk,
        m: *m,
        aux,
        ctr: cred.ctr,
        p_cred: b.pub_i.path(cred.ctr),
        p_rev: b.pub_ra.path(cred.ctr),
    }
}

/// `rt_cred || rt_rev || ctx || params` with a zero `ctx`.
pub fn public(b: &Board, params: &[F]) -> Vec<F> {
    let mut x = Vec::new();
    x.extend(b.pub_i.root());
    x.extend(b.pub_ra.root());
    x.extend([F::ZERO; CTX_LEN]);
    x.extend(params);
    x
}

/// Whether `trace` satisfies every constraint of `air`.
pub fn satisfied<A: StarkAir>(air: &A, trace: &RowMajorMatrix<F>, public: &[F]) -> bool {
    catch_unwind(AssertUnwindSafe(|| check_constraints(air, trace, public))).is_ok()
}

/// The rows on which `trace` violates a constraint of `air`, in order.
pub fn violated_rows<A>(air: &A, trace: &RowMajorMatrix<F>, public: &[F]) -> Vec<usize>
where
    A: for<'a> Air<DebugConstraintBuilder<'a, F>>,
{
    let report = check_all_constraints(air, trace, public, None);
    let mut rows: Vec<usize> = report.failures.iter().map(|f| f.row).collect();
    rows.dedup();
    rows
}
