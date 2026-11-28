use super::{Crossing, Edge, PD};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

/// The face-oriented occurrences of the two edges used by an R2 move.
pub type R2Move = [Dart; 2];

/// The three edge labels around a triangular face; their order is irrelevant.
pub type R3Move = [Edge; 3];

#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum ReidemeisterError {
    #[error("edge {edge} does not occur in the PD")]
    EdgeNotFound { edge: Edge },
    #[error("edge {edge} occurs {occurrences} times; every PD edge must occur twice")]
    InvalidEdgeMultiplicity { edge: Edge, occurrences: usize },
    #[error("an R2 move needs two different edges")]
    RepeatedR2Edge,
    #[error("edges {first} and {second} do not bound a common face")]
    EdgesNotCofacial { first: Edge, second: Edge },
    #[error("edges {first} and {second} have more than one common face incidence")]
    AmbiguousR2Face { first: Edge, second: Edge },
    #[error("an R3 move needs three different edges")]
    RepeatedR3Edge,
    #[error("edges {edges:?} do not bound a triangular face")]
    NotATriangularFace { edges: R3Move },
    #[error("triangle {edges:?} does not have the over-under ordering required by R3")]
    NotAnR3Move { edges: R3Move },
    #[error("crossing {crossing}, slot {slot} is not a dart in the PD")]
    InvalidDart { crossing: usize, slot: usize },
    #[error("no fresh edge labels remain above the largest label")]
    EdgeLabelOverflow,
}

/// Specifies an edge in relation to a crossing (retains some orientation and over/under information)
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Dart {
    pub crossing: usize,
    pub slot: usize, // index in a crossing (0 to 3), specifies an edge
}

pub type EdgeOccurrences = BTreeMap<Edge, [Dart; 2]>;

impl PD {
    /// Lists every distinct pair of face incidences where an R2 can be added.
    ///
    /// Darts distinguish the two sides of an edge, so the returned placement is
    /// unambiguous even when the same pair of edge labels shares multiple faces.
    pub fn possible_r2_moves(&self) -> Result<Vec<R2Move>, ReidemeisterError> {
        let occurrences = self.edge_occurrences()?;
        let mut moves = Vec::new();

        for face in self.faces(&occurrences) {
            for first in 0..face.len() {
                for second in first + 1..face.len() {
                    if self[face[first].crossing][face[first].slot]
                        != self[face[second].crossing][face[second].slot]
                    {
                        moves.push([face[first], face[second]]);
                    }
                }
            }
        }

        Ok(moves)
    }

    /// Lists the edge triples that support an R3 move.
    pub fn possible_r3_moves(&self) -> Result<Vec<R3Move>, ReidemeisterError> {
        let occurrences = self.edge_occurrences()?;
        let mut moves = BTreeSet::new();

        for face in self.faces(&occurrences) {
            if face.len() != 3
                || face
                    .iter()
                    .map(|dart| dart.crossing)
                    .collect::<BTreeSet<_>>()
                    .len()
                    != 3
            {
                continue;
            }

            let mut triangle = face
                .iter()
                .map(|dart| self[dart.crossing][dart.slot])
                .collect::<Vec<_>>();
            triangle.sort_unstable();
            triangle.dedup();
            if triangle.len() != 3 {
                continue;
            }
            let triangle: R3Move = triangle
                .try_into()
                .unwrap_or_else(|_| unreachable!("triangle length was checked"));
            if validate_r3_ordering(&occurrences, triangle).is_ok() {
                moves.insert(triangle);
            }
        }

        Ok(moves.into_iter().collect())
    }

    /// Applies the two possible R1 additions to `edge`.
    pub fn r1(&self, edge: Edge) -> Result<[PD; 2], ReidemeisterError> {
        let occurrences = self.selected_edge_occurrences([edge])?;
        self.r1_with_occurrences(edge, &occurrences)
    }

    /// Applies R1 using a previously calculated occurrence index.
    pub fn r1_with_occurrences(
        &self,
        edge: Edge,
        occurrences: &EdgeOccurrences,
    ) -> Result<[PD; 2], ReidemeisterError> {
        let &[_, second] = require_edge(occurrences, edge)?;
        let [split, loop_edge] = self.fresh_edge_labels()?;

        let mut base = self.clone();
        base[second.crossing][second.slot] = split;

        // The two cyclic orders put the curl on opposite sides of the crossing.
        let mut first_move = base.clone();
        first_move.push([edge, split, loop_edge, loop_edge]);

        let mut second_move = base;
        second_move.push([edge, loop_edge, loop_edge, split]);

        Ok([first_move, second_move])
    }

    /// Applies the two possible R2 additions inside the face shared by the edges.
    pub fn r2(&self, first: Edge, second: Edge) -> Result<[PD; 2], ReidemeisterError> {
        if first == second {
            return Err(ReidemeisterError::RepeatedR2Edge);
        }
        let occurrences = self.edge_occurrences()?;
        self.r2_with_occurrences(first, second, &occurrences)
    }

    /// Applies R2 using a previously calculated occurrence index.
    pub fn r2_with_occurrences(
        &self,
        first: Edge,
        second: Edge,
        occurrences: &EdgeOccurrences,
    ) -> Result<[PD; 2], ReidemeisterError> {
        if first == second {
            return Err(ReidemeisterError::RepeatedR2Edge);
        }

        let first_occurrences = require_edge(occurrences, first)?;
        require_edge(occurrences, second)?;

        // A dart selects one side of an edge. Exactly one pair must occur on the
        // same face, otherwise two edge labels do not determine a unique R2 move.
        let mut placements = Vec::new();
        for &first_dart in first_occurrences {
            for second_dart in self
                .walk_face(occurrences, first_dart)
                .into_iter()
                .filter(|dart| self[dart.crossing][dart.slot] == second)
            {
                placements.push([first_dart, second_dart]);
            }
        }

        let placement = match placements.as_slice() {
            [] => {
                return Err(ReidemeisterError::EdgesNotCofacial { first, second });
            }
            [placement] => *placement,
            _ => {
                return Err(ReidemeisterError::AmbiguousR2Face { first, second });
            }
        };

        self.apply_r2(first, second, placement, occurrences)
    }

    /// Applies R2 at precomputed face darts without walking or checking the face.
    pub fn r2_unchecked(&self, placement: R2Move) -> Result<[PD; 2], ReidemeisterError> {
        let first = self.edge_at(placement[0])?;
        let second = self.edge_at(placement[1])?;
        if first == second {
            return Err(ReidemeisterError::RepeatedR2Edge);
        }
        let occurrences = self.selected_edge_occurrences([first, second])?;
        self.r2_unchecked_with_occurrences(placement, &occurrences)
    }

    /// Applies unchecked R2 using a previously calculated occurrence index.
    pub fn r2_unchecked_with_occurrences(
        &self,
        placement: R2Move,
        occurrences: &EdgeOccurrences,
    ) -> Result<[PD; 2], ReidemeisterError> {
        let first = self.edge_at(placement[0])?;
        let second = self.edge_at(placement[1])?;
        require_edge(occurrences, first)?;
        require_edge(occurrences, second)?;
        self.apply_r2(first, second, placement, occurrences)
    }

    fn apply_r2(
        &self,
        first: Edge,
        second: Edge,
        [first_dart, second_dart]: R2Move,
        occurrences: &EdgeOccurrences,
    ) -> Result<[PD; 2], ReidemeisterError> {
        if first == second {
            return Err(ReidemeisterError::RepeatedR2Edge);
        }

        let first_mate = self.mate(occurrences, first_dart);
        let second_mate = self.mate(occurrences, second_dart);
        let [first_split, second_split, first_middle, second_middle] = self.fresh_edge_labels()?;

        let mut base = self.clone();
        base[first_mate.crossing][first_mate.slot] = first_split;
        base[second_mate.crossing][second_mate.slot] = second_split;

        // The face orientation pairs the start of one edge with the end of the
        // other. One crossing must switch parity so the same strand passes over twice.
        let first_crossing = [first, second_middle, first_middle, second_split];
        let second_crossing = [second, first_middle, second_middle, first_split];
        let mut first_move = base.clone();
        first_move.extend([first_crossing, swap_over_under(second_crossing)]);

        let mut second_move = base;
        second_move.extend([swap_over_under(first_crossing), second_crossing]);

        Ok([first_move, second_move])
    }

    /// Applies an R3 move to the triangular face whose boundary has these edges.
    pub fn r3(&self, triangle: R3Move) -> Result<PD, ReidemeisterError> {
        if triangle.into_iter().collect::<BTreeSet<_>>().len() != 3 {
            return Err(ReidemeisterError::RepeatedR3Edge);
        }
        let occurrences = self.selected_edge_occurrences(triangle)?;
        self.r3_with_occurrences(triangle, &occurrences)
    }

    /// Applies R3 using a previously calculated occurrence index.
    pub fn r3_with_occurrences(
        &self,
        triangle: R3Move,
        occurrences: &EdgeOccurrences,
    ) -> Result<PD, ReidemeisterError> {
        if triangle.into_iter().collect::<BTreeSet<_>>().len() != 3 {
            return Err(ReidemeisterError::RepeatedR3Edge);
        }

        for &edge in &triangle {
            require_edge(occurrences, edge)?;
        }
        self.validate_triangle_face(occurrences, triangle)?;
        validate_r3_ordering(occurrences, triangle)?;

        self.apply_r3(triangle, occurrences)
    }

    /// Applies R3 without checking that the supplied edges bound a triangular face.
    pub fn r3_unchecked(&self, triangle: R3Move) -> Result<PD, ReidemeisterError> {
        if triangle.into_iter().collect::<BTreeSet<_>>().len() != 3 {
            return Err(ReidemeisterError::RepeatedR3Edge);
        }
        let occurrences = self.selected_edge_occurrences(triangle)?;
        self.r3_unchecked_with_occurrences(triangle, &occurrences)
    }

    /// Applies unchecked R3 using a previously calculated occurrence index.
    pub fn r3_unchecked_with_occurrences(
        &self,
        triangle: R3Move,
        occurrences: &EdgeOccurrences,
    ) -> Result<PD, ReidemeisterError> {
        if triangle.into_iter().collect::<BTreeSet<_>>().len() != 3 {
            return Err(ReidemeisterError::RepeatedR3Edge);
        }
        for &edge in &triangle {
            require_edge(occurrences, edge)?;
        }
        validate_r3_ordering(occurrences, triangle)?;

        self.apply_r3(triangle, occurrences)
    }

    fn apply_r3(
        &self,
        triangle: R3Move,
        occurrences: &EdgeOccurrences,
    ) -> Result<PD, ReidemeisterError> {
        let mut result = self.clone();

        // Keeping the triangle edges fixed and swapping each strand's outside ends
        // differs from the four-assignment rewrite only by rotating crossings 180°.
        for &edge in &triangle {
            let [first, second] = occurrences[&edge];
            let first_opposite = first.opposite();
            let second_opposite = second.opposite();
            let first_outside = self[first_opposite.crossing][first_opposite.slot];
            let second_outside = self[second_opposite.crossing][second_opposite.slot];

            result[first_opposite.crossing][first_opposite.slot] = second_outside;
            result[second_opposite.crossing][second_opposite.slot] = first_outside;
        }

        Ok(result)
    }

    /// Calculates the occurrence pair for every edge in a PD.
    pub fn edge_occurrences(&self) -> Result<EdgeOccurrences, ReidemeisterError> {
        let mut all = BTreeMap::<Edge, Vec<Dart>>::new();
        for (crossing, edges) in self.iter().enumerate() {
            for (slot, &edge) in edges.iter().enumerate() {
                all.entry(edge).or_default().push(Dart { crossing, slot });
            }
        }

        all.into_iter()
            .map(|(edge, darts)| occurrence_pair(edge, darts).map(|pair| (edge, pair)))
            .collect()
    }

    fn selected_edge_occurrences<const N: usize>(
        &self,
        edges: [Edge; N],
    ) -> Result<EdgeOccurrences, ReidemeisterError> {
        let mut selected = edges
            .into_iter()
            .map(|edge| (edge, Vec::new()))
            .collect::<BTreeMap<_, _>>();

        for (crossing, crossing_edges) in self.iter().enumerate() {
            for (slot, edge) in crossing_edges.iter().enumerate() {
                if let Some(darts) = selected.get_mut(edge) {
                    darts.push(Dart { crossing, slot });
                }
            }
        }

        selected
            .into_iter()
            .map(|(edge, darts)| {
                if darts.is_empty() {
                    Err(ReidemeisterError::EdgeNotFound { edge })
                } else {
                    occurrence_pair(edge, darts).map(|pair| (edge, pair))
                }
            })
            .collect()
    }
}

fn occurrence_pair(edge: Edge, darts: Vec<Dart>) -> Result<[Dart; 2], ReidemeisterError> {
    darts.try_into().map_err(
        |darts: Vec<Dart>| ReidemeisterError::InvalidEdgeMultiplicity {
            edge,
            occurrences: darts.len(),
        },
    )
}

fn require_edge(
    occurrences: &EdgeOccurrences,
    edge: Edge,
) -> Result<&[Dart; 2], ReidemeisterError> {
    occurrences
        .get(&edge)
        .ok_or(ReidemeisterError::EdgeNotFound { edge })
}

impl PD {
    fn edge_at(&self, dart: Dart) -> Result<Edge, ReidemeisterError> {
        self.get(dart.crossing)
            .and_then(|crossing| crossing.get(dart.slot))
            .copied()
            .ok_or(ReidemeisterError::InvalidDart {
                crossing: dart.crossing,
                slot: dart.slot,
            })
    }

    fn fresh_edge_labels<const N: usize>(&self) -> Result<[Edge; N], ReidemeisterError> {
        let largest = self.iter().flatten().copied().max().unwrap_or(0);
        let mut next = largest
            .checked_add(1)
            .ok_or(ReidemeisterError::EdgeLabelOverflow)?;
        let mut labels = Vec::with_capacity(N);

        for index in 0..N {
            labels.push(next);
            if index + 1 < N {
                next = next
                    .checked_add(1)
                    .ok_or(ReidemeisterError::EdgeLabelOverflow)?;
            }
        }

        Ok(labels
            .try_into()
            .unwrap_or_else(|_| unreachable!("label count matches the array length")))
    }

    /// Given one crossing (dart) of an edge, produce the other one
    fn mate(&self, occurrences: &EdgeOccurrences, dart: Dart) -> Dart {
        let edge = self[dart.crossing][dart.slot];
        let [first, second] = occurrences[&edge];
        if dart == first {
            second
        } else {
            first
        }
    }

    /// Walks around the face on the left of the dart
    fn walk_face(&self, occurrences: &EdgeOccurrences, start: Dart) -> Vec<Dart> {
        let mut face = Vec::new();
        let mut current = start;

        loop {
            face.push(current);
            let across_edge = self.mate(occurrences, current);
            current = Dart {
                crossing: across_edge.crossing,
                slot: (across_edge.slot + 3) % 4,
            };
            if current == start {
                return face;
            }

            debug_assert!(face.len() <= self.len() * 4);
        }
    }

    fn faces(&self, occurrences: &EdgeOccurrences) -> Vec<Vec<Dart>> {
        let mut remaining = self
            .iter()
            .enumerate()
            .flat_map(|(crossing, _)| (0..4).map(move |slot| Dart { crossing, slot }))
            .collect::<BTreeSet<_>>();
        let mut faces = Vec::new();

        while let Some(&start) = remaining.first() {
            let face = self.walk_face(occurrences, start);
            for dart in &face {
                remaining.remove(dart);
            }
            faces.push(face);
        }

        faces
    }

    fn walk_face_bounded(
        &self,
        occurrences: &EdgeOccurrences,
        start: Dart,
        max_len: usize,
    ) -> Option<Vec<Dart>> {
        let mut face = Vec::new();
        let mut current = start;

        loop {
            face.push(current);
            let edge = self[current.crossing][current.slot];
            let &[first, second] = occurrences.get(&edge)?;
            let across_edge = if current == first { second } else { first };
            current = Dart {
                crossing: across_edge.crossing,
                slot: (across_edge.slot + 3) % 4,
            };
            if current == start {
                return Some(face);
            }
            if face.len() == max_len {
                return None;
            }
        }
    }

    fn validate_triangle_face(
        &self,
        occurrences: &EdgeOccurrences,
        triangle: R3Move,
    ) -> Result<(), ReidemeisterError> {
        let triangle_set = triangle.into_iter().collect::<BTreeSet<_>>();
        let is_face = occurrences[&triangle[0]].iter().any(|&start| {
            self.walk_face_bounded(occurrences, start, 3)
                .is_some_and(|face| {
                    face.len() == 3
                        && face
                            .iter()
                            .map(|dart| self[dart.crossing][dart.slot])
                            .collect::<BTreeSet<_>>()
                            == triangle_set
                        && face
                            .iter()
                            .map(|dart| dart.crossing)
                            .collect::<BTreeSet<_>>()
                            .len()
                            == 3
                })
        });

        if is_face {
            Ok(())
        } else {
            Err(ReidemeisterError::NotATriangularFace { edges: triangle })
        }
    }
}

fn validate_r3_ordering(
    occurrences: &EdgeOccurrences,
    triangle: R3Move,
) -> Result<(), ReidemeisterError> {
    let mut over_counts = triangle.map(|edge| {
        occurrences[&edge]
            .iter()
            .filter(|dart| dart.slot % 2 == 1)
            .count()
    });
    over_counts.sort_unstable();

    // A valid R3 triangle has a bottom, middle, and top strand. A cyclic
    // over-under ordering would give one over-crossing to every strand.
    if over_counts == [0, 1, 2] {
        Ok(())
    } else {
        Err(ReidemeisterError::NotAnR3Move { edges: triangle })
    }
}

impl Dart {
    fn opposite(self) -> Dart {
        Dart {
            crossing: self.crossing,
            slot: (self.slot + 2) % 4,
        }
    }
}

fn swap_over_under(crossing: Crossing) -> Crossing {
    [crossing[1], crossing[2], crossing[3], crossing[0]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pd::writhe;
    use crate::test_support::jones;

    const TREFOIL: [Crossing; 3] = [[1, 5, 2, 4], [3, 1, 4, 6], [5, 3, 6, 2]];

    #[test]
    fn r1_adds_both_curl_crossings() {
        let pd: PD = TREFOIL.to_vec().into();
        let [positive, negative] = pd.r1(1).unwrap();

        assert_eq!(positive[1], [3, 7, 4, 6]);
        assert_eq!(positive[3], [1, 7, 8, 8]);
        assert_eq!(negative[3], [1, 8, 8, 7]);
        assert_valid_pd(&positive);
        assert_valid_pd(&negative);
        assert_eq!(face_count(&positive), face_count(&pd) + 1);
        assert_eq!(face_count(&negative), face_count(&pd) + 1);

        let mut changes = [
            writhe(&positive) - writhe(&pd),
            writhe(&negative) - writhe(&pd),
        ];
        changes.sort_unstable();
        assert_eq!(changes, [-1, 1]);
        assert_eq!(jones(&positive), jones(&pd));
        assert_eq!(jones(&negative), jones(&pd));
    }

    #[test]
    fn r2_adds_both_cancelling_crossing_pairs() {
        let pd: PD = TREFOIL.to_vec().into();
        let [first, second] = pd.r2(1, 3).unwrap();

        for moved in [&first, &second] {
            assert_valid_pd(moved);
            assert_eq!(moved.len(), pd.len() + 2);
            assert_eq!(face_count(moved), face_count(&pd) + 2);
            assert_eq!(writhe(moved), writhe(&pd));
            assert_eq!(jones(moved), jones(&pd));
        }
        assert_ne!(first, second);
    }

    #[test]
    fn possible_r2_moves_are_face_specific_and_applicable() {
        let pd: PD = TREFOIL.to_vec().into();
        let moves = pd.possible_r2_moves().unwrap();

        assert!(!moves.is_empty());
        assert!(moves.iter().all(|&placement| {
            let [first, second] = placement;
            pd[first.crossing][first.slot] != pd[second.crossing][second.slot]
                && pd.r2_unchecked(placement).is_ok()
        }));
    }

    #[test]
    fn unchecked_r2_uses_precomputed_face_darts() {
        let pd: PD = TREFOIL.to_vec().into();
        let placement = [
            Dart {
                crossing: 0,
                slot: 0,
            },
            Dart {
                crossing: 1,
                slot: 0,
            },
        ];
        let occurrences = pd.edge_occurrences().unwrap();

        assert_eq!(pd.r2_unchecked(placement), pd.r2(1, 3));
        assert_eq!(
            pd.r2_unchecked_with_occurrences(placement, &occurrences),
            pd.r2(1, 3)
        );
    }

    #[test]
    fn r2_rejects_edges_without_a_common_face() {
        let pd: PD = TREFOIL.to_vec().into();

        assert_eq!(
            pd.r2(1, 2),
            Err(ReidemeisterError::EdgesNotCofacial {
                first: 1,
                second: 2
            })
        );
    }

    #[test]
    fn r3_two_write_form_matches_rotated_form_and_is_an_involution() {
        let pd: PD = vec![[3, 4, 6, 1], [2, 1, 5, 4], [3, 2, 6, 5]].into();
        let moved = pd.r3([1, 2, 3]).unwrap();

        assert_eq!(moved, pd);
        assert_eq!(
            moved
                .iter()
                .map(|crossing| [crossing[2], crossing[3], crossing[0], crossing[1]])
                .collect::<PD>(),
            vec![[6, 1, 3, 4], [5, 4, 2, 1], [6, 5, 3, 2]].into()
        );
        assert_valid_pd(&moved);
        assert_eq!(face_count(&moved), face_count(&pd));
        assert_eq!(writhe(&moved), writhe(&pd));
        assert_eq!(jones(&moved), jones(&pd));
        assert_eq!(moved.r3([1, 2, 3]).unwrap(), pd);
    }

    #[test]
    fn possible_r3_moves_lists_each_valid_triangle_once() {
        let pd: PD = vec![[3, 4, 6, 1], [2, 1, 5, 4], [3, 2, 6, 5]].into();

        assert_eq!(pd.possible_r3_moves().unwrap(), vec![[1, 2, 3], [4, 5, 6]]);
    }

    #[test]
    fn unchecked_r3_skips_only_the_triangle_face_check() {
        let pd: PD = vec![[3, 4, 6, 1], [2, 1, 5, 4], [3, 2, 6, 5]].into();

        assert_eq!(
            pd.r3([2, 3, 4]),
            Err(ReidemeisterError::NotATriangularFace { edges: [2, 3, 4] })
        );
        assert!(pd.r3_unchecked([2, 3, 4]).is_ok());
    }

    #[test]
    fn r3_rejects_cyclic_over_under_ordering() {
        let pd: PD = vec![[1, 3, 4, 6], [2, 1, 5, 4], [3, 2, 6, 5]].into();

        assert_eq!(
            pd.r3([1, 2, 3]),
            Err(ReidemeisterError::NotAnR3Move { edges: [1, 2, 3] })
        );
    }

    #[test]
    fn moves_reject_malformed_edge_multiplicity() {
        let pd: PD = vec![[1, 2, 3, 4]].into();

        assert_eq!(
            pd.r1(1),
            Err(ReidemeisterError::InvalidEdgeMultiplicity {
                edge: 1,
                occurrences: 1
            })
        );
    }

    #[test]
    fn default_moves_index_only_the_edges_they_need() {
        let r1_pd: PD = vec![[1, 2, 1, 3]].into();
        assert!(r1_pd.r1(1).is_ok());

        let mut r2_pd: PD = TREFOIL.to_vec().into();
        r2_pd.push([20, 21, 22, 23]);
        let placement = [
            Dart {
                crossing: 0,
                slot: 0,
            },
            Dart {
                crossing: 1,
                slot: 0,
            },
        ];
        assert!(r2_pd.r2_unchecked(placement).is_ok());

        let mut r3_pd: PD = vec![[3, 4, 6, 1], [2, 1, 5, 4], [3, 2, 6, 5]].into();
        r3_pd.push([20, 21, 22, 23]);
        assert!(r3_pd.r3([1, 2, 3]).is_ok());
    }

    #[test]
    fn checked_moves_accept_a_reusable_occurrence_index() {
        let pd: PD = TREFOIL.to_vec().into();
        let occurrences = pd.edge_occurrences().unwrap();
        assert_eq!(pd.r1_with_occurrences(1, &occurrences), pd.r1(1));
        assert_eq!(pd.r2_with_occurrences(1, 3, &occurrences), pd.r2(1, 3));

        let pd: PD = vec![[3, 4, 6, 1], [2, 1, 5, 4], [3, 2, 6, 5]].into();
        let occurrences = pd.edge_occurrences().unwrap();
        assert_eq!(
            pd.r3_with_occurrences([1, 2, 3], &occurrences),
            pd.r3([1, 2, 3])
        );
    }

    fn assert_valid_pd(pd: &PD) {
        pd.edge_occurrences().unwrap();
    }

    fn face_count(pd: &PD) -> usize {
        let occurrences = pd.edge_occurrences().unwrap();
        let mut remaining = pd
            .iter()
            .enumerate()
            .flat_map(|(crossing, _)| (0..4).map(move |slot| Dart { crossing, slot }))
            .collect::<BTreeSet<_>>();
        let mut count = 0;

        while let Some(&start) = remaining.first() {
            for dart in pd.walk_face(&occurrences, start) {
                remaining.remove(&dart);
            }
            count += 1;
        }
        count
    }
}
