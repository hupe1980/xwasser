//! How long reading, checking and writing take: `cargo bench`.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

#[path = "../tests/common/mod.rs"]
mod common;

use std::hint::black_box;
use std::time::Instant;

use common::{complete, result};
use xwasser::{Version, check, read};

/// Parameters with a limit and some without.
const PARAMETERS: [&str; 10] =
    ["15015", "12005", "12006", "15025", "15038", "12025", "15001", "15007", "15008", "12022"];

fn report(results: usize) -> Vec<u8> {
    let mut report = complete(Version::V1_0_1);
    for number in 2..=results {
        let parameter = PARAMETERS[number % PARAMETERS.len()];
        report
            .add("probe[1]/analyseergebnisParameter", result(number, parameter, "", "0.002", "1310"))
            .unwrap();
    }
    report.write().unwrap()
}

/// The middle time of many runs, in microseconds.
fn measure(runs: usize, mut work: impl FnMut()) -> f64 {
    let mut times: Vec<f64> = (0..runs)
        .map(|_| {
            let start = Instant::now();
            work();
            start.elapsed().as_secs_f64() * 1e6
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[runs / 2]
}

fn main() {
    println!("results      size     read    check     edit+write   (µs, median)");
    for (results, runs) in [(1, 501), (50, 501), (5_000, 21)] {
        let xml = report(results);
        let parsed = read(&xml).unwrap();
        let reading = measure(runs, || drop(black_box(read(black_box(&xml)))));
        let checking = measure(runs, || drop(black_box(check(black_box(&parsed)))));
        let mut edited = parsed.clone();
        let writing = measure(runs, || {
            edited.set("titel", "Neu").unwrap();
            drop(black_box(edited.write()));
        });
        println!("{results:7} {:7} kB {reading:8.0} {checking:8.0} {writing:14.0}", xml.len() / 1000);
    }
}
