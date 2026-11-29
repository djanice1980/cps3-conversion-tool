//! cps3table: with arguments, the command line; without, the window.

mod cli;
mod gui;

/// On Windows this is a console program, so the command line behaves like any other. Started by a double-click it
/// is given a console window of its own, which the window version lets go of. Started from a terminal it stays
/// on that terminal's console (more than one process is on it then), so its messages are still seen there.
#[cfg(windows)]
fn leave_own_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
        fn FreeConsole() -> i32;
    }
    let mut ids = [0u32; 2];
    // SAFETY: the buffer holds the two entries the call is told about; FreeConsole takes no arguments.
    unsafe {
        if GetConsoleProcessList(ids.as_mut_ptr(), 2) == 1 {
            FreeConsole();
        }
    }
}

#[cfg(not(windows))]
fn leave_own_console() {}

fn main() {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    if args.is_empty() {
        leave_own_console();
        if let Err(e) = gui::run() {
            eprintln!("cps3table: the window could not be opened: {e}");
            eprintln!("The command line works without one: cps3table --help");
            std::process::exit(1);
        }
        return;
    }
    std::process::exit(cli::run(&args));
}
