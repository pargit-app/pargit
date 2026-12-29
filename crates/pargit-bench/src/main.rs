//! Runs Pargit and Fork the same way on one repository and measures them (ADR 0001, decision 6):
//! warm startup to the window and to the first rows, memory after the history loads,
//! and a scripted scroll timed by PresentMon.
//! With `--diff <revision>`, Pargit opens that commit's diff instead,
//! and the run times its first screen and its syntax colors, and scrolls the diff;
//! Fork has no command-line way to open a commit, so it is left out (ADR 0001, Results So Far).
//!
//! `cargo run --release -p pargit-bench -- --repo <path> --pargit <pargit.exe> --fork <Fork.exe> --presentmon <PresentMon.exe>`

// Off Windows only the tests use these modules.
#![cfg_attr(not(windows), allow(dead_code))]

mod presentmon;
mod rows;
mod stats;

#[cfg(windows)]
mod run;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() -> anyhow::Result<()> {
    windows_main::main()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("pargit-bench measures Windows apps and runs only on Windows.");
    std::process::exit(1);
}

#[cfg(windows)]
mod windows_main {
    use std::ffi::OsString;
    use std::fmt::Write as _;
    use std::path::PathBuf;
    use std::time::Duration;

    use anyhow::{Context as _, Result, bail};

    use crate::rows::Region;
    use crate::run::{App, Colors, Options, QUIET_SHARE, QUIET_WINDOW, Report, measure};
    use crate::stats::{ScrollStats, missed_refresh_threshold};
    use crate::win;

    const USAGE: &str = "usage: pargit-bench --repo <path> --pargit <exe> --fork <exe> --presentmon <exe> \
                         [--only pargit|fork] [--diff <revision>] [--launches 5] [--settle-seconds 10] \
                         [--scroll-seconds 5] [--wheel-delta 40] [--out bench-results]";

    pub fn main() -> Result<()> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.len() % 2 == 1 {
            bail!("every option takes a value\n{USAGE}");
        }
        let (mut repo, mut pargit, mut fork, mut presentmon, mut only, mut diff) =
            (None, None, None, None, None, None);
        let mut options = Options {
            launches: 5,
            settle: Duration::from_secs(10),
            scroll: Duration::from_secs(5),
            wheel_delta: 40,
            presentmon: PathBuf::new(),
            out: PathBuf::from("bench-results"),
        };
        for pair in args.chunks(2) {
            let (flag, given) = (pair[0].as_str(), pair[1].as_str());
            let seconds = |given: &str| -> Result<Duration> {
                Ok(Duration::from_secs(given.parse().context(flag.to_owned())?))
            };
            match flag {
                "--repo" => repo = Some(PathBuf::from(given)),
                "--pargit" => pargit = Some(PathBuf::from(given)),
                "--fork" => fork = Some(PathBuf::from(given)),
                "--presentmon" => presentmon = Some(PathBuf::from(given)),
                "--only" if ["pargit", "fork"].contains(&given) => only = Some(given.to_owned()),
                "--only" => bail!("--only takes pargit or fork\n{USAGE}"),
                "--diff" => diff = Some(given.to_owned()),
                "--launches" => options.launches = given.parse().context("--launches")?,
                "--settle-seconds" => options.settle = seconds(given)?,
                "--scroll-seconds" => options.scroll = seconds(given)?,
                "--wheel-delta" => options.wheel_delta = given.parse().context("--wheel-delta")?,
                "--out" => options.out = PathBuf::from(given),
                other => bail!("unknown option {other}\n{USAGE}"),
            }
        }
        if options.settle < Duration::from_secs(1) {
            bail!(
                "--settle-seconds must be at least 1, so that the app lays out at its maximized size first"
            );
        }
        if options.launches == 0 {
            bail!("--launches must be at least 1, since the first launch is discarded");
        }
        let repo = repo.with_context(|| format!("--repo is required\n{USAGE}"))?;
        options.presentmon =
            presentmon.with_context(|| format!("--presentmon is required\n{USAGE}"))?;
        std::fs::create_dir_all(&options.out)
            .with_context(|| format!("creating {}", options.out.display()))?;

        if diff.is_some() && only.as_deref() == Some("fork") {
            bail!("--diff measures Pargit only, since Fork cannot be told which commit to open");
        }
        let mut apps = Vec::new();
        if only.as_deref() != Some("fork") {
            let exe = pargit.with_context(|| format!("--pargit is required\n{USAGE}"))?;
            apps.push(match &diff {
                None => App {
                    name: "pargit",
                    exe,
                    args: vec![OsString::from(&repo)],
                    content: "commit rows",
                    // Lanes and subjects, below the header.
                    rows: Region {
                        left: 0.01,
                        top: 0.08,
                        right: 0.45,
                        bottom: 0.9,
                    },
                    colored: false,
                    pointer: (0.3, 0.5),
                },
                Some(revision) => App {
                    name: "pargit",
                    exe,
                    args: vec![OsString::from(&repo), "--commit".into(), revision.into()],
                    content: "diff",
                    // The diff's code: right of the file list and the line numbers, below the graph and the file header.
                    rows: Region {
                        left: 0.45,
                        top: 0.55,
                        right: 0.98,
                        bottom: 0.95,
                    },
                    colored: true,
                    pointer: (0.7, 0.75),
                },
            });
        }
        if diff.is_some() {
            eprintln!("Fork is left out: it cannot be told which commit to open.");
        } else if only.as_deref() != Some("pargit") {
            apps.push(App {
                name: "fork",
                exe: fork.with_context(|| format!("--fork is required\n{USAGE}"))?,
                args: vec![OsString::from(&repo)],
                content: "commit rows",
                // The commit list, right of the sidebar and above the details pane.
                rows: Region {
                    left: 0.2,
                    top: 0.12,
                    right: 0.75,
                    bottom: 0.5,
                },
                colored: false,
                pointer: (0.5, 0.3),
            });
        }

        win::become_dpi_aware()?;
        let mut reports = Vec::new();
        for app in &apps {
            match measure(app, &options) {
                Ok(report) => reports.push((app.name, report)),
                Err(error) => {
                    // Keep the apps measured so far.
                    if !reports.is_empty() {
                        write_summary(&reports, &options)?;
                    }
                    return Err(error.context(format!("measuring {}", app.name)));
                }
            }
        }
        write_summary(&reports, &options)
    }

    fn write_summary(reports: &[(&str, Report)], options: &Options) -> Result<()> {
        let text = summary(reports, options);
        print!("{text}");
        let path = options.out.join("summary.md");
        std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))
    }

    fn scroll_cells(scroll: &ScrollStats, refresh_ms: f64) -> String {
        format!(
            "{} | {} ({:.1}%) | {} | {:.2} ms | {:.2} ms | {}",
            scroll.displayed,
            scroll.missed,
            scroll.missed_share() * 100.,
            scroll.dropped,
            scroll.p50_ms,
            scroll.p99_ms,
            if scroll.p99_on_time(refresh_ms) {
                "yes"
            } else {
                "no"
            },
        )
    }

    fn summary(reports: &[(&str, Report)], options: &Options) -> String {
        let mut text = String::new();
        let _ = writeln!(
            text,
            "A frame misses a refresh when it comes more than {} refresh intervals after the one before.",
            missed_refresh_threshold(1.)
        );
        let _ = writeln!(
            text,
            "Median of {} warm launches, each at the app's own window size.\n\
             The whole history counts as loaded once the app and the processes it started used at most {}% of a core for {} s.\n\
             Memory and the scroll are measured with the window maximized, with a wheel step of {} every refresh for {} s.\n",
            options.launches,
            QUIET_SHARE * 100.,
            QUIET_WINDOW.as_secs_f64(),
            options.wheel_delta,
            options.scroll.as_secs()
        );
        // A diff run shows the diff's first screen where the graph's first rows would be, then its syntax colors.
        let diff = reports
            .iter()
            .any(|(_, report)| report.colors != Colors::NotWaited);
        let (first, colors, colors_rule) = if diff {
            ("First diff", " Colors |", "---|")
        } else {
            ("First rows", "", "")
        };
        let _ = writeln!(
            text,
            "| App | Window | {first} |{colors} Whole history | Private bytes | Working set | Maximized | Refresh | Frames | Missed | Dropped | p50 | p99 | p99 on time |"
        );
        let _ = writeln!(
            text,
            "|---|---|---|{colors_rule}---|---|---|---|---|---|---|---|---|---|---|"
        );
        for (name, report) in reports {
            let colors = match report.colors {
                Colors::NotWaited if diff => " |".to_owned(),
                Colors::NotWaited => String::new(),
                Colors::NotShown => " none |".to_owned(),
                Colors::Shown(time) => format!(" {time:.0} ms |"),
            };
            let _ = writeln!(
                text,
                "| {name} | {:.0} ms | {:.0} ms |{colors} {:.0} ms | {:.0} MB | {:.0} MB | {}×{} | {:.2} ms | {} |",
                report.window_ms,
                report.rows_ms,
                report.history_ms,
                report.private_bytes as f64 / 1e6,
                report.working_set as f64 / 1e6,
                report.size.0,
                report.size.1,
                report.refresh_ms,
                scroll_cells(&report.scroll[0], report.refresh_ms),
            );
        }
        let _ = writeln!(
            text,
            "\nThe scroll columns above come from each app's swap chain 1, the one that displayed the most frames.\n\
             Every swap chain that presented during the scroll:\n"
        );
        let _ = writeln!(
            text,
            "| App | Swap chain | Frames | Missed | Dropped | p50 | p99 | p99 on time |"
        );
        let _ = writeln!(text, "|---|---|---|---|---|---|---|---|");
        for (name, report) in reports {
            for (number, chain) in report.scroll.iter().enumerate() {
                let _ = writeln!(
                    text,
                    "| {name} | {} | {} |",
                    number + 1,
                    scroll_cells(chain, report.refresh_ms)
                );
            }
        }
        text
    }
    #[cfg(test)]
    mod tests {
        use std::path::PathBuf;
        use std::time::Duration;

        use super::summary;
        use crate::run::{Colors, Options, Report};
        use crate::stats::ScrollStats;

        fn report(colors: Colors) -> Report {
            Report {
                refresh_ms: 16.67,
                size: (2560, 1400),
                window_ms: 210.,
                rows_ms: 330.,
                colors,
                history_ms: 1100.,
                private_bytes: 80_000_000,
                working_set: 120_000_000,
                scroll: vec![ScrollStats {
                    displayed: 600,
                    dropped: 0,
                    missed: 3,
                    p50_ms: 16.67,
                    p99_ms: 17.1,
                }],
            }
        }

        fn table(reports: &[(&str, Report)]) -> Vec<String> {
            let options = Options {
                launches: 3,
                settle: Duration::from_secs(5),
                scroll: Duration::from_secs(10),
                wheel_delta: 120,
                presentmon: PathBuf::new(),
                out: PathBuf::new(),
            };
            summary(reports, &options)
                .lines()
                .skip_while(|line| !line.starts_with("| App | Window"))
                .take_while(|line| line.starts_with('|'))
                .map(str::to_owned)
                .collect()
        }

        fn cells(line: &str) -> usize {
            line.matches('|').count()
        }

        #[test]
        fn a_diff_run_adds_a_colors_column_to_every_line() {
            let lines = table(&[
                ("pargit", report(Colors::Shown(358.))),
                ("other", report(Colors::NotShown)),
                ("fork", report(Colors::NotWaited)),
            ]);
            assert_eq!(lines.len(), 5);
            assert!(lines[0].contains("| First diff | Colors |"));
            assert!(lines[2].contains("| 330 ms | 358 ms |"));
            assert!(lines[3].contains("| 330 ms | none |"));
            assert!(lines.iter().all(|line| cells(line) == cells(&lines[0])));
        }

        #[test]
        fn a_run_without_a_diff_has_no_colors_column() {
            let lines = table(&[("pargit", report(Colors::NotWaited))]);
            assert_eq!(lines.len(), 3);
            assert!(lines[0].contains("| First rows | Whole history |"));
            assert!(lines.iter().all(|line| cells(line) == cells(&lines[0])));
        }
    }
}
