//! The two conversions a finding and a receipt need: a line number into the kernel's `u32`, and a
//! count into its `i64`.

/// A line as a finding holds it. A line past `u32::MAX` is in a text of more than 4 GiB, which
/// Node cannot hold as one string (its limit is 2^29 units), so eess has no answer there to match;
/// such a line is written as `u32::MAX`.
pub fn line(n: impl TryInto<u32>) -> u32 {
    n.try_into().unwrap_or(u32::MAX)
}

/// A count of elements as a receipt's evidence holds it: a count of a Vec's elements is at most
/// `isize::MAX`, which an `i64` holds, so the `i64::MAX` it would be held at is never reached.
pub fn count(n: impl TryInto<i64>) -> i64 {
    n.try_into().unwrap_or(i64::MAX)
}
