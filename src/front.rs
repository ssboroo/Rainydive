//! OpenDive b4bbcde1ea471039c50b90dae9d7d5d7d543be62 • MIT (LICENSE-OpenDive)
//! The window the person works in, whichever way opendive's own windows lie.

#[cfg(windows)]
use opendive_core::Bounds;
use opendive_core::Front;
use xcap::Window;

pub struct InFront {
    pub window: Window,
    /// Whether one of opendive's own windows has the keyboard now.
    pub own_has_keyboard: bool,
    /// Where opendive's own panel is in front of it.
    #[cfg(windows)]
    pub covered: Vec<Bounds>,
}

impl InFront {
    /// The window that has the keyboard. When that is opendive's own, because the person just wrote
    /// there, it is the first one behind it.
    pub fn find() -> Option<Self> {
        // From front to back.
        let mut windows = Window::all().ok()?;
        let active = windows.iter().position(|window| window.is_focused().unwrap_or(false))?;
        let own = |window: &&Window| window.pid().is_ok_and(|pid| pid == std::process::id());
        let front = active
            + windows[active..]
                .iter()
                .position(|window| !own(&window) && !window.is_minimized().unwrap_or(true))?;
        Some(Self {
            own_has_keyboard: own(&&windows[active]),
            #[cfg(windows)]
            covered: windows[..front].iter().filter(own).filter_map(panel).collect(),
            window: windows.swap_remove(front),
        })
    }

    pub fn told(&self) -> Option<Front> {
        Some(Front {
            id: self.window.id().ok()?,
            app: self.window.app_name().unwrap_or_default(),
            title: self.window.title().unwrap_or_default(),
        })
    }
}

/// Where an own window is, unless it is the overlay: that covers the whole display and lets every
/// click through.
#[cfg(windows)]
fn panel(window: &Window) -> Option<Bounds> {
    let display = window.current_monitor().ok()?;
    let (width, height) = (window.width().ok()?, window.height().ok()?);
    let is_overlay = width >= display.width().ok()? && height >= display.height().ok()?;
    (!is_overlay).then_some(Bounds::new(window.x().ok()?, window.y().ok()?, width, height))
}
