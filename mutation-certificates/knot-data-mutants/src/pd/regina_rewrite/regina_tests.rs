use super::super::diagram::signature;
use super::super::Error;
use super::*;
use knot_data::pd::mirror;
use std::collections::BTreeMap;

/// Build an oriented PD from the signed crossings and over/under visit lists
/// used by Regina's ExampleLink::fromData fixtures. A positive visit is over.
fn from_visits(signs: &[i32], visits: &[i32]) -> PD {
    let mut pd = vec![[0; 4]; signs.len()];
    for (position, &visit) in visits.iter().enumerate() {
        let crossing = visit.unsigned_abs() as usize - 1;
        let incoming = if position == 0 {
            visits.len()
        } else {
            position
        } as i32;
        let outgoing = position as i32 + 1;
        if visit < 0 {
            pd[crossing][0] = incoming;
            pd[crossing][2] = outgoing;
        } else if signs[crossing] > 0 {
            pd[crossing][1] = outgoing;
            pd[crossing][3] = incoming;
        } else {
            pd[crossing][1] = incoming;
            pd[crossing][3] = outgoing;
        }
    }
    pd.into()
}

fn trefoil() -> PD {
    from_visits(&[1, 1, 1], &[1, -2, 3, -1, 2, -3])
}

fn figure_eight() -> PD {
    from_visits(&[1, 1, -1, -1], &[-1, 2, -3, 4, -2, 1, -4, 3])
}

#[test]
fn regina_source_fixtures_have_the_expected_binary_bytes() {
    let options = SignatureOptions::default();
    assert_eq!(regina_signature(&PD::new(), options).unwrap(), vec![0]);
    assert_eq!(
        regina_signature(&vec![[1, 1, 2, 2]].into(), options).unwrap(),
        vec![0x01, 0x0d]
    );
    assert_eq!(
        regina_signature(&vec![[1, 2, 2, 1]].into(), options).unwrap(),
        vec![0x01, 0x05]
    );

    // Derived from ExampleLink::{trefoilRight,trefoilLeft,figureEight}, the
    // documented triple order, and LinkSigBinary's LSB-first fields. These
    // constants are independent of this encoder's own traversal/bit writer.
    assert_eq!(
        regina_signature(&trefoil(), options).unwrap(),
        vec![0x03, 0x47, 0x4f, 0x02]
    );
    assert_eq!(
        regina_signature(&mirror(&trefoil()), options).unwrap(),
        vec![0x03, 0x47, 0x41, 0x02]
    );
    assert_eq!(
        regina_signature(&figure_eight(), options).unwrap(),
        vec![0x04, 0x0f, 0x35, 0xc1, 0x04]
    );
}

#[test]
fn regina_canonicalization_uses_the_requested_mirror_policy_and_diagram_symmetries() {
    for pd in [trefoil(), figure_eight()] {
        for reflection_equivalent in [false, true] {
            let options = SignatureOptions {
                reflection_equivalent,
            };
            let expected = regina_signature(&pd, options).unwrap();
            let rearranged = pd
                .iter()
                .rev()
                .enumerate()
                .map(|(i, c)| {
                    let mut c = c.map(|e| i32::MIN + e * 31);
                    if i % 2 == 0 {
                        c.rotate_left(2);
                    }
                    c
                })
                .collect();
            assert_eq!(regina_signature(&rearranged, options).unwrap(), expected);
            let rotated = pd.iter().map(|c| [c[1], c[0], c[3], c[2]]).collect();
            assert_eq!(regina_signature(&rotated, options).unwrap(), expected);
            if reflection_equivalent {
                assert_eq!(regina_signature(&mirror(&pd), options).unwrap(), expected);
            }
        }
    }
    let options = SignatureOptions::default();
    assert_ne!(
        regina_signature(&trefoil(), options).unwrap(),
        regina_signature(&mirror(&trefoil()), options).unwrap()
    );
    let options = SignatureOptions {
        reflection_equivalent: true,
    };
    assert_eq!(
        regina_signature(&mirror(&trefoil()), options).unwrap(),
        vec![0x03, 0x47, 0x4f, 0x02]
    );
}

fn curl_chain(crossings: usize) -> PD {
    (0..crossings)
        .map(|c| {
            [
                (c + 1) as i32,
                ((c + 1) % crossings + 1) as i32,
                (crossings + c + 1) as i32,
                (crossings + c + 1) as i32,
            ]
        })
        .collect()
}

/// Independent reader: address individual bits in the finished byte slice,
/// rather than sharing the encoder's streaming byte construction.
struct Reader<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl Reader<'_> {
    fn integer(&mut self, width: usize) -> usize {
        let result = (0..width)
            .map(|offset| {
                let bit = self.position + offset;
                usize::from((self.bytes[bit / 8] >> (bit % 8)) & 1) << offset
            })
            .sum();
        self.position += width;
        result
    }
}

#[test]
fn regina_bit_packing_handles_cross_byte_fields_and_the_large_size_prefix() {
    for (n, expected_length) in [
        (1, 2),
        (3, 4),
        (10, 11),
        (32, 41),
        (127, 176),
        (128, 194),
        (129, 196),
        (256, 419),
    ] {
        let bytes = regina_signature(&curl_chain(n), SignatureOptions::default()).unwrap();
        assert_eq!(bytes.len(), expected_length, "{n} crossings");
        let mut reader = Reader {
            bytes: &bytes,
            position: 0,
        };
        let first = reader.integer(8);
        let width = if first < 128 {
            assert_eq!(first, n);
            usize::BITS as usize - n.leading_zeros() as usize
        } else {
            let width = first & 127;
            assert_eq!(reader.integer(width), n);
            width
        };
        // The canonical traversal of these positive curls is
        // (0,over,+),(0,under,+),(1,over,+),(1,under,+),...
        for visit in 0..2 * n {
            assert_eq!(reader.integer(1), usize::from(visit % 2 == 0));
        }
        for _ in 0..2 * n {
            assert_eq!(reader.integer(1), 1); // first over bits, then positive bits
        }
        for crossing in 0..n {
            assert_eq!(reader.integer(width), crossing);
        }
        while reader.position < 8 * bytes.len() {
            assert_eq!(reader.integer(1), 0);
        }
    }
}

fn pairings(n: usize, action: &mut impl FnMut(&PD)) {
    fn visit(slots: &mut [i32], label: i32, action: &mut impl FnMut(&PD)) {
        let Some(a) = slots.iter().position(|&e| e == 0) else {
            action(
                &slots
                    .chunks_exact(4)
                    .map(|c| c.try_into().unwrap())
                    .collect(),
            );
            return;
        };
        slots[a] = label;
        for b in a + 1..slots.len() {
            if slots[b] == 0 {
                slots[b] = label;
                visit(slots, label + 1, action);
                slots[b] = 0;
            }
        }
        slots[a] = 0;
    }
    visit(&mut vec![0; 4 * n], 1, action);
}

#[test]
fn both_encodings_identify_the_same_small_diagram_classes() {
    for reflection_equivalent in [false, true] {
        let options = SignatureOptions {
            reflection_equivalent,
        };
        let mut new_to_regina = BTreeMap::new();
        let mut regina_to_new = BTreeMap::new();
        for n in 0..=3 {
            pairings(n, &mut |pd| {
                if let Ok(new) = signature(pd, options) {
                    let regina = regina_signature(pd, options).unwrap();
                    if let Some(previous) = new_to_regina.insert(new.clone(), regina.clone()) {
                        assert_eq!(previous, regina);
                    }
                    if let Some(previous) = regina_to_new.insert(regina, new.clone()) {
                        assert_eq!(previous, new);
                    }
                }
            });
        }
        assert!(new_to_regina.len() > 10);
        assert_eq!(new_to_regina.len(), regina_to_new.len());
    }
}

#[test]
fn regina_encoder_rejects_invalid_inputs() {
    let options = SignatureOptions::default();
    assert!(matches!(
        regina_signature(&vec![[1, 2, 3, 4]].into(), options),
        Err(Error::Reidemeister(_))
    ));
    assert!(matches!(
        regina_signature(&vec![[1, 1, 2, 2], [3, 3, 4, 4]].into(), options),
        Err(Error::Components)
    ));
    assert!(matches!(
        regina_signature(&vec![[1, 4, 2, 3], [2, 1, 3, 4]].into(), options),
        Err(Error::NonPlanar { .. })
    ));
}
