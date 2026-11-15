//! Attribute layout of a credential and sample users, following the attribute table of the
//! evaluation section.

use crate::params::{Attributes, F, NUM_ATTRS};

/// Position of each attribute in `m`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Attr {
    GivenName,
    FamilyName,
    Sex,
    BirthDate,
    BirthPlace,
    Nationality,
    ResidentCity,
    ResidentPostalCode,
}

const _: () = assert!(Attr::ResidentPostalCode as usize + 1 == NUM_ATTRS);

/// Plain attribute values; each one becomes a single field element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Person {
    /// Placeholder.
    pub given_name: u32,
    /// Placeholder.
    pub family_name: u32,
    /// ISO/IEC 5218: 0 not known, 1 male, 2 female, 9 not applicable.
    pub sex: u32,
    /// YYYYMMDD.
    pub birth_date: u32,
    /// ISO 3166-1 numeric country code.
    pub birth_place: u32,
    /// ISO 3166-1 numeric country code.
    pub nationality: u32,
    /// GeoNames ID.
    pub resident_city: u32,
    pub resident_postal_code: u32,
}

impl Person {
    /// Values in the order of `Attr`.
    pub fn values(&self) -> [u32; NUM_ATTRS] {
        let mut v = [0; NUM_ATTRS];
        v[Attr::GivenName as usize] = self.given_name;
        v[Attr::FamilyName as usize] = self.family_name;
        v[Attr::Sex as usize] = self.sex;
        v[Attr::BirthDate as usize] = self.birth_date;
        v[Attr::BirthPlace as usize] = self.birth_place;
        v[Attr::Nationality as usize] = self.nationality;
        v[Attr::ResidentCity as usize] = self.resident_city;
        v[Attr::ResidentPostalCode as usize] = self.resident_postal_code;
        v
    }

    pub fn encode(&self) -> Attributes {
        self.values().map(F::new)
    }
}

/// Latest birth date, in YYYYMMDD, that counts as adult: `birth_date <= ADULT_CUTOFF`.
pub const ADULT_CUTOFF: u32 = 20081109;

/// Earliest birth date that counts as a child, under 12 on 2026-11-09:
/// `birth_date >= CHILD_CUTOFF`.
pub const CHILD_CUTOFF: u32 = 20141110;

/// Latest birth date that counts as an elder, 65 or over on 2026-11-09:
/// `birth_date <= ELDER_CUTOFF`.
pub const ELDER_CUTOFF: u32 = 19611109;

/// Latest birth date for each digital consent age τ on 2026-11-09: `birth_date <= d_τ`.
pub const CONSENT_CUTOFFS: [(u32, u32); 4] = [
    (13, 20131109),
    (14, 20121109),
    (15, 20111109),
    (16, 20101109),
];

/// GDPR Art. 8 digital consent age of each EU member state, by ISO 3166-1 numeric code
/// (national laws as summarised by privacydesign.ch/kb/ages, 2026-11).
pub const CONSENT_AGES: [(u32, u32); 27] = [
    (40, 14),  // Austria
    (56, 13),  // Belgium
    (100, 14), // Bulgaria
    (191, 16), // Croatia
    (196, 14), // Cyprus
    (203, 15), // Czechia
    (208, 13), // Denmark
    (233, 13), // Estonia
    (246, 13), // Finland
    (250, 15), // France
    (276, 16), // Germany
    (300, 15), // Greece
    (348, 16), // Hungary
    (372, 16), // Ireland
    (380, 14), // Italy
    (428, 13), // Latvia
    (440, 14), // Lithuania
    (442, 16), // Luxembourg
    (470, 16), // Malta
    (528, 16), // Netherlands
    (616, 16), // Poland
    (620, 13), // Portugal
    (642, 16), // Romania
    (703, 16), // Slovakia
    (705, 15), // Slovenia
    (724, 14), // Spain
    (752, 13), // Sweden
];

/// `(country, latest birth date)` for every member state.
pub fn consent_table() -> Vec<(u32, u32)> {
    CONSENT_AGES
        .iter()
        .map(|&(country, age)| {
            let &(_, cutoff) = CONSENT_CUTOFFS.iter().find(|(a, _)| *a == age).unwrap();
            (country, cutoff)
        })
        .collect()
}

/// Born well before the cutoff.
pub const ADULT: Person = Person {
    given_name: 255808012,
    family_name: 686087736,
    sex: 2,
    birth_date: 19900517,
    birth_place: 156,
    nationality: 36,
    resident_city: 2174003,
    resident_postal_code: 4000,
};

/// Born on the cutoff.
pub const JUST_ADULT: Person = Person {
    given_name: 1079144365,
    family_name: 1099130909,
    sex: 1,
    birth_date: 20081109,
    birth_place: 276,
    nationality: 276,
    resident_city: 2950159,
    resident_postal_code: 10115,
};

/// Born the day after the cutoff.
pub const ALMOST_ADULT: Person = Person {
    given_name: 1389847499,
    family_name: 1846837192,
    sex: 2,
    birth_date: 20081110,
    birth_place: 250,
    nationality: 250,
    resident_city: 2988507,
    resident_postal_code: 75001,
};

/// Born well after the cutoff.
pub const MINOR: Person = Person {
    given_name: 220410946,
    family_name: 1898632805,
    sex: 1,
    birth_date: 20120301,
    birth_place: 36,
    nationality: 36,
    resident_city: 2147714,
    resident_postal_code: 2000,
};

/// Under 12 on 2026-11-09; the other values are random.
pub const CHILD: Person = Person {
    given_name: 232643717,
    family_name: 1990811993,
    sex: 9,
    birth_date: 20161121,
    birth_place: 76,
    nationality: 752,
    resident_city: 6410343,
    resident_postal_code: 54226,
};

/// Over 65 on 2026-11-09; the other values are random.
pub const ELDER: Person = Person {
    given_name: 1343730542,
    family_name: 1942076141,
    sex: 1,
    birth_date: 19521120,
    birth_place: 356,
    nationality: 484,
    resident_city: 4004402,
    resident_postal_code: 37265,
};

pub const SAMPLE_USERS: [Person; 6] = [ADULT, JUST_ADULT, ALMOST_ADULT, MINOR, CHILD, ELDER];

#[cfg(test)]
mod tests {
    use p3_field::PrimeField32;

    use super::*;

    #[test]
    fn values_are_below_the_modulus() {
        for user in SAMPLE_USERS {
            for (value, element) in user.values().iter().zip(user.encode()) {
                assert!(*value < F::ORDER_U32);
                assert_eq!(element.as_canonical_u32(), *value);
            }
        }
    }

    #[test]
    fn birth_dates_are_well_formed() {
        for user in SAMPLE_USERS {
            let (month, day) = (user.birth_date / 100 % 100, user.birth_date % 100);
            assert!((1..=12).contains(&month) && (1..=31).contains(&day));
        }
    }

    #[test]
    fn users_straddle_the_cutoff() {
        let is_adult = SAMPLE_USERS.map(|u| u.birth_date <= ADULT_CUTOFF);
        assert_eq!(is_adult, [true, true, false, false, false, true]);
    }

    #[test]
    fn consent_table_covers_each_state_once() {
        let table = consent_table();
        let mut countries: Vec<u32> = table.iter().map(|&(c, _)| c).collect();
        countries.sort();
        countries.dedup();
        assert_eq!(countries.len(), 27);
        let per_age = CONSENT_CUTOFFS.map(|(_, d)| table.iter().filter(|&&(_, t)| t == d).count());
        assert_eq!(per_age, [7, 6, 4, 10]);
    }

    #[test]
    fn child_and_elder_ages() {
        const { assert!(CHILD.birth_date >= CHILD_CUTOFF && ELDER.birth_date <= ELDER_CUTOFF) };
        let either =
            SAMPLE_USERS.map(|u| u.birth_date >= CHILD_CUTOFF || u.birth_date <= ELDER_CUTOFF);
        assert_eq!(either, [false, false, false, false, true, true]);
    }
}
