//! The game's window: shown on the GPU, through the CRT look or plain, with
//! the keyboard read as presses, repeats and releases.
//!
//! The game drives its own loop (it waits for the next frame in straight-line
//! code), so the window's events are pumped once a frame rather than the
//! window running the loop.

mod crt;
mod display;
pub mod keys;
mod oranges;
mod plain;

use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::platform::pump_events::EventLoopExtPumpEvents;
use winit::window::{Fullscreen, Window as WinitWindow, WindowId};

use self::display::Display;
use self::keys::{KeyEvent, KeyRepeat};
use crate::graphics::Canvas;
use crate::menu::ui::{SCREEN_HEIGHT, SCREEN_WIDTH};

pub use self::crt::Look;
pub use winit::keyboard::KeyCode as Key;

/// The window was closed.
#[derive(Debug)]
pub struct Closed;

/// How the window starts.
pub struct Options {
    pub title: String,
    /// The window's size, in multiples of the frame (in the system's
    /// points, so a Retina screen has twice the pixels).
    pub scale: u8,
    pub fullscreen: bool,
    /// The CRT look; plain pixels without.
    pub look: Option<Look>,
    /// How much to soften the oranges and reds under it, 0 to 1.
    pub soften_oranges: f32,
}

pub struct Window {
    event_loop: EventLoop<()>,
    state: State,
    keys: KeyRepeat<KeyCode>,
}

/// What the window's events update.
struct State {
    options: Options,
    window: Option<Arc<WinitWindow>>,
    display: Option<Display>,
    error: Option<String>,
    changes: Vec<(KeyCode, bool)>,
    modifiers: ModifiersState,
    focus_lost: bool,
    closed: bool,
}

impl Window {
    pub fn open(options: Options) -> Result<Self, String> {
        let event_loop = EventLoop::new().map_err(|error| error.to_string())?;
        let mut window = Self {
            event_loop,
            state: State {
                options,
                window: None,
                display: None,
                error: None,
                changes: Vec::new(),
                modifiers: ModifiersState::empty(),
                focus_lost: false,
                closed: false,
            },
            keys: KeyRepeat::default(),
        };
        // The window is made once the event loop says the app can start.
        while window.state.display.is_none() {
            window.pump(Some(Duration::from_millis(10)));
            if let Some(error) = window.state.error.take() {
                return Err(error);
            }
            if window.state.closed {
                return Err("the window closed as it opened".into());
            }
        }
        Ok(window)
    }

    /// Shows `canvas`, then waits until `until` while handling the
    /// window's events. Returns the keys pressed, repeated and released.
    pub fn show(
        &mut self,
        canvas: &Canvas,
        until: Instant,
    ) -> Result<Vec<KeyEvent<KeyCode>>, Closed> {
        if let Some(display) = &mut self.state.display {
            display.show(canvas);
        }
        loop {
            let wait = until.saturating_duration_since(Instant::now());
            self.pump(Some(wait));
            if self.state.closed {
                return Err(Closed);
            }
            if Instant::now() >= until {
                break;
            }
        }
        let mut events = if std::mem::take(&mut self.state.focus_lost) {
            self.keys.release_all()
        } else {
            Vec::new()
        };
        let changes = std::mem::take(&mut self.state.changes);
        events.extend(self.keys.update(&changes, Instant::now()));
        Ok(events)
    }

    /// Whether key presses come to this window.
    pub fn has_focus(&self) -> bool {
        self.state.window.as_ref().is_some_and(|w| w.has_focus())
    }

    pub fn set_title(&self, title: &str) {
        if let Some(window) = &self.state.window {
            window.set_title(title);
        }
    }

    fn pump(&mut self, timeout: Option<Duration>) {
        let _ = self.event_loop.pump_app_events(timeout, &mut self.state);
    }
}

/// The system's shortcut for fullscreen: Ctrl+Cmd+F on a Mac, F11
/// elsewhere.
fn is_fullscreen_shortcut(code: KeyCode, modifiers: ModifiersState) -> bool {
    if cfg!(target_os = "macos") {
        code == KeyCode::KeyF && modifiers == ModifiersState::CONTROL | ModifiersState::SUPER
    } else {
        code == KeyCode::F11
    }
}

fn fullscreen(on: bool) -> Option<Fullscreen> {
    on.then_some(Fullscreen::Borderless(None))
}

impl State {
    fn toggle_fullscreen(&self) {
        if let Some(window) = &self.window {
            window.set_fullscreen(fullscreen(window.fullscreen().is_none()));
        }
    }

    fn key(&mut self, code: KeyCode, pressed: bool) {
        if pressed && is_fullscreen_shortcut(code, self.modifiers) {
            self.toggle_fullscreen();
            return;
        }
        // Cmd and the Windows key make shortcuts, not moves; and a Mac does
        // not say when a key pressed with Cmd is let go.
        if pressed && self.modifiers.super_key() {
            return;
        }
        self.changes.push((code, pressed));
    }
}

impl ApplicationHandler for State {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let scale = f64::from(self.options.scale);
        let attributes = WinitWindow::default_attributes()
            .with_title(self.options.title.clone())
            .with_inner_size(LogicalSize::new(
                SCREEN_WIDTH as f64 * scale,
                SCREEN_HEIGHT as f64 * scale,
            ))
            .with_min_inner_size(LogicalSize::new(SCREEN_WIDTH as f64, SCREEN_HEIGHT as f64));
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                self.error = Some(error.to_string());
                return;
            }
        };
        match Display::new(
            Arc::clone(&window),
            self.options.look.clone(),
            self.options.soften_oranges,
        ) {
            Ok(display) => self.display = Some(display),
            Err(error) => self.error = Some(error),
        }
        // Only now, so that it has a size to go back to.
        window.set_fullscreen(fullscreen(self.options.fullscreen));
        window.set_cursor_visible(!self.options.fullscreen);
        self.window = Some(window);
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => self.closed = true,
            WindowEvent::Resized(size) => {
                if let Some(display) = &mut self.display {
                    display.resize(size.width, size.height);
                }
                // However it got there: the shortcut or the title bar.
                if let Some(window) = &self.window {
                    window.set_cursor_visible(window.fullscreen().is_none());
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::Focused(false) => self.focus_lost = true,
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    if !event.repeat {
                        self.key(code, event.state == ElementState::Pressed);
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_systems_shortcut_switches_fullscreen() {
        let (control, cmd) = (ModifiersState::CONTROL, ModifiersState::SUPER);
        let mac = cfg!(target_os = "macos");
        assert_eq!(is_fullscreen_shortcut(KeyCode::KeyF, control | cmd), mac);
        assert_eq!(
            is_fullscreen_shortcut(KeyCode::F11, ModifiersState::empty()),
            !mac
        );
        // F alone is the game's, and so is F with the fire button's Ctrl.
        assert!(!is_fullscreen_shortcut(
            KeyCode::KeyF,
            ModifiersState::empty()
        ));
        assert!(!is_fullscreen_shortcut(KeyCode::KeyF, control));
    }
}
