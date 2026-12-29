use std::fmt::Write;
use std::time::{Duration, Instant};

use serde_json::json;

use crate::home_server::HomeServer;

const ROWS: usize = 100_000;
const IDLE: Duration = Duration::from_secs(10);
const TICKS_A_SECOND: u32 = 100;

fn large_csv() -> String {
    let mut csv = "Transaction Date,Posting Date,Description,Debit (CAD),Credit (CAD)\n".to_owned();
    for row in 0..ROWS {
        let (month, day) = (row / 28 % 12 + 1, row % 28 + 1);
        let (dollars, cents) = (row % 900 + 1, row % 100);
        writeln!(
            csv,
            "2026-{month:02}-{day:02},2026-{month:02}-{day:02},SYNTHETIC SHOP {row},{dollars}.{cents:02},"
        )
        .unwrap();
    }
    csv
}

fn megabytes(server: &HomeServer, field: &str) -> u32 {
    let status = server.process_information("status");
    let line = status.lines().find(|line| line.starts_with(field)).unwrap();
    let kilobytes: u32 = line.split_whitespace().nth(1).unwrap().parse().unwrap();
    kilobytes.div_ceil(1024)
}

fn processor_ticks(server: &HomeServer) -> u32 {
    let statistics = server.process_information("stat");
    let (_, numbers) = statistics.rsplit_once(") ").unwrap();
    let ticks = numbers.split(' ').skip(11).take(2);
    ticks.map(|ticks| ticks.parse::<u32>().unwrap()).sum()
}

#[test]
#[ignore = "needs Docker and the image from docker compose build"]
fn the_server_meets_its_targets_on_two_processors_and_four_gigabytes() {
    let server = HomeServer::new();
    server.write("large.csv", large_csv());
    let key = server.make_key();

    let (assistant, startup) = server.start(&key);
    let (measured, before) = (Instant::now(), processor_ticks(&server));
    std::thread::sleep(IDLE);
    let ticks = processor_ticks(&server) - before;
    let idle_processor = f64::from(ticks) / f64::from(TICKS_A_SECOND);
    let idle_processor = 100.0 * idle_processor / measured.elapsed().as_secs_f64();
    let idle_memory = megabytes(&server, "VmRSS:");
    let started = Instant::now();
    let status = assistant.process();
    let large_csv = started.elapsed();
    let peak_memory = megabytes(&server, "VmHWM:");
    let waiting = assistant.ask("list_review_items", &json!({}));

    println!(
        "startup {startup:.1?}, idle {idle_memory} MB and {idle_processor:.1} % of a processor, \
        {ROWS} CSV rows in {large_csv:.1?} with a peak of {peak_memory} MB"
    );
    assert_eq!(status["finished"], 1);
    assert_eq!(waiting["items"][0]["causes"], json!(["pdf_missing"]));
    assert!(startup < Duration::from_secs(5));
    assert!(idle_memory < 100);
    assert!(idle_processor < 1.0);
    assert!(large_csv < Duration::from_secs(10));
    assert!(peak_memory < 512);
}
