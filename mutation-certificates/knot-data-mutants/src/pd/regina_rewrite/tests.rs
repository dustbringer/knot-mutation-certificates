use super::diagram::{validate, SignatureOptions};
use super::link::{Link, Moves};
use super::moves::{MoveFamily, MoveGenerator};
use super::regina::regina_signature;
use super::Rewrite;
use crate::test_support::jones;
use knot_data::pd::PD;
use std::collections::BTreeSet;

fn finish(search: &mut Rewrite, budget: u64) {
    for _ in 0..100_000 {
        if search.advance(budget).unwrap().exhausted {
            return;
        }
    }
    panic!("search failed to finish");
}

fn trefoil() -> PD {
    vec![[1, 5, 2, 4], [3, 1, 4, 6], [5, 3, 6, 2]].into()
}

fn options() -> SignatureOptions {
    SignatureOptions::default()
}

#[test]
fn canonical_signature_decoder_round_trips_and_rejects_bad_payloads() {
    for pd in [PD::new(), vec![[1, 1, 2, 2]].into(), trefoil()] {
        for reflection_equivalent in [false, true] {
            let options = SignatureOptions {
                reflection_equivalent,
            };
            let key = regina_signature(&pd, options).unwrap();
            let link = Link::from_signature(&key).unwrap();
            assert_eq!(regina_signature(&link.pd(), options).unwrap(), key);
        }
    }
    for bytes in [vec![], vec![0, 0], vec![3], vec![0x80], vec![1, 0xff]] {
        assert!(Link::from_signature(&bytes).is_err());
    }
}

#[test]
fn original_move_families_agree_with_existing_moves_and_preserve_jones() {
    for input in [PD::new(), vec![[1, 1, 2, 2]].into(), trefoil()] {
        let key = regina_signature(&input, options()).unwrap();
        let link = Link::from_signature(&key).unwrap();
        let pd = link.pd();
        let moves = Moves::new(link);
        let existing = MoveGenerator::new(&pd).unwrap();
        let polynomial = jones(&pd);
        for family in 0..5 {
            let mut actual = BTreeSet::new();
            for cursor in 0..moves.len(family) {
                if let Some(candidate) = moves.candidate(family, cursor) {
                    let pd = candidate.pd();
                    validate(&pd).unwrap();
                    assert_eq!(
                        jones(&pd),
                        polynomial,
                        "family {family} cursor {cursor}: {pd:?}"
                    );
                    actual.insert(regina_signature(&pd, options()).unwrap());
                }
            }
            let expected: BTreeSet<_> = if family == 4 {
                pd.possible_r2_moves()
                    .unwrap()
                    .into_iter()
                    .flat_map(|placement| pd.r2_unchecked(placement).unwrap())
                    .map(|p| regina_signature(&p, options()).unwrap())
                    .collect()
            } else {
                let family = MoveFamily::ALL[family];
                (0..existing.len(family))
                    .filter_map(|i| existing.candidate(family, i).unwrap())
                    .map(|p| regina_signature(&p, options()).unwrap())
                    .collect()
            };
            assert_eq!(actual, expected, "family {family}, PD {pd:?}");
        }
    }
}

#[test]
fn original_search_reaches_the_same_bounded_small_diagrams_as_independent_traversal() {
    let mut visited = BTreeSet::new();
    let mut queue = std::collections::VecDeque::from([PD::new()]);
    visited.insert(regina_signature(&PD::new(), options()).unwrap());
    while let Some(pd) = queue.pop_front() {
        let moves = MoveGenerator::new(&pd).unwrap();
        for family in MoveFamily::ALL {
            if pd.len() + family.added_crossings() > 3 {
                continue;
            }
            for i in 0..moves.len(family) {
                if let Some(candidate) = moves.candidate(family, i).unwrap() {
                    if visited.insert(regina_signature(&candidate, options()).unwrap()) {
                        queue.push_back(candidate);
                    }
                }
            }
        }
    }
    let mut search = Rewrite::in_memory(&PD::new(), 3, false).unwrap();
    finish(&mut search, 100_000);
    assert_eq!(
        search
            .raw_keys()
            .map(<[u8]>::to_vec)
            .collect::<BTreeSet<_>>(),
        visited
    );
}

#[test]
fn nontrivial_r3_moves_match_existing_pd_rewrites() {
    let base = Link::from_signature(&regina_signature(&trefoil(), options()).unwrap()).unwrap();
    let moves = Moves::new(base);
    let mut changed = 0;
    for i in 0..moves.len(4) {
        let Some(candidate) = moves.candidate(4, i) else {
            continue;
        };
        let candidate =
            Link::from_signature(&regina_signature(&candidate.pd(), options()).unwrap()).unwrap();
        let pd = candidate.pd();
        let r3 = Moves::new(candidate);
        let actual: BTreeSet<_> = (0..r3.len(2))
            .filter_map(|j| r3.candidate(2, j))
            .map(|p| {
                assert_eq!(jones(&p.pd()), jones(&pd));
                let key = regina_signature(&p.pd(), options()).unwrap();
                if key != regina_signature(&pd, options()).unwrap() {
                    changed += 1;
                }
                key
            })
            .collect();
        let expected: BTreeSet<_> = pd
            .possible_r3_moves()
            .unwrap()
            .into_iter()
            .map(|triangle| regina_signature(&pd.r3(triangle).unwrap(), options()).unwrap())
            .collect();
        assert_eq!(actual, expected);
    }
    assert!(changed > 0);
}

#[test]
fn decoder_handles_the_regina_large_size_prefix() {
    let pd: PD = (0..128)
        .map(|c| [c + 1, (c + 1) % 128 + 1, 129 + c, 129 + c])
        .collect();
    let key = regina_signature(&pd, options()).unwrap();
    assert_eq!(&key[..2], &[0x88, 0x80]);
    assert_eq!(
        regina_signature(&Link::from_signature(&key).unwrap().pd(), options()).unwrap(),
        key
    );
}

#[test]
fn small_work_windows_preserve_discovery_order_across_height_increases() {
    let seed = trefoil();
    let mut entire = Rewrite::in_memory(&seed, 0, false).unwrap();
    let mut chunked = Rewrite::in_memory(&seed, 0, true).unwrap();
    for height in 0..=3 {
        entire.increase_height(height).unwrap();
        chunked.increase_height(height).unwrap();
        finish(&mut entire, 100_000);
        finish(&mut chunked, 7);
        assert!(entire.raw_keys().eq(chunked.raw_keys()));
        assert_eq!(entire.statistics().steps, chunked.statistics().steps);
        assert_eq!(
            serde_json::to_string(entire.seen_knots()).unwrap(),
            serde_json::to_string(chunked.seen_knots()).unwrap()
        );
    }
    assert!(chunked.increase_height(2).is_err());
}

#[test]
fn raising_height_during_expansion_preserves_pending_work() {
    let seed = trefoil();
    let mut direct = Rewrite::in_memory(&seed, 2, false).unwrap();
    finish(&mut direct, 100_000);

    let mut partial = Rewrite::in_memory(&seed, 1, false).unwrap();
    assert!(!partial.advance(15).unwrap().exhausted);
    partial.increase_height(2).unwrap();
    finish(&mut partial, 7);
    assert!(direct.raw_keys().eq(partial.raw_keys()));
}

#[test]
fn pending_output_replays_until_acknowledged() {
    let seed: PD = vec![[1, 1, 2, 2]].into();
    let mut search = Rewrite::in_memory(&seed, 0, false).unwrap();
    let page = search.peek_knots(10, 1000).unwrap();
    assert!(page.progress.exhausted);
    assert_eq!(page.items.len(), 1);
    assert!(page.items[0].pd.is_empty());
    let repeated = search.peek_knots(1, 0).unwrap();
    assert_eq!(page.items[0].signature, repeated.items[0].signature);
    search.acknowledge_knots(page.items[0].id).unwrap();
    assert!(search.peek_knots(1, 0).unwrap().items.is_empty());
    assert!(search.acknowledge_knots(page.items[0].id).is_err());
}

#[test]
fn mirror_distinction_keeps_both_unknot_curls() {
    let mut search = Rewrite::in_memory(&PD::new(), 1, false).unwrap();
    finish(&mut search, 1000);
    assert_eq!(search.statistics().diagrams, 3);
    assert_eq!(search.statistics().reduced, 1);
}
