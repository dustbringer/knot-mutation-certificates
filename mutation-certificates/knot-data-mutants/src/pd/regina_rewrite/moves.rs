use super::diagram::{compact, Topology};
#[cfg(test)]
use super::Error;
use super::Result;
use knot_data::pd::reidemeister::Dart;
use knot_data::pd::{Edge, PD};
use std::collections::BTreeMap;

/// Move families in the order used by the Regina search.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[repr(i64)]
#[serde(rename_all = "snake_case")]
pub enum MoveFamily {
    RemoveR1 = 0,
    RemoveR2 = 1,
    R3 = 2,
    AddR1 = 3,
    AddR2 = 4,
}

impl MoveFamily {
    pub const ALL: [Self; 5] = [
        Self::RemoveR1,
        Self::RemoveR2,
        Self::R3,
        Self::AddR1,
        Self::AddR2,
    ];

    pub fn added_crossings(self) -> usize {
        match self {
            Self::AddR1 => 1,
            Self::AddR2 => 2,
            _ => 0,
        }
    }
}

/// Owns one source diagram and a linear-size topology index. The cursor addresses
/// move *slots*, including invalid reduction/triangle sites, so continuation
/// never has to regenerate and skip a prefix of candidate diagrams.
pub struct MoveGenerator {
    pub(super) pd: PD,
    pub(super) topology: Topology,
}

impl MoveGenerator {
    pub fn new(pd: &PD) -> Result<Self> {
        let pd = compact(pd);
        let topology = Topology::new(&pd)?;
        Ok(Self { pd, topology })
    }

    pub fn len(&self, family: MoveFamily) -> u64 {
        let n = match family {
            MoveFamily::RemoveR1 => self.pd.len(),
            MoveFamily::RemoveR2 | MoveFamily::R3 => self.topology.faces.len(),
            MoveFamily::AddR1 if self.pd.is_empty() => 2,
            MoveFamily::AddR1 => self.topology.edges.len() * 4,
            MoveFamily::AddR2 if self.pd.is_empty() => 2,
            MoveFamily::AddR2 => {
                self.topology
                    .faces
                    .iter()
                    .map(|f| f.len() * (f.len() - 1))
                    .sum::<usize>()
                    + self.topology.edges.len() * 4
            }
        };
        n as u64
    }

    /// Returns at most one candidate; no list of moves or diagrams is retained.
    pub fn candidate(&self, family: MoveFamily, cursor: u64) -> Result<Option<PD>> {
        if cursor >= self.len(family) {
            return Ok(None);
        }
        let i = cursor as usize;
        let candidate = match family {
            MoveFamily::RemoveR1 => {
                if !r1_site(&self.pd, i) {
                    return Ok(None);
                }
                erase(&self.pd, &[i])
            }
            MoveFamily::RemoveR2 => {
                let Some([a, b]) = r2_site(&self.topology, i) else {
                    return Ok(None);
                };
                erase(&self.pd, &[a, b])
            }
            MoveFamily::R3 => {
                let face = &self.topology.faces[i];
                if face.len() != 3
                    || face[0] / 4 == face[1] / 4
                    || face[0] / 4 == face[2] / 4
                    || face[1] / 4 == face[2] / 4
                {
                    return Ok(None);
                }
                let triangle = std::array::from_fn(|j| self.edge(face[j]));
                let mut over = [0; 3];
                for j in 0..3 {
                    over[j] = face[j] % 2 + self.topology.mate[face[j]] % 2;
                }
                over.sort_unstable();
                if over != [0, 1, 2] {
                    return Ok(None);
                }
                self.pd.r3_unchecked(triangle)?
            }
            MoveFamily::AddR1 if self.pd.is_empty() => {
                if i == 0 {
                    vec![[1, 1, 2, 2]].into()
                } else {
                    vec![[1, 2, 2, 1]].into()
                }
            }
            MoveFamily::AddR1 => {
                let variants = self.pd.r1(self.topology.edges[i / 4])?;
                let mut moved = variants[i % 2].clone();
                // The existing two variants omit the other over/under choice at
                // the new curl. Together these are all four side/sign choices.
                if i % 4 >= 2 {
                    moved.last_mut().unwrap().rotate_left(1);
                }
                moved
            }
            MoveFamily::AddR2 if self.pd.is_empty() => {
                let mut pd: PD = vec![[1, 4, 3, 1], [3, 4, 2, 2]].into();
                if i == 1 {
                    for c in &mut pd {
                        c.rotate_left(1);
                    }
                }
                pd
            }
            MoveFamily::AddR2 => {
                let mut offset = i;
                for face in &self.topology.faces {
                    let count = face.len() * (face.len() - 1);
                    if offset >= count {
                        offset -= count;
                        continue;
                    }
                    let variant = offset % 2;
                    let mut pair = offset / 2;
                    for a in 0..face.len() - 1 {
                        let row = face.len() - a - 1;
                        if pair >= row {
                            pair -= row;
                            continue;
                        }
                        let b = a + 1 + pair;
                        if self.edge(face[a]) == self.edge(face[b]) {
                            return Ok(None);
                        }
                        let darts = [face[a], face[b]].map(|d| Dart {
                            crossing: d / 4,
                            slot: d % 4,
                        });
                        let variants = self.pd.r2_unchecked(darts)?;
                        return Ok(Some(compact(&variants[variant])));
                    }
                    unreachable!("pair cursor fits in its face");
                }
                // Two subarcs of the same edge can also form a cancellable
                // bigon. Implicit subdivision joins the two inner ends into a
                // monogon; no artificial crossing is added for subdivision.
                self.same_arc_r2(offset)
            }
        };
        Ok(Some(compact(&candidate)))
    }

    fn edge(&self, d: usize) -> Edge {
        self.pd[d / 4][d % 4]
    }

    fn same_arc_r2(&self, cursor: usize) -> PD {
        let index = cursor / 4;
        let mut ends = self.topology.occurrences[index];
        if cursor % 4 >= 2 {
            ends.swap(0, 1);
        }
        let edge = self.topology.edges[index];
        let base = (2 * self.pd.len()) as Edge;
        let [join, split, a, b] = [base + 1, base + 2, base + 3, base + 4];
        let mut moved = self.pd.clone();
        moved[ends[1] / 4][ends[1] % 4] = split;
        let mut new = [[edge, b, a, split], [a, b, join, join]];
        if cursor % 2 == 1 {
            for c in &mut new {
                c.rotate_left(1);
            }
        }
        moved.extend(new);
        moved
    }
}

fn r1_site(pd: &PD, crossing: usize) -> bool {
    pd.get(crossing)
        .is_some_and(|c| (0..4).any(|s| c[s] == c[(s + 1) % 4]))
}

fn r2_site(topology: &Topology, face: usize) -> Option<[usize; 2]> {
    let f = topology.faces.get(face)?;
    if f.len() != 2 || f[0] / 4 == f[1] / 4 {
        return None;
    }
    // The same strand must pass over (or under) at both ends of the bigon.
    if f[0] % 2 != topology.mate[f[0]] % 2 {
        return None;
    }
    Some([f[0] / 4, f[1] / 4])
}

/// Delete crossings by joining opposite half-strands. Unioning edge labels
/// follows chains through both removed crossings and handles the empty unknot.
fn erase(pd: &PD, removed: &[usize]) -> PD {
    let mut parent: BTreeMap<Edge, Edge> = pd.iter().flatten().map(|&e| (e, e)).collect();
    fn root(parent: &BTreeMap<Edge, Edge>, mut e: Edge) -> Edge {
        while parent[&e] != e {
            e = parent[&e];
        }
        e
    }
    for &c in removed {
        for s in 0..2 {
            let a = root(&parent, pd[c][s]);
            let b = root(&parent, pd[c][s + 2]);
            parent.insert(a, b);
        }
    }
    let moved = pd
        .iter()
        .enumerate()
        .filter(|(c, _)| !removed.contains(c))
        .map(|(_, c)| c.map(|e| root(&parent, e)))
        .collect();
    compact(&moved)
}

#[cfg(test)]
pub fn remove_r1(pd: &PD, crossing: usize) -> Result<PD> {
    Topology::new(pd)?;
    if !r1_site(pd, crossing) {
        return Err(Error::InvalidMove("crossing does not bound an R1 monogon"));
    }
    Ok(erase(pd, &[crossing]))
}

#[cfg(test)]
pub fn remove_r2(pd: &PD, first: usize, second: usize) -> Result<PD> {
    let topology = Topology::new(pd)?;
    if !(0..topology.faces.len()).any(|i| {
        r2_site(&topology, i)
            .is_some_and(|[a, b]| (a == first && b == second) || (a == second && b == first))
    }) {
        return Err(Error::InvalidMove(
            "crossings do not bound a cancellable R2 bigon",
        ));
    }
    Ok(erase(pd, &[first, second]))
}

/// Reduce a result to a fixed point by trying R1 removals before R2 removals.
pub fn simplify(pd: &PD) -> Result<PD> {
    simplify_with(pd, |_, _| Ok(()))
}

pub(crate) fn simplify_with(
    pd: &PD,
    mut on_move: impl FnMut(MoveFamily, &PD) -> Result<()>,
) -> Result<PD> {
    let mut current = compact(pd);
    loop {
        let generator = MoveGenerator::new(&current)?;
        let mut reduced = None;
        'families: for family in [MoveFamily::RemoveR1, MoveFamily::RemoveR2] {
            for cursor in 0..generator.len(family) {
                if let Some(pd) = generator.candidate(family, cursor)? {
                    on_move(family, &pd)?;
                    reduced = Some(pd);
                    break 'families;
                }
            }
        }
        match reduced {
            Some(pd) => current = pd,
            None => return Ok(current),
        }
    }
}
