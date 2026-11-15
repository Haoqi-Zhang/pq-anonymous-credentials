//! `R_member`: the credential part and `resident_city ∈ S` in one AIR, for a public set `S` of
//! GeoNames IDs given by the root `rt_set` of its [`SetTree`]. `aux` is the opening of the city.
//!
//! The city is copied into a column that is constant over all rows and equal to the attribute
//! absorbed by `H_leaf`. Row `CRED_ROWS` computes `H_set(resident_city)`, the next
//! `SET_DEPTH` rows climb the set tree with their own sibling and bit columns, and the last
//! output must be `rt_set`.

use std::borrow::Cow;

use p3_air::{Air, AirBuilder, BaseAir, WindowAccess};
use p3_field::PrimeCharacteristicRing;
use p3_matrix::dense::RowMajorMatrix;

use super::{FIXED_PUBLIC_LEN, Relation, Witness};
use crate::air::credential::{self, CRED_ROWS, CRED_WIDTH, CredentialAir, HEIGHT, M_ROW};
use crate::air::periodic_selector;
use crate::attributes::Attr;
use crate::hash::Hasher;
use crate::params::{Attributes, DIGEST_LEN, Digest, Domain, F, RATE, SET_DEPTH};
use crate::scheme::PublicParams;
use crate::set_tree::{self, SetOpening};

/// `resident_city` on every row.
const CITY: usize = CRED_WIDTH;
/// Sibling on set path rows.
const SSIB: usize = CITY + 1;
/// Direction bit on set path rows.
const SB: usize = SSIB + DIGEST_LEN;
const WIDTH: usize = SB + 1;

const LEAF_ROW: usize = CRED_ROWS;
const PATH_ROW: usize = LEAF_ROW + 1;
const ROOT_ROW: usize = LEAF_ROW + SET_DEPTH;

const SEL_M: usize = credential::NUM_PERIODIC;
const SEL_LEAF: usize = SEL_M + 1;
const SEL_CHAIN: usize = SEL_M + 2;
const SEL_PATH: usize = SEL_M + 3;
const SEL_ROOT: usize = SEL_M + 4;

const _: () = assert!(ROOT_ROW < HEIGHT);

#[derive(Clone)]
pub struct MembershipRelation {
    cred: CredentialAir,
    hasher: Hasher,
    rt_set: Digest,
    periodic: Vec<Vec<F>>,
}

impl MembershipRelation {
    /// φ(m, aux) = [aux opens resident_city under rt_set].
    pub fn new(pp: &PublicParams, rt_set: Digest) -> Self {
        let mut periodic = credential::periodic_columns();
        periodic.push(periodic_selector(|i| i == M_ROW));
        periodic.push(periodic_selector(|i| i == LEAF_ROW));
        periodic.push(periodic_selector(|i| (LEAF_ROW..ROOT_ROW).contains(&i)));
        periodic.push(periodic_selector(|i| (PATH_ROW..=ROOT_ROW).contains(&i)));
        periodic.push(periodic_selector(|i| i == ROOT_ROW));
        Self {
            cred: CredentialAir::new(pp.v),
            hasher: pp.hasher.clone(),
            rt_set,
            periodic,
        }
    }

    /// The trace for `w` with `city` in the city column, the set path starting from the
    /// permutation of `leaf_input` and climbing with `bits` and `siblings`. Also returns the root
    /// the path reaches.
    fn build<A>(
        &self,
        w: &Witness<A>,
        city: F,
        leaf_input: [F; 2 * DIGEST_LEN],
        bits: [F; SET_DEPTH],
        siblings: &[Digest; SET_DEPTH],
    ) -> (RowMajorMatrix<F>, Digest) {
        let digest = |input: &[F; 2 * DIGEST_LEN]| {
            let (left, right) = input.split_at(DIGEST_LEN);
            self.hasher
                .compress(left.try_into().unwrap(), right.try_into().unwrap())
        };

        let mut inputs = vec![leaf_input];
        let mut node = digest(&leaf_input);
        for (&b, s) in bits.iter().zip(siblings) {
            let input: [F; 2 * DIGEST_LEN] = core::array::from_fn(|i| {
                let (v, s) = (node[i % DIGEST_LEN], s[i % DIGEST_LEN]);
                if i < DIGEST_LEN {
                    v + (s - v) * b
                } else {
                    s - (s - v) * b
                }
            });
            node = digest(&input);
            inputs.push(input);
        }

        let mut trace = self.cred.generate_trace_with(w, WIDTH, &inputs);
        for (i, row) in trace.values.chunks_mut(WIDTH).enumerate() {
            row[CITY] = city;
            if (PATH_ROW..=ROOT_ROW).contains(&i) {
                row[SSIB..SB].copy_from_slice(&siblings[i - PATH_ROW]);
                row[SB] = bits[i - PATH_ROW];
            }
        }
        (trace, node)
    }
}

/// The input of `H_set(x)`: rate `(x, 0, ..., 0)`, capacity `(tag_set_leaf, 0, ..., 0)`.
fn leaf_input(x: F) -> [F; 2 * DIGEST_LEN] {
    let mut input = [F::ZERO; 2 * DIGEST_LEN];
    input[0] = x;
    input[RATE] = Domain::SetLeaf.tag();
    input
}

fn index_bits(index: u32) -> [F; SET_DEPTH] {
    core::array::from_fn(|l| F::from_u32((index >> l) & 1))
}

impl BaseAir<F> for MembershipRelation {
    fn width(&self) -> usize {
        WIDTH
    }

    fn num_public_values(&self) -> usize {
        FIXED_PUBLIC_LEN + DIGEST_LEN
    }

    fn num_periodic_columns(&self) -> usize {
        self.periodic.len()
    }

    fn periodic_columns(&self) -> Cow<'_, [Vec<F>]> {
        Cow::Borrowed(&self.periodic)
    }
}

impl<AB: AirBuilder<F = F>> Air<AB> for MembershipRelation {
    fn eval(&self, builder: &mut AB) {
        self.cred.eval(builder);

        let main = builder.main();
        let (local, next) = (main.current_slice(), main.next_slice());
        let (input, out) = (credential::inputs(local), credential::outputs(local));
        let next_input = credential::inputs(next);
        let periodic = builder.periodic_values();
        let [sel_m, sel_leaf, sel_chain, sel_path, sel_root]: [AB::Expr; 5] =
            [SEL_M, SEL_LEAF, SEL_CHAIN, SEL_PATH, SEL_ROOT].map(|k| periodic[k].into());
        let rt_set: [AB::Expr; DIGEST_LEN] =
            core::array::from_fn(|i| builder.public_values()[FIXED_PUBLIC_LEN + i].into());

        builder.when_transition().assert_eq(next[CITY], local[CITY]);
        builder
            .when(sel_m)
            .assert_eq(input[Attr::ResidentCity as usize], local[CITY]);

        // H_set(resident_city).
        let mut b = builder.when(sel_leaf);
        b.assert_eq(input[0], local[CITY]);
        b.assert_eq(input[RATE], Domain::SetLeaf.tag());
        for (i, x) in input.iter().enumerate().skip(1) {
            if i != RATE {
                b.assert_zero(*x);
            }
        }

        // The next level hashes this output with the next sibling, ordered by the next bit.
        let mut b = builder.when(sel_chain);
        for i in 0..DIGEST_LEN {
            let (v, s): (AB::Expr, AB::Expr) = (out[i].into(), next[SSIB + i].into());
            let diff = s.clone() - v.clone();
            b.assert_eq(next_input[i], v + diff.clone() * next[SB].into());
            b.assert_eq(next_input[DIGEST_LEN + i], s - diff * next[SB].into());
        }

        builder.when(sel_path).assert_bool(local[SB]);
        let mut b = builder.when(sel_root);
        for (o, r) in out[..DIGEST_LEN].iter().zip(rt_set) {
            b.assert_eq(*o, r);
        }
    }
}

impl Relation for MembershipRelation {
    type Aux = SetOpening;

    fn holds(&self, m: &Attributes, aux: &SetOpening) -> bool {
        let city = m[Attr::ResidentCity as usize];
        set_tree::verify(&self.hasher, &self.rt_set, city, aux)
    }

    fn params(&self) -> Vec<F> {
        self.rt_set.to_vec()
    }

    fn trace(&self, w: &Witness<SetOpening>) -> RowMajorMatrix<F> {
        let city = w.m[Attr::ResidentCity as usize];
        assert!(w.aux.index < 1 << SET_DEPTH, "φ does not hold");
        let bits = index_bits(w.aux.index);
        let (trace, root) = self.build(w, city, leaf_input(city), bits, &w.aux.path);
        assert!(root == self.rt_set, "φ does not hold");
        trace
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attributes::{ADULT, ALMOST_ADULT, JUST_ADULT, MINOR};
    use crate::relations::testing::{Board, board, public, satisfied, violated_rows, witness_with};
    use crate::scheme::{revoke, setup};
    use crate::set_tree::SetTree;

    /// Brisbane, Berlin and Paris at indices 0, 1 and 2; MINOR lives in Sydney.
    const SET: [u32; 3] = [
        ADULT.resident_city,
        JUST_ADULT.resident_city,
        ALMOST_ADULT.resident_city,
    ];

    fn tree(b: &Board) -> SetTree {
        SetTree::new(&b.pp.hasher, &SET)
    }

    fn air(b: &Board) -> MembershipRelation {
        MembershipRelation::new(&b.pp, tree(b).root())
    }

    fn statement(b: &Board) -> Vec<F> {
        public(b, &tree(b).root())
    }

    fn opening(b: &Board, city: u32) -> SetOpening {
        tree(b).open(city).unwrap()
    }

    /// The trace of user `k` claiming `city` with its opening, whatever city the credential
    /// holds.
    fn claim(b: &Board, k: usize, city: u32) -> RowMajorMatrix<F> {
        let o = opening(b, city);
        let w = witness_with(b, k, o.clone());
        let city = F::new(city);
        air(b)
            .build(&w, city, leaf_input(city), index_bits(o.index), &o.path)
            .0
    }

    /// ADULT's trace with the set leaf input and the bits replaced; the public root is the one
    /// the trace reaches.
    fn adult_with(
        leaf: impl Fn(&mut [F; 2 * DIGEST_LEN]),
        bits: impl Fn(&mut [F; SET_DEPTH]),
    ) -> Vec<usize> {
        let b = board(&[ADULT]);
        let air = air(&b);
        let o = opening(&b, ADULT.resident_city);
        let city = F::new(ADULT.resident_city);
        let (mut input, mut index) = (leaf_input(city), index_bits(o.index));
        leaf(&mut input);
        bits(&mut index);
        let w = witness_with(&b, 0, o.clone());
        let (trace, root) = air.build(&w, city, input, index, &o.path);
        violated_rows(&air, &trace, &public(&b, &root))
    }

    #[test]
    fn security_level() {
        let pp = setup();
        let air = MembershipRelation::new(&pp, SetTree::new(&pp.hasher, &SET).root());
        let log_height = HEIGHT.ilog2() as usize;
        assert_eq!(crate::stark::security_bits(&air, log_height), (123, 71));
    }

    #[test]
    fn params_are_the_root() {
        let b = board(&[ADULT]);
        let air = air(&b);
        assert_eq!(air.params(), tree(&b).root());
        assert_eq!(air.num_public_values(), FIXED_PUBLIC_LEN + DIGEST_LEN);
    }

    #[test]
    fn holds_matches_the_set() {
        let b = board(&[ADULT]);
        let air = air(&b);
        let brisbane = opening(&b, ADULT.resident_city);
        let paris = opening(&b, ALMOST_ADULT.resident_city);
        assert!(air.holds(&ADULT.encode(), &brisbane));
        assert!(air.holds(&ALMOST_ADULT.encode(), &paris));
        assert!(!air.holds(&MINOR.encode(), &brisbane));
        assert!(!air.holds(&ADULT.encode(), &paris));
    }

    #[test]
    fn honest_traces_satisfy_the_constraints() {
        let b = board(&[ADULT, ALMOST_ADULT]);
        let air = air(&b);
        for (k, city) in [(0, ADULT.resident_city), (1, ALMOST_ADULT.resident_city)] {
            let w = witness_with(&b, k, opening(&b, city));
            assert!(satisfied(&air, &air.trace(&w), &statement(&b)));
        }
    }

    #[test]
    fn city_column_is_bound_to_m() {
        // MINOR (Sydney) claims Brisbane with its valid opening.
        let b = board(&[MINOR]);
        let trace = claim(&b, 0, ADULT.resident_city);
        assert_eq!(violated_rows(&air(&b), &trace, &statement(&b)), [M_ROW]);
    }

    #[test]
    fn city_column_is_constant() {
        let b = board(&[MINOR]);
        let mut trace = claim(&b, 0, ADULT.resident_city);
        for row in trace.values.chunks_mut(WIDTH).take(CRED_ROWS) {
            row[CITY] = F::new(MINOR.resident_city);
        }
        assert_eq!(
            violated_rows(&air(&b), &trace, &statement(&b)),
            [CRED_ROWS - 1]
        );
    }

    #[test]
    fn set_leaf_hashes_the_city() {
        let b = board(&[MINOR]);
        let mut trace = claim(&b, 0, ADULT.resident_city);
        for row in trace.values.chunks_mut(WIDTH) {
            row[CITY] = F::new(MINOR.resident_city);
        }
        assert_eq!(violated_rows(&air(&b), &trace, &statement(&b)), [LEAF_ROW]);
    }

    #[test]
    fn set_leaf_capacity_is_fixed() {
        let rows = adult_with(|input| input[RATE] = Domain::Leaf.tag(), |_| {});
        assert_eq!(rows, [LEAF_ROW]);
    }

    #[test]
    fn set_leaf_rate_is_padded_with_zeros() {
        let rows = adult_with(|input| input[1] = F::ONE, |_| {});
        assert_eq!(rows, [LEAF_ROW]);
    }

    #[test]
    fn set_path_bits_are_boolean() {
        for l in 0..SET_DEPTH {
            let rows = adult_with(|_| {}, |bits| bits[l] = F::TWO);
            assert_eq!(rows, [PATH_ROW + l]);
        }
    }

    #[test]
    fn each_level_hashes_the_output_below() {
        // Bit 1 is 0 for Brisbane (index 0) and 1 for Paris (index 2), so the sibling sits in
        // each half of the input once. Level 0 hashes the output of the set leaf row.
        let b = board(&[ADULT, ALMOST_ADULT]);
        let air = air(&b);
        for (k, city) in [(0, ADULT.resident_city), (1, ALMOST_ADULT.resident_city)] {
            let honest = air.trace(&witness_with(&b, k, opening(&b, city)));
            for l in 0..SET_DEPTH {
                let mut trace = honest.clone();
                trace.values[(PATH_ROW + l) * WIDTH + SSIB] += F::ONE;
                assert_eq!(
                    violated_rows(&air, &trace, &statement(&b)),
                    [PATH_ROW + l - 1]
                );
            }
        }
    }

    #[test]
    fn set_path_starts_from_the_city_leaf() {
        // MINOR hashes Sydney on the leaf row, then climbs from Brisbane's leaf to rt_set.
        let b = board(&[MINOR]);
        let air = air(&b);
        let o = opening(&b, ADULT.resident_city);
        let w = witness_with(&b, 0, o.clone());
        let sydney = F::new(MINOR.resident_city);
        let bits = index_bits(o.index);
        let (mut trace, _) = air.build(&w, sydney, leaf_input(sydney), bits, &o.path);
        let brisbane = claim(&b, 0, ADULT.resident_city);
        for i in PATH_ROW..=ROOT_ROW {
            let cells = i * WIDTH..i * WIDTH + CRED_WIDTH;
            trace.values[cells.clone()].copy_from_slice(&brisbane.values[cells]);
        }
        assert_eq!(violated_rows(&air, &trace, &statement(&b)), [LEAF_ROW]);
    }

    #[test]
    fn root_is_rt_set() {
        // MINOR's real city opened in another set.
        let b = board(&[MINOR]);
        let other = SetTree::new(&b.pp.hasher, &[MINOR.resident_city]);
        let o = other.open(MINOR.resident_city).unwrap();
        let w = witness_with(&b, 0, o.clone());
        let air = air(&b);
        let city = F::new(MINOR.resident_city);
        let (trace, _) = air.build(&w, city, leaf_input(city), index_bits(o.index), &o.path);
        assert_eq!(violated_rows(&air, &trace, &statement(&b)), [ROOT_ROW]);
    }

    #[test]
    #[should_panic(expected = "φ does not hold")]
    fn trace_needs_a_valid_opening() {
        // MINOR with Brisbane's opening.
        let b = board(&[MINOR]);
        let w = witness_with(&b, 0, opening(&b, ADULT.resident_city));
        air(&b).trace(&w);
    }

    #[test]
    fn revoked_credential_is_rejected() {
        let mut b = board(&[ADULT]);
        revoke(&b.pp, &mut b.pub_ra, b.users[0].2.ctr);
        let w = witness_with(&b, 0, opening(&b, ADULT.resident_city));
        let air = air(&b);
        assert_eq!(
            violated_rows(&air, &air.trace(&w), &statement(&b)),
            [CRED_ROWS - 1]
        );
    }
}
