//! AIR building blocks shared by the showing relations.

pub mod credential;
pub mod range;

use p3_field::PrimeCharacteristicRing;

use crate::params::F;

/// A periodic column with period `credential::HEIGHT` that is 1 on the rows where `on` holds.
pub fn periodic_selector(on: impl Fn(usize) -> bool) -> Vec<F> {
    (0..credential::HEIGHT)
        .map(|i| F::from_bool(on(i)))
        .collect()
}
