//! Dictifex: the program. It creates the real adapters, hands them to the
//! application and prints what it returns. The decisions are not here.
//! See `ARCHITECTURE.md`.

#[cfg(windows)]
mod window;

#[cfg(windows)]
fn main() {
    use dictifex_app::console::Console;
    use dictifex_app::{Command, StatusService};
    use dictifex_platform::{
        install_stderr_log, HoundExporter, HoundTakeFiles, SystemClock, WasapiCapture,
        WasapiMicrophones,
    };

    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = match Command::parse(&args) {
        Ok(command) => command,
        Err(error) => {
            install_stderr_log();
            dictifex_domain::log_error!("{error}");
            std::process::exit(2);
        }
    };
    if matches!(command, Command::Window) {
        // The window leaves its log in the data folder; the console commands only talk.
        match dictifex_platform::data_folder() {
            Ok(folder) => dictifex_platform::install_file_log(&folder),
            Err(_) => install_stderr_log(),
        }
        if let Err(error) = window::run() {
            dictifex_domain::log_error!("{error}");
            std::process::exit(1);
        }
        return;
    }
    install_stderr_log();
    if command.needs_audio() {
        let mut console = Console::new(
            Box::new(WasapiMicrophones::new()),
            Box::new(WasapiCapture::new()),
            Box::new(HoundTakeFiles::new()),
            Box::new(HoundExporter::new()),
            Box::new(SystemClock::new()),
        );
        if let Some(output) = command.run_audio(&mut console) {
            println!("{}", output.text);
            std::process::exit(if output.ok { 0 } else { 1 });
        }
        return;
    }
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
