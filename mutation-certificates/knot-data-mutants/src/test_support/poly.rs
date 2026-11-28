use num_rational::Rational64;
use num_traits::Zero;
use std::collections::BTreeMap;

pub type Power = Rational64;
pub type PolyBase = BTreeMap<Power, i64>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Poly {
    pub shift: Power,
    pub terms: PolyBase,
}

impl Poly {
    pub fn new(shift: Power, terms: PolyBase) -> Self {
        Self { shift, terms }
    }

    pub fn from_terms(terms: impl IntoIterator<Item = (i64, i64)>) -> Self {
        let terms = terms
            .into_iter()
            .map(|(p, c)| (power_from_i64(p), c))
            .collect();
        Self::new(Power::zero(), terms)
    }
}

pub fn power_from_i64(n: i64) -> Power {
    Rational64::from_integer(n)
}

pub fn poly_to_poly_base(p: &Poly) -> PolyBase {
    let mut res = PolyBase::new();
    for (&k, &v) in &p.terms {
        if v != 0 {
            res.insert(k + p.shift, v);
        }
    }
    res
}

pub fn poly_base_to_poly(p: PolyBase) -> Poly {
    Poly::new(Power::zero(), p)
}

pub fn one() -> Poly {
    Poly::from_terms([(0, 1)])
}

pub fn zero() -> Poly {
    Poly::from_terms([(0, 0)])
}

pub fn is_zero(p: &Poly) -> bool {
    p.terms.values().all(|&v| v == 0)
}

pub fn deg_rescale(p: &Poly, scale: Power) -> Poly {
    let terms = p.terms.iter().map(|(&k, &v)| (k * scale, v)).collect();
    Poly::new(p.shift * scale, terms)
}

pub fn dumb_mult(p1: &Poly, p2: &Poly) -> Poly {
    let mut r = PolyBase::new();
    r.insert(Power::zero(), 0);
    for (&k1, &v1) in &p1.terms {
        if v1 == 0 {
            continue;
        }
        for (&k2, &v2) in &p2.terms {
            if v2 == 0 {
                continue;
            }
            *r.entry(k1 + k2).or_insert(0) += v1 * v2;
        }
    }
    Poly::new(p1.shift + p2.shift, r)
}

pub fn dumb_add(p1: &Poly, p2: &Poly) -> Poly {
    let (base, other) = if p1.shift <= p2.shift {
        (p1, p2)
    } else {
        (p2, p1)
    };
    let diff = other.shift - base.shift;
    let mut r = base.terms.clone();
    for (&k, &v) in &other.terms {
        if v != 0 {
            *r.entry(k + diff).or_insert(0) += v;
        }
    }
    Poly::new(base.shift, r)
}

pub fn karatsuba(p1: &Poly, p2: &Poly) -> Poly {
    dumb_mult(p1, p2)
}

pub fn poly_prod(ps: &[Poly]) -> Poly {
    match ps.split_first() {
        None => one(),
        Some((first, rest)) => rest.iter().fold(first.clone(), |acc, p| karatsuba(&acc, p)),
    }
}

pub fn poly_sum(ps: &[Poly]) -> Poly {
    match ps.split_first() {
        None => zero(),
        Some((first, rest)) => rest.iter().fold(first.clone(), |acc, p| dumb_add(&acc, p)),
    }
}
