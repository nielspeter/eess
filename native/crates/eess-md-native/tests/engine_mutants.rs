//! The command line that ships holds none of the engine mutants of eess's non-vacuity rows
//! (finding 4850): they are compiled only with the `nonvacuity-mutants` feature. The proof reads the
//! built program's bytes for the variable that names them and for each mutant's name, every one of
//! which a build with the feature must hold (so the test also fails if it stops seeing them).

/// What the mutants' code holds as text: the variable, and the five names it takes.
const MARKS: &[&str] = &[
    "EESS_MD_NATIVE_SABOTAGE",
    "mention-fix-at-least-one",
    "cited-token-always",
    "name-rule-removed",
    "keep-backticks-ignored",
    "code-groups-every",
];

/// The marks `program` holds.
fn held(program: &[u8]) -> Vec<&'static str> {
    MARKS
        .iter()
        .copied()
        .filter(|mark| memchr::memmem::find(program, mark.as_bytes()).is_some())
        .collect()
}

#[cfg(not(feature = "nonvacuity-mutants"))]
#[test]
fn the_command_line_that_ships_holds_no_engine_mutant() {
    let program = std::fs::read(env!("CARGO_BIN_EXE_eess-md-native")).unwrap();
    assert_eq!(held(&program), Vec::<&str>::new());
}

#[cfg(feature = "nonvacuity-mutants")]
#[test]
fn a_build_with_the_mutants_holds_every_one() {
    let program = std::fs::read(env!("CARGO_BIN_EXE_eess-md-native")).unwrap();
    assert_eq!(held(&program), MARKS);
}
