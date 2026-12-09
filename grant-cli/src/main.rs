//! Minimal grant CLI: same shared operations as every other app.
//! Credentials arrive via files or flags; only endpoint and program ID persist.
mod args;
mod build;
mod dispatch;
mod install;
mod install_write;
mod output;
mod push;
mod timeout;
use dispatch::dispatch;
use skrynia_tools::grant::{RealTransport, parse, target};

fn real_main(argv: &[String]) -> i32 {
    let invocation = parse(argv).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(3);
    });
    if invocation.op == "init-local" {
        return output::init_local(&invocation.flags);
    }
    let (endpoint, program) = target(&invocation).unwrap_or_else(|e| {
        eprintln!("invalid input: {e}");
        std::process::exit(3);
    });
    let mut flags = invocation.flags.clone();
    let timeout = timeout::timeout(&flags).unwrap_or_else(|e| {
        eprintln!("invalid input: {e}");
        std::process::exit(3);
    });
    let body = match args::resolve(&mut flags) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("invalid input: {e}");
            return 3;
        }
    };
    let transport = match RealTransport::new(timeout) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("unknown outcome: {e}");
            return 2;
        }
    };
    let op = &invocation.op;
    let outcome = dispatch(&transport, &endpoint, &program, op, &flags, body);
    output::finish(outcome)
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(real_main(&argv));
}
