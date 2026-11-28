use super::{e_relabel, mirror2, orient, sort_knot, x_eq, x_shift, Crossing, Edge, PD};
use crate::helpers::{remove_dupe, remove_dupe_occurrence};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MutantKnot {
    pub tangle_index: usize,
    pub mutation_index: usize,
    pub knot: PD,
}

pub fn get_boundary(pretangle: &PD) -> Vec<Edge> {
    if pretangle.len() == 1 {
        return pretangle[0].to_vec();
    }

    let pretangle_f = pretangle
        .iter()
        .flat_map(|x| x.iter().copied())
        .collect::<Vec<_>>();
    let mut count: BTreeMap<Edge, usize> = BTreeMap::new();
    for e in pretangle_f {
        *count.entry(e).or_insert(0) += 1;
    }

    let mut x_remaining = pretangle.iter().skip(1).copied().collect::<PD>();
    // Self-loops in the first crossing are already internal to the tangle.
    let mut boundary = pretangle
        .first()
        .map_or_else(Vec::new, |x| remove_dupe(x, |a, b| a == b));
    let mut i = 0;
    while i < boundary.len() {
        if count.get(&boundary[i]).copied().unwrap_or(0) > 1 {
            let crossing_idx = x_remaining
                .iter()
                .position(|x| x.contains(&boundary[i]))
                .expect("crossings exhausted while finding boundary");
            let crossing = x_remaining.remove(crossing_idx);
            let index_of_i = crossing
                .iter()
                .position(|&e| e == boundary[i])
                .expect("crossing should contain boundary edge");
            let crossing_rotated = crossing[index_of_i..]
                .iter()
                .chain(crossing[..index_of_i].iter())
                .copied()
                .collect::<Vec<_>>();
            boundary.splice(i..=i, crossing_rotated.into_iter().skip(1));
            boundary = remove_dupe(&boundary, |a, b| a == b);
        } else {
            i += 1;
        }
    }

    boundary
}

pub fn flip_boundary(b: &[Edge]) -> Vec<Edge> {
    b.iter().rev().copied().collect()
}

pub fn eq_boundary(b1: &[Edge], b2: &[Edge]) -> bool {
    if b1.len() != b2.len() {
        return false;
    }
    if b1.is_empty() {
        return true;
    }
    let n = b1.len();
    let Some(mut j) = b2.iter().position(|&e| e == b1[0]) else {
        return false;
    };
    for &value in b1 {
        if value != b2[j] {
            return false;
        }
        j = (j + 1) % n;
    }
    true
}

pub fn get_4_tangles(k: &PD) -> Vec<PD> {
    let n = k.len();
    if n >= usize::BITS as usize {
        panic!("get_4_tangles only supports knots with fewer than usize::BITS crossings");
    }
    let mut out = Vec::new();
    for mask in 1usize..(1usize << n) {
        let pretangle = k
            .iter()
            .enumerate()
            .filter_map(|(i, x)| if (mask >> i) & 1 == 1 { Some(*x) } else { None })
            .collect::<PD>();
        let pretangle_f = pretangle
            .iter()
            .flat_map(|x| x.iter().copied())
            .collect::<Vec<_>>();
        let loose = remove_dupe(&pretangle_f, |a, b| a == b).len();
        if loose == 4 {
            out.push(pretangle);
        }
    }
    out
}

pub fn remove_complement_tangles(ts: &[PD]) -> Vec<PD> {
    remove_dupe_occurrence(ts, |t1, t2| {
        eq_boundary(&get_boundary(t1), &flip_boundary(&get_boundary(t2)))
    })
}

pub fn tangle_complement(k: &PD, t: &PD) -> PD {
    k.iter()
        .filter(|x| !t.iter().any(|y| x_eq(x, y, true)))
        .copied()
        .collect()
}

fn relabel_from_boundary(tangle: &PD, boundary: &[Edge], pairs: &[(usize, usize)]) -> PD {
    e_relabel(tangle, |e| {
        pairs
            .iter()
            .find_map(|&(from, to)| {
                if e == boundary[from] {
                    Some(boundary[to])
                } else {
                    None
                }
            })
            .unwrap_or(e)
    })
}

pub fn get_4_tangle_mutations(tangle: &PD, knot_len: usize, include_input: bool) -> Vec<PD> {
    let mut ms = if include_input {
        vec![tangle.clone()]
    } else {
        Vec::new()
    };
    if tangle.len() == 1 || tangle.len() + 1 == knot_len {
        return ms;
    }

    let boundary = get_boundary(tangle);
    if boundary.len() < 4 {
        return ms;
    }

    ms.push(relabel_from_boundary(
        tangle,
        &boundary,
        &[(0, 2), (1, 3), (2, 0), (3, 1)],
    ));

    let tangle_m = mirror2(tangle)
        .into_iter()
        .map(|x| {
            let rev: Crossing = [x[3], x[2], x[1], x[0]];
            x_shift(rev, 1)
        })
        .collect::<PD>();

    ms.push(relabel_from_boundary(
        &tangle_m,
        &boundary,
        &[(0, 1), (1, 0), (2, 3), (3, 2)],
    ));

    ms.push(relabel_from_boundary(
        &tangle_m,
        &boundary,
        &[(0, 3), (1, 2), (2, 1), (3, 0)],
    ));

    ms
}

pub fn mutant_knots_with_sources(knot: &PD, include_original: bool) -> Vec<MutantKnot> {
    let mut mutants = Vec::new();
    visit_mutant_knots(
        knot,
        include_original,
        |tangle_index, mutation_index, knot| {
            mutants.push(MutantKnot {
                tangle_index,
                mutation_index,
                knot,
            });
        },
    );
    mutants
}

fn visit_mutant_knots<F>(knot: &PD, include_original: bool, mut visit: F)
where
    F: FnMut(usize, usize, PD),
{
    let tangles = remove_complement_tangles(&get_4_tangles(knot));
    let mut seen = if include_original {
        BTreeSet::new()
    } else {
        BTreeSet::from([knot_key(&sort_knot(&orient(knot)))])
    };

    for (tangle_index, tangle) in tangles.iter().enumerate() {
        let complement = tangle_complement(knot, tangle);
        for (mutation_index, mutation) in
            get_4_tangle_mutations(tangle, knot.len(), include_original)
                .into_iter()
                .enumerate()
        {
            let mut mutant = complement.clone();
            mutant.extend(mutation);
            let mutant = sort_knot(&orient(&mutant));
            if seen.insert(knot_key(&mutant)) {
                visit(tangle_index, mutation_index, mutant);
            }
        }
    }
}

fn knot_key(knot: &PD) -> String {
    serde_json::to_string(knot).expect("PD should serialize as JSON")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundary_handles_self_loop_in_first_crossing() {
        let tangle: PD = vec![[17, 16, 18, 17], [18, 8, 19, 7]].into();

        assert_eq!(get_boundary(&tangle), vec![16, 8, 19, 7]);
    }

    #[test]
    fn single_crossing_complement_is_not_mutated() {
        let tangle: PD = vec![[1, 5, 2, 4], [3, 1, 4, 6]].into();

        assert!(get_4_tangle_mutations(&tangle, 3, false).is_empty());
        assert_eq!(
            get_4_tangle_mutations(&tangle, 3, true),
            vec![tangle.clone()]
        );
        assert_eq!(get_4_tangle_mutations(&tangle, 4, false).len(), 3);
    }
}
