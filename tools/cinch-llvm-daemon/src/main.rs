use cinch_llvm_daemon::daemon::{default_socket_path, ping_daemon, run_daemon, shutdown_daemon};
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut sock = default_socket_path();
    let mut cmd = "serve";
    let mut i = 1usize;
    while i < args.len() {
        if args[i] == "--socket" && i + 1 < args.len() {
            sock = PathBuf::from(&args[i + 1]);
            i += 2;
        } else if args[i] == "ping" || args[i] == "shutdown" || args[i] == "serve" {
            cmd = match args[i].as_str() {
                "ping" => "ping",
                "shutdown" => "shutdown",
                _ => "serve",
            };
            i += 1;
        } else {
            i += 1;
        }
    }
    match cmd {
        "ping" => match ping_daemon(&sock) {
            Ok(msg) => println!("{msg}"),
            Err(e) => {
                eprintln!("cinch-llvm-daemon ping failed: {e}");
                std::process::exit(1);
            }
        },
        "shutdown" => {
            if let Err(e) = shutdown_daemon(&sock) {
                eprintln!("cinch-llvm-daemon shutdown failed: {e}");
                std::process::exit(1);
            }
        }
        _ => {
            eprintln!("cinch-llvm-daemon listening on {}", sock.display());
            if let Err(e) = run_daemon(&sock) {
                eprintln!("cinch-llvm-daemon error: {e}");
                std::process::exit(1);
            }
        }
    }
}
