use super::poly::{
    deg_rescale, is_zero, one, poly_base_to_poly, poly_prod, poly_sum, poly_to_poly_base,
    power_from_i64, Poly, PolyBase,
};
use knot_data::pd::{sort_knot, writhe, Edge, PD};
use num_rational::Rational64;
use std::collections::{BTreeMap, BTreeSet};

pub fn replace_e(src: Edge, dst: Edge, k: &PD) -> PD {
    k.iter()
        .map(|x| x.map(|e| if e == src { dst } else { e }))
        .collect()
}

pub fn connect(src: Edge, dst: Edge, k: &PD) -> PD {
    replace_e(src.max(dst), src.min(dst), k)
}

pub fn breakdown(c: &Poly, k: &PD) -> Vec<(Poly, PD)> {
    if is_zero(c) {
        return Vec::new();
    }
    if k.is_empty() {
        return vec![(c.clone(), k.clone())];
    }

    let x = k[0];
    let x_set_len = x.into_iter().collect::<BTreeSet<_>>().len();
    let k_tail = k.iter().skip(1).copied().collect::<PD>();

    if x_set_len == 4 {
        let k1 = connect(x[3], x[2], &connect(x[1], x[0], &k_tail));
        let k2 = connect(x[3], x[0], &connect(x[2], x[1], &k_tail));
        vec![
            (poly_prod(&[c.clone(), Poly::from_terms([(1, 1)])]), k1),
            (poly_prod(&[c.clone(), Poly::from_terms([(-1, 1)])]), k2),
        ]
    } else if x_set_len == 3 {
        let x_rot = if x[1] == x[2] || x[2] == x[3] {
            [x[2], x[3], x[0], x[1]]
        } else {
            x
        };
        if x_rot[0] == x_rot[1] {
            vec![(
                poly_prod(&[c.clone(), Poly::from_terms([(3, -1)])]),
                connect(x_rot[3], x_rot[2], &k_tail),
            )]
        } else {
            vec![(
                poly_prod(&[c.clone(), Poly::from_terms([(-3, -1)])]),
                connect(x_rot[2], x_rot[1], &k_tail),
            )]
        }
    } else if x[0] == x[1] {
        let mut factors = vec![c.clone(), Poly::from_terms([(3, -1)])];
        if !k_tail.is_empty() {
            factors.push(Poly::from_terms([(2, -1), (-2, -1)]));
        } else {
            factors.push(one());
        }
        vec![(poly_prod(&factors), k_tail)]
    } else {
        let mut factors = vec![c.clone(), Poly::from_terms([(-3, -1)])];
        if !k_tail.is_empty() {
            factors.push(Poly::from_terms([(2, -1), (-2, -1)]));
        } else {
            factors.push(one());
        }
        vec![(poly_prod(&factors), k_tail)]
    }
}

pub fn kauffman_bracket(k_in: &PD) -> PolyBase {
    let mut output_knots = breakdown(&one(), k_in);
    while output_knots.iter().map(|(_, k)| k.len()).sum::<usize>() > 0 {
        output_knots = output_knots
            .iter()
            .flat_map(|(c, k)| breakdown(c, k))
            .collect();

        let mut grouped: BTreeMap<String, (Vec<Poly>, PD)> = BTreeMap::new();
        for (p, k) in output_knots {
            let sorted = sort_knot(&k);
            let hash = format!("{sorted:?}");
            grouped
                .entry(hash)
                .or_insert_with(|| (Vec::new(), sorted))
                .0
                .push(p);
        }
        output_knots = grouped
            .into_values()
            .map(|(ps, k)| (poly_sum(&ps), k))
            .collect();
    }

    poly_to_poly_base(&poly_sum(
        &output_knots
            .iter()
            .map(|(c, _)| c.clone())
            .collect::<Vec<_>>(),
    ))
}

pub fn jones(k: &PD) -> PolyBase {
    if k.is_empty() {
        return [(power_from_i64(0), 1)].into();
    }

    let w = writhe(k);
    let sign = if w.abs() % 2 == 0 { 1 } else { -1 };
    let pre = poly_prod(&[
        poly_base_to_poly([(power_from_i64(3 * -w), sign)].into()),
        poly_base_to_poly(kauffman_bracket(k)),
    ]);
    poly_to_poly_base(&deg_rescale(&pre, Rational64::new(-1, 4)))
}
