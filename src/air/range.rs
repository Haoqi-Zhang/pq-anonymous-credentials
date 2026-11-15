//! Range check `value < 2^BITS` over `BITS` consecutive rows, one bit per row, most significant
//! bit first. Uses two columns: the bit and the running prefix.

use p3_air::AirBuilder;
use p3_field::PrimeCharacteristicRing;
use p3_matrix::dense::RowMajorMatrix;

use super::periodic_selector;
use crate::params::F;

pub const BITS: usize = 25;

/// Periodic columns of one check: its first row, the rows with a successor in the check, every
/// row, and its last row.
pub const NUM_PERIODIC: usize = 4;

pub fn periodic_columns(start: usize) -> [Vec<F>; NUM_PERIODIC] {
    let last = start + BITS - 1;
    [
        periodic_selector(|i| i == start),
        periodic_selector(|i| (start..last).contains(&i)),
        periodic_selector(|i| (start..=last).contains(&i)),
        periodic_selector(|i| i == last),
    ]
}

/// Constraints of the check whose selectors are periodic columns `sel..sel + NUM_PERIODIC`;
/// the last prefix must equal `target`.
pub fn eval<AB: AirBuilder>(
    builder: &mut AB,
    sel: usize,
    local: &[AB::Var],
    next: &[AB::Var],
    (bit, acc): (usize, usize),
    target: AB::Expr,
) {
    let [first, inner, all, last]: [AB::Expr; NUM_PERIODIC] =
        core::array::from_fn(|k| builder.periodic_values()[sel + k].into());
    builder.when(all).assert_bool(local[bit]);
    builder.when(first).assert_eq(local[acc], local[bit]);
    builder
        .when(inner)
        .assert_eq(next[acc], local[acc].into().double() + next[bit].into());
    builder.when(last).assert_eq(local[acc], target);
}

/// Writes the bits of `value` and the prefixes into rows `start..start + BITS`.
pub fn fill(trace: &mut RowMajorMatrix<F>, start: usize, (bit, acc): (usize, usize), value: u32) {
    assert!(value < 1 << BITS, "value out of range");
    let width = trace.width;
    for k in 0..BITS {
        let row = &mut trace.values[(start + k) * width..(start + k + 1) * width];
        let shift = BITS - 1 - k;
        row[bit] = F::from_u32((value >> shift) & 1);
        row[acc] = F::from_u32(value >> shift);
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use p3_air::{Air, BaseAir, WindowAccess};

    use super::*;
    use crate::air::credential::HEIGHT;
    use crate::relations::testing::violated_rows;

    const START: usize = 5;
    const LAST: usize = START + BITS - 1;
    const VALUE: u32 = 20081109;

    /// One check on columns `(bit, acc) = (0, 1)` whose target is the public value.
    struct RangeOnly(Vec<Vec<F>>);

    impl BaseAir<F> for RangeOnly {
        fn width(&self) -> usize {
            2
        }

        fn num_public_values(&self) -> usize {
            1
        }

        fn num_periodic_columns(&self) -> usize {
            NUM_PERIODIC
        }

        fn periodic_columns(&self) -> Cow<'_, [Vec<F>]> {
            Cow::Borrowed(&self.0)
        }
    }

    impl<AB: AirBuilder<F = F>> Air<AB> for RangeOnly {
        fn eval(&self, builder: &mut AB) {
            let main = builder.main();
            let target: AB::Expr = builder.public_values()[0].into();
            eval(
                builder,
                0,
                main.current_slice(),
                main.next_slice(),
                (0, 1),
                target,
            );
        }
    }

    fn honest() -> RowMajorMatrix<F> {
        let mut trace = RowMajorMatrix::new(F::zero_vec(HEIGHT * 2), 2);
        fill(&mut trace, START, (0, 1), VALUE);
        trace
    }

    /// Recomputes the prefixes after row `from` from the bits and returns the last one.
    fn recompute(trace: &mut RowMajorMatrix<F>, from: usize) -> F {
        for k in from..LAST {
            let (acc, next_bit) = (trace.values[2 * k + 1], trace.values[2 * k + 2]);
            trace.values[2 * k + 3] = acc.double() + next_bit;
        }
        trace.values[2 * LAST + 1]
    }

    fn rows(trace: &RowMajorMatrix<F>, target: F) -> Vec<usize> {
        violated_rows(
            &RangeOnly(periodic_columns(START).to_vec()),
            trace,
            &[target],
        )
    }

    #[test]
    fn honest_trace_satisfies_the_constraints() {
        assert!(rows(&honest(), F::from_u32(VALUE)).is_empty());
    }

    #[test]
    fn last_prefix_is_the_target() {
        assert_eq!(rows(&honest(), F::from_u32(VALUE + 1)), [LAST]);
    }

    #[test]
    fn bits_are_boolean() {
        // A first bit of 2 reaches 2^BITS.
        let mut trace = RowMajorMatrix::new(F::zero_vec(HEIGHT * 2), 2);
        trace.values[2 * START] = F::TWO;
        trace.values[2 * START + 1] = F::TWO;
        let target = recompute(&mut trace, START);
        assert_eq!(target, F::from_u32(1 << BITS));
        assert_eq!(rows(&trace, target), [START]);

        // A bit of 2 on each later row, with the prefixes following it.
        for row in START + 1..=LAST {
            let mut trace = honest();
            trace.values[2 * row] = F::TWO;
            trace.values[2 * row + 1] = trace.values[2 * row - 1].double() + F::TWO;
            let target = recompute(&mut trace, row);
            assert_eq!(rows(&trace, target), [row]);
        }
    }

    #[test]
    fn first_prefix_is_the_first_bit() {
        let mut trace = honest();
        trace.values[2 * START + 1] += F::ONE;
        let target = recompute(&mut trace, START);
        assert_eq!(rows(&trace, target), [START]);
    }

    #[test]
    fn prefixes_follow_the_bits() {
        // The prefix jumps on each row after the first.
        for jump in START + 1..=LAST {
            let mut trace = honest();
            trace.values[2 * jump + 1] += F::ONE;
            let target = recompute(&mut trace, jump);
            assert_eq!(rows(&trace, target), [jump - 1]);
        }
    }
}
