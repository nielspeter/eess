//! Conversions between the integer types this crate counts in (finding 4804): lengths and indexes
//! in memory (`usize`), the YAML port's and JavaScript's offsets (`i64`), counts and lines read
//! from JSON or the document model (`u64`), and the kernel's lines (`u32`). A cast with `as`
//! truncates or wraps without a word; each of these says what it does at the edge, and none of the
//! edges is reached by a document that fits in memory.

/// A length, offset or index in memory (or a count read as `u64`) as an `i64` (the YAML port's
/// offsets, JavaScript's numbers, the kernel's evidence). Every one fits: nothing in memory is
/// longer than `isize::MAX`.
pub fn i64_of(n: impl TryInto<i64>) -> i64 {
    n.try_into().unwrap_or(i64::MAX)
}

/// A length or offset in memory as an `isize`, to count a signed distance between two. Every one
/// fits: nothing in memory is longer than `isize::MAX`.
pub fn isize_of(n: usize) -> isize {
    isize::try_from(n).unwrap_or(isize::MAX)
}

/// A count, line or index (`u64` from JSON or the document model, or a signed offset) as an index
/// into memory. One that names no place in memory (past `usize::MAX`, or negative, as
/// JavaScript's `-1` for "none") becomes `usize::MAX`, past every end: `get` finds nothing there.
pub fn usize_of(n: impl TryInto<usize>) -> usize {
    n.try_into().unwrap_or(usize::MAX)
}

/// A line or column as the `u32` the kernel counts lines in; past `u32::MAX` it saturates (a
/// document of more than 4,294,967,295 lines is not one this reads).
pub fn u32_of(n: impl TryInto<u32>) -> u32 {
    n.try_into().unwrap_or(u32::MAX)
}

/// A count in memory as the `u64` JSON and the kernel count in. Every one fits.
pub fn u64_of(n: impl TryInto<u64>) -> u64 {
    n.try_into().unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_conversion_keeps_what_fits_and_saturates_past_it() {
        assert_eq!(i64_of(7), 7);
        assert_eq!(isize_of(7), 7);
        assert_eq!(usize_of(7_u64), 7);
        assert_eq!(usize_of(-1_i64), usize::MAX);
        assert_eq!(u32_of(7_usize), 7);
        assert_eq!(u32_of(u64::from(u32::MAX) + 1), u32::MAX);
        assert_eq!(u64_of(7_u128), 7);
        assert_eq!(u64_of(u128::MAX), u64::MAX);
    }
}
