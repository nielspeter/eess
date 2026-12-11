//! The engine mutants of eess's non-vacuity rows over eess-mermaid's line map (finding 4813) and its
//! outcome table (`verdict.rs`, finding 5956), built
//! only with the `nonvacuity-mutants` feature (finding 4850): the library and command line that ship
//! hold none of this, and every `mutant!` in the engine is `false` there.
//!
//! eess's rows `corpus/mermaid-parser/line-map/*` each remove one behaviour of the built
//! `dist/parser/mermaid-line-map.js`, which a native build does not run: `mermaidLineMap` is the
//! engine's (`kind.rs`). `check:nonvacuity` loads a library built with this feature for those rows
//! and sets [`MUTANT_VAR`] instead, naming the same edit here. An answer made with a mutant on says
//! so on stderr; a name the engine does not have is refused. The rows `ok-wins` and
//! `line-map/lexical-plus-one` rewrote `dist/mermaid-js/create-mermaid-parser.js`, whose outcome
//! table is the engine's since finding 5956: they name the same edit here too.
use eess_kernel::Invocation;
use serde_json::Value;

/// The environment variable that names the mutants an answer is made with (`a,b`).
pub const MUTANT_VAR: &str = "EESS_MERMAID_NATIVE_SABOTAGE";

/// One edit of `mermaid-line-map.ts`, made in the engine (`kind.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mutant {
    /// `const COMMENT = /^\s*%%…` read as `/^[^\S\n]*%%…`: a comment's leading blank lines kept.
    CommentLeadingBlanks,
    /// `withoutPreamble`: `cut(cut(trace(text), FRONTMATTER), DIRECTIVE)` read as
    /// `cut(trace(text), FRONTMATTER)`: a directive no longer collapsed.
    DirectiveCollapse,
    /// `mermaidPreprocessed`: `cut(withoutPreamble(text), COMMENT)` read as `withoutPreamble(text)`.
    CommentRemoval,
    /// `mermaidPreprocessed`: the leading blanks Mermaid's `trimStart` drops kept (`const lead = 0`).
    TrimStart,
    /// `verdictFor`: `case 'ok': return { outcome: 'valid' }` read as `case 'ok': if
    /// (diagramPreamble(text).reason === 'declared') return { outcome: 'valid' }; break` (bug 0409's
    /// regression: the preamble read before Mermaid's acceptance).
    OkWins,
    /// `mermaidLine`: a lexical error's `fact.hashLine + 1` read as `fact.hashLine`.
    LexicalPlusOne,
}

impl Mutant {
    const ALL: [Mutant; 6] = [
        Mutant::CommentLeadingBlanks,
        Mutant::DirectiveCollapse,
        Mutant::CommentRemoval,
        Mutant::TrimStart,
        Mutant::OkWins,
        Mutant::LexicalPlusOne,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Mutant::CommentLeadingBlanks => "comment-leading-blanks",
            Mutant::DirectiveCollapse => "directive-collapse",
            Mutant::CommentRemoval => "comment-removal",
            Mutant::TrimStart => "trim-start",
            Mutant::OkWins => "ok-wins",
            Mutant::LexicalPlusOne => "lexical-plus-one",
        }
    }
}

thread_local! {
    /// The mutants on for the answer this thread is making.
    static MUTANTS: std::cell::RefCell<Vec<Mutant>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The mutants `spec` names (`a,b`), or why it names one the engine does not have.
pub fn mutants_of(spec: &str) -> Result<Vec<Mutant>, String> {
    spec.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            Mutant::ALL
                .into_iter()
                .find(|m| m.name() == s)
                .ok_or_else(|| {
                    let all: Vec<&str> = Mutant::ALL.iter().map(|m| m.name()).collect();
                    format!("{MUTANT_VAR}={spec}: no mutant `{s}` ({})", all.join(", "))
                })
        })
        .collect()
}

/// Whether `m` is on for the answer this thread is making.
pub fn mutant(m: Mutant) -> bool {
    MUTANTS.with(|on| on.borrow().contains(&m))
}

/// `answer()` made with the mutants the run's environment names on: its value and what it says on
/// stderr (the banner, when any is on), or why the variable names a mutant the engine does not have.
pub fn answered_with(
    run: Option<&Invocation>,
    answer: impl FnOnce() -> Value,
) -> Result<(Value, String), String> {
    let on = match run.and_then(|r| r.var("EESS_MERMAID_NATIVE_SABOTAGE")) {
        None => Vec::new(),
        Some(spec) => mutants_of(spec)?,
    };
    let said = if on.is_empty() {
        String::new()
    } else {
        let names: Vec<&str> = on.iter().map(|m| m.name()).collect();
        format!(
            "eess-mermaid-native: SABOTAGE ON ({}) — a non-vacuity probe: this answer is not the gate's verdict\n",
            names.join(", ")
        )
    };
    /// Turns the mutants off when the answer is made, or when making it panicked.
    struct Off;
    impl Drop for Off {
        fn drop(&mut self) {
            MUTANTS.with(|m| m.borrow_mut().clear());
        }
    }
    MUTANTS.with(|m| *m.borrow_mut() = on);
    let _off = Off;
    Ok((answer(), said))
}
