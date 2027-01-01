//! Controllers, read through the operating system by `gilrs` and turned
//! into the same button events as the keyboard's.
//!
//! The first controller used plays team 1 and works the menus; the second
//! plays team 2. The Amiga's joystick had one button, so a controller's
//! others are the port's own controls or do nothing.

use std::time::Instant;

use gilrs::{Axis, EventType, GamepadId, Gilrs};

use crate::game::geometry::Side;
use crate::menu::host::{Button, Control};
use crate::window::keys::{KeyEvent, KeyRepeat};

/// How far the stick must be pushed to count, and how far back it must come
/// to stop counting, so that it can't flicker between the two.
const PUSHED: f32 = 0.5;
const LET_GO: f32 = 0.35;
/// The same for each direction's share of the push. At the sine of 22.5
/// degrees the eight directions have equal room.
const SHARE: f32 = 0.42;
const SHARE_LET_GO: f32 = 0.34;

const DIRECTIONS: [Control; 4] = [Control::Up, Control::Down, Control::Left, Control::Right];

/// The system's controllers, if it has any way to read them.
pub struct Pads {
    gilrs: Option<Gilrs>,
    players: Players<GamepadId>,
}

impl Pads {
    pub fn open() -> Self {
        let gilrs = Gilrs::new()
            .map_err(|error| eprintln!("controllers off: {error}"))
            .ok();
        Self {
            gilrs,
            players: Players::new(),
        }
    }

    /// No controllers, whatever is connected.
    pub fn off() -> Self {
        Self {
            gilrs: None,
            players: Players::new(),
        }
    }

    /// What happened on the controllers since the last frame. They are
    /// ignored while the window is not `focused`.
    pub fn events(&mut self, focused: bool, now: Instant) -> Vec<KeyEvent<Button>> {
        let Some(gilrs) = &mut self.gilrs else {
            return Vec::new();
        };
        self.players.focused = focused;
        while let Some(event) = gilrs.next_event() {
            match event.event {
                EventType::ButtonPressed(button, _) => {
                    self.players.button(event.id, button, true);
                }
                EventType::ButtonReleased(button, _) => {
                    self.players.button(event.id, button, false);
                }
                EventType::AxisChanged(Axis::LeftStickX, x, _) => {
                    self.players.pad(event.id).stick.0 = x;
                }
                EventType::AxisChanged(Axis::LeftStickY, y, _) => {
                    self.players.pad(event.id).stick.1 = y;
                }
                EventType::Disconnected => self.players.disconnected(event.id),
                _ => {}
            }
        }
        let events = self.players.frame(now);
        for (id, number) in self.players.joined.drain(..) {
            println!("player {number}: {}", gilrs.gamepad(id).name());
        }
        events
    }
}

/// What is held on a controller.
#[derive(Clone, Copy, Default)]
struct Pad {
    /// Right and up are positive.
    stick: (f32, f32),
    /// The directions the stick and the d-pad point, as [`DIRECTIONS`].
    stick_points: [bool; 4],
    d_pad: [bool; 4],
    /// The directions the game was told are held.
    told: [bool; 4],
}

/// Which controller each player has, and what the game should hear.
struct Players<Id> {
    pads: Vec<(Id, Pad)>,
    /// Team 1's and team 2's.
    players: [Option<Id>; 2],
    /// Who has just joined, as player 1 or 2.
    joined: Vec<(Id, usize)>,
    changes: Vec<(Button, bool)>,
    repeat: KeyRepeat<Button>,
    focused: bool,
}

impl<Id: Copy + PartialEq> Players<Id> {
    fn new() -> Self {
        Self {
            pads: Vec::new(),
            players: [None; 2],
            joined: Vec::new(),
            changes: Vec::new(),
            repeat: KeyRepeat::default(),
            focused: true,
        }
    }

    fn pad(&mut self, id: Id) -> &mut Pad {
        let index = match self.pads.iter().position(|(pad, _)| *pad == id) {
            Some(index) => index,
            None => {
                self.pads.push((id, Pad::default()));
                self.pads.len() - 1
            }
        };
        &mut self.pads[index].1
    }

    fn side(&self, id: Id) -> Option<Side> {
        match self.players.iter().position(|player| *player == Some(id))? {
            0 => Some(Side::Team1),
            _ => Some(Side::Team2),
        }
    }

    /// The side `id` plays on, joining in if there is a place.
    fn join(&mut self, id: Id) -> Option<Side> {
        if self.side(id).is_none() && self.focused {
            let place = self.players.iter().position(Option::is_none)?;
            self.players[place] = Some(id);
            self.joined.push((id, place + 1));
        }
        self.side(id)
    }

    fn button(&mut self, id: Id, button: gilrs::Button, pressed: bool) {
        let direction = match button {
            gilrs::Button::DPadUp => Some(0),
            gilrs::Button::DPadDown => Some(1),
            gilrs::Button::DPadLeft => Some(2),
            gilrs::Button::DPadRight => Some(3),
            _ => None,
        };
        if let Some(direction) = direction {
            if pressed {
                self.join(id);
            }
            self.pad(id).d_pad[direction] = pressed;
            self.tell_directions(id);
            return;
        }
        let Some(make) = (match button {
            gilrs::Button::South => {
                Some((|side| Button::Joystick(side, Control::Fire)) as fn(_) -> _)
            }
            gilrs::Button::Start => Some((|_| Button::Pause) as fn(_) -> _),
            gilrs::Button::Select => Some((|_| Button::Escape) as fn(_) -> _),
            // The right shoulder.
            gilrs::Button::RightTrigger => Some((|_| Button::FastForward) as fn(_) -> _),
            _ => None,
        }) else {
            return;
        };
        let side = if pressed {
            self.join(id)
        } else {
            self.side(id)
        };
        if let Some(side) = side {
            self.changes.push((make(side), pressed));
        }
    }

    /// Tells the game which directions `id` has started or stopped holding.
    fn tell_directions(&mut self, id: Id) {
        let Some(side) = self.side(id) else { return };
        let pad = self.pad(id);
        let mut changes = Vec::new();
        for (i, control) in DIRECTIONS.into_iter().enumerate() {
            let held = pad.d_pad[i] || pad.stick_points[i];
            if held != pad.told[i] {
                pad.told[i] = held;
                changes.push((Button::Joystick(side, control), held));
            }
        }
        self.changes.extend(changes);
    }

    /// The player's place is free for the next controller used.
    fn disconnected(&mut self, id: Id) {
        if let Some(side) = self.side(id) {
            for control in DIRECTIONS.into_iter().chain([Control::Fire]) {
                self.changes.push((Button::Joystick(side, control), false));
            }
            for button in [Button::Pause, Button::Escape, Button::FastForward] {
                self.changes.push((button, false));
            }
        }
        for player in &mut self.players {
            if *player == Some(id) {
                *player = None;
            }
        }
        self.pads.retain(|(pad, _)| *pad != id);
    }

    /// The events for this frame, once everything has been noted. The
    /// sticks are read only now, as their two axes arrive one at a time.
    fn frame(&mut self, now: Instant) -> Vec<KeyEvent<Button>> {
        let ids: Vec<Id> = self.pads.iter().map(|(id, _)| *id).collect();
        for id in ids {
            let pad = self.pad(id);
            pad.stick_points = stick_points(pad.stick, pad.stick_points);
            if pad.stick_points.contains(&true) {
                self.join(id);
            }
            self.tell_directions(id);
        }
        let changes = std::mem::take(&mut self.changes);
        if !self.focused {
            // What is still held counts again once the window is back.
            for (_, pad) in &mut self.pads {
                pad.told = [false; 4];
            }
            return self.repeat.release_all();
        }
        self.repeat.update(&changes, now)
    }
}

/// The directions, as [`DIRECTIONS`], a stick at `(x, y)` points, given
/// those it pointed before.
fn stick_points((x, y): (f32, f32), before: [bool; 4]) -> [bool; 4] {
    let push = x.hypot(y);
    let needed = if before.contains(&true) {
        LET_GO
    } else {
        PUSHED
    };
    if push < needed {
        return [false; 4];
    }
    let mut points = [y, -y, -x, x];
    for (share, before) in points.iter_mut().zip(before) {
        let needed = if before { SHARE_LET_GO } else { SHARE };
        *share = *share / push - needed;
    }
    points.map(|share| share >= 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window::keys::DELAY;
    use gilrs::Button as PadButton;

    const NONE: [bool; 4] = [false; 4];
    const UP: [bool; 4] = [true, false, false, false];
    const UP_RIGHT: [bool; 4] = [true, false, false, true];
    const RIGHT: [bool; 4] = [false, false, false, true];

    fn joystick(side: Side, control: Control) -> Button {
        Button::Joystick(side, control)
    }

    fn pressed(key: Button) -> KeyEvent<Button> {
        KeyEvent::Pressed { key, repeat: false }
    }

    fn at(degrees: f32, push: f32) -> (f32, f32) {
        let (sin, cos) = degrees.to_radians().sin_cos();
        (cos * push, sin * push)
    }

    #[test]
    fn the_stick_points_eight_ways_past_its_dead_zone() {
        assert_eq!(stick_points((0.1, -0.2), NONE), NONE);
        assert_eq!(stick_points(at(0.0, 1.0), NONE), RIGHT);
        assert_eq!(stick_points(at(45.0, 1.0), NONE), UP_RIGHT);
        assert_eq!(stick_points(at(90.0, 0.6), NONE), UP);
        let down_left = [false, true, true, false];
        assert_eq!(stick_points(at(225.0, 1.0), NONE), down_left);
        // Every angle points somewhere, one way or two neighbouring ones.
        for angle in 0..360 {
            let ways = stick_points(at(angle as f32, 1.0), NONE);
            let count = ways.iter().filter(|&&way| way).count();
            assert!((1..=2).contains(&count), "{angle} degrees: {ways:?}");
        }
    }

    #[test]
    fn the_stick_does_not_flicker_at_the_edges() {
        // Hovering at the dead zone's edge.
        assert_eq!(stick_points(at(0.0, 0.45), NONE), NONE);
        assert_eq!(stick_points(at(0.0, 0.45), RIGHT), RIGHT);
        // Hovering between right and up-right.
        assert_eq!(stick_points(at(22.5, 1.0), RIGHT), RIGHT);
        assert_eq!(stick_points(at(22.5, 1.0), UP_RIGHT), UP_RIGHT);
    }

    #[test]
    fn controllers_join_in_the_order_they_are_used() {
        let now = Instant::now();
        let mut players = Players::new();
        players.pad('a');
        players.button('b', PadButton::South, true);
        players.button('a', PadButton::DPadLeft, true);
        // There is no third player.
        players.button('c', PadButton::Start, true);
        assert_eq!(
            players.frame(now),
            [
                pressed(joystick(Side::Team1, Control::Fire)),
                pressed(joystick(Side::Team2, Control::Left)),
            ]
        );
        assert_eq!(players.joined, [('b', 1), ('a', 2)]);
    }

    #[test]
    fn the_stick_and_d_pad_hold_a_direction_together() {
        let now = Instant::now();
        let right = joystick(Side::Team1, Control::Right);
        let mut players = Players::new();
        players.pad('a').stick = (1.0, 0.0);
        assert_eq!(players.frame(now), [pressed(right)]);
        players.button('a', PadButton::DPadRight, true);
        players.pad('a').stick = (0.0, 0.0);
        assert_eq!(players.frame(now), []);
        let repeat = KeyEvent::Pressed {
            key: right,
            repeat: true,
        };
        assert_eq!(players.frame(now + DELAY), [repeat]);
        players.button('a', PadButton::DPadRight, false);
        assert_eq!(players.frame(now + DELAY), [KeyEvent::Released(right)]);
    }

    #[test]
    fn unplugging_lets_go_and_frees_the_place() {
        let now = Instant::now();
        let fire = joystick(Side::Team1, Control::Fire);
        let mut players = Players::new();
        players.button('a', PadButton::South, true);
        players.frame(now);
        players.disconnected('a');
        assert_eq!(players.frame(now), [KeyEvent::Released(fire)]);
        players.button('b', PadButton::South, true);
        assert_eq!(players.frame(now), [pressed(fire)]);
    }

    #[test]
    fn nothing_counts_while_the_window_is_in_the_background() {
        let now = Instant::now();
        let up = joystick(Side::Team1, Control::Up);
        let mut players = Players::new();
        players.button('a', PadButton::DPadUp, true);
        players.frame(now);
        players.focused = false;
        players.button('a', PadButton::Select, true);
        players.button('b', PadButton::South, true);
        assert_eq!(players.frame(now), [KeyEvent::Released(up)]);
        assert_eq!(players.frame(now + DELAY), []);
        players.focused = true;
        players.button('a', PadButton::Select, false);
        assert_eq!(players.frame(now + DELAY), [pressed(up)]);
    }
}
