//! eess-md over the seam: `eess-md-native serve`'s requests (`documents`, `corpus`, `judge`, `drop`,
//! and a host's corpus held by ticket: `load`, `read`, `release`, finding 4313; `prose`, finding 4815), each answered by
//! the library's own link (finding 4152) with the line `serve` writes on stdout and the lines it
//! writes on stderr (`documents`' timings, when the request's `env` asks for them: finding 4178). The parses `documents` keeps are bounded by
//! [`crate::PARSED_TEXT_AT_MOST`]; the corpora a host hands over stay until it drops them (finding 4164).
//!
//! `serve` sizes rayon's global pool at four threads before its first request and reads
//! `documents` on every core. Here every request is judged on the calling thread, each of its
//! parallel parts asking the handle's pool for threads by its number of documents, until one has
//! work for them; from then in the handle's pool (`Engine`: at most [`crate::THREADS`] threads
//! unless the host asked for another number, findings 4286 and 6036), which a held corpus allows
//! now that it is `Send + Sync` (finding 4154); `documents` too, since its caller names a pool of
//! its own or judges in it.
use eess_kernel::Invocation;
use eess_md_native::cmd::named::Unheld;
use eess_md_native::cmd::serve::Link;
use serde_json::{Map, Value};

use crate::{Declined, PARSED_TEXT_AT_MOST, Refused, Said, needed};

#[derive(Default)]
pub struct State {
    link: Option<Link>,
}

pub fn answer(
    op: &str,
    request: Map<String, Value>,
    state: &mut State,
    run: Option<&Invocation>,
    host: Option<&mut crate::HostFn<'_>>,
) -> Option<Result<Said, Refused>> {
    if !matches!(
        op,
        "documents"
            | "corpus"
            | "judge"
            | "drop"
            | "load"
            | "read"
            | "release"
            | "parses"
            | "prose"
    ) {
        return None;
    }
    // A corpus handed over names its own root; only `documents` and `load` read the working
    // directory.
    let run = match (op, run) {
        ("documents" | "load", run) => match needed(run) {
            Ok(run) => run.clone(),
            Err(refused) => return Some(Err(refused)),
        },
        (_, run) => run.cloned().unwrap_or_default(),
    };
    let link = match &mut state.link {
        Some(link) => {
            link.run_as(run);
            link
        }
        None => state.link.insert(Link::new(run)),
    };
    let request = Value::Object(request);
    // A corpus the request names and this process does not hold is refused by its own name: no rule
    // is judged on another corpus than its own (plan 0686, task 82).
    if op == "judge"
        && let Some(why) = link.unheld(&request)
    {
        let name = match &why {
            Unheld::OfAnotherProcess(_) => Declined::CorpusOfAnotherProcess,
            Unheld::Released(_) => Declined::CorpusReleased,
            Unheld::Unread(_) => Declined::OperationNotRead,
        };
        return Some(Err(Refused(name, why.words().to_string())));
    }
    // A request with a host is judged as any other; its calls to the host are answered on the
    // calling thread (`Engine::judge_with`).
    let answer = match host {
        Some(host) => {
            // eess-md's calls are small: each is handed to the host as its own text.
            let mut by_text = |text: &str| host(text.to_owned());
            let host = eess_md_native::host::Host::new(&mut by_text);
            link.answer_text_with(&request, Some(&host))
        }
        None => link.answer_text_with(&request, None),
    };
    // `serve` writes each line said on stderr with `eprintln!`.
    let stderr: String = link
        .take_stderr()
        .iter()
        .map(|line| format!("{line}\n"))
        .collect();
    // Only a request that may keep a parse can take the link past its bound: a read or a release
    // keeps none, and is answered without the walk over what the link keeps.
    if !matches!(op, "read" | "release" | "parses") {
        link.trim(PARSED_TEXT_AT_MOST);
    }
    // `serve` writes each answer as a line: the line break added in place, since a `read`'s answer
    // is the whole text or tree read (finding 4546).
    let mut line = answer;
    line.push('\n');
    Some(Ok(Said::of(line, stderr, 0)))
}
