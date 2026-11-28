//! Regina's second-generation binary signature for classical single knots.
//!
//! Canonical ordering and bit layout follow Regina's `engine/link/linksig.cpp`
//! (`LinkSigData` and `LinkSigBinary`) and `utilities/sigutils.h` (`BitEncoder`).

use super::diagram::{SignatureOptions, Topology};
use super::Result;
use knot_data::pd::PD;
use std::cmp::Ordering;

/// Return Regina-compatible second-generation binary bytes, without the new
/// signature's version/policy header. Equivalent to Regina's
/// `sig<2, LinkSigBinary>(options.reflection_equivalent, true, true)` for a
/// classical single-component knot. Set reflection equivalence to true to
/// match Regina's usual signature defaults; `SignatureOptions::default()`
/// distinguishes mirrors, just as the other Rust encoder does.
///
/// Empty PD means one unknot and encodes as `[0]`. Regina's empty *link* has a
/// different encoding, but is outside this module's single-knot input model.
pub fn regina_signature(pd: &PD, options: SignatureOptions) -> Result<Vec<u8>> {
    let topology = Topology::new(pd)?;
    if pd.is_empty() {
        return Ok(vec![0]);
    }
    let traversal = canonical_traversal(&topology, pd.len(), options);
    Ok(encode(&traversal, pd.len()))
}

/// Deriving ordering on these fields implements Regina's triple comparison:
/// smaller crossing ID, then over before under, then positive before negative.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Term {
    crossing: usize,
    under: bool,
    negative: bool,
}

fn canonical_traversal(
    topology: &Topology,
    crossings: usize,
    options: SignatureOptions,
) -> Vec<Term> {
    let mut incoming = vec![[0; 2]; crossings];
    let mut darts = Vec::with_capacity(2 * crossings);
    let mut dart = 0;
    loop {
        incoming[dart / 4][dart % 2] = dart % 4;
        darts.push(dart);
        dart = topology.mate[dart ^ 2];
        if dart == 0 {
            break;
        }
    }
    let walk: Vec<_> = darts
        .iter()
        .map(|&d| {
            let [under, over] = incoming[d / 4];
            Term {
                crossing: d / 4,
                under: d % 2 == 0,
                // Align the incoming under-slot with PD slot 0. Regina calls
                // a crossing positive when the outgoing over-slot is slot 1,
                // i.e. when its incoming over-slot is slot 3.
                negative: (over + 4 - under) % 4 == 1,
            }
        })
        .collect();

    let start_positive = options.reflection_equivalent || walk.iter().any(|t| !t.negative);
    let mut ids = vec![usize::MAX; crossings];
    let mut best = Vec::new();
    let mut candidate = Vec::with_capacity(walk.len());
    for reflect in 0..=usize::from(options.reflection_equivalent) {
        for reverse in [false, true] {
            for start in 0..walk.len() {
                if start_positive && (walk[start].negative ^ (reflect != 0)) {
                    continue;
                }
                // Regina always starts at an apparent over-strand. Choosing
                // this half-turn covers both spatial rotations as the starting
                // position ranges over original over- and under-strands.
                let rotate = walk[start].under;
                ids.fill(usize::MAX);
                candidate.clear();
                let mut next_id = 0;
                let mut order = if best.is_empty() {
                    Ordering::Less
                } else {
                    Ordering::Equal
                };
                for offset in 0..walk.len() {
                    let position = if reverse {
                        (start + walk.len() - offset) % walk.len()
                    } else {
                        (start + offset) % walk.len()
                    };
                    let original = walk[position];
                    if ids[original.crossing] == usize::MAX {
                        ids[original.crossing] = next_id;
                        next_id += 1;
                    }
                    let term = Term {
                        crossing: ids[original.crossing],
                        under: original.under ^ rotate,
                        negative: original.negative ^ (reflect != 0),
                    };
                    if order == Ordering::Equal {
                        order = term.cmp(&best[offset]);
                    }
                    if order == Ordering::Greater {
                        break;
                    }
                    candidate.push(term);
                }
                if order == Ordering::Less {
                    std::mem::swap(&mut best, &mut candidate);
                }
            }
        }
    }
    best
}

fn encode(traversal: &[Term], crossings: usize) -> Vec<u8> {
    // bitsRequired(n + 1) in Regina: enough bits for every integer in 0..=n.
    let width = usize::BITS - crossings.leading_zeros();
    let prefix = if crossings < 128 { 8 } else { 8 + width };
    let length = (prefix as usize + (4 + width as usize) * crossings + 7) / 8;
    let mut writer = BitWriter {
        bytes: Vec::with_capacity(length),
        position: 0,
    };
    if crossings < 128 {
        writer.integer(crossings, 8);
    } else {
        writer.integer(128 | width as usize, 8);
        writer.integer(crossings, width);
    }

    let mut seen = vec![false; crossings];
    let mut first_over = vec![false; crossings];
    let mut positive = vec![false; crossings];
    let mut revisited = Vec::with_capacity(crossings);
    for term in traversal {
        writer.bit(!seen[term.crossing]);
        if seen[term.crossing] {
            revisited.push(term.crossing);
        } else {
            seen[term.crossing] = true;
            first_over[term.crossing] = !term.under;
            positive[term.crossing] = !term.negative;
        }
    }
    for bit in first_over.into_iter().chain(positive) {
        writer.bit(bit);
    }
    for crossing in revisited {
        writer.integer(crossing, width);
    }
    debug_assert_eq!(writer.bytes.len(), length);
    writer.bytes
}

/// Regina appends bits least-significant first, including across byte
/// boundaries; only the final byte is padded with zero bits.
struct BitWriter {
    bytes: Vec<u8>,
    position: usize,
}

impl BitWriter {
    fn bit(&mut self, value: bool) {
        if self.position % 8 == 0 {
            self.bytes.push(0);
        }
        if value {
            self.bytes[self.position / 8] |= 1 << (self.position % 8);
        }
        self.position += 1;
    }

    fn integer(&mut self, mut value: usize, width: u32) {
        for _ in 0..width {
            self.bit(value & 1 != 0);
            value >>= 1;
        }
    }
}

#[cfg(test)]
#[path = "regina_tests.rs"]
mod tests;
