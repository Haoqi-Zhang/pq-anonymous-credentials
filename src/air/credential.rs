//! The credential part of every showing relation: `upk = H_key(usk)`,
//! `leaf = H_leaf(upk, m, r)` and the paths of `leaf` and `V` at slot `ctr`.
//!
//! One Poseidon2 permutation per row: row 0 is `H_key`, rows 1-3 are `H_leaf`, rows 4-33 the
//! issuance path and rows 34-63 the revocation path. Rows from `CRED_ROWS` on are left to the
//! predicate; their permutation columns hold permutations of zero.

#![allow(deprecated)]

use core::borrow::Borrow;

use p3_air::{Air, AirBuilder, WindowAccess};
use p3_baby_bear::{
    BABYBEAR_POSEIDON2_HALF_FULL_ROUNDS, BABYBEAR_POSEIDON2_PARTIAL_ROUNDS_16,
    BABYBEAR_POSEIDON2_RC_16_EXTERNAL_FINAL, BABYBEAR_POSEIDON2_RC_16_EXTERNAL_INITIAL,
    BABYBEAR_POSEIDON2_RC_16_INTERNAL, BABYBEAR_S_BOX_DEGREE, GenericPoseidon2LinearLayersBabyBear,
    default_babybear_poseidon2_16,
};
use p3_field::PrimeCharacteristicRing;
use p3_matrix::dense::RowMajorMatrix;
use p3_poseidon2_air::{
    Poseidon2Air, Poseidon2Cols, RoundConstants, generate_trace_rows, num_cols,
};
use p3_symmetric::Permutation;
use p3_uni_stark::SubAirBuilder;

use super::periodic_selector;
use crate::hash::Perm;
use crate::merkle::Path;
use crate::params::{
    DIGEST_LEN, Digest, Domain, F, NUM_ATTRS, R_LEN, RATE, SHOW_PERMS, TREE_DEPTH, USK_LEN, WIDTH,
};
use crate::relations::Witness;

const HALF_FULL_ROUNDS: usize = BABYBEAR_POSEIDON2_HALF_FULL_ROUNDS;
const PARTIAL_ROUNDS: usize = BABYBEAR_POSEIDON2_PARTIAL_ROUNDS_16;
const SBOX_REGISTERS: usize = 1;

type LinearLayers = GenericPoseidon2LinearLayersBabyBear;
type P2Air = Poseidon2Air<
    F,
    LinearLayers,
    WIDTH,
    BABYBEAR_S_BOX_DEGREE,
    SBOX_REGISTERS,
    HALF_FULL_ROUNDS,
    PARTIAL_ROUNDS,
>;
type P2Cols<T> = Poseidon2Cols<
    T,
    WIDTH,
    BABYBEAR_S_BOX_DEGREE,
    SBOX_REGISTERS,
    HALF_FULL_ROUNDS,
    PARTIAL_ROUNDS,
>;
type Constants = RoundConstants<F, WIDTH, HALF_FULL_ROUNDS, PARTIAL_ROUNDS>;

/// Trace height. Hiding FRI with 37 queries needs at least 2 * (5 * 2 + 37) = 94 rows.
pub const HEIGHT: usize = 128;

const KEY_ROW: usize = 0;
/// The row absorbing `m`: its permutation input starts with the attributes.
pub const M_ROW: usize = 2;
const LEAF_LAST_ROW: usize = 3;
const CRED_PATH_ROW: usize = 4;
const REV_PATH_ROW: usize = CRED_PATH_ROW + TREE_DEPTH;
/// First row the credential part does not use.
pub const CRED_ROWS: usize = REV_PATH_ROW + TREE_DEPTH;

/// Columns of one Poseidon2 permutation.
pub const P2_WIDTH: usize =
    num_cols::<WIDTH, BABYBEAR_S_BOX_DEGREE, SBOX_REGISTERS, HALF_FULL_ROUNDS, PARTIAL_ROUNDS>();
/// Sibling on path rows.
const SIB: usize = P2_WIDTH;
/// Direction bit on path rows.
const B: usize = SIB + DIGEST_LEN;
/// `ctr >> level` on path rows.
const ACC: usize = B + 1;
/// `ctr` on every row.
const CTR: usize = ACC + 1;
/// First column the credential part does not use.
pub const CRED_WIDTH: usize = CTR + 1;

const SEL_KEY: usize = 0;
const SEL_ABSORB: usize = 1;
const SEL_CHAIN: usize = 2;
const SEL_REV_START: usize = 3;
const SEL_CRED_ROOT: usize = 4;
const SEL_REV_ROOT: usize = 5;
const SEL_PATH: usize = 6;
const SEL_ACC_INNER: usize = 7;
const SEL_ACC_TOP: usize = 8;
const SEL_ACC_BOTTOM: usize = 9;
/// Number of periodic columns of the credential part; a relation's own ones follow.
pub const NUM_PERIODIC: usize = 10;

const _: () = {
    assert!(USK_LEN == RATE && NUM_ATTRS == RATE && R_LEN == RATE && DIGEST_LEN == RATE);
    assert!(2 * DIGEST_LEN == WIDTH);
    assert!(CRED_ROWS == SHOW_PERMS && CRED_ROWS <= HEIGHT);
};

/// Periodic selectors in the order of the `SEL_*` indices.
pub fn periodic_columns() -> Vec<Vec<F>> {
    let cred = |i| (CRED_PATH_ROW..REV_PATH_ROW).contains(&i);
    let rev = |i| (REV_PATH_ROW..CRED_ROWS).contains(&i);
    let cred_top = REV_PATH_ROW - 1;
    let rev_top = CRED_ROWS - 1;
    vec![
        periodic_selector(|i| i == KEY_ROW),
        periodic_selector(|i| i == 1 || i == M_ROW),
        periodic_selector(|i| {
            i == LEAF_LAST_ROW || (cred(i) && i != cred_top) || (rev(i) && i != rev_top)
        }),
        periodic_selector(|i| i == REV_PATH_ROW),
        periodic_selector(|i| i == cred_top),
        periodic_selector(|i| i == rev_top),
        periodic_selector(|i| cred(i) || rev(i)),
        periodic_selector(|i| (cred(i) && i != cred_top) || (rev(i) && i != rev_top)),
        periodic_selector(|i| i == cred_top || i == rev_top),
        periodic_selector(|i| i == CRED_PATH_ROW || i == REV_PATH_ROW),
    ]
}

/// The permutation input of a trace row.
pub fn inputs<T>(row: &[T]) -> &[T; WIDTH] {
    let cols: &P2Cols<T> = row[..P2_WIDTH].borrow();
    &cols.inputs
}

/// The permutation output of a trace row.
pub fn outputs<T>(row: &[T]) -> &[T; WIDTH] {
    let cols: &P2Cols<T> = row[..P2_WIDTH].borrow();
    &cols.ending_full_rounds[HALF_FULL_ROUNDS - 1].post
}

#[derive(Clone)]
pub struct CredentialAir {
    p2: P2Air,
    constants: Constants,
    perm: Perm,
    v: Digest,
}

impl CredentialAir {
    pub fn new(v: Digest) -> Self {
        let constants = Constants::new(
            BABYBEAR_POSEIDON2_RC_16_EXTERNAL_INITIAL,
            BABYBEAR_POSEIDON2_RC_16_INTERNAL,
            BABYBEAR_POSEIDON2_RC_16_EXTERNAL_FINAL,
        );
        Self {
            p2: P2Air::new(constants.clone()),
            constants,
            perm: default_babybear_poseidon2_16(),
            v,
        }
    }

    /// Constraints of the credential part. Public values start with `rt_cred || rt_rev`.
    pub fn eval<AB: AirBuilder<F = F>>(&self, builder: &mut AB) {
        let mut p2_builder = SubAirBuilder::<AB, P2Air, AB::Var>::new(builder, 0..P2_WIDTH);
        self.p2.eval(&mut p2_builder);

        let main = builder.main();
        let (local, next) = (main.current_slice(), main.next_slice());
        let lp: &P2Cols<AB::Var> = local[..P2_WIDTH].borrow();
        let np: &P2Cols<AB::Var> = next[..P2_WIDTH].borrow();
        let out = lp.ending_full_rounds[HALF_FULL_ROUNDS - 1].post;
        let sel: [AB::Expr; NUM_PERIODIC] =
            core::array::from_fn(|k| builder.periodic_values()[k].into());
        let roots: [AB::Expr; 2 * DIGEST_LEN] =
            core::array::from_fn(|i| builder.public_values()[i].into());

        // H_key: capacity (tag_key, 0, ..., 0); then H_leaf absorbs upk with capacity
        // (tag_leaf, 0, ..., 0).
        let mut b = builder.when(sel[SEL_KEY].clone());
        b.assert_eq(lp.inputs[RATE], Domain::Key.tag());
        b.assert_eq(np.inputs[RATE], Domain::Leaf.tag());
        for i in RATE + 1..WIDTH {
            b.assert_zero(lp.inputs[i]);
            b.assert_zero(np.inputs[i]);
        }
        for (x, y) in np.inputs[..RATE].iter().zip(&out[..RATE]) {
            b.assert_eq(*x, *y);
        }

        // H_leaf absorbs m and r in overwrite mode: the capacity carries over.
        let mut b = builder.when(sel[SEL_ABSORB].clone());
        for (x, y) in np.inputs[RATE..].iter().zip(&out[RATE..]) {
            b.assert_eq(*x, *y);
        }

        // The next level hashes this output with the next sibling, ordered by the next bit.
        let mut b = builder.when(sel[SEL_CHAIN].clone());
        let v: [AB::Expr; DIGEST_LEN] = core::array::from_fn(|i| out[i].into());
        assert_ordered(&mut b, &np.inputs, &v, next[B], &next[SIB..B]);

        // The revocation path starts from V.
        let mut b = builder.when(sel[SEL_REV_START].clone());
        let v: [AB::Expr; DIGEST_LEN] = core::array::from_fn(|i| self.v[i].into());
        assert_ordered(&mut b, &lp.inputs, &v, local[B], &local[SIB..B]);

        let mut b = builder.when(sel[SEL_CRED_ROOT].clone());
        for i in 0..DIGEST_LEN {
            b.assert_eq(out[i], roots[i].clone());
        }
        let mut b = builder.when(sel[SEL_REV_ROOT].clone());
        for i in 0..DIGEST_LEN {
            b.assert_eq(out[i], roots[DIGEST_LEN + i].clone());
        }

        // Both paths read their bits from the same ctr.
        builder.when(sel[SEL_PATH].clone()).assert_bool(local[B]);
        builder
            .when(sel[SEL_ACC_INNER].clone())
            .assert_eq(local[ACC], next[ACC].into().double() + local[B].into());
        builder
            .when(sel[SEL_ACC_TOP].clone())
            .assert_eq(local[ACC], local[B]);
        builder
            .when(sel[SEL_ACC_BOTTOM].clone())
            .assert_eq(local[ACC], local[CTR]);
        builder.when_transition().assert_eq(next[CTR], local[CTR]);
    }

    /// A trace of `width` columns with the credential part filled in and the rest zero.
    pub fn generate_trace<A>(&self, w: &Witness<A>, width: usize) -> RowMajorMatrix<F> {
        self.generate_trace_with(w, width, &[])
    }

    /// Like `generate_trace`, with the permutations of `free` on rows `CRED_ROWS..`; the rows
    /// after them keep permutations of zero.
    pub fn generate_trace_with<A>(
        &self,
        w: &Witness<A>,
        width: usize,
        free: &[[F; WIDTH]],
    ) -> RowMajorMatrix<F> {
        assert!(free.len() <= HEIGHT - CRED_ROWS, "too many free rows");
        let mut inputs = self.permutation_inputs(w);
        inputs[CRED_ROWS..CRED_ROWS + free.len()].copy_from_slice(free);
        let p2 = generate_trace_rows::<
            F,
            LinearLayers,
            WIDTH,
            BABYBEAR_S_BOX_DEGREE,
            SBOX_REGISTERS,
            HALF_FULL_ROUNDS,
            PARTIAL_ROUNDS,
        >(inputs, &self.constants, 0);

        let mut trace = RowMajorMatrix::new(F::zero_vec(HEIGHT * width), width);
        for (i, (row, p2_row)) in trace
            .values
            .chunks_mut(width)
            .zip(p2.values.chunks(P2_WIDTH))
            .enumerate()
        {
            row[..P2_WIDTH].copy_from_slice(p2_row);
            row[CTR] = F::from_u32(w.ctr);
            let level = match i {
                CRED_PATH_ROW..REV_PATH_ROW => Some((i - CRED_PATH_ROW, &w.p_cred)),
                REV_PATH_ROW..CRED_ROWS => Some((i - REV_PATH_ROW, &w.p_rev)),
                _ => None,
            };
            if let Some((l, path)) = level {
                row[SIB..B].copy_from_slice(&path[l]);
                row[B] = F::from_u32((w.ctr >> l) & 1);
                row[ACC] = F::from_u32(w.ctr >> l);
            }
        }
        trace
    }

    /// Input of every row's permutation.
    fn permutation_inputs<A>(&self, w: &Witness<A>) -> Vec<[F; WIDTH]> {
        let mut inputs = vec![[F::ZERO; WIDTH]; HEIGHT];

        let mut state = [F::ZERO; WIDTH];
        state[..RATE].copy_from_slice(&w.usk);
        state[RATE] = Domain::Key.tag();
        inputs[KEY_ROW] = state;
        let upk = self.perm.permute(state);

        let mut state = [F::ZERO; WIDTH];
        state[..RATE].copy_from_slice(&upk[..RATE]);
        state[RATE] = Domain::Leaf.tag();
        for (row, block) in [(1, None), (M_ROW, Some(&w.m)), (LEAF_LAST_ROW, Some(&w.r))] {
            if let Some(block) = block {
                state[..RATE].copy_from_slice(block);
            }
            inputs[row] = state;
            state = self.perm.permute(state);
        }
        let leaf: Digest = state[..DIGEST_LEN].try_into().unwrap();

        self.path_inputs(
            &mut inputs[CRED_PATH_ROW..REV_PATH_ROW],
            leaf,
            w.ctr,
            &w.p_cred,
        );
        self.path_inputs(
            &mut inputs[REV_PATH_ROW..CRED_ROWS],
            self.v,
            w.ctr,
            &w.p_rev,
        );
        inputs
    }

    fn path_inputs(&self, rows: &mut [[F; WIDTH]], leaf: Digest, ctr: u32, path: &Path) {
        let mut node = leaf;
        for (l, row) in rows.iter_mut().enumerate() {
            let (left, right) = if (ctr >> l) & 1 == 0 {
                (node, path[l])
            } else {
                (path[l], node)
            };
            row[..DIGEST_LEN].copy_from_slice(&left);
            row[DIGEST_LEN..].copy_from_slice(&right);
            node = self.perm.permute(*row)[..DIGEST_LEN].try_into().unwrap();
        }
    }
}

/// `inputs = ord_b(v, s)`: `v || s` when `b = 0`, `s || v` when `b = 1`.
fn assert_ordered<AB: AirBuilder>(
    builder: &mut AB,
    inputs: &[AB::Var; WIDTH],
    v: &[AB::Expr; DIGEST_LEN],
    b: AB::Var,
    s: &[AB::Var],
) {
    for i in 0..DIGEST_LEN {
        let diff = s[i].into() - v[i].clone();
        builder.assert_eq(inputs[i], v[i].clone() + diff.clone() * b.into());
        builder.assert_eq(inputs[DIGEST_LEN + i], s[i].into() - diff * b.into());
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use p3_air::BaseAir;
    use rand::rngs::StdRng;
    use rand::{RngExt, SeedableRng};

    use super::*;
    use crate::attributes::ADULT;
    use crate::relations::testing::{Board, board, violated_rows, witness};
    use crate::scheme::revoke;

    /// The credential part alone. Public values are `rt_cred || rt_rev`.
    struct CredOnly {
        cred: CredentialAir,
        periodic: Vec<Vec<F>>,
    }

    impl BaseAir<F> for CredOnly {
        fn width(&self) -> usize {
            CRED_WIDTH
        }

        fn num_public_values(&self) -> usize {
            2 * DIGEST_LEN
        }

        fn num_periodic_columns(&self) -> usize {
            NUM_PERIODIC
        }

        fn periodic_columns(&self) -> Cow<'_, [Vec<F>]> {
            Cow::Borrowed(&self.periodic)
        }
    }

    impl<AB: AirBuilder<F = F>> Air<AB> for CredOnly {
        fn eval(&self, builder: &mut AB) {
            self.cred.eval(builder);
        }
    }

    fn cred_only(b: &Board) -> CredOnly {
        CredOnly {
            cred: CredentialAir::new(b.pp.v),
            periodic: periodic_columns(),
        }
    }

    /// `rt_cred || rt_rev` of the board.
    fn roots(b: &Board) -> Vec<F> {
        [b.pub_i.root(), b.pub_ra.root()].concat()
    }

    fn row(trace: &RowMajorMatrix<F>, i: usize) -> &[F] {
        &trace.values[i * CRED_WIDTH..(i + 1) * CRED_WIDTH]
    }

    fn row_mut(trace: &mut RowMajorMatrix<F>, i: usize) -> &mut [F] {
        &mut trace.values[i * CRED_WIDTH..(i + 1) * CRED_WIDTH]
    }

    /// `ord_b(v, s)` as the constraints define it, for any field element `b`.
    fn ordered(v: &[F], s: &[F], b: F) -> [F; WIDTH] {
        core::array::from_fn(|i| {
            let (v, s) = (v[i % DIGEST_LEN], s[i % DIGEST_LEN]);
            if i < DIGEST_LEN {
                v + (s - v) * b
            } else {
                s - (s - v) * b
            }
        })
    }

    /// Recomputes rows `from..` up to the top of their path: the permutation columns of each
    /// row from its input, and the next input from the output as the constraints require.
    fn rehash_from(air: &CredentialAir, trace: &mut RowMajorMatrix<F>, from: usize) {
        let end = if from < REV_PATH_ROW {
            REV_PATH_ROW
        } else {
            CRED_ROWS
        };
        for i in from..end {
            let input = *inputs(row(trace, i));
            let p2 = generate_trace_rows::<
                F,
                LinearLayers,
                WIDTH,
                BABYBEAR_S_BOX_DEGREE,
                SBOX_REGISTERS,
                HALF_FULL_ROUNDS,
                PARTIAL_ROUNDS,
            >(vec![input], &air.constants, 0);
            row_mut(trace, i)[..P2_WIDTH].copy_from_slice(&p2.values);
            if i + 1 == end {
                break;
            }
            let out = air.perm.permute(input);
            let next = row(trace, i + 1);
            let mut next_input = *inputs(next);
            match i {
                KEY_ROW => next_input[..RATE].copy_from_slice(&out[..RATE]),
                1 | M_ROW => next_input[RATE..].copy_from_slice(&out[RATE..]),
                _ => next_input = ordered(&out[..DIGEST_LEN], &next[SIB..B], next[B]),
            }
            row_mut(trace, i + 1)[..WIDTH].copy_from_slice(&next_input);
        }
    }

    /// `rt_cred || rt_rev` as `trace` computes them.
    fn tops(air: &CredentialAir, trace: &RowMajorMatrix<F>) -> Vec<F> {
        [REV_PATH_ROW - 1, CRED_ROWS - 1]
            .into_iter()
            .flat_map(|i| air.perm.permute(*inputs(row(trace, i)))[..DIGEST_LEN].to_vec())
            .collect()
    }

    /// Adds one to cell `cell` of the input of row `i`, recomputes everything above it and
    /// takes the roots from the trace. Returns the violated rows.
    fn tampered(i: usize, cell: usize) -> Vec<usize> {
        let b = board(&[ADULT]);
        let air = cred_only(&b);
        let mut trace = air.cred.generate_trace(&witness(&b, 0), CRED_WIDTH);
        row_mut(&mut trace, i)[cell] += F::ONE;
        rehash_from(&air.cred, &mut trace, i);
        violated_rows(&air, &trace, &tops(&air.cred, &trace))
    }

    /// The revoked credential of slot 0 with the revocation rows of the valid slot `other`.
    /// CTR stays 0 on every row.
    fn other_revocation_path(b: &Board, air: &CredOnly, other: u32) -> RowMajorMatrix<F> {
        let own = witness(b, 0);
        let mut trace = air.cred.generate_trace(&own, CRED_WIDTH);
        let mut w = own;
        w.ctr = other;
        w.p_rev = b.pub_ra.path(other);
        let borrowed = air.cred.generate_trace(&w, CRED_WIDTH);
        for i in REV_PATH_ROW..CRED_ROWS {
            row_mut(&mut trace, i)[..CTR].copy_from_slice(&row(&borrowed, i)[..CTR]);
        }
        trace
    }

    #[test]
    fn honest_trace_satisfies_the_constraints() {
        let b = board(&[ADULT]);
        let air = cred_only(&b);
        let trace = air.cred.generate_trace(&witness(&b, 0), CRED_WIDTH);
        assert_eq!(tops(&air.cred, &trace), roots(&b));
        assert!(violated_rows(&air, &trace, &roots(&b)).is_empty());
    }

    #[test]
    fn permutation_is_constrained() {
        // Another usk under the honest upk.
        let b = board(&[ADULT]);
        let air = cred_only(&b);
        let mut trace = air.cred.generate_trace(&witness(&b, 0), CRED_WIDTH);
        row_mut(&mut trace, KEY_ROW)[0] += F::ONE;
        assert_eq!(violated_rows(&air, &trace, &roots(&b)), [KEY_ROW]);
    }

    #[test]
    fn h_key_capacity_is_fixed() {
        assert_eq!(tampered(KEY_ROW, RATE), [KEY_ROW]);
        assert_eq!(tampered(KEY_ROW, WIDTH - 1), [KEY_ROW]);
    }

    #[test]
    fn h_leaf_capacity_is_fixed() {
        assert_eq!(tampered(1, RATE), [KEY_ROW]);
        assert_eq!(tampered(1, WIDTH - 1), [KEY_ROW]);
    }

    #[test]
    fn h_leaf_absorbs_upk() {
        assert_eq!(tampered(1, 0), [KEY_ROW]);
    }

    #[test]
    fn h_leaf_capacity_carries_over() {
        assert_eq!(tampered(M_ROW, RATE), [1]);
        assert_eq!(tampered(LEAF_LAST_ROW, WIDTH - 1), [M_ROW]);
    }

    #[test]
    fn each_level_hashes_the_output_below() {
        // The node half and the sibling half of an input, on both paths.
        for (i, cell) in [
            (CRED_PATH_ROW, 0),
            (CRED_PATH_ROW, DIGEST_LEN),
            (CRED_PATH_ROW + 7, 0),
            (REV_PATH_ROW + 7, DIGEST_LEN),
        ] {
            assert_eq!(tampered(i, cell), [i - 1]);
        }
    }

    #[test]
    fn issuance_path_ends_at_rt_cred() {
        // A leaf that is not on the board: the issued one with another r.
        let b = board(&[ADULT]);
        let air = cred_only(&b);
        let mut w = witness(&b, 0);
        w.r[0] += F::ONE;
        let trace = air.cred.generate_trace(&w, CRED_WIDTH);
        assert_eq!(violated_rows(&air, &trace, &roots(&b)), [REV_PATH_ROW - 1]);
    }

    #[test]
    fn revocation_path_ends_at_rt_rev() {
        // A revoked credential: its slot no longer holds V.
        let mut b = board(&[ADULT]);
        revoke(&b.pp, &mut b.pub_ra, b.users[0].2.ctr);
        let air = cred_only(&b);
        let trace = air.cred.generate_trace(&witness(&b, 0), CRED_WIDTH);
        assert_eq!(violated_rows(&air, &trace, &roots(&b)), [CRED_ROWS - 1]);
    }

    #[test]
    fn revocation_path_starts_from_v() {
        // A revoked user opens the leaf its slot really holds, Z0_rev, and reaches rt_rev.
        let mut b = board(&[ADULT]);
        revoke(&b.pp, &mut b.pub_ra, b.users[0].2.ctr);
        let air = cred_only(&b);
        let mut trace = air.cred.generate_trace(&witness(&b, 0), CRED_WIDTH);
        let first = row(&trace, REV_PATH_ROW);
        let start = ordered(&b.pp.z0_rev, &first[SIB..B], first[B]);
        row_mut(&mut trace, REV_PATH_ROW)[..WIDTH].copy_from_slice(&start);
        rehash_from(&air.cred, &mut trace, REV_PATH_ROW);
        assert_eq!(tops(&air.cred, &trace), roots(&b));
        assert_eq!(violated_rows(&air, &trace, &roots(&b)), [REV_PATH_ROW]);
    }

    #[test]
    fn direction_bits_are_boolean() {
        // ctr = 2 is slot 2 on the revocation path, but 2 * 1 at level 0 on the issuance
        // path, which keeps the siblings of slot 0.
        let b = board(&[ADULT]);
        let air = cred_only(&b);
        let mut w = witness(&b, 0);
        w.ctr = 2;
        w.p_rev = b.pub_ra.path(2);
        let mut trace = air.cred.generate_trace(&w, CRED_WIDTH);
        for l in 0..TREE_DEPTH {
            let bit = if l == 0 { F::TWO } else { F::ZERO };
            let cells = row_mut(&mut trace, CRED_PATH_ROW + l);
            cells[B] = bit;
            cells[ACC] = bit;
        }
        rehash_from(&air.cred, &mut trace, LEAF_LAST_ROW);
        let x = tops(&air.cred, &trace);
        assert_eq!(violated_rows(&air, &trace, &x), [CRED_PATH_ROW]);
    }

    #[test]
    fn both_paths_use_the_same_slot() {
        let mut b = board(&[ADULT]);
        revoke(&b.pp, &mut b.pub_ra, b.users[0].2.ctr);
        let air = cred_only(&b);
        let x = roots(&b);

        // ACC follows slot 2 but CTR is 0.
        let trace = other_revocation_path(&b, &air, 2);
        assert_eq!(violated_rows(&air, &trace, &x), [REV_PATH_ROW]);

        // CTR changes to 2 where the revocation path starts.
        let mut t = trace.clone();
        for i in REV_PATH_ROW..HEIGHT {
            row_mut(&mut t, i)[CTR] = F::TWO;
        }
        assert_eq!(violated_rows(&air, &t, &x), [REV_PATH_ROW - 1]);

        // ACC follows slot 0 while the bits follow the other slot, which differs from 0 in
        // bit 1 or in the top bit.
        for (other, level) in [(2, 1), (1 << (TREE_DEPTH - 1), TREE_DEPTH - 1)] {
            let mut t = other_revocation_path(&b, &air, other);
            for i in REV_PATH_ROW..CRED_ROWS {
                row_mut(&mut t, i)[ACC] = F::ZERO;
            }
            assert_eq!(violated_rows(&air, &t, &x), [REV_PATH_ROW + level]);
        }
    }

    #[test]
    fn layout() {
        assert_eq!(P2_WIDTH, 298);
        assert_eq!(CRED_WIDTH, 309);
        let sel = periodic_columns();
        assert_eq!(sel.len(), NUM_PERIODIC);
        let count = |k: usize| sel[k].iter().filter(|x| **x == F::ONE).count();
        assert_eq!(count(SEL_CHAIN), 1 + 2 * (TREE_DEPTH - 1));
        assert_eq!(count(SEL_PATH), 2 * TREE_DEPTH);
        assert_eq!(count(SEL_ACC_INNER), 2 * (TREE_DEPTH - 1));
    }

    #[test]
    fn p2_columns_compute_the_hasher_permutation() {
        let air = CredentialAir::new([F::ZERO; DIGEST_LEN]);
        let mut rng = StdRng::seed_from_u64(1);
        let inputs: Vec<[F; WIDTH]> = (0..4).map(|_| rng.random()).collect();
        let trace = generate_trace_rows::<
            F,
            LinearLayers,
            WIDTH,
            BABYBEAR_S_BOX_DEGREE,
            SBOX_REGISTERS,
            HALF_FULL_ROUNDS,
            PARTIAL_ROUNDS,
        >(inputs.clone(), &air.constants, 0);
        for (input, row) in inputs.iter().zip(trace.values.chunks(P2_WIDTH)) {
            let cols: &P2Cols<F> = row.borrow();
            assert_eq!(
                cols.ending_full_rounds[HALF_FULL_ROUNDS - 1].post,
                air.perm.permute(*input)
            );
        }
    }
}
