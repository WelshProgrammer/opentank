//! Reports of the ids play reaches that do nothing, each logged once per level or front end
//! screen: a warning for an id opentank has no meaning for, or that the retail game never
//! makes or uses, and a debug line for a known id whose routine does nothing.
//!
//! What has been logged is kept per thread, beside the state of play: no saved, hashed or
//! compared value holds it, and keeping it draws no random number and changes no result.

use std::cell::RefCell;
use std::collections::HashSet;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher, Hash};

/// What a report is given once in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scope {
    /// A level, from the making of its world.
    Level,
    /// A front end screen, from its coming up.
    Screen,
}

/// A report already given: its scope, the file and line of its call, and a hash of its id
/// and of the values that tell its callers apart.
type Given = (Scope, &'static str, u32, u64);

thread_local! {
    static GIVEN: RefCell<HashSet<Given>> = RefCell::new(HashSet::new());
}

/// Whether the report at `line` of `file`, told apart by `key`, is the first of its kind in
/// `scope` on this thread, which then counts it as given.
#[must_use]
pub fn first(scope: Scope, file: &'static str, line: u32, key: &impl Hash) -> bool {
    let hash = BuildHasherDefault::<DefaultHasher>::default().hash_one(key);
    GIVEN.with_borrow_mut(|given| given.insert((scope, file, line, hash)))
}

/// Forgets the reports given in `scope` on this thread, as a new level or screen starts.
pub fn forget(scope: Scope) {
    GIVEN.with_borrow_mut(|given| given.retain(|(of, ..)| *of != scope));
}

/// Logs, once per `scope` as [`first`] counts, the warning
/// `An unknown <what> ID: <id> was <called|wanted> but is not implemented`, with the id and
/// the given fields as structured fields. "called" is for an id that is run, "wanted" for one
/// that is looked up. `key` tells callers at the same place apart, such as a trigger's place
/// in its level; the id itself is always part of it. A known id whose routine does nothing
/// goes through [`no_op_id!`](crate::no_op_id) instead.
///
/// The crate that calls it depends on `tracing`.
///
/// ```text
/// unknown_id!(Scope::Level, called "trigger action", 66_u8, key = (trigger, place), trigger, place);
/// ```
#[macro_export]
macro_rules! unknown_id {
    ($scope:expr, called $what:expr, $id:expr, key = $key:expr $(, $($field:tt)+)?) => {
        $crate::unknown_id!(@give $scope, "called", $what, $id, $key $(, $($field)+)?)
    };
    ($scope:expr, wanted $what:expr, $id:expr, key = $key:expr $(, $($field:tt)+)?) => {
        $crate::unknown_id!(@give $scope, "wanted", $what, $id, $key $(, $($field)+)?)
    };
    (@give $scope:expr, $verb:literal, $what:expr, $id:expr, $key:expr $(, $($field:tt)+)?) => {{
        let id = $id;
        if $crate::report::first($scope, file!(), line!(), &(id, $key)) {
            ::tracing::warn!(
                id,
                $($($field)+,)?
                "An unknown {} ID: {} was {} but is not implemented",
                $what,
                id,
                $verb
            );
        }
    }};
}

/// Logs at debug level, once per `scope` as [`first`] counts, the line
/// `The <what> ID: <id> (<name>) was called and does nothing`, with the id, `name` and the
/// given fields as structured fields. It is for an id that is known and named, whose routine
/// does nothing in play; an id with no known meaning, or one the retail game never uses, goes
/// through [`unknown_id!`] and is a warning. `name` is written as `Debug` writes it, so a
/// variant gives its own name. `key` is as for [`unknown_id!`].
///
/// The crate that calls it depends on `tracing`.
///
/// ```text
/// no_op_id!(Scope::Level, "trigger action", 76_u8, name = kind, key = (trigger, place), trigger, place);
/// ```
#[macro_export]
macro_rules! no_op_id {
    ($scope:expr, $what:expr, $id:expr, name = $name:expr, key = $key:expr $(, $($field:tt)+)?) => {{
        let id = $id;
        let name = $name;
        if $crate::report::first($scope, file!(), line!(), &(id, $key)) {
            ::tracing::debug!(
                id,
                name = ?name,
                $($($field)+,)?
                "The {} ID: {} ({:?}) was called and does nothing",
                $what,
                id,
                name
            );
        }
    }};
}

#[cfg(test)]
mod tests {
    use super::{Scope, first, forget};

    #[test]
    fn a_warning_is_first_once_per_scope_and_key_until_its_scope_is_forgotten() {
        assert!(first(Scope::Level, "a.rs", 1, &(66_u8, 3_usize)));
        assert!(!first(Scope::Level, "a.rs", 1, &(66_u8, 3_usize)));
        assert!(first(Scope::Level, "a.rs", 1, &(66_u8, 4_usize)));
        assert!(first(Scope::Level, "a.rs", 2, &(66_u8, 3_usize)));
        assert!(first(Scope::Screen, "a.rs", 1, &(66_u8, 3_usize)));
        forget(Scope::Level);
        assert!(first(Scope::Level, "a.rs", 1, &(66_u8, 3_usize)));
        assert!(!first(Scope::Screen, "a.rs", 1, &(66_u8, 3_usize)));
    }
}
