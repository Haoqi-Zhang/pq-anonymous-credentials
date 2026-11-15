//! `R_child_or_elder`: the credential part and
//! `birth_date >= child_cutoff ∨ birth_date <= elder_cutoff` in one AIR.
//!
//! A hidden bit `s` picks the branch (1: child, 0: elder). Rows from `CRED_ROWS` on range-check
//! `birth_date` and `s (birth_date - child_cutoff) + (1 - s) (elder_cutoff - birth_date)` to
//! 25 bits, so the verifier learns only that one branch holds.

use std::borrow::Cow;

use p3_air::{Air, AirBuilder, BaseAir, WindowAccess};
use p3_field::{PrimeCharacteristicRing, PrimeField32};
use p3_matrix::dense::RowMajorMatrix;

use super::{FIXED_PUBLIC_LEN, Relation, Witness};
use crate::air::credential::{self, CRED_ROWS, CRED_WIDTH, CredentialAir, M_ROW};
use crate::air::{periodic_selector, range};
use crate::attributes::Attr;
use crate::params::{Attributes, F};
use crate::scheme::PublicParams;

/// `birth_date` on every row.
const BD: usize = CRED_WIDTH;
/// The branch bit `s` on every row.
const S: usize = BD + 1;
const BIT: usize = S + 1;
const RACC: usize = BIT + 1;
const WIDTH: usize = RACC + 1;

const BD_CHECK_ROW: usize = CRED_ROWS;
const BRANCH_CHECK_ROW: usize = BD_CHECK_ROW + range::BITS;

const SEL_M: usize = credential::NUM_PERIODIC;
const SEL_BD_CHECK: usize = SEL_M + 1;
const SEL_BRANCH_CHECK: usize = SEL_BD_CHECK + range::NUM_PERIODIC;

const _: () = assert!(BRANCH_CHECK_ROW + range::BITS <= credential::HEIGHT);

#[derive(Clone)]
pub struct ChildOrElderRelation {
    cred: CredentialAir,
    child_cutoff: u32,
    elder_cutoff: u32,
    periodic: Vec<Vec<F>>,
}

impl ChildOrElderRelation {
    /// φ(m, aux) = [birth_date >= child_cutoff ∨ birth_date <= elder_cutoff], all in YYYYMMDD;
    /// `aux` is empty.
    pub fn new(pp: &PublicParams, child_cutoff: u32, elder_cutoff: u32) -> Self {
        assert!(child_cutoff < 1 << range::BITS, "child cutoff out of range");
        assert!(elder_cutoff < 1 << range::BITS, "elder cutoff out of range");
        let mut periodic = credential::periodic_columns();
        periodic.push(periodic_selector(|i| i == M_ROW));
        periodic.extend(range::periodic_columns(BD_CHECK_ROW));
        periodic.extend(range::periodic_columns(BRANCH_CHECK_ROW));
        Self {
            cred: CredentialAir::new(pp.v),
            child_cutoff,
            elder_cutoff,
            periodic,
        }
    }

    /// The branch bit and the value range-checked for it, or `None` if neither branch holds.
    fn branch(&self, bd: u32) -> Option<(u32, u32)> {
        if bd >= self.child_cutoff {
            Some((1, bd - self.child_cutoff))
        } else if bd <= self.elder_cutoff {
            Some((0, self.elder_cutoff - bd))
        } else {
            None
        }
    }
}

impl BaseAir<F> for ChildOrElderRelation {
    fn width(&self) -> usize {
        WIDTH
    }

    fn num_public_values(&self) -> usize {
        FIXED_PUBLIC_LEN + 2
    }

    fn num_periodic_columns(&self) -> usize {
        self.periodic.len()
    }

    fn periodic_columns(&self) -> Cow<'_, [Vec<F>]> {
        Cow::Borrowed(&self.periodic)
    }
}

impl<AB: AirBuilder<F = F>> Air<AB> for ChildOrElderRelation {
    fn eval(&self, builder: &mut AB) {
        self.cred.eval(builder);

        let main = builder.main();
        let (local, next) = (main.current_slice(), main.next_slice());
        let sel_m: AB::Expr = builder.periodic_values()[SEL_M].into();
        let child_cutoff: AB::Expr = builder.public_values()[FIXED_PUBLIC_LEN].into();
        let elder_cutoff: AB::Expr = builder.public_values()[FIXED_PUBLIC_LEN + 1].into();
        let bd: AB::Expr = local[BD].into();
        let s: AB::Expr = local[S].into();

        builder.when_transition().assert_eq(next[BD], local[BD]);
        builder.when_transition().assert_eq(next[S], local[S]);
        builder.assert_bool(local[S]);
        builder.when(sel_m).assert_eq(
            credential::inputs(local)[Attr::BirthDate as usize],
            local[BD],
        );
        range::eval(builder, SEL_BD_CHECK, local, next, (BIT, RACC), bd.clone());
        let branch =
            s.clone() * (bd.clone() - child_cutoff) + (AB::Expr::ONE - s) * (elder_cutoff - bd);
        range::eval(builder, SEL_BRANCH_CHECK, local, next, (BIT, RACC), branch);
    }
}

impl Relation for ChildOrElderRelation {
    type Aux = ();

    fn holds(&self, m: &Attributes, _aux: &()) -> bool {
        let bd = m[Attr::BirthDate as usize].as_canonical_u32();
        bd < 1 << range::BITS && self.branch(bd).is_some()
    }

    fn params(&self) -> Vec<F> {
        vec![F::new(self.child_cutoff), F::new(self.elder_cutoff)]
    }

    fn trace(&self, w: &Witness<()>) -> RowMajorMatrix<F> {
        let bd = w.m[Attr::BirthDate as usize].as_canonical_u32();
        let (s, value) = self.branch(bd).expect("φ does not hold");
        let mut trace = self.cred.generate_trace(w, WIDTH);
        for row in trace.values.chunks_mut(WIDTH) {
            row[BD] = F::new(bd);
            row[S] = F::new(s);
        }
        range::fill(&mut trace, BD_CHECK_ROW, (BIT, RACC), bd);
        range::fill(&mut trace, BRANCH_CHECK_ROW, (BIT, RACC), value);
        trace
    }
}

#[cfg(test)]
mod tests {
    use p3_field::Field;

    use super::*;
    use crate::attributes::{ADULT, CHILD, CHILD_CUTOFF, ELDER, ELDER_CUTOFF, MINOR, Person};
    use crate::relations::testing::{self, board, public, satisfied, violated_rows, witness};
    use crate::scheme::{revoke, setup};

    fn params(child: u32, elder: u32) -> [F; 2] {
        [F::new(child), F::new(elder)]
    }

    #[test]
    fn security_level() {
        let air = ChildOrElderRelation::new(&setup(), CHILD_CUTOFF, ELDER_CUTOFF);
        let log_height = credential::HEIGHT.ilog2() as usize;
        assert_eq!(crate::stark::security_bits(&air, log_height), (123, 71));
    }

    #[test]
    fn both_branches_satisfy_the_constraints() {
        let b = board(&[CHILD, ELDER]);
        let air = ChildOrElderRelation::new(&b.pp, CHILD_CUTOFF, ELDER_CUTOFF);
        let x = public(&b, &params(CHILD_CUTOFF, ELDER_CUTOFF));
        for k in 0..2 {
            assert!(satisfied(&air, &air.trace(&witness(&b, k)), &x));
        }
    }

    #[test]
    fn cutoffs_are_bound() {
        let b = board(&[CHILD, ELDER]);
        let air = ChildOrElderRelation::new(&b.pp, CHILD_CUTOFF, ELDER_CUTOFF);
        let child = air.trace(&witness(&b, 0));
        let elder = air.trace(&witness(&b, 1));
        let later_child = public(&b, &params(CHILD.birth_date + 1, ELDER_CUTOFF));
        let earlier_elder = public(&b, &params(CHILD_CUTOFF, ELDER.birth_date - 1));
        assert!(!satisfied(&air, &child, &later_child));
        assert!(!satisfied(&air, &elder, &earlier_elder));
    }

    #[test]
    fn neither_branch_works_for_an_adult() {
        let b = board(&[ADULT]);
        let air = ChildOrElderRelation::new(&b.pp, CHILD_CUTOFF, ELDER_CUTOFF);
        let x = public(&b, &params(CHILD_CUTOFF, ELDER_CUTOFF));
        let bd = ADULT.birth_date;
        let mask = (1 << range::BITS) - 1;
        // The branch value wraps for an adult; keep its low 25 bits and try both bits.
        for (s, value) in [
            (1, bd.wrapping_sub(CHILD_CUTOFF)),
            (0, ELDER_CUTOFF.wrapping_sub(bd)),
        ] {
            let mut trace = air.cred.generate_trace(&witness(&b, 0), WIDTH);
            for row in trace.values.chunks_mut(WIDTH) {
                row[BD] = F::new(bd);
                row[S] = F::new(s);
            }
            range::fill(&mut trace, BD_CHECK_ROW, (BIT, RACC), bd);
            range::fill(&mut trace, BRANCH_CHECK_ROW, (BIT, RACC), value & mask);
            assert!(!satisfied(&air, &trace, &x));
        }
    }

    #[test]
    fn birth_date_column_is_bound_to_m() {
        let b = board(&[MINOR]);
        let air = ChildOrElderRelation::new(&b.pp, CHILD_CUTOFF, ELDER_CUTOFF);
        let mut trace = air.cred.generate_trace(&witness(&b, 0), WIDTH);
        let fake = CHILD.birth_date;
        for row in trace.values.chunks_mut(WIDTH) {
            row[BD] = F::new(fake);
            row[S] = F::ONE;
        }
        range::fill(&mut trace, BD_CHECK_ROW, (BIT, RACC), fake);
        range::fill(
            &mut trace,
            BRANCH_CHECK_ROW,
            (BIT, RACC),
            fake - CHILD_CUTOFF,
        );
        let x = public(&b, &params(CHILD_CUTOFF, ELDER_CUTOFF));
        assert!(!satisfied(&air, &trace, &x));
    }

    /// An adult's trace with `s = (bd - e) / (2 bd - c - e)`, which zeroes the branch value.
    fn non_boolean_branch_trace(
        air: &ChildOrElderRelation,
        b: &testing::Board,
    ) -> RowMajorMatrix<F> {
        let bd = F::new(ADULT.birth_date);
        let (c, e) = (F::new(CHILD_CUTOFF), F::new(ELDER_CUTOFF));
        let s = (bd - e) * (bd.double() - c - e).inverse();
        let mut trace = air.cred.generate_trace(&witness(b, 0), WIDTH);
        for row in trace.values.chunks_mut(WIDTH) {
            row[BD] = bd;
            row[S] = s;
        }
        range::fill(&mut trace, BD_CHECK_ROW, (BIT, RACC), ADULT.birth_date);
        range::fill(&mut trace, BRANCH_CHECK_ROW, (BIT, RACC), 0);
        trace
    }

    #[test]
    fn branch_bit_must_be_boolean() {
        let b = board(&[ADULT]);
        let air = ChildOrElderRelation::new(&b.pp, CHILD_CUTOFF, ELDER_CUTOFF);
        let trace = non_boolean_branch_trace(&air, &b);
        let x = public(&b, &params(CHILD_CUTOFF, ELDER_CUTOFF));
        assert!(!satisfied(&air, &trace, &x));
    }

    #[test]
    fn revoked_credential_is_rejected() {
        let mut b = board(&[CHILD]);
        revoke(&b.pp, &mut b.pub_ra, b.users[0].2.ctr);
        let air = ChildOrElderRelation::new(&b.pp, CHILD_CUTOFF, ELDER_CUTOFF);
        let trace = air.trace(&witness(&b, 0));
        let x = public(&b, &params(CHILD_CUTOFF, ELDER_CUTOFF));
        assert_eq!(violated_rows(&air, &trace, &x), [CRED_ROWS - 1]);
    }

    #[test]
    fn birth_date_column_is_constant() {
        // The real birth date where H_leaf absorbs it, a fake one on the range-check rows.
        let b = board(&[MINOR]);
        let air = ChildOrElderRelation::new(&b.pp, CHILD_CUTOFF, ELDER_CUTOFF);
        let mut trace = air.cred.generate_trace(&witness(&b, 0), WIDTH);
        let (real, fake) = (MINOR.birth_date, CHILD.birth_date);
        for (i, row) in trace.values.chunks_mut(WIDTH).enumerate() {
            row[BD] = F::new(if i < CRED_ROWS { real } else { fake });
            row[S] = F::ONE;
        }
        range::fill(&mut trace, BD_CHECK_ROW, (BIT, RACC), fake);
        range::fill(
            &mut trace,
            BRANCH_CHECK_ROW,
            (BIT, RACC),
            fake - CHILD_CUTOFF,
        );
        let x = public(&b, &params(CHILD_CUTOFF, ELDER_CUTOFF));
        assert_eq!(violated_rows(&air, &trace, &x), [CRED_ROWS - 1]);
    }

    #[test]
    fn branch_bit_column_is_constant() {
        let b = board(&[CHILD]);
        let air = ChildOrElderRelation::new(&b.pp, CHILD_CUTOFF, ELDER_CUTOFF);
        let mut trace = air.trace(&witness(&b, 0));
        trace.values[S] = F::ZERO;
        let x = public(&b, &params(CHILD_CUTOFF, ELDER_CUTOFF));
        assert_eq!(violated_rows(&air, &trace, &x), [0]);
    }

    #[test]
    fn birth_date_is_range_checked() {
        // birth_date = -1 makes elder_cutoff - birth_date small, but -1 has no 25-bit form.
        let b = board(&[Person {
            birth_date: F::ORDER_U32 - 1,
            ..MINOR
        }]);
        let air = ChildOrElderRelation::new(&b.pp, CHILD_CUTOFF, ELDER_CUTOFF);
        let w = witness(&b, 0);
        let mut trace = air.cred.generate_trace(&w, WIDTH);
        for row in trace.values.chunks_mut(WIDTH) {
            row[BD] = w.m[Attr::BirthDate as usize];
        }
        range::fill(&mut trace, BD_CHECK_ROW, (BIT, RACC), 0);
        range::fill(&mut trace, BRANCH_CHECK_ROW, (BIT, RACC), ELDER_CUTOFF + 1);
        let x = public(&b, &params(CHILD_CUTOFF, ELDER_CUTOFF));
        assert_eq!(
            violated_rows(&air, &trace, &x),
            [BD_CHECK_ROW + range::BITS - 1]
        );
    }
}
