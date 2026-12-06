//! Dictifex: the program. It creates the real adapters, hands them to the
//! application and prints what it returns. The decisions are not here.
//! See `ARCHITECTURE.md`.

#[cfg(windows)]
fn main() {
    use dictifex_app::{Command, StatusService};
    use dictifex_platform::{install_stderr_log, SystemClock};

    install_stderr_log();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = match Command::parse(&args) {
        Ok(command) => command,
        Err(error) => {
            dictifex_domain::log_error!("{error}");
            std::process::exit(2);
        }
    };
    let status = StatusService::new(SystemClock::new());
    let output = command.run(&status);
    println!("{}", output.text);
    std::process::exit(if output.ok { 0 } else { 1 });
}

/// Dictifex only has its system adapters for Windows so far.
#[cfg(not(windows))]
fn main() {
    dictifex_platform::install_stderr_log();
    dictifex_domain::log_error!("Dictifex does not have an adapter for this system yet.");
    std::process::exit(1);
}
