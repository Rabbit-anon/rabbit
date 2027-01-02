use rabbit_core::run;
use std::{
    env, fs,
    io::{self, Read},
    process,
};

fn main() {
    let mut args = env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: rabbit-core <source.rt|->");
        process::exit(64);
    };
    if args.next().is_some() {
        eprintln!("usage: rabbit-core <source.rt|->");
        process::exit(64);
    }

    let source = if path == "-" {
        let mut input = String::new();
        if let Err(error) = io::stdin().read_to_string(&mut input) {
            eprintln!("rabbit-core: io: {error}");
            process::exit(74);
        }
        input
    } else {
        match fs::read_to_string(&path) {
            Ok(source) => source,
            Err(error) => {
                eprintln!("rabbit-core: io: {error}");
                process::exit(74);
            }
        }
    };

    match run(&source) {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
        }
        Err(error) => {
            let offset = error
                .byte_offset
                .map(|n| format!(" at byte {n}"))
                .unwrap_or_default();
            eprintln!(
                "rabbit-core: {}:{}: {}{}",
                error.phase.as_str(),
                error.code,
                error.message,
                offset
            );
            let status = match error.phase {
                rabbit_core::Phase::Parse => 2,
                rabbit_core::Phase::Type => 3,
                rabbit_core::Phase::Runtime => 4,
            };
            process::exit(status);
        }
    }
}
