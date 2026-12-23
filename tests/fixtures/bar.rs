// A separate process gives the session test real, checkable /proc identities.
use std::{env, fs, path::Path, process, thread, time::Duration};

fn main() {
    let args: Vec<_> = env::args().collect();
    let name = Path::new(&args[0]).file_name().unwrap().to_str().unwrap();
    let record = Path::new(&env::var("HOME").unwrap()).join(name);
    if args.iter().any(|a| a == "-vv") {
        return;
    }
    match args.get(1).map(String::as_str) {
        Some("ping") => process::exit(if record.exists() { 0 } else { 1 }),
        Some("bar") => {
            println!("true");
            return;
        }
        _ => {}
    }
    if name == "ironbar" && env::var_os("FAIL_START").is_some() {
        process::exit(1);
    }
    fs::write(record, process::id().to_string()).unwrap();
    thread::sleep(Duration::from_secs(30));
}
