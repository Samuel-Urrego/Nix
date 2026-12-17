use nix_ai::cli;
use nix_core::paths::Environment;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env = Environment::from_process();
    let code = match cli::run(&args, &env) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    };
    if code != 0 {
        std::process::exit(code);
    }
}
