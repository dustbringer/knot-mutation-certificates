use knot_data::pd::mutants::{
    get_4_tangle_mutations, get_4_tangles, get_boundary, remove_complement_tangles, tangle_complement,
};
use knot_data::pd::{mirror, orient, sort_knot, Edge, PD};
use std::collections::BTreeSet;
use std::env;
use std::io::{self, Read};

struct Args {
    input: String,
    include_original: bool,
    include_mirror: bool,
}

#[derive(serde::Serialize)]
struct MutantOutput<'a> {
    source: &'a str,
    /// Selected tangle before mutation.
    original_tangle: PD,
    /// Pre-mutation boundary edge labels in the order returned by `get_boundary`.
    original_tangle_boundary: Vec<Edge>,
    /// Already mutated; join with `complement_tangle` using the shared edge labels.
    tangle: PD,
    complement_tangle: PD,
    /// Indices 0, 1, 2 match `get_4_tangle_mutations(tangle, knot_len, false)`.
    mutation: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    original_pd: Option<&'a PD>,
}

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args = parse_args()?;
    let knot: PD = serde_json::from_str(args.input.trim())
        .map_err(|err| format!("failed to parse PD JSON: {err}"))?;

    print_mutants("knot", &knot, args.include_original);
    if args.include_mirror {
        print_mutants("mirror", &mirror(&knot), args.include_original);
    }

    Ok(())
}

fn print_mutants(source: &str, knot: &PD, include_original: bool) {
    for mutant in mutant_outputs(source, knot, include_original) {
        println!(
            "{}",
            serde_json::to_string(&mutant).expect("mutant should serialize as JSON")
        );
    }
}

fn mutant_outputs<'a>(
    source: &'a str,
    knot: &'a PD,
    include_original: bool,
) -> Vec<MutantOutput<'a>> {
    // The original is metadata only; always exclude original-equivalent results.
    let mut seen = BTreeSet::from([sort_knot(&orient(knot))]);
    let mut outputs = Vec::new();
    for original_tangle in remove_complement_tangles(&get_4_tangles(knot)) {
        let complement = tangle_complement(knot, &original_tangle);
        for (mutation, tangle) in get_4_tangle_mutations(&original_tangle, knot.len(), false)
            .into_iter()
            .enumerate()
        {
            let mut combined = complement.clone();
            combined.extend(tangle.iter().copied());
            // Normalize only for deduplication, preserving shared labels in both parts.
            if seen.insert(sort_knot(&orient(&combined))) {
                outputs.push(MutantOutput {
                    source,
                    original_tangle: original_tangle.clone(),
                    original_tangle_boundary: get_boundary(&original_tangle),
                    tangle,
                    complement_tangle: complement.clone(),
                    mutation,
                    original_pd: include_original.then_some(knot),
                });
            }
        }
    }
    outputs
}

fn parse_args() -> Result<Args, String> {
    let mut include_original = false;
    let mut include_mirror = false;
    let args = env::args()
        .skip(1)
        .filter(|arg| {
            if arg == "--include-original" || arg == "--with-original" {
                include_original = true;
                false
            } else if arg == "--mirror" {
                include_mirror = true;
                false
            } else {
                true
            }
        })
        .collect::<Vec<_>>();

    let input = if args.len() == 1 && args[0] == "-" {
        let mut input = String::new();
        io::stdin()
            .read_to_string(&mut input)
            .map_err(|err| format!("failed to read stdin: {err}"))?;
        input
    } else if args.is_empty() || args.iter().any(|arg| arg.starts_with('-')) {
        return Err(usage());
    } else {
        args.join(" ")
    };

    Ok(Args {
        input,
        include_original,
        include_mirror,
    })
}

fn usage() -> String {
    "usage: cargo run --example mutants -- [--include-original] [--mirror] '<pd-json>'\n       cargo run --example mutants -- [--include-original] [--mirror] - < pd.json\n\nonly mutants of the input knot are printed by default; --mirror also prints mutants of its mirror; each JSON row includes source, original_tangle (before mutation), original_tangle_boundary (before mutation, in get_boundary order), tangle (already mutated), complement_tangle, and mutation (0-2); join tangle and complement_tangle to reconstruct the mutant; --include-original adds original_pd to every row (the mirrored input for mirror rows) without printing a separate original row".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use knot_data::pd::mutants::mutant_knots_with_sources;

    fn example_knot() -> PD {
        vec![
            [1, 7, 2, 6],
            [3, 10, 4, 11],
            [5, 3, 6, 2],
            [7, 1, 8, 12],
            [9, 4, 10, 5],
            [11, 9, 12, 8],
        ]
        .into()
    }

    #[test]
    fn output_tangles_reconstruct_shared_mutants() {
        let knot = example_knot();
        for (source, original) in [("knot", knot.clone()), ("mirror", mirror(&knot))] {
            let expected = mutant_knots_with_sources(&original, false);
            let outputs = mutant_outputs(source, &original, false);
            let tangles = remove_complement_tangles(&get_4_tangles(&original));

            assert_eq!(outputs.len(), 12);
            assert_eq!(outputs.len(), expected.len());
            for (output, expected) in outputs.iter().zip(expected) {
                let original_tangle = &tangles[expected.tangle_index];
                assert_eq!(output.source, source);
                assert_eq!(output.mutation, expected.mutation_index);
                assert_eq!(
                    output.tangle,
                    get_4_tangle_mutations(original_tangle, original.len(), false)[output.mutation]
                );
                assert_eq!(
                    output.complement_tangle,
                    tangle_complement(&original, original_tangle)
                );

                let mut combined = output.complement_tangle.clone();
                combined.extend(output.tangle.iter().copied());
                assert_eq!(sort_knot(&orient(&combined)), expected.knot);
            }
        }
    }

    #[test]
    fn include_original_only_adds_metadata_to_every_json_row() {
        let knot = example_knot();
        for (source, original) in [("knot", knot.clone()), ("mirror", mirror(&knot))] {
            let outputs = mutant_outputs(source, &original, false);
            let with_original = mutant_outputs(source, &original, true);
            assert!(!outputs.is_empty());
            assert_eq!(outputs.len(), with_original.len());

            for (output, with_original) in outputs.iter().zip(&with_original) {
                let json = serde_json::to_value(output).unwrap();
                assert!(json["tangle"].is_array());
                assert!(json["complement_tangle"].is_array());
                assert!(json.get("pd").is_none());
                assert!(json.get("original_pd").is_none());

                let mut with_original = serde_json::to_value(with_original).unwrap();
                assert_eq!(with_original["original_pd"], serde_json::json!(original));
                with_original.as_object_mut().unwrap().remove("original_pd");
                assert_eq!(with_original, json);
            }
        }
    }

    #[test]
    fn include_original_does_not_emit_a_standalone_original() {
        for knot in [PD::new(), vec![[1, 2, 3, 4]].into()] {
            assert!(mutant_outputs("knot", &knot, false).is_empty());
            assert!(mutant_outputs("knot", &knot, true).is_empty());
        }
    }
}
