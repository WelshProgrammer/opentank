//! The console log: one compact line per event, with the spans it happened in.

use std::io::IsTerminal;

use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::time::uptime;
use tracing_subscriber::fmt::writer::BoxMakeWriter;

/// Logs to standard error at info and above, or at the levels `RUST_LOG` gives. Lines are in
/// colour only when standard error is a terminal, and records made through the `log` crate by a
/// dependency come out with the rest. With `console_freed` the lines go nowhere: standard error
/// is then a handle to a console that is gone, and a failed write could panic.
///
/// # Panics
///
/// When a logger is already set up.
pub fn init(console_freed: bool) {
    let writer = if console_freed {
        BoxMakeWriter::new(std::io::sink)
    } else {
        BoxMakeWriter::new(std::io::stderr)
    };
    tracing_subscriber::fmt()
        .compact()
        .with_timer(uptime())
        .with_env_filter(filter())
        .with_ansi(!console_freed && std::io::stderr().is_terminal())
        .with_writer(writer)
        .init();
}

/// Logs as [`init`] does, through the test harness's capture of standard output. Does nothing
/// when a logger is already set up, so each test may call it.
#[cfg(test)]
pub fn init_for_tests() {
    let _ = tracing_subscriber::fmt()
        .compact()
        .with_timer(uptime())
        .with_env_filter(filter())
        .with_ansi(std::io::stdout().is_terminal())
        .with_test_writer()
        .try_init();
}

/// Info and above, unless `RUST_LOG` says otherwise.
fn filter() -> EnvFilter {
    EnvFilter::builder()
        .with_default_directive(tracing::level_filters::LevelFilter::INFO.into())
        .from_env_lossy()
}
