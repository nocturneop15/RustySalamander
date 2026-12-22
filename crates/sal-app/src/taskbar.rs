//! The file operations' progress on the main window's taskbar button.

/// What the taskbar button shows. The fractions are 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum State {
    /// No operation runs: a plain button.
    #[default]
    Idle,
    /// Something runs, how much of it is done isn't known (a moving bar).
    Working,
    /// This much is done (green).
    Running(f32),
    /// Everything running is paused (yellow).
    Paused(f32),
    /// An operation waits for an answer (red).
    Waiting(f32),
}

/// The button's bar has this many steps: Windows is told only of a change
/// that can be seen.
const STEPS: u64 = 200;
/// A paused or waiting operation shows at least this many steps, or its
/// colour couldn't be seen at the start.
const MIN_COLOURED: u64 = 10;

/// How Windows is told: the kind of bar, and its steps done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Shown {
    #[default]
    None,
    Moving,
    Green(u64),
    Yellow(u64),
    Red(u64),
}

fn shown(state: State) -> Shown {
    let steps = |f: f32| ((f.clamp(0.0, 1.0) * STEPS as f32) as u64).min(STEPS);
    match state {
        State::Idle => Shown::None,
        State::Working => Shown::Moving,
        State::Running(f) => Shown::Green(steps(f)),
        State::Paused(f) => Shown::Yellow(steps(f).max(MIN_COLOURED)),
        State::Waiting(f) => Shown::Red(steps(f).max(MIN_COLOURED)),
    }
}

/// The main window's taskbar button.
#[derive(Default)]
pub struct Taskbar {
    last: Shown,
    /// Windows' taskbar, once needed; `Some(None)`: there is none.
    #[cfg(windows)]
    list: Option<Option<windows::Win32::UI::Shell::ITaskbarList3>>,
}

impl Taskbar {
    /// Show `state` on the button of the window `hwnd`. Only on the window's
    /// thread, once COM is there (`dnd::register`).
    pub fn show(&mut self, hwnd: isize, state: State) {
        let new = shown(state);
        if new != self.last {
            self.last = new;
            self.tell(hwnd, new);
        }
    }

    #[cfg(windows)]
    fn tell(&mut self, hwnd: isize, new: Shown) {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
        use windows::Win32::UI::Shell::{ITaskbarList3, TaskbarList, TBPF_ERROR, TBPF_INDETERMINATE, TBPF_NOPROGRESS, TBPF_NORMAL, TBPF_PAUSED};
        let list = self.list.get_or_insert_with(|| unsafe {
            let made = CoCreateInstance::<_, ITaskbarList3>(&TaskbarList, None, CLSCTX_INPROC_SERVER).and_then(|l| l.HrInit().map(|_| l));
            made.map_err(|e| crate::debuglog::write(format!("no progress on the taskbar button: {e}"))).ok()
        });
        let Some(list) = list else { return };
        let (flag, steps) = match new {
            Shown::None => (TBPF_NOPROGRESS, None),
            Shown::Moving => (TBPF_INDETERMINATE, None),
            Shown::Green(n) => (TBPF_NORMAL, Some(n)),
            Shown::Yellow(n) => (TBPF_PAUSED, Some(n)),
            Shown::Red(n) => (TBPF_ERROR, Some(n)),
        };
        let h = HWND(hwnd as *mut _);
        // only for show: a taskbar that doesn't answer changes nothing else
        unsafe {
            if let Some(n) = steps {
                let _ = list.SetProgressValue(h, n, STEPS);
            }
            let _ = list.SetProgressState(h, flag);
        }
    }

    /// Elsewhere no taskbar button.
    #[cfg(not(windows))]
    fn tell(&mut self, _: isize, _: Shown) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_steps() {
        assert_eq!(shown(State::Idle), Shown::None);
        assert_eq!(shown(State::Working), Shown::Moving);
        assert_eq!(shown(State::Running(0.0)), Shown::Green(0));
        assert_eq!(shown(State::Running(0.5)), Shown::Green(100));
        assert_eq!(shown(State::Running(1.5)), Shown::Green(STEPS));
        // the colour is seen from the start
        assert_eq!(shown(State::Paused(0.0)), Shown::Yellow(MIN_COLOURED));
        assert_eq!(shown(State::Waiting(0.0)), Shown::Red(MIN_COLOURED));
        assert_eq!(shown(State::Waiting(0.75)), Shown::Red(150));
    }
}
