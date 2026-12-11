//! A subscriber that keeps the events a test logs.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Debug;
use std::sync::OnceLock;

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};

/// An event a test logged: its level and its fields by name, the message under `message`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Logged {
    /// The event's level.
    pub level: Level,
    /// Each field's value, as `Debug` writes it and a string as it is.
    pub fields: BTreeMap<&'static str, String>,
}

impl Logged {
    /// The value of field `name`, if the event has it.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<&str> {
        self.fields.get(name).map(String::as_str)
    }
}

thread_local! {
    /// The events kept on this thread while [`logged`] runs on it.
    static KEPT: RefCell<Option<Vec<Logged>>> = const { RefCell::new(None) };
}

/// Whether [`Keeper`] is the process's global subscriber.
static GLOBAL: OnceLock<bool> = OnceLock::new();

/// Runs `run` with every event it logs on this thread kept, and gives its result and the
/// events in order.
pub fn logged<T>(run: impl FnOnce() -> T) -> (T, Vec<Logged>) {
    let global = *GLOBAL.get_or_init(|| tracing::subscriber::set_global_default(Keeper).is_ok());
    let outer = Outer(KEPT.replace(Some(Vec::new())));
    let result = if global {
        tracing::callsite::rebuild_interest_cache();
        run()
    } else {
        tracing::subscriber::with_default(Keeper, run)
    };
    let events = KEPT.take().unwrap_or_default();
    drop(outer);
    (result, events)
}

/// The events of an enclosing [`logged`] on this thread, put back as this one ends, on a
/// panic too.
struct Outer(Option<Vec<Logged>>);

impl Drop for Outer {
    fn drop(&mut self) {
        KEPT.set(self.0.take());
    }
}

/// Keeps each event logged on a thread that [`logged`] is running on, drops the rest and
/// ignores spans.
///
/// tracing caches whether a callsite is wanted from the subscriber of the first thread to reach
/// it, so a test thread with no subscriber would switch the callsite off for every other test.
/// This one is therefore installed globally when nothing else took that place. It wants every
/// callsite, and each run rebuilds the cache to cover a callsite reached while it was being
/// installed. Where another subscriber is global, every thread already has one, and this one
/// is set for the run alone.
struct Keeper;

impl Subscriber for Keeper {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        if !KEPT.try_with(|kept| kept.borrow().is_some()).unwrap_or(false) {
            return;
        }
        let mut fields = Fields(BTreeMap::new());
        event.record(&mut fields);
        let logged = Logged {
            level: *event.metadata().level(),
            fields: fields.0,
        };
        KEPT.with_borrow_mut(|kept| {
            if let Some(kept) = kept {
                kept.push(logged);
            }
        });
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

/// The fields of one event, written out.
struct Fields(BTreeMap<&'static str, String>);

impl Visit for Fields {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.0.insert(field.name(), value.to_owned());
    }

    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        self.0.insert(field.name(), format!("{value:?}"));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;

    use super::logged;

    fn warn() {
        tracing::warn!("reached");
    }

    #[test]
    fn an_event_is_kept_when_another_thread_reached_its_callsite_first() {
        let collecting = Barrier::new(2);
        let reached = Barrier::new(2);
        let logs = std::thread::scope(|scope| {
            scope.spawn(|| {
                collecting.wait();
                warn();
                reached.wait();
            });
            logged(|| {
                collecting.wait();
                reached.wait();
                warn();
            })
            .1
        });
        assert_eq!(logs.len(), 1, "{logs:#?}");
        assert_eq!(logs[0].field("message"), Some("reached"));
    }
}
