//! `R_age`: the credential part and `birth_date <= cutoff` in one AIR.
//!
//! `birth_date` is copied into a column that is constant over all rows and equal to the
//! attribute absorbed by `H_leaf`. Rows from `CRED_ROWS` on range-check `birth_date` and
//! `cutoff - birth_date` to 25 bits, which makes the comparison exact for YYYYMMDD dates.

use std::borrow::Cow;

use p3_air::{Air, AirBuilder, BaseAir, WindowAccess};
use p3_field::PrimeField32;
use p3_matrix::dense::RowMajorMatrix;

use super::{FIXED_PUBLIC_LEN, Relation, Witness};
use crate::air::credential::{self, CRED_ROWS, CRED_WIDTH, CredentialAir, M_ROW};
use crate::air::{periodic_selector, range};
use crate::attributes::Attr;
use crate::params::{Attributes, F};
use crate::scheme::PublicParams;

/// `birth_date` on every row.
const BD: usize = CRED_WIDTH;
const BIT: usize = BD + 1;
const RACC: usize = BIT + 1;
const WIDTH: usize = RACC + 1;

const BD_CHECK_ROW: usize = CRED_ROWS;
const DIFF_CHECK_ROW: usize = BD_CHECK_ROW + range::BITS;

const SEL_M: usize = credential::NUM_PERIODIC;
const SEL_BD_CHECK: usize = SEL_M + 1;
const SEL_DIFF_CHECK: usize = SEL_BD_CHECK + range::NUM_PERIODIC;

const _: () = assert!(DIFF_CHECK_ROW + range::BITS <= credential::HEIGHT);

#[derive(Clone)]
pub struct AgeRelation {
    cred: CredentialAir,
    cutoff: u32,
    periodic: Vec<Vec<F>>,
}

impl AgeRelation {
    /// φ(m,aux) = [birth_date <= cutoff], both in YYYYMMDD.
    // in this relation, aux is set as null
    pub fn new(pp: &PublicParams, cutoff: u32) -> Self {
        assert!(cutoff < 1 << range::BITS, "cutoff out of range");
        let mut periodic = credential::periodic_columns();
        periodic.push(periodic_selector(|i| i == M_ROW));
        periodic.extend(range::periodic_columns(BD_CHECK_ROW));
        periodic.extend(range::periodic_columns(DIFF_CHECK_ROW));
        Self {
            cred: CredentialAir::new(pp.v),
            cutoff,
            periodic,
        }
    }
}

impl BaseAir<F> for AgeRelation {
    fn width(&self) -> usize {
        WIDTH
    }

    fn num_public_values(&self) -> usize {
        FIXED_PUBLIC_LEN + 1
    }

    fn num_periodic_columns(&self) -> usize {
        self.periodic.len()
    }

    fn periodic_columns(&self) -> Cow<'_, [Vec<F>]> {
        Cow::Borrowed(&self.periodic)
    }
}

impl<AB: AirBuilder<F = F>> Air<AB> for AgeRelation {
    fn eval(&self, builder: &mut AB) {
        self.cred.eval(builder);

        let main = builder.main();
        let (local, next) = (main.current_slice(), main.next_slice());
        let sel_m: AB::Expr = builder.periodic_values()[SEL_M].into();
        let cutoff: AB::Expr = builder.public_values()[FIXED_PUBLIC_LEN].into();
        let bd: AB::Expr = local[BD].into();

        builder.when_transition().assert_eq(next[BD], local[BD]);
        builder.when(sel_m).assert_eq(
            credential::inputs(local)[Attr::BirthDate as usize],
            local[BD],
        );
        range::eval(builder, SEL_BD_CHECK, local, next, (BIT, RACC), bd.clone());
        range::eval(
            builder,
            SEL_DIFF_CHECK,
            local,
            next,
            (BIT, RACC),
            cutoff - bd,
        );
    }
}

impl Relation for AgeRelation {
    type Aux = ();

    fn holds(&self, m: &Attributes, _aux: &()) -> bool {
        let bd = m[Attr::BirthDate as usize].as_canonical_u32();
        bd < 1 << range::BITS && bd <= self.cutoff
    }

    fn params(&self) -> Vec<F> {
        vec![F::new(self.cutoff)]
    }

    fn trace(&self, w: &Witness<()>) -> RowMajorMatrix<F> {
        let bd = w.m[Attr::BirthDate as usize].as_canonical_u32();
        let mut trace = self.cred.generate_trace(w, WIDTH);
        for row in trace.values.chunks_mut(WIDTH) {
            row[BD] = F::new(bd);
        }
        range::fill(&mut trace, BD_CHECK_ROW, (BIT, RACC), bd);
        range::fill(&mut trace, DIFF_CHECK_ROW, (BIT, RACC), self.cutoff - bd);
        trace
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attributes::{ADULT, ADULT_CUTOFF, JUST_ADULT, MINOR, Person};
    use crate::params::TREE_DEPTH;
    use crate::relations::testing::{board, public, satisfied, violated_rows, witness};
    use crate::scheme::{revoke, setup};

    #[test]
    fn security_level() {
        let air = AgeRelation::new(&setup(), ADULT_CUTOFF);
        let log_height = credential::HEIGHT.ilog2() as usize;
        assert_eq!(crate::stark::security_bits(&air, log_height), (123, 71));
    }

    #[test]
    fn honest_traces_satisfy_the_constraints() {
        let b = board(&[ADULT, JUST_ADULT]);
        let air = AgeRelation::new(&b.pp, ADULT_CUTOFF);
        for k in 0..2 {
            assert!(satisfied(
                &air,
                &air.trace(&witness(&b, k)),
                &public(&b, &[F::new(ADULT_CUTOFF)])
            ));
        }
    }

    #[test]
    fn cutoff_is_bound() {
        let b = board(&[JUST_ADULT]);
        let air = AgeRelation::new(&b.pp, ADULT_CUTOFF);
        let trace = air.trace(&witness(&b, 0));
        assert!(!satisfied(
            &air,
            &trace,
            &public(&b, &[F::new(ADULT_CUTOFF - 1)])
        ));
    }

    #[test]
    fn birth_date_column_is_bound_to_m() {
        let b = board(&[MINOR]);
        let air = AgeRelation::new(&b.pp, ADULT_CUTOFF);
        let mut trace = air.cred.generate_trace(&witness(&b, 0), WIDTH);
        let fake = ADULT.birth_date;
        for row in trace.values.chunks_mut(WIDTH) {
            row[BD] = F::new(fake);
        }
        range::fill(&mut trace, BD_CHECK_ROW, (BIT, RACC), fake);
        range::fill(&mut trace, DIFF_CHECK_ROW, (BIT, RACC), ADULT_CUTOFF - fake);
        assert!(!satisfied(
            &air,
            &trace,
            &public(&b, &[F::new(ADULT_CUTOFF)])
        ));
    }

    #[test]
    fn both_paths_use_the_same_slot() {
        let mut b = board(&[ADULT, JUST_ADULT]);
        revoke(&b.pp, &mut b.pub_ra, b.users[0].2.ctr);
        let air = AgeRelation::new(&b.pp, ADULT_CUTOFF);

        // The revoked credential in slot 0 with the still-valid revocation path of slot 1.
        // Only the credential columns of the revocation rows are swapped; CTR stays 0.
        let mut trace = air.trace(&witness(&b, 0));
        let other = air.trace(&witness(&b, 1));
        let first_rev_row = CRED_ROWS - TREE_DEPTH;
        for i in first_rev_row..CRED_ROWS {
            let cells = i * WIDTH..i * WIDTH + CRED_WIDTH - 1;
            trace.values[cells.clone()].copy_from_slice(&other.values[cells]);
        }
        assert_eq!(
            violated_rows(&air, &trace, &public(&b, &[F::new(ADULT_CUTOFF)])),
            [first_rev_row]
        );
    }

    #[test]
    fn birth_date_column_is_constant() {
        // The real birth date where H_leaf absorbs it, a fake one on the range-check rows.
        let b = board(&[MINOR]);
        let air = AgeRelation::new(&b.pp, ADULT_CUTOFF);
        let mut trace = air.cred.generate_trace(&witness(&b, 0), WIDTH);
        let (real, fake) = (MINOR.birth_date, ADULT.birth_date);
        for (i, row) in trace.values.chunks_mut(WIDTH).enumerate() {
            row[BD] = F::new(if i < CRED_ROWS { real } else { fake });
        }
        range::fill(&mut trace, BD_CHECK_ROW, (BIT, RACC), fake);
        range::fill(&mut trace, DIFF_CHECK_ROW, (BIT, RACC), ADULT_CUTOFF - fake);
        assert_eq!(
            violated_rows(&air, &trace, &public(&b, &[F::new(ADULT_CUTOFF)])),
            [CRED_ROWS - 1]
        );
    }

    #[test]
    fn birth_date_is_range_checked() {
        // birth_date = -1 makes cutoff - birth_date small, but -1 has no 25-bit form.
        let b = board(&[Person {
            birth_date: F::ORDER_U32 - 1,
            ..MINOR
        }]);
        let air = AgeRelation::new(&b.pp, ADULT_CUTOFF);
        let w = witness(&b, 0);
        let mut trace = air.cred.generate_trace(&w, WIDTH);
        for row in trace.values.chunks_mut(WIDTH) {
            row[BD] = w.m[Attr::BirthDate as usize];
        }
        range::fill(&mut trace, BD_CHECK_ROW, (BIT, RACC), 0);
        range::fill(&mut trace, DIFF_CHECK_ROW, (BIT, RACC), ADULT_CUTOFF + 1);
        assert_eq!(
            violated_rows(&air, &trace, &public(&b, &[F::new(ADULT_CUTOFF)])),
            [BD_CHECK_ROW + range::BITS - 1]
        );
    }
}
