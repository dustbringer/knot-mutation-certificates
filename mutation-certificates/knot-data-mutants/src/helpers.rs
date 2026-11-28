pub fn remove_dupe<T, F>(xs: &[T], mut eq: F) -> Vec<T>
where
    T: Clone,
    F: FnMut(&T, &T) -> bool,
{
    xs.iter()
        .enumerate()
        .filter_map(|(i, curr)| {
            let occurs_elsewhere = xs
                .iter()
                .enumerate()
                .any(|(j, oth)| i != j && eq(curr, oth));
            if occurs_elsewhere {
                None
            } else {
                Some(curr.clone())
            }
        })
        .collect()
}

pub fn remove_dupe_occurrence<T, F>(xs: &[T], mut eq: F) -> Vec<T>
where
    T: Clone,
    F: FnMut(&T, &T) -> bool,
{
    xs.iter()
        .enumerate()
        .filter_map(|(i, curr)| {
            let seen_before = xs.iter().take(i).any(|prev| eq(curr, prev));
            if seen_before {
                None
            } else {
                Some(curr.clone())
            }
        })
        .collect()
}

pub fn mod_i64(n: i64, m: i64) -> i64 {
    ((n % m) + m) % m
}
