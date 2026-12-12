//! Every rule id each native gate can emit under its own prefix (`corpus/…`, `ledger/…`), one
//! registry per gate. Every emit site takes its id from here, so the list cannot lose an id the gate
//! emits: a constant cannot be declared outside its gate's `ALL`, and `tests/rule_ids.rs` reds on any
//! `"corpus/…"` or `"ledger/…"` literal written anywhere else in the crate. `eess-md-native corpus
//! --rule-ids` and `ledger --rule-ids` print `ALL`, one id a line, for the non-vacuity audit
//! (`proto/nonvacuity/rule-id-audit.mjs`), which reads the binary rather than a script's source.
//!
//! Not listed: what a gate emits under another prefix, from eess-md (`md/…`) or the kernel
//! (`emitter/…`); those are the library's ids, not the gate's.

macro_rules! registry {
    ($(#[$doc:meta])* $gate:ident { $($name:ident = $id:literal,)* }) => {
        $(#[$doc])*
        pub mod $gate {
            $(pub const $name: &str = $id;)*
            /// Every id of this gate, in the order declared.
            pub const ALL: &[&str] = &[$($name),*];
        }
    };
}

registry! {
    /// `check:corpus` (`scripts/check-corpus.mjs`).
    corpus {
        BROKEN_LINKS = "corpus/broken-links",
        POINTERS_RESOLVE = "corpus/pointers-resolve",
        ADR_EXTENDS_LINKED_BACK = "corpus/adr-extends-linked-back",
        STATE_IN_VOCABULARY_PLANS = "corpus/state-in-vocabulary-plans",
        STATE_IN_VOCABULARY_BUGS = "corpus/state-in-vocabulary-bugs",
        STATE_PRESENT = "corpus/state-present",
        CLOSED_RECORDS_SIT_IN_DONE_FOLDERS = "corpus/closed-records-sit-in-done-folders",
        RECORD_NUMBER_UNIQUE = "corpus/record-number-unique",
        RECORD_NUMBER_IN_TITLE = "corpus/record-number-in-title",
        RECORD_NUMBER_IN_TITLE_LANES = "corpus/record-number-in-title-lanes",
        DONE_FOLDERS_HOLD_DONE_VALUES_PLANS = "corpus/done-folders-hold-done-values-plans",
        DONE_FOLDERS_HOLD_DONE_VALUES_BUGS = "corpus/done-folders-hold-done-values-bugs",
        DONE_FOLDERS_HOLD_DONE_VALUES_PROPOSALS = "corpus/done-folders-hold-done-values-proposals",
        ACCEPTED_PROPOSAL_UNCITED = "corpus/accepted-proposal-uncited",
        ACCEPTED_PROPOSAL_DENOMINATOR_EMPTY = "corpus/accepted-proposal-denominator-empty",
        PROPOSAL_RULING_UNPARSEABLE = "corpus/proposal-ruling-unparseable",
        PLAN_IMPLEMENTS_UNPARSEABLE = "corpus/plan-implements-unparseable",
        PLAN_IMPLEMENTS_UNRESOLVED = "corpus/plan-implements-unresolved",
        PROPOSAL_BOARD_MISSING = "corpus/proposal-board-missing",
        PROPOSAL_BOARD_UNREADABLE = "corpus/proposal-board-unreadable",
        PROPOSAL_BOARD_EXAMINED_NOTHING = "corpus/proposal-board-examined-nothing",
        PROPOSAL_BOARD_ROW_UNRESOLVED = "corpus/proposal-board-row-unresolved",
        PROPOSAL_MISSING_FROM_BOARD = "corpus/proposal-missing-from-board",
        PROPOSAL_NUMBER_DUPLICATED = "corpus/proposal-number-duplicated",
        PROPOSAL_BOARD_RULING_DRIFT = "corpus/proposal-board-ruling-drift",
        PROMOTED_PROPOSAL_NAMES_NO_OWNER = "corpus/promoted-proposal-names-no-owner",
        PROMOTED_PROPOSAL_NOT_DISPATCHABLE = "corpus/promoted-proposal-not-dispatchable",
        PROMOTED_PROPOSAL_HAS_HELD_ASKS = "corpus/promoted-proposal-has-held-asks",
        PROPOSAL_STATES_NO_ACCEPTANCE_CRITERIA = "corpus/proposal-states-no-acceptance-criteria",
        PROPOSAL_ACCEPTANCE_CRITERIA_EMPTY = "corpus/proposal-acceptance-criteria-empty",
        DOCS_ONLY_RULING_NAMES_NO_OWNER = "corpus/docs-only-ruling-names-no-owner",
        LANES_MATCH_DIRECTORIES = "corpus/lanes-match-directories",
        LANE_TABLE_UNREADABLE = "corpus/lane-table-unreadable",
        RECORD_MENTION_IS_A_LINK = "corpus/record-mention-is-a-link",
        RECORD_MENTION_TARGET = "corpus/record-mention-target",
        RECORD_MENTION_WAIVER = "corpus/record-mention-waiver",
        RECORD_MENTION_KEY_SHARED = "corpus/record-mention-key-shared",
        RECORD_MENTION_LEFT_OUT = "corpus/record-mention-left-out",
        FROZEN_SCOPE = "corpus/frozen-scope",
        UNCLASSIFIED_ROOT = "corpus/unclassified-root",
        SITE_RESOLVES_DIRECTORIES = "corpus/site-resolves-directories",
    }
}

registry! {
    /// `check:ledger` (`scripts/check-ledger.mjs`, its `scripts/lib/` modules and eess-md's ledger preset).
    ledger {
        STATES_DISAGREE = "ledger/states-disagree",
        UNKNOWN_STATE = "ledger/unknown-state",
        STATE_FOLDER_MISMATCH = "ledger/state-folder-mismatch",
        DEFERRED_NONE_LIE = "ledger/deferred-none-lie",
        STATE_UNDER_ANOTHER_LABEL = "ledger/state-under-another-label",
        UNTERMINATED_FENCE = "ledger/unterminated-fence",
        STATE_IN_CODE = "ledger/state-in-code",
        STATE_OUTSIDE_HEADER = "ledger/state-outside-header",
        NO_READABLE_STATE = "ledger/no-readable-state",
        SILENT_OPEN_BOX = "ledger/silent-open-box",
        FINISHED_NOT_CLOSED = "ledger/finished-not-closed",
        FINISHED_NOT_CLOSED_EXAMINED_NOTHING = "ledger/finished-not-closed-examined-nothing",
        UNCOVERED_LANE = "ledger/uncovered-lane",
        UNCLAIMED_DOCUMENT = "ledger/unclaimed-document",
        CLAIMED_TWICE = "ledger/claimed-twice",
        LANE_DONE_VACUOUS = "ledger/lane-done-vacuous",
    }
}

/// `STATE_RULES[lane]` (`corpus/state-in-vocabulary-<lane>`): the registered id of a lane's rule.
/// A lane with no registered id is a new emit site that skipped the registry; it stops the run.
pub fn state_in_vocabulary(lane: &str) -> &'static str {
    match lane {
        "plans" => corpus::STATE_IN_VOCABULARY_PLANS,
        "bugs" => corpus::STATE_IN_VOCABULARY_BUGS,
        #[expect(
            clippy::panic,
            reason = "called only for the lanes has_state_rule names, plans and bugs; a new one is a program error the registry test catches"
        )]
        other => panic!(
            "corpus/state-in-vocabulary-{other} is not in the rule-id registry (src/rule_ids.rs)"
        ),
    }
}

/// `--rule-ids`: the gate's list on stdout, one id a line.
pub fn print(all: &[&str]) -> ! {
    let mut text = String::new();
    for id in all {
        text.push_str(id);
        text.push('\n');
    }
    use std::io::Write;
    // This function ends the process, so an error writing stdout ends it here, as `main` would.
    if let Err(e) = std::io::stdout().lock().write_all(text.as_bytes()) {
        eprintln!("eess-md-native: stdout: {e}");
        std::process::exit(i32::from(eess_kernel::fail::EXIT_CODE));
    }
    std::process::exit(0);
}
