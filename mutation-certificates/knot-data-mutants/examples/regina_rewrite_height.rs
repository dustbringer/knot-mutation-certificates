//! RAM-only enumeration of reduced representatives first reachable at height h.
//! Every lower height is exhausted before any requested-height result is emitted.

#[path = "../src/pd/regina_rewrite/mod.rs"]
mod regina_rewrite;

#[cfg(test)]
#[path = "../src/test_support/mod.rs"]
mod test_support;

use knot_data::pd::PD;
use regina_rewrite::{CertificateMove, Knot, Rewrite};
use std::io::{self, Read, Write};

const USAGE: &str = "regina_rewrite_height --pd '<PD JSON>' --height <h> [--start <n>] [--end <n|inf>] [--pd-only|--certificates] [--quiet]\nUses RAM and distinguishes mirrors. Exhausts all lower heights, reducing both lower-height and requested-height diagrams by R1/R2, then prints only representatives new at h. Select zero-based positions [start,end) in this filtered list. Defaults: start 0, end inf (exhaust the list). --pd-only prints one PD array per line without metadata. --certificates adds a replayable move list to each result. Height must be finite and nonnegative. Use --pd - for stdin.";
const WORK_WINDOW: u64 = 10_000;
const PAGE_SIZE: usize = 256;

struct Args {
    pd: String,
    height: i32,
    range: OutputRange,
    format: OutputFormat,
    quiet: bool,
}

#[derive(Clone, Copy)]
enum OutputFormat {
    Full,
    PdOnly,
    Certificates,
}

#[derive(serde::Serialize)]
struct CertifiedKnot<'a> {
    #[serde(flatten)]
    knot: &'a Knot,
    certificate: Vec<CertificateMove>,
}

#[derive(Clone, Copy, Debug, Default)]
struct OutputRange {
    start: u64,
    end: Option<u64>,
}

impl OutputRange {
    fn is_empty(self) -> bool {
        self.end == Some(self.start)
    }

    fn validate(self) -> Result<(), &'static str> {
        if self.end.is_some_and(|end| end < self.start) {
            Err("--end must be greater than or equal to --start")
        } else {
            Ok(())
        }
    }
}

#[derive(Debug, serde::Serialize)]
struct Report {
    original_crossings: usize,
    height: i32,
    ceiling: usize,
    distinguish_mirrors: bool,
    excluded_lower: u64,
    start: u64,
    end: Option<u64>,
    skipped: u64,
    emitted: u64,
    diagrams: u64,
    reduced: u64,
    steps: u64,
    exhausted: bool,
}

fn arguments() -> Result<Option<Args>, String> {
    let mut pd = None;
    let mut height = None;
    let mut range = OutputRange::default();
    let mut pd_only = false;
    let mut certificates = false;
    let mut quiet = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                eprintln!("{USAGE}");
                return Ok(None);
            }
            "--quiet" => quiet = true,
            "--pd-only" => pd_only = true,
            "--certificates" => certificates = true,
            "--distinguish-mirrors" => {}
            "--merge-mirrors" => return Err("this rewrite always distinguishes mirrors".into()),
            "--pd" | "--height" | "--start" | "--end" => {
                let value = args
                    .next()
                    .ok_or_else(|| format!("missing value for {arg}"))?;
                match arg.as_str() {
                    "--pd" => pd = Some(value),
                    "--height" => {
                        let parsed = value
                            .parse::<i32>()
                            .map_err(|_| "height must be a finite nonnegative integer")?;
                        if parsed < 0 {
                            return Err("height must be a finite nonnegative integer".into());
                        }
                        height = Some(parsed);
                    }
                    "--start" => {
                        range.start = value
                            .parse()
                            .map_err(|_| "--start must be a nonnegative integer")?
                    }
                    "--end" => {
                        range.end = if value == "inf" {
                            None
                        } else {
                            Some(
                                value
                                    .parse()
                                    .map_err(|_| "--end must be a nonnegative integer or inf")?,
                            )
                        }
                    }
                    _ => unreachable!(),
                }
            }
            _ => return Err(format!("unknown argument {arg}\n{USAGE}")),
        }
    }
    range.validate()?;
    let format = if certificates {
        if pd_only {
            return Err("--certificates requires result metadata".into());
        }
        OutputFormat::Certificates
    } else if pd_only {
        OutputFormat::PdOnly
    } else {
        OutputFormat::Full
    };
    Ok(Some(Args {
        pd: pd.ok_or_else(|| format!("--pd is required\n{USAGE}"))?,
        height: height.ok_or_else(|| format!("--height is required\n{USAGE}"))?,

        range,
        format,
        quiet,
    }))
}

fn generate(
    pd: &PD,
    height: i32,
    range: OutputRange,
    format: OutputFormat,
    output: &mut impl Write,
) -> Result<Report, Box<dyn std::error::Error>> {
    range.validate()?;
    if height < 0 {
        return Err("height must be a finite nonnegative integer".into());
    }
    if pd
        .len()
        .checked_add(height as usize)
        .filter(|&n| n <= (i32::MAX as usize - 4) / 2)
        .is_none()
    {
        return Err("height exceeds the PD crossing limit".into());
    }
    let mut search = Rewrite::in_memory(pd, 0, matches!(format, OutputFormat::Certificates))?;

    // The same search retains raw states and reduced signatures as its ceiling
    // rises. Complete every lower level so later filtering has a full baseline.
    for lower in 0..height {
        search.increase_height(lower)?;
        while !search.advance(WORK_WINDOW)?.exhausted {}
    }
    let excluded_lower = if height == 0 {
        0
    } else {
        search.statistics().reduced
    };
    if excluded_lower != 0 {
        // Skip the entire lower-height result prefix without copying another
        // signature set. Its registry stays available to deduplicate new forms.
        search.acknowledge_knots(excluded_lower)?;
    }
    search.increase_height(height)?;

    let mut emitted = 0;
    let mut position = 0;
    while !range.is_empty() && range.end.map_or(true, |end| position < end) {
        // Bound the request itself so a finite end stops calculation once
        // that prefix is found, without expanding the rest of this height.
        let page_size = range.end.map_or(PAGE_SIZE as u64, |end| {
            (end - position).min(PAGE_SIZE as u64)
        }) as usize;
        let batch = search.peek_knots(page_size, WORK_WINDOW)?;
        for knot in &batch.items {
            if position >= range.start {
                match format {
                    OutputFormat::Full => serde_json::to_writer(&mut *output, knot)?,
                    OutputFormat::PdOnly => serde_json::to_writer(&mut *output, &knot.pd)?,
                    OutputFormat::Certificates => {
                        let certificate = search.certificate(pd, knot)?;
                        serde_json::to_writer(&mut *output, &CertifiedKnot { knot, certificate })?;
                    }
                }
                writeln!(output)?;
                emitted += 1;
            }
            position += 1;
        }
        output.flush()?;
        if let Some(last) = batch.items.last() {
            search.acknowledge_knots(last.id)?;
        } else if batch.progress.exhausted {
            break;
        }
        // Empty work windows can still have unfinished moves. Exhausted work
        // can also have a result backlog, so drain it before returning.
    }

    let statistics = search.statistics();
    Ok(Report {
        original_crossings: pd.len(),
        height,
        ceiling: statistics.ceiling,
        distinguish_mirrors: true,
        excluded_lower,
        start: range.start,
        end: range.end,
        skipped: position - emitted,
        emitted,
        diagrams: statistics.diagrams,
        reduced: statistics.reduced,
        steps: statistics.steps,
        exhausted: statistics.exhausted,
    })
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let Some(mut args) = arguments()? else {
        return Ok(());
    };
    if args.pd == "-" {
        args.pd.clear();
        io::stdin().read_to_string(&mut args.pd)?;
    }
    let pd = serde_json::from_str(&args.pd)?;
    let mut output = io::BufWriter::new(io::stdout().lock());
    let report = generate(&pd, args.height, args.range, args.format, &mut output)?;
    if !args.quiet {
        eprintln!("{}", serde_json::to_string(&report)?);
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn trefoil() -> PD {
        vec![[1, 5, 2, 4], [3, 1, 4, 6], [5, 3, 6, 2]].into()
    }

    fn results(pd: &PD, height: i32) -> (Report, Vec<serde_json::Value>) {
        ranged_results(pd, height, OutputRange::default())
    }

    fn ranged_results(
        pd: &PD,
        height: i32,
        range: OutputRange,
    ) -> (Report, Vec<serde_json::Value>) {
        let mut output = Vec::new();
        let report = generate(pd, height, range, OutputFormat::Full, &mut output).unwrap();
        let records = String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        (report, records)
    }

    fn signature_set(records: &[serde_json::Value]) -> BTreeSet<String> {
        records
            .iter()
            .map(|r| r["signature"].as_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn retained_certificates_replay_to_the_same_reduced_results() {
        let curl: PD = vec![[13, 13, 29, 29]].into();
        let trefoil: PD = trefoil()
            .iter()
            .rev()
            .map(|c| c.map(|e| 3 * e + 90))
            .collect();
        for (seed, height) in [(&curl, 0), (&trefoil, 1), (&trefoil, 3)] {
            let mut output = Vec::new();
            let report = generate(
                seed,
                height,
                OutputRange::default(),
                OutputFormat::Certificates,
                &mut output,
            )
            .unwrap();
            let (plain_report, plain) = results(seed, height);
            assert!(report.distinguish_mirrors);
            assert_eq!(report.steps, plain_report.steps);
            assert_eq!(report.emitted, plain_report.emitted);
            assert!(report.emitted > 0);
            let mut replayed = Vec::new();
            for line in String::from_utf8(output).unwrap().lines() {
                let mut row: serde_json::Value = serde_json::from_str(line).unwrap();
                let moves: Vec<CertificateMove> = serde_json::from_value(
                    row.as_object_mut().unwrap().remove("certificate").unwrap(),
                )
                .unwrap();
                let target = serde_json::from_value(row["pd"].clone()).unwrap();
                assert!(!moves.is_empty());
                regina_rewrite::verify_certificate(seed, &target, height as usize, &moves).unwrap();
                replayed.push(row);
            }
            assert_eq!(replayed, plain);
        }
    }

    #[test]
    fn target_output_equals_full_reduced_set_minus_all_lower_heights() {
        let pd = trefoil();
        let mut lower = BTreeSet::new();
        for height in 0..=3 {
            let (report, records) = results(&pd, height);
            let mut reference = Rewrite::in_memory(&pd, height, false).unwrap();
            while !reference.advance(WORK_WINDOW).unwrap().exhausted {}
            let all: BTreeSet<_> = reference
                .seen_knots()
                .iter()
                .map(|k| {
                    serde_json::to_value(k).unwrap()["signature"]
                        .as_str()
                        .unwrap()
                        .to_owned()
                })
                .collect();
            let expected = all.difference(&lower).cloned().collect();
            assert_eq!(signature_set(&records), expected);
            assert!(records.iter().all(|r| r["first_height"] == height));
            assert_eq!(report.excluded_lower, lower.len() as u64);
            assert_eq!(report.emitted, records.len() as u64);
            assert_eq!(report.reduced, report.excluded_lower + report.emitted);
            assert!(report.exhausted);
            lower.extend(all);
        }
    }

    #[test]
    fn a_height_can_produce_no_new_reduced_representatives() {
        let (report, records) = results(&trefoil(), 2);
        assert!(records.is_empty());
        assert_eq!(report.excluded_lower, 2);
        assert_eq!(report.emitted, 0);
        assert_eq!(report.ceiling, 5);
        assert_eq!(report.diagrams, 71);
        assert!(generate(
            &PD::new(),
            i32::MAX,
            OutputRange::default(),
            OutputFormat::Full,
            &mut Vec::new()
        )
        .is_err());
    }

    #[test]
    fn both_sides_are_r1_r2_reduced_and_height_uses_the_original_pd_size() {
        let curl: PD = vec![[1, 1, 2, 2]].into();
        let (report, records) = results(&curl, 1);
        assert!(records.is_empty());
        assert_eq!(report.excluded_lower, 1);

        let pd = trefoil();
        let placement = pd.possible_r2_moves().unwrap()[0];
        let expanded = pd.r2_unchecked(placement).unwrap()[0].clone();
        let (report, records) = results(&expanded, 1);
        assert_eq!((report.original_crossings, report.ceiling), (5, 6));
        assert_eq!(report.excluded_lower, 2);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0]["pd"].as_array().unwrap().len(), 6);
    }

    #[test]
    fn mirror_policy_applies_to_the_reduced_keys() {
        let pd = trefoil();
        let mirror: PD = pd.iter().map(|c| [c[0], c[3], c[2], c[1]]).collect();
        let (_, a) = results(&pd, 0);
        let (_, b) = results(&mirror, 0);
        assert_ne!(signature_set(&a), signature_set(&b));
    }

    #[test]
    fn ranges_match_slices_and_a_finite_end_stops_calculation_early() {
        let pd = trefoil();
        let expanded = pd.r2_unchecked(pd.possible_r2_moves().unwrap()[0]).unwrap()[0].clone();
        let (full_report, all) = results(&expanded, 0);
        assert_eq!(all.len(), 2);
        for (start, end) in [
            (0, Some(0)),
            (0, Some(1)),
            (1, Some(1)),
            (1, Some(2)),
            (1, None),
            (2, None),
            (5, Some(10)),
            (0, Some(100)),
        ] {
            let (report, rows) = ranged_results(&expanded, 0, OutputRange { start, end });
            let first = (start as usize).min(all.len());
            let last = end.map_or(all.len(), |end| (end as usize).min(all.len()));
            assert_eq!(rows, all[first..last]);
            assert_eq!(
                report.skipped,
                if end == Some(start) {
                    0
                } else {
                    start.min(all.len() as u64)
                }
            );
            assert_eq!(report.emitted, rows.len() as u64);
            if end == Some(1) {
                assert!(report.steps < full_report.steps);
                assert!(!report.exhausted);
            }
        }
    }

    #[test]
    fn range_positions_are_relative_to_the_list_after_lower_height_exclusion() {
        let (report, first) = ranged_results(
            &trefoil(),
            1,
            OutputRange {
                start: 0,
                end: Some(1),
            },
        );
        assert_eq!(report.excluded_lower, 1);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0]["first_height"], 1);
        assert_eq!(first[0]["id"], 2);
        let (report, tail) = ranged_results(
            &trefoil(),
            1,
            OutputRange {
                start: 1,
                end: None,
            },
        );
        assert!(tail.is_empty());
        assert_eq!(report.skipped, 1);
        assert!(report.exhausted);
    }

    #[test]
    fn reversed_ranges_are_rejected_before_calculation_or_output() {
        let mut output = Vec::new();
        assert!(generate(
            &trefoil(),
            3,
            OutputRange {
                start: 2,
                end: Some(1)
            },
            OutputFormat::Full,
            &mut output
        )
        .is_err());
        assert!(output.is_empty());
    }
}
