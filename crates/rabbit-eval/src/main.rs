use rabbit_eval::run;
use std::{
    env, fs,
    io::{self, Read},
    process,
};

fn main() {
    let mut args = env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: rabbit-eval <source.rt|source.rabbit|->");
        process::exit(64);
    };
    if args.next().is_some() {
        eprintln!("usage: rabbit-eval <source.rt|source.rabbit|->");
        process::exit(64);
    }

    let source = if path == "-" {
        let mut input = String::new();
        if let Err(error) = io::stdin().read_to_string(&mut input) {
            eprintln!("rabbit-eval: io: {error}");
            process::exit(74);
        }
        input
    } else {
        match fs::read_to_string(&path) {
            Ok(source) => source,
            Err(error) => {
                eprintln!("rabbit-eval: io: {error}");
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
                "rabbit-eval: {}:{}: {}{}",
                error.phase.as_str(),
                error.code,
                error.message,
                offset
            );
            let status = match error.phase {
                rabbit_eval::Phase::Parse => 2,
                rabbit_eval::Phase::Type => 3,
                rabbit_eval::Phase::Runtime => 4,
            };
            process::exit(status);
        }
    }
}
