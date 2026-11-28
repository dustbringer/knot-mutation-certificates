pub mod mutants;
pub mod reidemeister;

use crate::helpers::mod_i64;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::{Deref, DerefMut};

pub type Edge = i32;
pub type Crossing = [Edge; 4];
pub type GraphEdge = (i64, i64);
pub type DirGraph = BTreeMap<Edge, GraphEdge>;

#[derive(
    Clone, Default, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Deserialize, serde::Serialize,
)]
#[serde(transparent)]
pub struct PD(pub Vec<Crossing>);

impl PD {
    pub fn new() -> Self {
        Self(Vec::new())
    }
}

impl fmt::Debug for PD {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl Deref for PD {
    type Target = Vec<Crossing>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for PD {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl From<Vec<Crossing>> for PD {
    fn from(crossings: Vec<Crossing>) -> Self {
        Self(crossings)
    }
}

impl From<PD> for Vec<Crossing> {
    fn from(pd: PD) -> Self {
        pd.0
    }
}

impl FromIterator<Crossing> for PD {
    fn from_iter<T: IntoIterator<Item = Crossing>>(iter: T) -> Self {
        Self(iter.into_iter().collect())
    }
}

impl IntoIterator for PD {
    type Item = Crossing;
    type IntoIter = std::vec::IntoIter<Crossing>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a> IntoIterator for &'a PD {
    type Item = &'a Crossing;
    type IntoIter = std::slice::Iter<'a, Crossing>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a> IntoIterator for &'a mut PD {
    type Item = &'a mut Crossing;
    type IntoIter = std::slice::IterMut<'a, Crossing>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter_mut()
    }
}

fn crossing_contains(x: &Crossing, e: Edge) -> bool {
    x.iter().any(|&v| v == e)
}

fn crossing_find(x: &Crossing, e: Edge) -> Option<usize> {
    x.iter().position(|&v| v == e)
}

fn flat_edges(k: &PD) -> Vec<Edge> {
    k.iter().flat_map(|x| x.iter().copied()).collect()
}

fn unique_edges(k: &PD) -> Vec<Edge> {
    flat_edges(k)
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

pub fn pd_to_dir_graph(vs: &PD) -> DirGraph {
    if vs.is_empty() {
        return DirGraph::new();
    }

    let mut edge_idxs = unique_edges(vs);

    let next = |v: usize, e_in_v: usize| -> (usize, usize) {
        let e_idx = vs[v][e_in_v];
        let candidates = (0..vs.len())
            .filter(|&i| i != v && crossing_contains(&vs[i], e_idx))
            .collect::<Vec<_>>();

        if candidates.is_empty() {
            let next_idx = if vs[v][(e_in_v + 1) % 4] == e_idx {
                (e_in_v + 1 + 2) % 4
            } else {
                (e_in_v + 3 + 2) % 4
            };
            (v, next_idx)
        } else {
            let idx = crossing_find(&vs[candidates[0]], e_idx)
                .expect("edge candidate should contain edge");
            (candidates[0], (idx + 2) % 4)
        }
    };

    let mut edges = DirGraph::new();
    let mut cur_v = 0usize;
    let mut cur_e = vs[0][2];
    let mut cur_e_in_v = 2usize;

    while !edge_idxs.is_empty() {
        if !edge_idxs.contains(&cur_e) {
            cur_e = edge_idxs[0];
            cur_v = vs
                .iter()
                .position(|x| crossing_contains(x, cur_e))
                .expect("remaining edge should occur in knot");
            cur_e_in_v = crossing_find(&vs[cur_v], cur_e).expect("edge should occur in crossing");
        }

        let (nxt_v, nxt_e_in_v) = next(cur_v, cur_e_in_v);
        edges.insert(cur_e, (cur_v as i64, nxt_v as i64));
        edge_idxs.retain(|&e| e != cur_e);
        cur_v = nxt_v;
        cur_e_in_v = nxt_e_in_v;
        cur_e = vs[nxt_v][nxt_e_in_v];
    }

    edges
}

pub fn is_out(k: &PD, v: usize, i: usize) -> bool {
    let g = pd_to_dir_graph(k);
    let x = k[v];
    if x[i] == x[(i + 1) % 4] && x[(i + 3) % 4] == x[(i + 2) % 4] {
        i == 2 || i == 3
    } else if x[i] == x[(i + 3) % 4] && x[(i + 1) % 4] == x[(i + 2) % 4] {
        i == 1 || i == 2
    } else if x[i] == x[(i + 3) % 4] || x[i] == x[(i + 1) % 4] {
        g[&k[v][(i + 2) % 4]].0 != v as i64
    } else {
        g[&k[v][i]].0 == v as i64
    }
}

pub fn orient(k: &PD) -> PD {
    k.iter()
        .enumerate()
        .map(|(i, x)| {
            if is_out(k, i, 0) {
                [x[2], x[3], x[0], x[1]]
            } else {
                *x
            }
        })
        .collect()
}

pub fn writhe(k: &PD) -> i64 {
    k.iter()
        .enumerate()
        .map(|(i, _)| {
            let out_i = if is_out(k, i, 0) { 0 } else { 2 };
            if is_out(k, i, out_i + 1) {
                -1
            } else {
                1
            }
        })
        .sum()
}

pub fn mirror(k: &PD) -> PD {
    k.iter().map(|x| [x[0], x[3], x[2], x[1]]).collect()
}

pub fn mirror2(k: &PD) -> PD {
    k.iter().map(|x| [x[1], x[2], x[3], x[0]]).collect()
}

pub fn e_relabel<F>(k: &PD, mut f: F) -> PD
where
    F: FnMut(Edge) -> Edge,
{
    k.iter().map(|x| x.map(&mut f)).collect()
}

pub fn x_shift(x: Crossing, shift: i64) -> Crossing {
    [0, 1, 2, 3].map(|i| x[mod_i64(i + shift, 4) as usize])
}

pub fn x_eq(x1: &Crossing, x2: &Crossing, rot: bool) -> bool {
    if !rot {
        x1 == x2
    } else {
        x1 == x2 || (x1[0] == x2[2] && x1[1] == x2[3] && x1[2] == x2[0] && x1[3] == x2[1])
    }
}

pub fn x_cmp(x1: &Crossing, x2: &Crossing) -> Ordering {
    for i in 0..4 {
        match x1[i].cmp(&x2[i]) {
            Ordering::Equal => {}
            ordering => return ordering,
        }
    }
    Ordering::Equal
}

pub fn sort_knot(k: &PD) -> PD {
    let mut out = k
        .iter()
        .map(|x| {
            if x[0] >= x[2] {
                *x
            } else {
                [x[2], x[3], x[0], x[1]]
            }
        })
        .collect::<PD>();
    out.sort_by(x_cmp);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirror_swaps_crossing_sides() {
        let pd: PD = vec![[1, 2, 3, 4]].into();
        assert_eq!(mirror(&pd), vec![[1, 4, 3, 2]].into());
    }

    #[test]
    fn sorting_rotates_on_first_third_edge() {
        let pd: PD = vec![[1, 2, 3, 4]].into();
        assert_eq!(sort_knot(&pd), vec![[3, 4, 1, 2]].into());
    }

    #[test]
    fn crossing_comparator_returns_equal_for_equal_crossings() {
        assert_eq!(x_cmp(&[1, 2, 3, 4], &[1, 2, 3, 4]), Ordering::Equal);
    }
}
