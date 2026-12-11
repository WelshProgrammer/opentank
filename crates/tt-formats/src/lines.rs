//! The text tables of the pack that list one thing a line: ASCII lines, a name first on each,
//! with a `*` after the last.

/// The byte that ends a table's last line.
pub(crate) const END: char = '*';

/// The lines of `item` before its first [`END`], less those of white space alone, and what
/// follows the [`END`], or `None` when the item has none.
///
/// # Errors
///
/// The position of the first byte that is not ASCII.
pub(crate) fn lines(item: &[u8]) -> Result<(Vec<&str>, Option<&str>), usize> {
    if let Some(at) = item.iter().position(|byte| !byte.is_ascii()) {
        return Err(at);
    }
    let text = str::from_utf8(item).map_err(|error| error.valid_up_to())?;
    let (text, rest) = match text.split_once(END) {
        Some((text, rest)) => (text, Some(rest)),
        None => (text, None),
    };
    let lines = text
        .lines()
        .filter(|line| !line.trim_ascii().is_empty())
        .collect();
    Ok((lines, rest))
}

/// Whether `name` is a name a line may start with: printable ASCII, and not empty.
pub(crate) fn is_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_graphic())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_is_its_lines_up_to_the_end_mark() {
        assert_eq!(
            lines(b"one, 1\r\n \t\r\ntwo, 2*\r\nnot read"),
            Ok((vec!["one, 1", "two, 2"], Some("\r\nnot read")))
        );
        assert_eq!(lines(b"one\n"), Ok((vec!["one"], None)));
        assert_eq!(lines(b"one\n\xe9"), Err(4));
        assert!(is_name("WAVE_1"));
        assert!(!is_name(""));
        assert!(!is_name("two words"));
    }
}
