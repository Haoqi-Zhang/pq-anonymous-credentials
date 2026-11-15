//! `R_true`: the credential part alone, with φ = true. The reference row of the benchmark.

use std::borrow::Cow;

use p3_air::{Air, AirBuilder, BaseAir};
use p3_matrix::dense::RowMajorMatrix;

use super::{FIXED_PUBLIC_LEN, Relation, Witness};
use crate::air::credential::{self, CRED_WIDTH, CredentialAir};
use crate::params::{Attributes, F};
use crate::scheme::PublicParams;

#[derive(Clone)]
pub struct BaselineRelation {
    cred: CredentialAir,
    periodic: Vec<Vec<F>>,
}

impl BaselineRelation {
    /// φ(m, aux) = true; aux is empty.
    pub fn new(pp: &PublicParams) -> Self {
        Self {
            cred: CredentialAir::new(pp.v),
            periodic: credential::periodic_columns(),
        }
    }
}

impl BaseAir<F> for BaselineRelation {
    fn width(&self) -> usize {
        CRED_WIDTH
    }

    fn num_public_values(&self) -> usize {
        FIXED_PUBLIC_LEN
    }

    fn num_periodic_columns(&self) -> usize {
        self.periodic.len()
    }

    fn periodic_columns(&self) -> Cow<'_, [Vec<F>]> {
        Cow::Borrowed(&self.periodic)
    }
}

impl<AB: AirBuilder<F = F>> Air<AB> for BaselineRelation {
    fn eval(&self, builder: &mut AB) {
        self.cred.eval(builder);
    }
}

impl Relation for BaselineRelation {
    type Aux = ();

    fn holds(&self, _m: &Attributes, _aux: &()) -> bool {
        true
    }

    fn params(&self) -> Vec<F> {
        vec![]
    }

    fn trace(&self, w: &Witness<()>) -> RowMajorMatrix<F> {
        self.cred.generate_trace(w, CRED_WIDTH)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::air::credential::{CRED_ROWS, HEIGHT};
    use crate::attributes::SAMPLE_USERS;
    use crate::relations::testing::{board, public, satisfied, violated_rows, witness};
    use crate::scheme::{revoke, setup};

    #[test]
    fn security_level() {
        let air = BaselineRelation::new(&setup());
        let log_height = HEIGHT.ilog2() as usize;
        assert_eq!(crate::stark::security_bits(&air, log_height), (123, 71));
    }

    #[test]
    fn honest_traces_satisfy_the_constraints() {
        let b = board(&SAMPLE_USERS);
        let air = BaselineRelation::new(&b.pp);
        for k in 0..SAMPLE_USERS.len() {
            assert!(air.holds(&b.users[k].1, &()));
            assert!(satisfied(
                &air,
                &air.trace(&witness(&b, k)),
                &public(&b, &[])
            ));
        }
    }

    #[test]
    fn revoked_credential_is_rejected() {
        let mut b = board(&SAMPLE_USERS[..1]);
        revoke(&b.pp, &mut b.pub_ra, b.users[0].2.ctr);
        let air = BaselineRelation::new(&b.pp);
        let trace = air.trace(&witness(&b, 0));
        assert_eq!(
            violated_rows(&air, &trace, &public(&b, &[])),
            [CRED_ROWS - 1]
        );
    }
}
