use std::time::{Duration, Instant};

use serde_json::json;
use statementproof_made_up_statements::draw_pages;

use crate::home_server::HomeServer;

const STATEMENTS: usize = 120;
const PAGES: usize = 5;
const ROWS_ON_A_PAGE: usize = 40;
const IDLE: Duration = Duration::from_secs(10);
const TICKS_A_SECOND: u32 = 100;

fn large_statement(number: usize) -> Vec<u8> {
    let (year, month) = (2016 + number / 12, number % 12 + 1);
    let rows = PAGES * ROWS_ON_A_PAGE;
    let facts = format!(
        "Statement period: {year}-{month:02}-01 – {year}-{month:02}-28\n\
        Account number: **** **** **** 1234\n\
        Previous balance|New balance|Minimum payment\n\
        $0.00|${rows}.00|$10.00\n"
    );
    let page = |page: usize| {
        let facts = if page == 0 { facts.as_str() } else { "" };
        let rows = (0..ROWS_ON_A_PAGE).map(|row| {
            let day = (page * ROWS_ON_A_PAGE + row) * 28 / rows + 1;
            let date = format!("{year}-{month:02}-{day:02}");
            format!("{date}|{date}|SYNTHETIC SHOP {page} {row}|$1.00\n")
        });
        let columns = "Trans date|Post date|Description|Amount (CAD)\n";
        format!("{facts}{columns}{}", rows.collect::<String>())
    };
    draw_pages(&(0..PAGES).map(page).collect::<Vec<_>>())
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
fn the_server_meets_its_targets_on_two_processors_and_two_gigabytes() {
    let server = HomeServer::new();
    for number in 0..STATEMENTS {
        server.write(&format!("{number}.pdf"), large_statement(number));
    }
    let key = server.make_key();

    let (assistant, startup) = server.start(&key);
    let (measured, before) = (Instant::now(), processor_ticks(&server));
    std::thread::sleep(IDLE);
    let ticks = processor_ticks(&server) - before;
    let idle_processor = f64::from(ticks) / f64::from(TICKS_A_SECOND);
    let idle_processor = 100.0 * idle_processor / measured.elapsed().as_secs_f64();
    let idle_memory = megabytes(&server, "VmRSS:");
    let started = Instant::now();
    let pages_read = assistant.read_every_page();
    let exported = assistant.ask("export_statements", &json!({}));
    let reading = started.elapsed();
    let peak_memory = megabytes(&server, "VmHWM:");

    println!(
        "startup {startup:.1?}, idle {idle_memory} MB and {idle_processor:.1} % of a processor, \
        {STATEMENTS} statements with {PAGES} pages each read and exported in {reading:.1?} \
        with a peak of {peak_memory} MB"
    );
    assert_eq!(exported["exports"].as_array().unwrap().len(), STATEMENTS);
    assert_eq!(pages_read, STATEMENTS * PAGES);
    assert!(startup < Duration::from_secs(5));
    assert!(idle_memory < 100);
    assert!(idle_processor < 1.0);
    assert!(reading < Duration::from_secs(60));
    assert!(peak_memory < 512);
}
