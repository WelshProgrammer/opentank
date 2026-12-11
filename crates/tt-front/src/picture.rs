//! The pictures of an item, f0 to f5 in the order of its file, by what each shows for each kind
//! of item.

/// F0, the picture every item starts out showing.
pub(crate) const FIRST: usize = 0;
/// F0 of a slot, a choice box, a score cell, a number box or the credits' box.
pub(crate) const PLAIN: usize = 0;
/// F1, drawn over an item whose pointer is on it.
pub(crate) const HOVER: usize = 1;
/// F2, shown while the item is pressed.
pub(crate) const PRESSED: usize = 2;

/// The pictures of a button, a slider's arrows and knob, and the status bar.
pub(crate) mod button {
    /// F0, the button at rest.
    pub(crate) const NORMAL: usize = 0;
}

/// The pictures of the toggle.
pub(crate) mod toggle {
    /// F0, a standard game.
    pub(crate) const STANDARD: usize = 0;
    /// F2, a tough game.
    pub(crate) const TOUGH: usize = 2;
    /// F3, a standard game while the toggle is pressed.
    pub(crate) const STANDARD_PRESSED: usize = 3;
    /// F4, a tough game while the toggle is pressed.
    pub(crate) const TOUGH_PRESSED: usize = 4;
}

/// The pictures of a level icon.
pub(crate) mod level {
    /// F0, a level already won.
    pub(crate) const OPEN: usize = 0;
    /// F3, a level not yet open.
    pub(crate) const LOCKED: usize = 3;
    /// F4, a level open and not yet won, the tank on a grey ground. A campaign map shows it on
    /// the next level only; training and the time trial show it on every unwon level.
    pub(crate) const UNWON: usize = 4;
    /// F5, [`UNWON`] while the icon is pressed.
    pub(crate) const UNWON_PRESSED: usize = 5;
}

/// The pictures of an era icon.
pub(crate) mod era {
    /// F0, an era open.
    pub(crate) const OPEN: usize = 0;
    /// F3, an era not yet open.
    pub(crate) const LOCKED: usize = 3;
}
