//! Oriented half-strand moves following Regina's link/rewrite.cpp and
//! link/reidemeister.cpp. Crossing c has strand IDs 2*c (under), 2*c+1 (over).

use super::{Error, Result};
use knot_data::pd::PD;

#[derive(Clone, Debug)]
pub(super) struct Link {
    pub signs: Vec<i8>,
    pub next: Vec<usize>,
    prev: Vec<usize>,
}

impl Link {
    pub fn from_signature(bytes: &[u8]) -> Result<Self> {
        let mut bits = Reader { bytes, position: 0 };
        let first = bits.integer(8)?;
        let (n, width) = if first < 128 {
            (first, usize::BITS as usize - first.leading_zeros() as usize)
        } else {
            let width = first & 127;
            if width == 0 || width > usize::BITS as usize {
                return Err(Error::Encoding("integer width"));
            }
            (bits.integer(width)?, width)
        };
        if n == 0 {
            if bytes != [0] {
                return Err(Error::Encoding("zero-crossing payload"));
            }
            return Ok(Self {
                signs: Vec::new(),
                next: Vec::new(),
                prev: Vec::new(),
            });
        }
        if n > (i32::MAX as usize - 4) / 2 {
            return Err(Error::Encoding("crossing count exceeds PD labels"));
        }
        let payload = n
            .checked_mul(4 + width)
            .and_then(|v| v.checked_add(bits.position))
            .ok_or(Error::Encoding("size overflow"))?;
        if (payload + 7) / 8 != bytes.len() {
            return Err(Error::Encoding("payload length"));
        }
        let visits: Vec<_> = (0..2 * n).map(|_| bits.integer(1)).collect::<Result<_>>()?;
        let over: Vec<_> = (0..n).map(|_| bits.integer(1)).collect::<Result<_>>()?;
        let signs: Vec<_> = (0..n)
            .map(|_| bits.integer(1).map(|v| if v == 1 { 1 } else { -1 }))
            .collect::<Result<_>>()?;
        let mut seen = vec![0; n];
        let mut unused = 0;
        let mut sequence = Vec::with_capacity(2 * n);
        for first_visit in visits {
            let c = if first_visit != 0 {
                let c = unused;
                unused += 1;
                c
            } else {
                bits.integer(width)?
            };
            if c >= n || seen[c] != usize::from(first_visit == 0) {
                return Err(Error::Encoding("crossing visits"));
            }
            sequence.push(2 * c + (over[c] ^ seen[c]));
            seen[c] += 1;
        }
        if unused != n || seen.iter().any(|&v| v != 2) {
            return Err(Error::Encoding("missing crossing visits"));
        }
        while bits.position < bytes.len() * 8 {
            if bits.integer(1)? != 0 {
                return Err(Error::Encoding("nonzero padding"));
            }
        }
        let mut link = Self {
            signs,
            next: vec![0; 2 * n],
            prev: vec![0; 2 * n],
        };
        for i in 0..sequence.len() {
            link.join(sequence[i], sequence[(i + 1) % sequence.len()]);
        }
        Ok(link)
    }

    pub fn pd(&self) -> PD {
        (0..self.signs.len())
            .map(|c| {
                let under_in = (self.prev[2 * c] + 1) as i32;
                let under_out = (2 * c + 1) as i32;
                let over_in = (self.prev[2 * c + 1] + 1) as i32;
                let over_out = (2 * c + 2) as i32;
                if self.signs[c] > 0 {
                    [under_in, over_out, under_out, over_in]
                } else {
                    [under_in, over_in, under_out, over_out]
                }
            })
            .collect()
    }

    fn join(&mut self, from: usize, to: usize) {
        self.next[from] = to;
        self.prev[to] = from;
    }

    fn erase(&self, removed: &[usize]) -> Self {
        let retained: Vec<_> = (0..self.signs.len())
            .filter(|c| !removed.contains(c))
            .collect();
        let mut mapping = vec![0; self.next.len()];
        let mut link = Self {
            signs: Vec::with_capacity(retained.len()),
            next: vec![0; 2 * retained.len()],
            prev: vec![0; 2 * retained.len()],
        };
        for (new, &old) in retained.iter().enumerate() {
            link.signs.push(self.signs[old]);
            mapping[2 * old] = 2 * new;
            mapping[2 * old + 1] = 2 * new + 1;
        }
        for &c in &retained {
            for strand in [2 * c, 2 * c + 1] {
                let mut next = self.next[strand];
                while removed.contains(&(next / 2)) {
                    next = self.next[next];
                }
                link.join(mapping[strand], mapping[next]);
            }
        }
        link
    }

    fn remove_r1(&self, c: usize) -> Option<Self> {
        (self.next[2 * c] == 2 * c + 1 || self.next[2 * c + 1] == 2 * c).then(|| self.erase(&[c]))
    }

    fn remove_r2(&self, c: usize) -> Option<Self> {
        let arc = 2 * c + 1;
        let to = self.next[arc];
        if to % 2 != 1 || self.signs[c] == self.signs[to / 2] {
            return None;
        }
        let a = arc ^ 1;
        let b = to ^ 1;
        (self.next[a] == b || self.prev[a] == b).then(|| self.erase(&[c, to / 2]))
    }

    fn add_r1(&self, arc: usize, side: usize, sign: i8) -> Self {
        let mut link = self.clone();
        let under = link.next.len();
        let over = under + 1;
        link.signs.push(sign);
        link.next.extend([0, 0]);
        link.prev.extend([0, 0]);
        let (first, second) = if (side == 0 && sign > 0) || (side == 1 && sign < 0) {
            (under, over)
        } else {
            (over, under)
        };
        if self.next.is_empty() {
            link.join(first, second);
            link.join(second, first);
        } else {
            link.join(arc, first);
            link.join(first, second);
            link.join(second, self.next[arc]);
        }
        link
    }

    fn add_r2(
        &self,
        upper: usize,
        upper_side: usize,
        lower: usize,
        lower_side: usize,
    ) -> Option<Self> {
        if upper == lower {
            return None;
        }
        let mut link = self.clone();
        let pos = link.signs.len();
        let neg = pos + 1;
        link.signs.extend([1, -1]);
        link.next.extend([0; 4]);
        link.prev.extend([0; 4]);
        // The opposite arc's face side determines which crossing comes first
        // on this arc. Graft the two over-strands, then the two under-strands.
        let (a, b) = if lower_side == 0 {
            (2 * pos + 1, 2 * neg + 1)
        } else {
            (2 * neg + 1, 2 * pos + 1)
        };
        link.join(upper, a);
        link.join(a, b);
        link.join(b, self.next[upper]);
        let (a, b) = if upper_side == 1 {
            (2 * pos, 2 * neg)
        } else {
            (2 * neg, 2 * pos)
        };
        link.join(lower, a);
        link.join(a, b);
        link.join(b, self.next[lower]);
        Some(link)
    }

    fn r3(&self, c: usize, side: usize) -> Option<Self> {
        if self.next[2 * c + 1] % 2 != 1 {
            return None;
        }
        let mut s = [0; 4];
        let mut forward = [false; 4];
        s[0] = 2 * c + 1;
        forward[0] = true;
        for i in 1..4 {
            let previous = forward[i - 1];
            s[i] = (if previous {
                self.next[s[i - 1]]
            } else {
                self.prev[s[i - 1]]
            }) ^ 1;
            let same = side == s[i] % 2;
            // Turning around the triangle can reverse the direction along the
            // next edge; the crossing sign and selected side determine this.
            forward[i] = same == (previous == (self.signs[s[i] / 2] > 0));
        }
        if s[3] != s[0]
            || !forward[3]
            || s[0] / 2 == s[1] / 2
            || s[0] / 2 == s[2] / 2
            || s[1] / 2 == s[2] / 2
            || (s[0] % 2 == s[1] % 2 && s[1] % 2 == s[2] % 2)
        {
            return None;
        }
        let mut link = self.clone();
        for i in 0..3 {
            let (first, second) = if forward[i] {
                (s[i], link.next[s[i]])
            } else {
                (link.prev[s[i]], s[i])
            };
            let before = link.prev[first];
            if before == second {
                continue;
            }
            let after = link.next[second];
            link.join(before, second);
            link.join(second, first);
            link.join(first, after);
        }
        Some(link)
    }

    /// Next directed edge-side around the left face, in Regina's walk order.
    fn face_next(&self, incidence: usize) -> usize {
        let arc = incidence / 2;
        let forward = incidence % 2 == 0;
        let reference = if forward { arc } else { self.next[arc] };
        let reference = (if forward {
            self.next[reference]
        } else {
            self.prev[reference]
        }) ^ 1;
        let next_forward = (self.signs[reference / 2] > 0)
            == (if forward {
                reference % 2 == 0
            } else {
                reference % 2 == 1
            });
        let arc = if next_forward {
            reference
        } else {
            self.prev[reference]
        };
        2 * arc + usize::from(!next_forward)
    }
}

/// All move families use the same crossing/strand/side/sign loop order as
/// Regina. Face cycles and prefix counts keep R2 enumeration linear in memory.
pub(super) struct Moves {
    link: Link,
    faces: Vec<Vec<usize>>,
    location: Vec<(usize, usize)>,
    prefix: Vec<u64>,
}

impl Moves {
    pub fn new(link: Link) -> Self {
        let mut faces = Vec::new();
        let mut location = vec![(usize::MAX, 0); 2 * link.next.len()];
        for start in 0..location.len() {
            if location[start].0 != usize::MAX {
                continue;
            }
            let mut face = Vec::new();
            let mut current = start;
            loop {
                location[current] = (faces.len(), face.len());
                face.push(current);
                current = link.face_next(current);
                if current == start {
                    break;
                }
            }
            faces.push(face);
        }
        let mut prefix = vec![0];
        for &(face, _) in &location {
            prefix.push(prefix.last().unwrap() + faces[face].len() as u64 - 1);
        }
        Self {
            link,
            faces,
            location,
            prefix,
        }
    }

    pub fn len(&self, family: usize) -> u64 {
        let n = self.link.signs.len() as u64;
        match family {
            0 | 1 => n,
            2 => 2 * n,
            3 if n == 0 => 2,
            3 => 8 * n,
            4 => *self.prefix.last().unwrap(),
            _ => unreachable!(),
        }
    }

    pub fn candidate(&self, family: usize, cursor: u64) -> Option<Link> {
        let i = cursor as usize;
        match family {
            0 => self.link.remove_r1(i),
            1 => self.link.remove_r2(i),
            2 => self.link.r3(i / 2, i % 2),
            3 if self.link.signs.is_empty() => {
                Some(self.link.add_r1(0, 0, if i == 0 { 1 } else { -1 }))
            }
            3 => Some(self.link.add_r1(
                2 * (i / 8) + (i / 4) % 2,
                (i / 2) % 2,
                if i % 2 == 0 { -1 } else { 1 },
            )),
            4 => {
                let start = self.prefix.partition_point(|&p| p <= cursor) - 1;
                let offset = (cursor - self.prefix[start]) as usize + 1;
                let (face, position) = self.location[start];
                let end = self.faces[face][(position + offset) % self.faces[face].len()];
                self.link.add_r2(start / 2, start % 2, end / 2, end % 2)
            }
            _ => unreachable!(),
        }
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    position: usize,
}
impl Reader<'_> {
    fn integer(&mut self, width: usize) -> Result<usize> {
        if width > usize::BITS as usize
            || self
                .position
                .checked_add(width)
                .map_or(true, |n| n > self.bytes.len() * 8)
        {
            return Err(Error::Encoding("truncated bits"));
        }
        let mut value = 0;
        for shift in 0..width {
            value |=
                usize::from((self.bytes[self.position / 8] >> (self.position % 8)) & 1) << shift;
            self.position += 1;
        }
        Ok(value)
    }
}
