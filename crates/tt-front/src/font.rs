//! The fonts the front end draws with and the text styles that pick them.

/// One of the three fonts of the front end, by its number in the font chunks. The roles are
/// taken from where the front end uses each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrontFont {
    /// Font 0, `FENDFNT1`: slot and score sheet text, and the credits' lines.
    Plain = 0,
    /// Font 1, `FENDFNT2`: the same widths and heights as [`FrontFont::Plain`]. Lit text and the
    /// credits' headings.
    Lit = 1,
    /// Font 2, `NEWHEAD`: the status bar and the credits' flashing line.
    Head = 2,
}

impl FrontFont {
    /// The font's number.
    pub(crate) fn index(self) -> usize {
        self as usize
    }
}

/// How an item's text is drawn, which picks its font.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextStyle {
    /// Style 0, in [`FrontFont::Head`]: the status bar.
    Status,
    /// Style 1, in [`FrontFont::Plain`]: a slot's name at rest and every score sheet number.
    Plain,
    /// Style 2, in [`FrontFont::Lit`]: a slot hovered or pressed, a name being typed and every
    /// high score cell.
    Lit,
}

impl TextStyle {
    /// The font the style draws with.
    pub(crate) fn font(self) -> FrontFont {
        match self {
            Self::Status => FrontFont::Head,
            Self::Plain => FrontFont::Plain,
            Self::Lit => FrontFont::Lit,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_style_picks_the_font_the_original_does() {
        assert_eq!(
            [TextStyle::Status, TextStyle::Plain, TextStyle::Lit].map(|style| style.font().index()),
            [2, 0, 1]
        );
    }
}
