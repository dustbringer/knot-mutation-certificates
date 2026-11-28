use super::{Error, Result};
use knot_data::pd::{Edge, PD};
use std::collections::BTreeMap;
use std::fmt;

/// Rotation and knot reversal are allowed. Reflection equivalence is optional.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SignatureOptions {
    pub reflection_equivalent: bool,
}

/// Versioned binary combinatorial diagram key, not a complete knot invariant
/// and not a Regina encoding. Display/JSON use lowercase hexadecimal.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct PdSignature(pub(super) Vec<u8>);

#[cfg(test)]
impl PdSignature {
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Display for PdSignature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in &self.0 {
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}

impl serde::Serialize for PdSignature {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// A linear-size rotation-system index. Flat dart `4*c+s` leaves crossing c
/// through slot s; `mate` crosses its edge and xor 2 crosses its strand.
pub(super) struct Topology {
    pub mate: Vec<usize>,
    pub faces: Vec<Vec<usize>>,
    pub edges: Vec<Edge>,
    pub occurrences: Vec<[usize; 2]>,
}

impl Topology {
    pub fn new(pd: &PD) -> Result<Self> {
        let occurrences = pd.edge_occurrences()?;
        let mut mate = vec![0; pd.len() * 4];
        let mut edges = Vec::with_capacity(occurrences.len());
        let mut pairs = Vec::with_capacity(occurrences.len());
        for (&edge, darts) in &occurrences {
            let [a, b] = darts.map(|d| 4 * d.crossing + d.slot);
            mate[a] = b;
            mate[b] = a;
            edges.push(edge);
            pairs.push([a, b]);
        }

        // A single oriented knot traversal must use every edge exactly once.
        if !pd.is_empty() {
            let mut d = 0;
            let mut visits = 0;
            loop {
                visits += 1;
                d = mate[d ^ 2];
                if d == 0 {
                    break;
                }
            }
            if visits != 2 * pd.len() {
                return Err(Error::Components);
            }
        }

        let mut seen = vec![false; mate.len()];
        let mut faces = Vec::new();
        for start in 0..mate.len() {
            if seen[start] {
                continue;
            }
            let mut face = Vec::new();
            let mut d = start;
            loop {
                seen[d] = true;
                face.push(d);
                let across = mate[d];
                d = across / 4 * 4 + (across % 4 + 3) % 4;
                if d == start {
                    break;
                }
            }
            faces.push(face);
        }
        if !pd.is_empty() && faces.len() != pd.len() + 2 {
            return Err(Error::NonPlanar {
                faces: faces.len(),
                crossings: pd.len(),
            });
        }
        Ok(Self {
            mate,
            faces,
            edges,
            occurrences: pairs,
        })
    }

    pub fn signature(&self, pd: &PD, options: SignatureOptions) -> PdSignature {
        let mut header = vec![b'P', b'D', 1, u8::from(options.reflection_equivalent)];
        varint(pd.len(), &mut header);
        if pd.is_empty() {
            return PdSignature(header);
        }

        let mut best: Option<Vec<u8>> = None;
        // All 4n incoming darts cover all starting points and both traversal
        // directions. Crossing signs come from the two oriented incoming slots.
        // A spatial half-turn swaps over/under and preserves crossing signs.
        for start in 0..self.mate.len() {
            let mut incoming = vec![[usize::MAX; 2]; pd.len()];
            let mut walk = Vec::with_capacity(2 * pd.len());
            let mut d = start;
            loop {
                incoming[d / 4][d % 2] = d % 4;
                walk.push(d);
                d = self.mate[d ^ 2];
                if d == start {
                    break;
                }
            }
            for rotation in 0..2 {
                for reflection in 0..=usize::from(options.reflection_equivalent) {
                    let mut ids = vec![usize::MAX; pd.len()];
                    let mut next_id = 0;
                    let mut encoding = Vec::with_capacity(walk.len());
                    for &d in &walk {
                        let c = d / 4;
                        if ids[c] == usize::MAX {
                            ids[c] = next_id;
                            next_id += 1;
                        }
                        let [under, over] = incoming[c];
                        let sign = usize::from((over + 4 - under) % 4 == 1);
                        let token = ids[c] * 4 + ((d % 2) ^ rotation) * 2 + (sign ^ reflection);
                        varint(token, &mut encoding);
                    }
                    if best.as_ref().map_or(true, |b| encoding < *b) {
                        best = Some(encoding);
                    }
                }
            }
        }
        header.extend(best.unwrap());
        PdSignature(header)
    }
}

fn varint(mut value: usize, bytes: &mut Vec<u8>) {
    while value >= 128 {
        bytes.push((value as u8 & 127) | 128);
        value >>= 7;
    }
    bytes.push(value as u8);
}

/// Empty PD denotes one zero-crossing unknot, not the empty link.
#[cfg(test)]
pub fn validate(pd: &PD) -> Result<()> {
    Topology::new(pd).map(|_| ())
}

pub fn signature(pd: &PD, options: SignatureOptions) -> Result<PdSignature> {
    Ok(Topology::new(pd)?.signature(pd, options))
}

/// Relabel only: retain actual crossing order and slots, including handedness.
/// Dense labels also avoid overflow when the caller used i32::MAX as a label.
pub(super) fn compact(pd: &PD) -> PD {
    let mut labels = BTreeMap::new();
    let mut next = 0i32;
    pd.iter()
        .map(|c| {
            c.map(|edge| {
                *labels.entry(edge).or_insert_with(|| {
                    next += 1;
                    next
                })
            })
        })
        .collect()
}
