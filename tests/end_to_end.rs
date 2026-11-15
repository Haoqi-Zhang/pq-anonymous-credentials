//! Setup, issuance, revocation and showing through the public API.

use benchmark_of_manuscript::attributes::{
    ADULT_CUTOFF, CHILD_CUTOFF, ELDER_CUTOFF, SAMPLE_USERS, consent_table,
};
use benchmark_of_manuscript::merkle::verify;
use benchmark_of_manuscript::params::{Attributes, F};
use benchmark_of_manuscript::relations::{
    AgeRelation, BaselineRelation, ChildOrElderRelation, ConsentAgeRelation, MembershipRelation,
};
use benchmark_of_manuscript::scheme::{
    PubRa, cred_grant, cred_req_finish, cred_req_start, cred_show, cred_verify, gen_pol, issue,
    issuer_setup, ra_setup, revoke, setup, user_setup,
};
use benchmark_of_manuscript::set_tree::SetTree;
use p3_field::PrimeCharacteristicRing;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

fn random_attributes(rng: &mut StdRng) -> Attributes {
    core::array::from_fn(|_| rng.random::<F>())
}

#[test]
fn issue_then_revoke() {
    let mut rng = StdRng::seed_from_u64(7);
    let pp = setup();
    let mut pub_i = issuer_setup(&pp);
    let mut pub_ra = ra_setup(&pp);

    let users: Vec<_> = (0..3)
        .map(|_| {
            let (usk, upk) = user_setup(&pp, &mut rng);
            let m = random_attributes(&mut rng);
            let cred = issue(&pp, &mut pub_i, &upk, &m, &mut rng).expect("issuance failed");
            (usk, upk, m, cred)
        })
        .collect();

    for (k, (usk, upk, m, cred)) in users.iter().enumerate() {
        assert_eq!(cred.ctr, k as u32);
        assert_eq!(pp.hasher.h_key(usk), *upk);
        let leaf = pp.hasher.h_leaf(upk, m, &cred.r);
        assert!(verify(
            &pp.hasher,
            &pub_i.root(),
            cred.ctr,
            &leaf,
            &pub_i.path(cred.ctr)
        ));
        assert!(verify(
            &pp.hasher,
            &pub_ra.root(),
            cred.ctr,
            &pp.v,
            &pub_ra.path(cred.ctr)
        ));
    }
    assert_eq!(pub_i.num_issued(), 3);

    let revoked = users[1].3.ctr;
    revoke(&pp, &mut pub_ra, revoked);
    let rt_rev = pub_ra.root();
    assert!(!verify(
        &pp.hasher,
        &rt_rev,
        revoked,
        &pp.v,
        &pub_ra.path(revoked)
    ));
    assert!(verify(
        &pp.hasher,
        &rt_rev,
        revoked,
        &pp.z0_rev,
        &pub_ra.path(revoked)
    ));
    for ctr in [users[0].3.ctr, users[2].3.ctr] {
        assert!(verify(&pp.hasher, &rt_rev, ctr, &pp.v, &pub_ra.path(ctr)));
    }

    let fresh = 3;
    assert!(verify(
        &pp.hasher,
        &pub_i.root(),
        fresh,
        &pp.z0_cred,
        &pub_i.path(fresh)
    ));
}

#[test]
fn user_rejects_wrong_slot() {
    let mut rng = StdRng::seed_from_u64(8);
    let pp = setup();
    let mut pub_i = issuer_setup(&pp);
    let (_, upk) = user_setup(&pp, &mut rng);
    let m = random_attributes(&mut rng);

    let r = cred_req_start(&mut rng);
    let ctr = cred_grant(&pp, &mut pub_i, &upk, &m, &r).unwrap();
    assert!(cred_req_finish(&pp, &pub_i, &upk, &m, r, ctr).is_some());
    assert!(cred_req_finish(&pp, &pub_i, &upk, &m, r, ctr + 1).is_none());

    let mut other_m = m;
    other_m[0] += F::from_u32(1);
    assert!(cred_req_finish(&pp, &pub_i, &upk, &other_m, r, ctr).is_none());
}

#[test]
fn show_and_verify_baseline() {
    let mut rng = StdRng::seed_from_u64(12);
    let pp = setup();
    let mut pub_i = issuer_setup(&pp);
    let mut pub_ra = ra_setup(&pp);
    let users: Vec<_> = SAMPLE_USERS
        .iter()
        .map(|person| {
            let (usk, upk) = user_setup(&pp, &mut rng);
            let m = person.encode();
            let cred = issue(&pp, &mut pub_i, &upk, &m, &mut rng).unwrap();
            (usk, m, cred)
        })
        .collect();
    let (phi, ctx) = gen_pol(BaselineRelation::new(&pp), &mut rng);
    let show = |k: usize, pub_ra: &PubRa| {
        let (usk, m, cred) = &users[k];
        cred_show(&pp, &pub_i, pub_ra, &phi, &ctx, usk, m, cred, &())
    };

    // φ = true: every unrevoked credential can be shown.
    for k in 0..users.len() {
        let pi = show(k, &pub_ra).expect("φ = true");
        assert!(cred_verify(&pp, &pub_i, &pub_ra, &phi, &ctx, &pi));
    }

    let pi = show(0, &pub_ra).unwrap();
    let (_, other_ctx) = gen_pol(BaselineRelation::new(&pp), &mut rng);
    assert!(!cred_verify(&pp, &pub_i, &pub_ra, &phi, &other_ctx, &pi));

    revoke(&pp, &mut pub_ra, users[0].2.ctr);
    assert!(show(0, &pub_ra).is_none());
    assert!(!cred_verify(&pp, &pub_i, &pub_ra, &phi, &ctx, &pi));
}

#[test]
fn show_and_verify_age() {
    let mut rng = StdRng::seed_from_u64(9);
    let pp = setup();
    let mut pub_i = issuer_setup(&pp);
    let mut pub_ra = ra_setup(&pp);
    let users: Vec<_> = SAMPLE_USERS
        .iter()
        .map(|person| {
            let (usk, upk) = user_setup(&pp, &mut rng);
            let m = person.encode();
            let cred = issue(&pp, &mut pub_i, &upk, &m, &mut rng).unwrap();
            (usk, m, cred)
        })
        .collect();
    let (phi, ctx) = gen_pol(AgeRelation::new(&pp, ADULT_CUTOFF), &mut rng);
    let show = |k: usize, pub_ra: &PubRa| {
        let (usk, m, cred) = &users[k];
        cred_show(&pp, &pub_i, pub_ra, &phi, &ctx, usk, m, cred, &())
    };

    // SAMPLE_USERS: ADULT, JUST_ADULT, ALMOST_ADULT, MINOR, CHILD, ELDER.
    let pi = show(1, &pub_ra).expect("JUST_ADULT is adult");
    assert!(cred_verify(&pp, &pub_i, &pub_ra, &phi, &ctx, &pi));
    assert!(show(2, &pub_ra).is_none());
    assert!(show(3, &pub_ra).is_none());
    assert!(show(4, &pub_ra).is_none());

    let (_, other_ctx) = gen_pol(AgeRelation::new(&pp, ADULT_CUTOFF), &mut rng);
    assert!(!cred_verify(&pp, &pub_i, &pub_ra, &phi, &other_ctx, &pi));
    let other_phi = AgeRelation::new(&pp, ADULT_CUTOFF + 1);
    assert!(!cred_verify(&pp, &pub_i, &pub_ra, &other_phi, &ctx, &pi));

    // Revoking any credential changes rt_rev, so old presentations stop verifying.
    revoke(&pp, &mut pub_ra, users[0].2.ctr);
    assert!(show(0, &pub_ra).is_none());
    assert!(!cred_verify(&pp, &pub_i, &pub_ra, &phi, &ctx, &pi));
}

#[test]
fn show_and_verify_child_or_elder() {
    let mut rng = StdRng::seed_from_u64(10);
    let pp = setup();
    let mut pub_i = issuer_setup(&pp);
    let pub_ra = ra_setup(&pp);
    let users: Vec<_> = SAMPLE_USERS
        .iter()
        .map(|person| {
            let (usk, upk) = user_setup(&pp, &mut rng);
            let m = person.encode();
            let cred = issue(&pp, &mut pub_i, &upk, &m, &mut rng).unwrap();
            (usk, m, cred)
        })
        .collect();
    let phi = ChildOrElderRelation::new(&pp, CHILD_CUTOFF, ELDER_CUTOFF);
    let (phi, ctx) = gen_pol(phi, &mut rng);

    // SAMPLE_USERS: ADULT, JUST_ADULT, ALMOST_ADULT, MINOR, CHILD, ELDER.
    for (k, (usk, m, cred)) in users.iter().enumerate() {
        let pi = cred_show(&pp, &pub_i, &pub_ra, &phi, &ctx, usk, m, cred, &());
        assert_eq!(pi.is_some(), k >= 4, "user {k}");
        if let Some(pi) = pi {
            assert!(cred_verify(&pp, &pub_i, &pub_ra, &phi, &ctx, &pi));
        }
    }
}

#[test]
fn show_and_verify_consent_age() {
    let mut rng = StdRng::seed_from_u64(11);
    let pp = setup();
    let mut pub_i = issuer_setup(&pp);
    let pub_ra = ra_setup(&pp);
    let users: Vec<_> = SAMPLE_USERS
        .iter()
        .map(|person| {
            let (usk, upk) = user_setup(&pp, &mut rng);
            let m = person.encode();
            let cred = issue(&pp, &mut pub_i, &upk, &m, &mut rng).unwrap();
            (usk, m, cred)
        })
        .collect();
    let (phi, ctx) = gen_pol(ConsentAgeRelation::new(&pp, &consent_table()), &mut rng);

    // The same table with another cutoff in its last row, which neither user below selects.
    let mut other_table = consent_table();
    other_table.last_mut().unwrap().1 -= 1;
    let other_phi = ConsentAgeRelation::new(&pp, &other_table);

    // SAMPLE_USERS: ADULT (AU), JUST_ADULT (DE, 18), ALMOST_ADULT (FR, 17), MINOR (AU),
    // CHILD (SE, 9), ELDER (MX). Only the German and the French user reach their consent age.
    for (k, (usk, m, cred)) in users.iter().enumerate() {
        let pi = cred_show(&pp, &pub_i, &pub_ra, &phi, &ctx, usk, m, cred, &());
        assert_eq!(pi.is_some(), k == 1 || k == 2, "user {k}");
        if let Some(pi) = pi {
            assert!(cred_verify(&pp, &pub_i, &pub_ra, &phi, &ctx, &pi));
            assert!(!cred_verify(&pp, &pub_i, &pub_ra, &other_phi, &ctx, &pi));
        }
    }
}

#[test]
fn show_and_verify_membership() {
    let mut rng = StdRng::seed_from_u64(13);
    let pp = setup();
    let mut pub_i = issuer_setup(&pp);
    let pub_ra = ra_setup(&pp);
    let users: Vec<_> = SAMPLE_USERS
        .iter()
        .map(|person| {
            let (usk, upk) = user_setup(&pp, &mut rng);
            let m = person.encode();
            let cred = issue(&pp, &mut pub_i, &upk, &m, &mut rng).unwrap();
            (usk, m, cred, person.resident_city)
        })
        .collect();

    // The cities of ADULT, JUST_ADULT and ALMOST_ADULT.
    let cities: Vec<u32> = SAMPLE_USERS[..3].iter().map(|p| p.resident_city).collect();
    let tree = SetTree::new(&pp.hasher, &cities);
    let (phi, ctx) = gen_pol(MembershipRelation::new(&pp, tree.root()), &mut rng);
    let other_tree = SetTree::new(&pp.hasher, &cities[..2]);
    let other_phi = MembershipRelation::new(&pp, other_tree.root());

    // Users outside the set try ADULT's opening.
    let adult_opening = tree.open(cities[0]).unwrap();
    for (k, (usk, m, cred, city)) in users.iter().enumerate() {
        assert_eq!(tree.open(*city).is_some(), k < 3, "user {k}");
        let aux = tree.open(*city).unwrap_or(adult_opening.clone());
        let pi = cred_show(&pp, &pub_i, &pub_ra, &phi, &ctx, usk, m, cred, &aux);
        assert_eq!(pi.is_some(), k < 3, "user {k}");
        if let Some(pi) = pi {
            assert!(cred_verify(&pp, &pub_i, &pub_ra, &phi, &ctx, &pi));
            assert!(!cred_verify(&pp, &pub_i, &pub_ra, &other_phi, &ctx, &pi));
        }
    }
}
