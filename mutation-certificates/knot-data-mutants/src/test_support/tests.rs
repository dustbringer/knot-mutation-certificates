use crate::pd::PD;
use crate::test_support::{jones, poly::*};
use num_rational::Rational64;
use num_traits::ToPrimitive;

fn power_to_json_key(power: Power) -> String {
    if *power.denom() == 1 {
        power.numer().to_string()
    } else {
        let f = power
            .to_f64()
            .expect("Rational64 should always convert to f64");
        let mut s = format!("{f}");
        if s == "-0" {
            s = "0".to_string();
        }
        s
    }
}

fn sorted_stringify(poly: &PolyBase) -> String {
    let parts = poly
        .iter()
        .filter(|(_, v)| **v != 0)
        .map(|(k, v)| format!("\"{}\":{}", power_to_json_key(*k), v))
        .collect::<Vec<_>>();
    format!("{{{}}}", parts.join(","))
}

#[test]
fn empty_knot_jones_is_one() {
    assert_eq!(jones(&PD::new()).get(&power_from_i64(0)), Some(&1));
}

#[test]
fn add_aligns_shifts() {
    let a = Poly::new(power_from_i64(-1), [(power_from_i64(0), 1)].into());
    let b = Poly::new(power_from_i64(1), [(power_from_i64(0), 2)].into());
    assert_eq!(
        sorted_stringify(&poly_to_poly_base(&dumb_add(&a, &b))),
        "{\"-1\":1,\"1\":2}"
    );
}

#[test]
fn rescale_allows_rational_powers() {
    let p = Poly::from_terms([(4, 1)]);
    let p = deg_rescale(&p, Rational64::new(-1, 4));
    assert_eq!(sorted_stringify(&poly_to_poly_base(&p)), "{\"-1\":1}");
}
