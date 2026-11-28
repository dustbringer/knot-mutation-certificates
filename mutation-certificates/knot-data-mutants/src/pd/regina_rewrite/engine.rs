use super::certificate::{append_move, diagram_key, CertificateMove};
use super::diagram::SignatureOptions;
use super::link::{Link, Moves};
use super::moves::{simplify, simplify_with, MoveFamily};
use super::regina::regina_signature;
use super::{checked_ceiling, Error, Result};
use knot_data::pd::PD;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, serde::Serialize)]
pub struct Knot {
    pub id: u64,
    #[serde(serialize_with = "hex")]
    pub signature: Vec<u8>,
    pub pd: PD,
    #[serde(serialize_with = "hex")]
    pub source_signature: Vec<u8>,
    pub first_height: i32,
}

fn hex<S: serde::Serializer>(bytes: &[u8], serializer: S) -> std::result::Result<S::Ok, S::Error> {
    use std::fmt::Write;
    let mut text = String::with_capacity(2 * bytes.len());
    for byte in bytes {
        write!(&mut text, "{byte:02x}").unwrap();
    }
    serializer.serialize_str(&text)
}

pub struct Progress {
    pub exhausted: bool,
}

pub struct Batch {
    pub items: Vec<Knot>,
    pub progress: Progress,
}

pub struct Statistics {
    pub ceiling: usize,
    pub diagrams: u64,
    pub reduced: u64,
    pub steps: u64,
    pub exhausted: bool,
}

struct State {
    signature: Vec<u8>,
    crossings: usize,
    done: u8,
    cursors: [u64; 5],
    queued: bool,
}

#[derive(Clone, Copy)]
struct Entry {
    index: usize,
    priority: usize,
}

/// Sequential Regina-style search. Both registries distinguish mirrors.
pub struct Rewrite {
    height: i32,
    ceiling: usize,
    states: Vec<State>,
    state_ids: BTreeMap<Vec<u8>, usize>,
    parents: Option<Vec<(usize, MoveFamily)>>,
    knots: Vec<Knot>,
    knot_signatures: BTreeSet<Vec<u8>>,
    returned: usize,
    steps: u64,
    heap: Vec<Entry>,
    active: Option<usize>,
}

impl Rewrite {
    pub fn in_memory(seed: &PD, height: i32, certificates: bool) -> Result<Self> {
        let ceiling = height_ceiling(seed.len(), height)?;
        let key = signature(seed)?;
        let knot = reduced_knot(&key, height, 1)?;
        let mut search = Self {
            height,
            ceiling,
            states: Vec::new(),
            state_ids: BTreeMap::new(),
            parents: certificates.then(Vec::new),
            knot_signatures: BTreeSet::from([knot.signature.clone()]),
            knots: vec![knot],
            returned: 0,
            steps: 0,
            heap: Vec::new(),
            active: None,
        };
        search.insert_state(key, seed.len(), None);
        Ok(search)
    }

    fn insert_state(
        &mut self,
        signature: Vec<u8>,
        crossings: usize,
        parent: Option<(usize, MoveFamily)>,
    ) {
        let index = self.states.len();
        let priority = signature.len();
        self.state_ids.insert(signature.clone(), index);
        self.states.push(State {
            signature,
            crossings,
            done: 0,
            cursors: [0; 5],
            queued: true,
        });
        if let (Some(parents), Some(parent)) = (&mut self.parents, parent) {
            parents.push(parent);
        }
        push(&mut self.heap, Entry { index, priority });
    }

    pub fn increase_height(&mut self, height: i32) -> Result<()> {
        if height < self.height {
            return Err(Error::Height);
        }
        if height == self.height {
            return Ok(());
        }
        self.ceiling = height_ceiling(self.states[0].crossings, height)?;
        self.height = height;
        // Requeue sources in discovery order to preserve the heap tie order.
        for (index, state) in self.states.iter_mut().enumerate() {
            if Some(index) != self.active
                && !state.queued
                && next_family(state, self.ceiling).is_some()
            {
                state.queued = true;
                push(
                    &mut self.heap,
                    Entry {
                        index,
                        priority: state.signature.len(),
                    },
                );
            }
        }
        Ok(())
    }

    pub fn advance(&mut self, budget: u64) -> Result<Progress> {
        self.advance_to(budget, None)
    }

    fn advance_to(&mut self, budget: u64, wanted: Option<usize>) -> Result<Progress> {
        let start = self.steps;
        let has_work = |this: &Self| {
            this.steps - start < budget && wanted.map_or(true, |end| this.knots.len() < end)
        };
        while has_work(self) {
            let index = match self.active {
                Some(index) => index,
                None => {
                    let Some(entry) = pop(&mut self.heap) else {
                        break;
                    };
                    self.active = Some(entry.index);
                    self.states[entry.index].queued = false;
                    entry.index
                }
            };
            let moves = Moves::new(Link::from_signature(&self.states[index].signature)?);
            while has_work(self) {
                let state = &self.states[index];
                let Some(family) = next_family(state, self.ceiling) else {
                    break;
                };
                let cursor = state.cursors[family];
                let total = moves.len(family);
                if cursor < total {
                    if let Some(link) = moves.candidate(family, cursor) {
                        let key = signature(&link.pd())?;
                        if !self.state_ids.contains_key(&key) {
                            let knot =
                                reduced_knot(&key, self.height, self.knots.len() as u64 + 1)?;
                            self.insert_state(
                                key,
                                link.signs.len(),
                                Some((index, MoveFamily::ALL[family])),
                            );
                            if self.knot_signatures.insert(knot.signature.clone()) {
                                self.knots.push(knot);
                            }
                        }
                    }
                    self.states[index].cursors[family] += 1;
                }
                // Empty move families also consume one slot, matching the search order.
                let state = &mut self.states[index];
                if state.cursors[family] == total {
                    state.done |= 1 << family;
                }
                self.steps += 1;
            }
            if next_family(&self.states[index], self.ceiling).is_none() {
                self.active = None;
            }
        }
        Ok(Progress {
            exhausted: self.active.is_none() && self.heap.is_empty(),
        })
    }

    /// Calculate a page and keep its output pending until it is acknowledged.
    pub fn peek_knots(&mut self, n: usize, budget: u64) -> Result<Batch> {
        let end = self.returned.saturating_add(n);
        let progress = self.advance_to(budget, Some(end))?;
        Ok(Batch {
            items: self.knots[self.returned..end.min(self.knots.len())].to_vec(),
            progress,
        })
    }

    pub fn acknowledge_knots(&mut self, id: u64) -> Result<()> {
        if id <= self.returned as u64 || id > self.knots.len() as u64 {
            return Err(Error::Limit);
        }
        self.returned = id as usize;
        Ok(())
    }

    pub fn certificate(&self, seed: &PD, knot: &Knot) -> Result<Vec<CertificateMove>> {
        let parents = self.parents.as_ref().ok_or(Error::CertificateUnavailable)?;
        let mut source = *self
            .state_ids
            .get(&knot.source_signature)
            .ok_or(Error::CertificateUnavailable)?;
        if signature(seed)? != self.states[0].signature {
            return Err(Error::CertificateUnavailable);
        }
        let mut trace = Vec::new();
        while source > 0 {
            let (parent, family) = parents[source - 1];
            trace.push((family, self.states[source].signature.as_slice()));
            source = parent;
        }
        // Translate the canonical search moves onto the concrete PD sequence.
        let mut pd = seed.clone();
        let mut path = Vec::with_capacity(trace.len());
        for (family, key) in trace.into_iter().rev() {
            let target = diagram_key(&Link::from_signature(key)?.pd())?;
            append_move(&mut pd, family, &target, &mut path)?;
        }
        let source = Link::from_signature(&knot.source_signature)?.pd();
        simplify_with(&source, |family, reduced| {
            append_move(&mut pd, family, &diagram_key(reduced)?, &mut path)
        })?;
        if diagram_key(&pd)? != diagram_key(&knot.pd)? {
            return Err(Error::CertificateTarget);
        }
        Ok(path)
    }

    pub fn statistics(&self) -> Statistics {
        Statistics {
            ceiling: self.ceiling,
            diagrams: self.states.len() as u64,
            reduced: self.knots.len() as u64,
            steps: self.steps,
            exhausted: self.active.is_none() && self.heap.is_empty(),
        }
    }

    #[cfg(test)]
    pub fn seen_knots(&self) -> &[Knot] {
        &self.knots
    }

    #[cfg(test)]
    pub(super) fn raw_keys(&self) -> impl Iterator<Item = &[u8]> {
        self.states.iter().map(|state| state.signature.as_slice())
    }
}

fn height_ceiling(original: usize, height: i32) -> Result<usize> {
    let height = usize::try_from(height).map_err(|_| Error::Height)?;
    checked_ceiling(original, height)
}

fn next_family(state: &State, ceiling: usize) -> Option<usize> {
    MoveFamily::ALL
        .iter()
        .enumerate()
        .position(|(index, family)| {
            state.done & (1 << index) == 0 && state.crossings + family.added_crossings() <= ceiling
        })
}

fn signature(pd: &PD) -> Result<Vec<u8>> {
    regina_signature(pd, SignatureOptions::default())
}

fn reduced_knot(key: &[u8], height: i32, id: u64) -> Result<Knot> {
    // Canonical strand numbering makes the deterministic reduction repeatable.
    let reduced = simplify(&Link::from_signature(key)?.pd())?;
    let signature = signature(&reduced)?;
    Ok(Knot {
        id,
        pd: Link::from_signature(&signature)?.pd(),
        signature,
        source_signature: key.to_vec(),
        first_height: height,
    })
}

// This heap uses the same tie order as Regina's libstdc++ priority queue.
fn push(heap: &mut Vec<Entry>, entry: Entry) {
    let hole = heap.len();
    heap.push(entry);
    sift_up(heap, hole, entry);
}

fn sift_up(heap: &mut [Entry], mut hole: usize, entry: Entry) {
    while hole > 0 {
        let parent = (hole - 1) / 2;
        let old = heap[parent];
        if old.priority <= entry.priority {
            break;
        }
        heap[hole] = old;
        hole = parent;
    }
    heap[hole] = entry;
}

fn pop(heap: &mut Vec<Entry>) -> Option<Entry> {
    let value = heap.pop()?;
    let length = heap.len();
    if length == 0 {
        return Some(value);
    }
    let result = heap[0];
    let mut hole = 0;
    let mut right = 2;
    while right < length {
        let child = if heap[right].priority > heap[right - 1].priority {
            right - 1
        } else {
            right
        };
        heap[hole] = heap[child];
        hole = child;
        right = 2 * (hole + 1);
    }
    if right == length {
        heap[hole] = heap[right - 1];
        hole = right - 1;
    }
    sift_up(heap, hole, value);
    Some(result)
}

#[cfg(test)]
mod heap_tests {
    use super::*;

    #[test]
    fn heap_ties_and_priorities_match_the_cpp_priority_queue_fixture() {
        // Expected traces were obtained independently with libstdc++.
        for (priorities, expected) in [
            (vec![3, 3, 3, 3, 3, 3, 3], vec![1, 3, 6, 7, 5, 2, 4]),
            (vec![4, 2, 3, 2, 5, 3, 2, 4], vec![2, 7, 4, 3, 6, 1, 8, 5]),
        ] {
            let mut heap = Vec::new();
            for (i, priority) in priorities.into_iter().enumerate() {
                push(
                    &mut heap,
                    Entry {
                        index: i + 1,
                        priority,
                    },
                );
            }
            let mut actual = Vec::new();
            while let Some(entry) = pop(&mut heap) {
                actual.push(entry.index);
            }
            assert_eq!(actual, expected);
        }
    }
}
