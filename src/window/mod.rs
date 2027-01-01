//! The game's window: shown on the GPU, through the CRT look or plain, with
//! the keyboard read as presses, repeats and releases.
//!
//! The game drives its own loop (it waits for the next frame in straight-line
//! code), so the window's events are pumped once a frame rather than the
//! window running the loop.

mod crt;
mod display;
pub mod keys;
mod plain;

use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::platform::pump_events::EventLoopExtPumpEvents;
use winit::window::{Window as WinitWindow, WindowId};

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
    /// The CRT look; plain pixels without.
    pub look: Option<Look>,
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

    pub fn set_title(&self, title: &str) {
        if let Some(window) = &self.state.window {
            window.set_title(title);
        }
    }

    fn pump(&mut self, timeout: Option<Duration>) {
        let _ = self.event_loop.pump_app_events(timeout, &mut self.state);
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
        match Display::new(Arc::clone(&window), self.options.look.clone()) {
            Ok(display) => self.display = Some(display),
            Err(error) => self.error = Some(error),
        }
        self.window = Some(window);
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => self.closed = true,
            WindowEvent::Resized(size) => {
                if let Some(display) = &mut self.display {
                    display.resize(size.width, size.height);
                }
            }
            WindowEvent::Focused(false) => self.focus_lost = true,
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    if !event.repeat {
                        self.changes
                            .push((code, event.state == ElementState::Pressed));
                    }
                }
            }
            _ => {}
        }
    }
}
