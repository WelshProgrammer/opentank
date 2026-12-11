//! The console a Windows program started from Explorer or a shortcut is given, and freeing it.

/// Whether a console with `attached` processes on it was made for this process alone: a
/// program started from Explorer or a shortcut is the only one on its console, where one run
/// from a terminal shares it with the shell.
#[must_use]
pub fn is_own(attached: u32) -> bool {
    attached == 1
}

/// Frees the console when it was made for this process alone, before anything reads or writes
/// it, so no console window stands behind the game. A program run from a terminal keeps it.
/// `true` when it was freed: standard input, output and error then reach no console. Always
/// `false` on systems other than Windows.
#[must_use]
pub fn free_own() -> bool {
    #[cfg(windows)]
    {
        let mut first = [0_u32; 1];
        // SAFETY: the list is a writable buffer of exactly the one entry its length gives.
        let attached = unsafe { GetConsoleProcessList(first.as_mut_ptr(), 1) };
        // SAFETY: FreeConsole takes nothing and only detaches this process from its console.
        is_own(attached) && unsafe { FreeConsole() } != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetConsoleProcessList(list: *mut u32, length: u32) -> u32;
    fn FreeConsole() -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_console_of_this_process_alone_is_its_own() {
        assert!(is_own(1));
        assert!(!is_own(0));
        assert!(!is_own(2));
        assert!(!is_own(3));
    }

    #[cfg(not(windows))]
    #[test]
    fn elsewhere_no_console_is_freed() {
        assert!(!free_own());
    }
}
