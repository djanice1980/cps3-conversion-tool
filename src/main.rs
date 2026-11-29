//! cps3table: with arguments, the command line; without, the window.

mod cli;
mod gui;

fn main() {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    if args.is_empty() {
        if let Err(e) = gui::run() {
            eprintln!("cps3table: the window could not be opened: {e}");
            eprintln!("The command line works without one: cps3table --help");
            std::process::exit(1);
        }
        return;
    }
    std::process::exit(cli::run(&args));
}
