//! `R_consent_age`: the credential part and
//! `⋁_τ (nationality ∈ C_τ ∧ birth_date <= d_τ)` in one AIR.
//!
//! Every country belongs to one group, so φ is a lookup in the public table of
//! `(country x_i, latest birth date d_i)`, kept in periodic columns on rows `0..n` and listed in
//! the public values. A hidden one-hot column `h` picks one row: `h_i (nationality - x_i) = 0`,
//! `h_i (D - d_i) = 0` and `Σ h_i = 1`. Rows from `CRED_ROWS` on range-check `birth_date` and
//! `D - birth_date` to 25 bits, so the verifier learns neither the country nor the group.

use std::borrow::Cow;

use p3_air::{Air, AirBuilder, BaseAir, WindowAccess};
use p3_field::{PrimeCharacteristicRing, PrimeField32};
use p3_matrix::dense::RowMajorMatrix;

use super::{FIXED_PUBLIC_LEN, Relation, Witness};
use crate::air::credential::{self, CRED_ROWS, CRED_WIDTH, CredentialAir, HEIGHT, M_ROW};
use crate::air::{periodic_selector, range};
use crate::attributes::Attr;
use crate::params::{Attributes, F};
use crate::scheme::PublicParams;

/// `birth_date` on every row.
const BD: usize = CRED_WIDTH;
/// `nationality` on every row.
const NAT: usize = BD + 1;
/// The selected latest birth date `D` on every row.
const D: usize = NAT + 1;
/// One-hot selector over the table rows.
const H: usize = D + 1;
/// Running sum of `h` over the table rows.
const HACC: usize = H + 1;
const BIT: usize = HACC + 1;
const RACC: usize = BIT + 1;
const WIDTH: usize = RACC + 1;

const BD_CHECK_ROW: usize = CRED_ROWS;
const DIFF_CHECK_ROW: usize = BD_CHECK_ROW + range::BITS;

const SEL_M: usize = credential::NUM_PERIODIC;
const SEL_BD_CHECK: usize = SEL_M + 1;
const SEL_DIFF_CHECK: usize = SEL_BD_CHECK + range::NUM_PERIODIC;
const SEL_TABLE: usize = SEL_DIFF_CHECK + range::NUM_PERIODIC;
const SEL_TABLE_FIRST: usize = SEL_TABLE + 1;
const SEL_TABLE_INNER: usize = SEL_TABLE + 2;
const SEL_TABLE_LAST: usize = SEL_TABLE + 3;
/// The table's countries and latest birth dates, 0 outside the table.
const TABLE_X: usize = SEL_TABLE + 4;
const TABLE_D: usize = SEL_TABLE + 5;

const _: () = assert!(DIFF_CHECK_ROW + range::BITS <= HEIGHT);

#[derive(Clone)]
pub struct ConsentAgeRelation {
    cred: CredentialAir,
    table: Vec<(u32, u32)>,
    periodic: Vec<Vec<F>>,
}

impl ConsentAgeRelation {
    /// φ(m, aux) = [∃ (x, d) ∈ table: nationality = x ∧ birth_date <= d], with `table` of
    /// `(ISO 3166-1 numeric code, YYYYMMDD)` pairs; `aux` is empty.
    pub fn new(pp: &PublicParams, table: &[(u32, u32)]) -> Self {
        let n = table.len();
        assert!(n > 0 && n <= HEIGHT, "table must fit in the trace");
        for (i, &(country, cutoff)) in table.iter().enumerate() {
            assert!(country < F::ORDER_U32, "country code out of range");
            assert!(cutoff < 1 << range::BITS, "cutoff out of range");
            assert!(
                table[..i].iter().all(|&(c, _)| c != country),
                "duplicate country"
            );
        }

        let column = |value: fn(&(u32, u32)) -> u32| -> Vec<F> {
            (0..HEIGHT)
                .map(|i| table.get(i).map_or(F::ZERO, |e| F::new(value(e))))
                .collect()
        };
        let mut periodic = credential::periodic_columns();
        periodic.push(periodic_selector(|i| i == M_ROW));
        periodic.extend(range::periodic_columns(BD_CHECK_ROW));
        periodic.extend(range::periodic_columns(DIFF_CHECK_ROW));
        periodic.push(periodic_selector(|i| i < n));
        periodic.push(periodic_selector(|i| i == 0));
        periodic.push(periodic_selector(|i| i + 1 < n));
        periodic.push(periodic_selector(|i| i + 1 == n));
        periodic.push(column(|e| e.0));
        periodic.push(column(|e| e.1));
        Self {
            cred: CredentialAir::new(pp.v),
            table: table.to_vec(),
            periodic,
        }
    }

    /// The table row of `country`.
    fn row_of(&self, country: u32) -> Option<usize> {
        self.table.iter().position(|&(c, _)| c == country)
    }
}

impl BaseAir<F> for ConsentAgeRelation {
    fn width(&self) -> usize {
        WIDTH
    }

    fn num_public_values(&self) -> usize {
        FIXED_PUBLIC_LEN + 2 * self.table.len()
    }

    fn num_periodic_columns(&self) -> usize {
        self.periodic.len()
    }

    fn periodic_columns(&self) -> Cow<'_, [Vec<F>]> {
        Cow::Borrowed(&self.periodic)
    }
}

impl<AB: AirBuilder<F = F>> Air<AB> for ConsentAgeRelation {
    fn eval(&self, builder: &mut AB) {
        self.cred.eval(builder);

        let main = builder.main();
        let (local, next) = (main.current_slice(), main.next_slice());
        let periodic = |k: usize| -> AB::Expr { builder.periodic_values()[k].into() };
        let (sel_m, sel_table) = (periodic(SEL_M), periodic(SEL_TABLE));
        let (first, inner, last) = (
            periodic(SEL_TABLE_FIRST),
            periodic(SEL_TABLE_INNER),
            periodic(SEL_TABLE_LAST),
        );
        let (x, d) = (periodic(TABLE_X), periodic(TABLE_D));
        let bd: AB::Expr = local[BD].into();
        let h: AB::Expr = local[H].into();

        let mut b = builder.when_transition();
        for col in [BD, NAT, D] {
            b.assert_eq(next[col], local[col]);
        }
        let inputs = credential::inputs(local);
        let mut b = builder.when(sel_m);
        b.assert_eq(inputs[Attr::BirthDate as usize], local[BD]);
        b.assert_eq(inputs[Attr::Nationality as usize], local[NAT]);

        // h picks exactly one table row, whose country and date must be the user's.
        let mut b = builder.when(sel_table);
        b.assert_bool(local[H]);
        b.assert_zero(h.clone() * (local[NAT].into() - x));
        b.assert_zero(h * (local[D].into() - d));
        builder.when(first).assert_eq(local[HACC], local[H]);
        builder
            .when(inner)
            .assert_eq(next[HACC], local[HACC].into() + next[H].into());
        builder.when(last).assert_one(local[HACC]);

        range::eval(builder, SEL_BD_CHECK, local, next, (BIT, RACC), bd.clone());
        range::eval(
            builder,
            SEL_DIFF_CHECK,
            local,
            next,
            (BIT, RACC),
            local[D].into() - bd,
        );
    }
}

impl Relation for ConsentAgeRelation {
    type Aux = ();

    fn holds(&self, m: &Attributes, _aux: &()) -> bool {
        let bd = m[Attr::BirthDate as usize].as_canonical_u32();
        let country = m[Attr::Nationality as usize].as_canonical_u32();
        bd < 1 << range::BITS && self.row_of(country).is_some_and(|i| bd <= self.table[i].1)
    }

    /// The table as `x_0, d_0, x_1, d_1, ...`. No constraint reads it; being public binds the
    /// presentation to it.
    fn params(&self) -> Vec<F> {
        self.table
            .iter()
            .flat_map(|&(x, d)| [F::new(x), F::new(d)])
            .collect()
    }

    fn trace(&self, w: &Witness<()>) -> RowMajorMatrix<F> {
        let bd = w.m[Attr::BirthDate as usize].as_canonical_u32();
        let country = w.m[Attr::Nationality as usize].as_canonical_u32();
        let i = self.row_of(country).expect("φ does not hold");
        let cutoff = self.table[i].1;
        assert!(bd <= cutoff, "φ does not hold");
        let mut trace = self.cred.generate_trace(w, WIDTH);
        for (j, row) in trace.values.chunks_mut(WIDTH).enumerate() {
            row[BD] = F::new(bd);
            row[NAT] = F::new(country);
            row[D] = F::new(cutoff);
            row[H] = F::from_bool(j == i);
            row[HACC] = F::from_bool(j >= i && j < self.table.len());
        }
        range::fill(&mut trace, BD_CHECK_ROW, (BIT, RACC), bd);
        range::fill(&mut trace, DIFF_CHECK_ROW, (BIT, RACC), cutoff - bd);
        trace
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attributes::{ADULT, ALMOST_ADULT, JUST_ADULT, MINOR, Person, consent_table};
    use crate::relations::testing::{board, public, satisfied, violated_rows, witness};
    use crate::scheme::{revoke, setup};

    const GERMANY: u32 = 276;
    const ITALY: u32 = 380;

    /// Born on Italy's cutoff (14), too young for Germany (16).
    const FOURTEEN: Person = Person {
        birth_date: 20121109,
        nationality: ITALY,
        ..MINOR
    };

    /// A German as old as `FOURTEEN`: too young for Germany's cutoff.
    const GERMAN_FOURTEEN: Person = Person {
        nationality: GERMANY,
        ..FOURTEEN
    };

    fn air(b: &crate::relations::testing::Board) -> ConsentAgeRelation {
        ConsentAgeRelation::new(&b.pp, &consent_table())
    }

    /// The public values for the consent table.
    fn statement(b: &crate::relations::testing::Board) -> Vec<F> {
        public(b, &air(b).params())
    }

    fn row(country: u32) -> usize {
        consent_table()
            .iter()
            .position(|&(c, _)| c == country)
            .unwrap()
    }

    #[test]
    fn security_level() {
        let air = ConsentAgeRelation::new(&setup(), &consent_table());
        let log_height = HEIGHT.ilog2() as usize;
        assert_eq!(crate::stark::security_bits(&air, log_height), (123, 71));
    }

    #[test]
    fn params_are_the_table() {
        let air = ConsentAgeRelation::new(&setup(), &consent_table());
        let flat: Vec<F> = consent_table()
            .iter()
            .flat_map(|&(x, d)| [F::new(x), F::new(d)])
            .collect();
        assert_eq!(air.params(), flat);
        assert_eq!(air.num_public_values(), FIXED_PUBLIC_LEN + flat.len());
    }

    #[test]
    fn holds_matches_the_table() {
        let air = ConsentAgeRelation::new(&setup(), &consent_table());
        let german = Person {
            nationality: GERMANY,
            ..FOURTEEN
        };
        let a_day_younger = Person {
            birth_date: 20121110,
            ..FOURTEEN
        };
        for (person, expected) in [
            (FOURTEEN, true),
            (german, false),
            (a_day_younger, false),
            (JUST_ADULT, true),
            (ALMOST_ADULT, true),
            (ADULT, false),
        ] {
            assert_eq!(air.holds(&person.encode(), &()), expected);
        }
    }

    #[test]
    fn honest_traces_satisfy_the_constraints() {
        let b = board(&[FOURTEEN, JUST_ADULT, ALMOST_ADULT]);
        let air = air(&b);
        let x = statement(&b);
        for k in 0..3 {
            assert!(satisfied(&air, &air.trace(&witness(&b, k)), &x));
        }
    }

    /// Fills the φ columns except the range checks; `h` selects table row `i`, or no row.
    fn fill(trace: &mut RowMajorMatrix<F>, bd: F, nat: u32, d: u32, i: Option<usize>) {
        let n = consent_table().len();
        for (j, r) in trace.values.chunks_mut(WIDTH).enumerate() {
            r[BD] = bd;
            r[NAT] = F::new(nat);
            r[D] = F::new(d);
            r[H] = F::from_bool(i == Some(j));
            r[HACC] = F::from_bool(i.is_some_and(|i| j >= i && j < n));
        }
    }

    /// A trace for user 0 that claims the table row of `country` with its cutoff.
    fn claim_row(
        b: &crate::relations::testing::Board,
        nat: u32,
        country: u32,
    ) -> RowMajorMatrix<F> {
        let air = air(b);
        let i = row(country);
        let cutoff = consent_table()[i].1;
        let bd = b.users[0].1[Attr::BirthDate as usize].as_canonical_u32();
        let mut trace = air.cred.generate_trace(&witness(b, 0), WIDTH);
        fill(&mut trace, F::new(bd), nat, cutoff, Some(i));
        // Wraps when the user is too young for the claimed cutoff; keep the low 25 bits.
        let diff = cutoff.wrapping_sub(bd) & ((1 << range::BITS) - 1);
        range::fill(&mut trace, BD_CHECK_ROW, (BIT, RACC), bd);
        range::fill(&mut trace, DIFF_CHECK_ROW, (BIT, RACC), diff);
        trace
    }

    #[test]
    fn selected_row_must_be_the_users_country() {
        // A 14-year-old German points at Italy's row.
        let b = board(&[Person {
            nationality: GERMANY,
            ..FOURTEEN
        }]);
        let trace = claim_row(&b, GERMANY, ITALY);
        assert_eq!(
            violated_rows(&air(&b), &trace, &statement(&b)),
            [row(ITALY)]
        );
    }

    #[test]
    fn nationality_column_is_bound_to_m() {
        // The same German claims to be Italian in the nationality column.
        let b = board(&[Person {
            nationality: GERMANY,
            ..FOURTEEN
        }]);
        let trace = claim_row(&b, ITALY, ITALY);
        assert_eq!(violated_rows(&air(&b), &trace, &statement(&b)), [M_ROW]);
    }

    #[test]
    fn selected_cutoff_is_bound() {
        // A 14-year-old German keeps Germany's row but uses the 14-year cutoff.
        let b = board(&[Person {
            nationality: GERMANY,
            ..FOURTEEN
        }]);
        let mut trace = claim_row(&b, GERMANY, GERMANY);
        let (bd, fake) = (FOURTEEN.birth_date, consent_table()[row(ITALY)].1);
        for r in trace.values.chunks_mut(WIDTH) {
            r[D] = F::new(fake);
        }
        range::fill(&mut trace, DIFF_CHECK_ROW, (BIT, RACC), fake - bd);
        assert_eq!(
            violated_rows(&air(&b), &trace, &statement(&b)),
            [row(GERMANY)]
        );
    }

    /// A trace for the non-member user 0 that selects no row and uses the first cutoff.
    fn nothing_selected(b: &crate::relations::testing::Board) -> RowMajorMatrix<F> {
        let bd = b.users[0].1[Attr::BirthDate as usize].as_canonical_u32();
        let nat = b.users[0].1[Attr::Nationality as usize].as_canonical_u32();
        let fake = consent_table()[0].1;
        let mut trace = air(b).cred.generate_trace(&witness(b, 0), WIDTH);
        fill(&mut trace, F::new(bd), nat, fake, None);
        range::fill(&mut trace, BD_CHECK_ROW, (BIT, RACC), bd);
        range::fill(&mut trace, DIFF_CHECK_ROW, (BIT, RACC), fake - bd);
        trace
    }

    #[test]
    fn exactly_one_row_is_selected() {
        // A non-member selects nothing, which would make the row constraints vacuous.
        let b = board(&[ADULT]);
        let trace = nothing_selected(&b);
        let last = consent_table().len() - 1;
        assert_eq!(violated_rows(&air(&b), &trace, &statement(&b)), [last]);
    }

    #[test]
    fn selection_sum_starts_at_the_first_row() {
        // Nothing is selected, but the running sum is 1 from the first row on.
        let b = board(&[ADULT]);
        let mut trace = nothing_selected(&b);
        let n = consent_table().len();
        for r in trace.values.chunks_mut(WIDTH).take(n) {
            r[HACC] = F::ONE;
        }
        assert_eq!(violated_rows(&air(&b), &trace, &statement(&b)), [0]);
    }

    #[test]
    fn selection_sum_follows_h() {
        // Nothing is selected, but the running sum jumps to 1 at row k.
        let b = board(&[ADULT]);
        let n = consent_table().len();
        for k in 1..n {
            let mut trace = nothing_selected(&b);
            for r in trace.values.chunks_mut(WIDTH).take(n).skip(k) {
                r[HACC] = F::ONE;
            }
            assert_eq!(violated_rows(&air(&b), &trace, &statement(&b)), [k - 1]);
        }
    }

    #[test]
    fn every_table_row_checks_the_country() {
        // An Australian old enough for every cutoff points at each row in turn.
        let b = board(&[Person {
            nationality: ADULT.nationality,
            ..JUST_ADULT
        }]);
        for (i, &(country, _)) in consent_table().iter().enumerate() {
            let trace = claim_row(&b, ADULT.nationality, country);
            assert_eq!(violated_rows(&air(&b), &trace, &statement(&b)), [i]);
        }
    }

    #[test]
    fn every_table_row_checks_the_cutoff() {
        // A citizen of each country selects the own row with a cutoff one day later.
        let bd = JUST_ADULT.birth_date;
        for (i, &(country, cutoff)) in consent_table().iter().enumerate() {
            let b = board(&[Person {
                nationality: country,
                ..JUST_ADULT
            }]);
            let mut trace = claim_row(&b, country, country);
            for r in trace.values.chunks_mut(WIDTH) {
                r[D] = F::new(cutoff + 1);
            }
            range::fill(&mut trace, DIFF_CHECK_ROW, (BIT, RACC), cutoff + 1 - bd);
            assert_eq!(violated_rows(&air(&b), &trace, &statement(&b)), [i]);
        }
    }

    #[test]
    fn birth_date_is_compared_with_the_selected_cutoff() {
        // A 14-year-old German with Germany's own row and cutoff: the difference wraps.
        let b = board(&[GERMAN_FOURTEEN]);
        let trace = claim_row(&b, GERMANY, GERMANY);
        assert_eq!(
            violated_rows(&air(&b), &trace, &statement(&b)),
            [DIFF_CHECK_ROW + range::BITS - 1]
        );
    }

    #[test]
    fn birth_date_is_range_checked() {
        // birth_date = -1 makes D - birth_date small, but -1 has no 25-bit form.
        let b = board(&[Person {
            birth_date: F::ORDER_U32 - 1,
            ..GERMAN_FOURTEEN
        }]);
        let air = air(&b);
        let w = witness(&b, 0);
        let cutoff = consent_table()[row(GERMANY)].1;
        let mut trace = air.cred.generate_trace(&w, WIDTH);
        let bd = w.m[Attr::BirthDate as usize];
        fill(&mut trace, bd, GERMANY, cutoff, Some(row(GERMANY)));
        range::fill(&mut trace, BD_CHECK_ROW, (BIT, RACC), 0);
        range::fill(&mut trace, DIFF_CHECK_ROW, (BIT, RACC), cutoff + 1);
        assert_eq!(
            violated_rows(&air, &trace, &statement(&b)),
            [BD_CHECK_ROW + range::BITS - 1]
        );
    }

    /// The 14-year-old German with Germany's row and an older birth date in the BD column
    /// from row `from` on.
    fn older_from(b: &crate::relations::testing::Board, from: usize) -> RowMajorMatrix<F> {
        let mut trace = claim_row(b, GERMANY, GERMANY);
        let (fake, cutoff) = (JUST_ADULT.birth_date, consent_table()[row(GERMANY)].1);
        for r in trace.values.chunks_mut(WIDTH).skip(from) {
            r[BD] = F::new(fake);
        }
        range::fill(&mut trace, BD_CHECK_ROW, (BIT, RACC), fake);
        range::fill(&mut trace, DIFF_CHECK_ROW, (BIT, RACC), cutoff - fake);
        trace
    }

    #[test]
    fn birth_date_column_is_bound_to_m() {
        let b = board(&[GERMAN_FOURTEEN]);
        let trace = older_from(&b, 0);
        assert_eq!(violated_rows(&air(&b), &trace, &statement(&b)), [M_ROW]);
    }

    #[test]
    fn birth_date_column_is_constant() {
        // The real birth date where H_leaf absorbs it, the older one on the range-check rows.
        let b = board(&[GERMAN_FOURTEEN]);
        let trace = older_from(&b, CRED_ROWS);
        assert_eq!(
            violated_rows(&air(&b), &trace, &statement(&b)),
            [CRED_ROWS - 1]
        );
    }

    #[test]
    fn nationality_column_is_constant() {
        // German where H_leaf absorbs the nationality, Italian from Italy's row on.
        let b = board(&[GERMAN_FOURTEEN]);
        let mut trace = claim_row(&b, ITALY, ITALY);
        for r in trace.values.chunks_mut(WIDTH).take(row(ITALY)) {
            r[NAT] = F::new(GERMANY);
        }
        assert_eq!(
            violated_rows(&air(&b), &trace, &statement(&b)),
            [row(ITALY) - 1]
        );
    }

    #[test]
    fn selected_cutoff_column_is_constant() {
        // Germany's cutoff on Germany's row, Italy's later one where the difference is checked.
        let b = board(&[GERMAN_FOURTEEN]);
        let mut trace = claim_row(&b, GERMANY, GERMANY);
        let (bd, fake) = (FOURTEEN.birth_date, consent_table()[row(ITALY)].1);
        for r in trace.values.chunks_mut(WIDTH).skip(CRED_ROWS) {
            r[D] = F::new(fake);
        }
        range::fill(&mut trace, DIFF_CHECK_ROW, (BIT, RACC), fake - bd);
        assert_eq!(
            violated_rows(&air(&b), &trace, &statement(&b)),
            [CRED_ROWS - 1]
        );
    }

    #[test]
    fn revoked_credential_is_rejected() {
        let mut b = board(&[JUST_ADULT]);
        revoke(&b.pp, &mut b.pub_ra, b.users[0].2.ctr);
        let air = air(&b);
        let trace = air.trace(&witness(&b, 0));
        assert_eq!(violated_rows(&air, &trace, &statement(&b)), [CRED_ROWS - 1]);
    }
}
