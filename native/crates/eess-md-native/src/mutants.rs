//! The engine mutants of eess's non-vacuity rows (finding 4796), built only with the
//! `nonvacuity-mutants` feature (finding 4850): the library and command line that ship hold none of
//! this, and every `mutant!` in the engine is `false` there.
//!
//! eess's rows over eess-md's examples (`examples/md-mention-fix-exactly-one`, the four
//! `appearInTheCitedFile` rows) prove each mechanism load-bearing by editing eess-md's built
//! JavaScript, which a native build does not run. `check:nonvacuity` loads a library built with this
//! feature for those rows and sets [`MUTANT_VAR`] instead, naming the same edit here. A judgement
//! made with a mutant on says so on stderr before anything else; a name the engine does not have is
//! refused.
use eess_kernel::Invocation;

/// The environment variable that names the mutants a judgement is made with (`a,b`).
pub const MUTANT_VAR: &str = "EESS_MD_NATIVE_SABOTAGE";

/// One edit of eess-md's own, made in the engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mutant {
    /// `conditions/be-linked.ts`: `candidates.length !== 1` read as `candidates.length < 1`.
    MentionFixAtLeastOne,
    /// `conditions/appear-in-the-cited-file.ts`: the cited file's token check made always true.
    CitedTokenAlways,
    /// `conditions/code-reference.ts`: the name rule (`!IDENTIFIER.test(judged)`) removed.
    NameRuleRemoved,
    /// `model/mentions.ts`: the reading's `keepBackticks` ignored (`const keep = false`).
    KeepBackticksIgnored,
    /// `model/mentions.ts`: `codeGroups` listing every captured group (`if (true)`).
    CodeGroupsEvery,
}

impl Mutant {
    const ALL: [Mutant; 5] = [
        Mutant::MentionFixAtLeastOne,
        Mutant::CitedTokenAlways,
        Mutant::NameRuleRemoved,
        Mutant::KeepBackticksIgnored,
        Mutant::CodeGroupsEvery,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Mutant::MentionFixAtLeastOne => "mention-fix-at-least-one",
            Mutant::CitedTokenAlways => "cited-token-always",
            Mutant::NameRuleRemoved => "name-rule-removed",
            Mutant::KeepBackticksIgnored => "keep-backticks-ignored",
            Mutant::CodeGroupsEvery => "code-groups-every",
        }
    }
}

thread_local! {
    /// The mutants on for the judgement this thread is making: each of the five edits is made on
    /// the thread that judges (none in the pool's work; a mention scan's threads are handed the
    /// judgement's, `MdCorpus::scanned`), and two judgements on two threads, each with its own
    /// host's environment, do not see each other's.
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

/// The mutants the run's environment names: none when the variable is not set.
pub fn of_run(run: &Invocation) -> Result<Vec<Mutant>, String> {
    run.var("EESS_MD_NATIVE_SABOTAGE")
        .map_or(Ok(Vec::new()), mutants_of)
}

/// Turns `mutants` on for this thread until the next call (an empty list turns them off).
pub fn set_mutants(mutants: Vec<Mutant>) {
    MUTANTS.with(|m| *m.borrow_mut() = mutants);
}

/// The mutants on for the judgement this thread is making: a judgement that hands part of its
/// work to threads of its own turns them on there too ([`set_mutants`]).
pub fn mutants_on() -> Vec<Mutant> {
    MUTANTS.with(|on| on.borrow().clone())
}

/// Whether `m` is on for the judgement this thread is making.
pub fn mutant(m: Mutant) -> bool {
    MUTANTS.with(|on| on.borrow().contains(&m))
}

/// The banner a judgement made with mutants on writes on stderr before anything else.
pub fn banner(mutants: &[Mutant]) -> String {
    let names: Vec<&str> = mutants.iter().map(|m| m.name()).collect();
    format!(
        "eess-md-native: SABOTAGE ON ({}) — a non-vacuity probe: this judgement is not the gate's verdict",
        names.join(", ")
    )
}
