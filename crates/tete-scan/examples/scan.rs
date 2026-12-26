//! Scans this PC and prints what was found. Changes nothing.
//!
//! `scan [en] [targets] [stop=MILLISECONDS]`

use std::error::Error;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use tete_core::{Area, Finding, Lang};
use tete_platform::host::SystemHost;
use tete_scan::{Event, scan};

fn main() -> Result<(), Box<dyn Error>> {
    let options: Vec<String> = std::env::args().skip(1).collect();
    let has = |name: &str| options.iter().any(|option| option == name);
    let lang = if has("en") { Lang::En } else { Lang::Vi };
    let stop_after = options
        .iter()
        .find_map(|option| option.strip_prefix("stop="))
        .map(str::parse)
        .transpose()?
        .map(Duration::from_millis);

    let events = Mutex::new(Vec::new());
    let stop = AtomicBool::new(false);
    let start = Instant::now();
    std::thread::scope(|threads| {
        if let Some(wait) = stop_after {
            let stop = &stop;
            threads.spawn(move || {
                std::thread::sleep(wait);
                stop.store(true, Ordering::Relaxed);
            });
        }
        scan(&SystemHost, SystemTime::now(), 0, &stop, &|event| {
            if let Ok(mut events) = events.lock() {
                events.push((start.elapsed(), event));
            }
        });
    });

    let returned = start.elapsed();

    let events = events.into_inner()?;
    let mut entered: Option<(Area, Duration)> = None;
    let mut first = None;
    for (at, event) in &events {
        if !matches!(event, Event::Found(_))
            && let Some((area, since)) = entered
        {
            println!("== {area:?}: {} ms", (*at - since).as_millis());
        }
        match event {
            Event::Entered(area) => entered = Some((*area, *at)),
            Event::Found(finding) => {
                first.get_or_insert(*at);
                print(finding, lang, has("targets"));
            }
            Event::Finished(summary) => println!("{summary:?} after {} ms", at.as_millis()),
        }
    }
    if let Some(first) = first {
        println!("first finding after {} ms", first.as_millis());
    }
    if let (Some(wait), Some((end, _))) = (stop_after, events.last()) {
        println!(
            "finished {} ms and returned {} ms after the stop",
            end.saturating_sub(wait).as_millis(),
            returned.saturating_sub(wait).as_millis()
        );
    }
    Ok(())
}

fn print(finding: &Finding, lang: Lang, targets: bool) {
    println!(
        "[{:?}] {} | {} | {} | {} | {}",
        finding.group,
        finding.id,
        finding.name.get(lang),
        lang.size(finding.bytes),
        lang.many(finding.files, "file", "file", "files"),
        finding.reason.get(lang),
    );
    println!("    {}", finding.about.get(lang));
    for evidence in &finding.evidence {
        println!("    {} {}", if evidence.supports { '+' } else { '-' }, evidence.text.get(lang));
    }
    println!("    > {}", finding.outcome.get(lang));
    for part in &finding.largest {
        println!("    * {}, {}", part.name, lang.size(part.bytes));
    }
    println!("    {} targets, {:?}", finding.targets.len(), finding.action);
    if targets {
        for target in &finding.targets {
            println!("      {} {}", lang.size(target.bytes), target.path.display());
        }
    }
}
