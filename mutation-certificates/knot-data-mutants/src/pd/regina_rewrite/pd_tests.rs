use super::diagram::{signature, validate, PdSignature, SignatureOptions};
use super::moves::{remove_r1, remove_r2, simplify, MoveFamily, MoveGenerator};
use super::Error;
use crate::test_support::jones;
use knot_data::pd::{mirror, writhe, PD};
use std::collections::BTreeSet;

fn trefoil() -> PD {
    vec![[1, 5, 2, 4], [3, 1, 4, 6], [5, 3, 6, 2]].into()
}

fn key(pd: &PD) -> PdSignature {
    signature(pd, SignatureOptions::default()).unwrap()
}

#[test]
fn signature_is_stable_under_diagram_symmetries_and_distinguishes_mirrors() {
    let pd = trefoil();
    let expected = key(&pd);
    let mut relabelled: PD = pd
        .iter()
        .rev()
        .enumerate()
        .map(|(i, c)| {
            let mut c = c.map(|e| i32::MAX - 31 * e);
            if i % 2 == 0 {
                c.rotate_left(2);
            }
            c
        })
        .collect();
    assert_eq!(key(&relabelled), expected);
    // Spatial half-turn: reverse the cyclic order and interchange over/under.
    for c in &mut relabelled {
        *c = [c[1], c[0], c[3], c[2]];
    }
    assert_eq!(key(&relabelled), expected);
    assert_ne!(key(&mirror(&pd)), expected);
    let options = SignatureOptions {
        reflection_equivalent: true,
    };
    assert_eq!(
        signature(&pd, options).unwrap(),
        signature(&mirror(&pd), options).unwrap()
    );
    assert_eq!(&expected.as_bytes()[..4], &[b'P', b'D', 1, 0]);
    assert_eq!(expected.to_string().len(), 2 * expected.as_bytes().len());
}

#[test]
fn validation_rejects_bad_multiplicities_components_and_positive_genus() {
    assert!(validate(&PD::new()).is_ok());
    assert!(matches!(
        validate(&vec![[1, 2, 3, 4]].into()),
        Err(Error::Reidemeister(_))
    ));
    assert!(matches!(
        validate(&vec![[1, 2, 1, 2]].into()),
        Err(Error::Components)
    ));
    assert!(matches!(
        validate(&vec![[1, 1, 2, 2], [3, 3, 4, 4]].into()),
        Err(Error::Components)
    ));
    let nonplanar: PD = vec![[1, 4, 2, 3], [2, 1, 3, 4]].into();
    assert!(matches!(validate(&nonplanar), Err(Error::NonPlanar { .. })));
}

#[test]
fn all_move_families_preserve_components_planarity_and_jones() {
    for seed in [PD::new(), vec![[1, 1, 2, 2]].into(), trefoil()] {
        let generator = MoveGenerator::new(&seed).unwrap();
        let polynomial = jones(&seed);
        for family in MoveFamily::ALL {
            for cursor in 0..generator.len(family) {
                if let Some(moved) = generator.candidate(family, cursor).unwrap() {
                    validate(&moved)
                        .unwrap_or_else(|e| panic!("{family:?} {cursor}: {moved:?}: {e}"));
                    assert_eq!(jones(&moved), polynomial, "{family:?} {cursor}: {moved:?}");
                    if family == MoveFamily::AddR1 {
                        assert_eq!(key(&remove_r1(&moved, seed.len()).unwrap()), key(&seed));
                    } else if family == MoveFamily::AddR2 {
                        assert_eq!(
                            key(&remove_r2(&moved, seed.len(), seed.len() + 1).unwrap()),
                            key(&seed)
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn r1_has_all_four_side_and_sign_variants() {
    let pd = trefoil();
    let generator = MoveGenerator::new(&pd).unwrap();
    assert_eq!(generator.len(MoveFamily::AddR1), pd.len() as u64 * 8);
    let variants: Vec<_> = (0..4)
        .map(|i| generator.candidate(MoveFamily::AddR1, i).unwrap().unwrap())
        .collect();
    let signs: BTreeSet<_> = variants.iter().map(|p| writhe(p) - writhe(&pd)).collect();
    assert_eq!(signs, [-1, 1].into());
    // Distinct raw cyclic orders cover the two sides even in symmetric knots.
    let orders: BTreeSet<_> = variants
        .iter()
        .map(|p| p.last().unwrap().to_owned())
        .collect();
    assert_eq!(orders.len(), 4);
}

#[test]
fn face_specific_r2_covers_the_existing_enumerator() {
    let pd = trefoil();
    let generator = MoveGenerator::new(&pd).unwrap();
    let actual: BTreeSet<_> = (0..generator.len(MoveFamily::AddR2))
        .filter_map(|i| generator.candidate(MoveFamily::AddR2, i).unwrap())
        .map(|p| key(&p))
        .collect();
    for placement in pd.possible_r2_moves().unwrap() {
        for moved in pd.r2_unchecked(placement).unwrap() {
            assert!(actual.contains(&key(&moved)));
        }
    }
}

#[test]
fn nontrivial_r3_moves_agree_with_the_existing_enumerator() {
    let seed = trefoil();
    let generator = MoveGenerator::new(&seed).unwrap();
    let polynomial = jones(&seed);
    let mut changed = 0;
    for i in 0..generator.len(MoveFamily::AddR2) {
        let Some(pd) = generator.candidate(MoveFamily::AddR2, i).unwrap() else {
            continue;
        };
        let moves = MoveGenerator::new(&pd).unwrap();
        let actual: BTreeSet<_> = (0..moves.len(MoveFamily::R3))
            .filter_map(|j| moves.candidate(MoveFamily::R3, j).unwrap())
            .map(|p| {
                validate(&p).unwrap();
                assert_eq!(jones(&p), polynomial);
                if key(&p) != key(&pd) {
                    changed += 1;
                }
                key(&p)
            })
            .collect();
        let expected: BTreeSet<_> = pd
            .possible_r3_moves()
            .unwrap()
            .into_iter()
            .map(|triangle| key(&pd.r3(triangle).unwrap()))
            .collect();
        assert_eq!(actual, expected);
    }
    assert!(changed > 0);
}

#[test]
fn reductions_reject_invalid_sites_and_simplify_to_a_fixed_point() {
    let pd = trefoil();
    assert!(remove_r1(&pd, 0).is_err());
    assert!(remove_r1(&PD::new(), 0).is_err());
    assert!(remove_r2(&pd, 0, 1).is_err());
    assert!(remove_r2(&pd, 0, 0).is_err());
    assert!(remove_r2(&pd, 0, 99).is_err());
    for seed in [PD::new(), pd] {
        let r1 = MoveGenerator::new(&seed)
            .unwrap()
            .candidate(MoveFamily::AddR1, 0)
            .unwrap()
            .unwrap();
        let r2 = MoveGenerator::new(&r1)
            .unwrap()
            .candidate(MoveFamily::AddR2, 0)
            .unwrap()
            .unwrap();
        let reduced = simplify(&r2).unwrap();
        assert_eq!(key(&reduced), key(&seed));
        let generator = MoveGenerator::new(&reduced).unwrap();
        for family in [MoveFamily::RemoveR1, MoveFamily::RemoveR2] {
            assert!((0..generator.len(family))
                .all(|i| generator.candidate(family, i).unwrap().is_none()));
        }
        assert_eq!(simplify(&reduced).unwrap(), reduced);
    }
}
