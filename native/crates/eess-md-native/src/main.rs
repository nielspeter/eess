//! eess-md-native <subcommand> …
//!
//!   corpus <repo root> [--threads N] [--timings FILE|-]     the whole `check:corpus` gate
//!   ledger <repo root> [--dump]                             the whole `check:ledger` gate
//!   documents                                               `corpus()` for a JavaScript caller (a request on stdin)
//!   serve                                                   judge rules for a JavaScript caller (one request per line)
//!   ready [pattern.json…]                                   the parser hand-off (paths on stdin)
//!   links | pointers | adr | model | mention-rule | corpus-rest   one rule family, for its comparison
#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use eess_md_native::cmd;

fn main() -> std::process::ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let command = if args.is_empty() {
        String::new()
    } else {
        args.remove(0)
    };
    let ran = match command.as_str() {
        "corpus" => cmd::corpus::main(args),
        "pointers" => eess_md_native::pointers::cli::main(&args),
        "adr" => eess_md_native::adr::cli::main(&args),
        "ledger" => cmd::ledger::main(args),
        "model" => cmd::model::main(&args),
        "documents" => cmd::documents::main(args),
        "serve" => cmd::serve::main(args),
        "corpus-rest" => cmd::corpus_rest::main(&args),
        "links" => cmd::links::main(&args),
        "mention-rule" => cmd::mention_rule::main(&args),
        "ready" | "time" | "json" | "adapted" | "both" | "mentions" => {
            cmd::ready::main(&command, &args)
        }
        _ => {
            eprintln!(
                "usage: eess-md-native corpus|ledger|documents|serve|ready|time|json|adapted|both|mentions|links|pointers|adr|model|mention-rule|corpus-rest …"
            );
            std::process::exit(2);
        }
    };
    eess_kernel::fail::exit(
        "eess-md-native",
        ran.map(|()| std::process::ExitCode::SUCCESS),
    )
}
