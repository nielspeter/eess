//! An error that ends a native program: what failed and why, passed up to `main`, which prints it
//! on stderr and exits with [`EXIT_CODE`] instead of panicking (the release profile aborts).
use std::fmt;
use std::process::ExitCode;

/// The exit code of a program that stopped on an error: eess's own code for an error that is not a
/// finding (a configuration error, an uncaught exception).
pub const EXIT_CODE: u8 = 1;

/// What failed, and why.
#[derive(Debug)]
pub struct Fail(String);

impl Fail {
    pub fn new(message: impl Into<String>) -> Self {
        Fail(message.into())
    }
}

impl fmt::Display for Fail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Fail {}

/// The reason a reader gives, as it gives it.
impl From<String> for Fail {
    fn from(message: String) -> Self {
        Fail(message)
    }
}

/// Names what was being done when a `Result` or `Option` came back empty-handed.
pub trait Context<T> {
    fn context(self, what: &str) -> Result<T, Fail>;
}

impl<T, E: fmt::Display> Context<T> for Result<T, E> {
    fn context(self, what: &str) -> Result<T, Fail> {
        self.map_err(|e| Fail(format!("{what}: {e}")))
    }
}

impl<T> Context<T> for Option<T> {
    fn context(self, what: &str) -> Result<T, Fail> {
        self.ok_or_else(|| Fail(format!("{what}: missing")))
    }
}

/// The end of `main`: an exit code the program chose, or the error it stopped on, printed as
/// `<program>: <error>` with [`EXIT_CODE`].
pub fn exit(program: &str, result: Result<ExitCode, Fail>) -> ExitCode {
    match result {
        Ok(code) => code,
        Err(fail) => {
            eprintln!("{program}: {fail}");
            ExitCode::from(EXIT_CODE)
        }
    }
}

/// A JSON value as text: a serde_json `Value` has string keys only, so writing it to memory
/// cannot fail.
pub fn value_bytes(value: &serde_json::Value) -> Vec<u8> {
    #[expect(
        clippy::expect_used,
        reason = "a serde_json Value has string keys only, so writing it to memory cannot fail"
    )]
    serde_json::to_vec(value).expect("a JSON value writes")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A failure prints as its message; `main` ends with the code the program chose, or with
    /// [`EXIT_CODE`] on a failure; a JSON value writes as its text.
    #[test]
    fn a_failure_is_printed_and_ends_the_program_with_its_code() {
        assert_eq!(Fail::new("no such rule").to_string(), "no such rule");
        assert_eq!(exit("p", Ok(ExitCode::from(3))), ExitCode::from(3));
        assert_eq!(exit("p", Err(Fail::new("x"))), ExitCode::from(EXIT_CODE));
        assert_eq!(
            value_bytes(&serde_json::json!({ "a": [1] })),
            b"{\"a\":[1]}"
        );
    }
}
