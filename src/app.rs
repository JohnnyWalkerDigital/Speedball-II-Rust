//! The desktop shell: a window, the keyboard, the speakers and the clock,
//! offered to the game as a [`Host`].

use std::error::Error;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::config::{Config, Platform};
use crate::content::{self, ContentSource, OriginalFiles, Originals, Pack};
use crate::data::animations::Animations;
use crate::data::files::{
    read_amiga_disk, read_amiga_files, read_atari_disk, AmigaFiles, LoadError,
};
use crate::data::lookups::Lookups;
use crate::data::save_disk::SaveDisk;
use crate::data::{GameFiles, Rom};
use crate::game::events::Sound;
use crate::game::geometry::Side;
use crate::game::roster::Teams;
use crate::game::start::MatchStart;
use crate::game::{Match, MatchSetup};
use crate::graphics::{Assets, Canvas};
use crate::menu::flow::{self, Game, MenuContent};
use crate::menu::host::{Button, ButtonEvent, Closed, Control, Host, SoundBank};
use crate::menu::intro::{self, IntroAssets};
use crate::menu::play::{run_match, Controls};
use crate::menu::ram::MenuRam;
use crate::menu::ui::Ui;
use crate::pads::Pads;
use crate::render::MatchRenderer;
use crate::sound::data::{SoundContent, SoundData};
use crate::sound::SoundOutput;
use crate::window::keys::KeyEvent;
use crate::window::{self, Key, Window};

const WINDOW_TITLE: &str = "Speedball 2";

const BINDINGS: &[(Key, Button)] = &[
    (Key::ArrowUp, Button::Joystick(Side::Team1, Control::Up)),
    (Key::ArrowDown, Button::Joystick(Side::Team1, Control::Down)),
    (Key::ArrowLeft, Button::Joystick(Side::Team1, Control::Left)),
    (
        Key::ArrowRight,
        Button::Joystick(Side::Team1, Control::Right),
    ),
    (Key::Space, Button::Joystick(Side::Team1, Control::Fire)),
    (
        Key::ControlRight,
        Button::Joystick(Side::Team1, Control::Fire),
    ),
    (Key::KeyW, Button::Joystick(Side::Team2, Control::Up)),
    (Key::KeyS, Button::Joystick(Side::Team2, Control::Down)),
    (Key::KeyA, Button::Joystick(Side::Team2, Control::Left)),
    (Key::KeyD, Button::Joystick(Side::Team2, Control::Right)),
    (Key::ShiftLeft, Button::Joystick(Side::Team2, Control::Fire)),
    (
        Key::ControlLeft,
        Button::Joystick(Side::Team2, Control::Fire),
    ),
    (Key::Escape, Button::Escape),
    (Key::KeyP, Button::Pause),
    (Key::KeyN, Button::Step),
    (Key::KeyF, Button::FastForward),
    (Key::Digit1, Button::Number(1)),
    (Key::Digit2, Button::Number(2)),
    (Key::Digit3, Button::Number(3)),
    (Key::Digit4, Button::Number(4)),
    (Key::Digit5, Button::Number(5)),
    (Key::Digit6, Button::Number(6)),
    (Key::Digit7, Button::Number(7)),
    (Key::Digit8, Button::Number(8)),
    (Key::Digit9, Button::Number(9)),
];

/// Saves the Amiga sound samples as WAV files.
pub fn export_sounds(config: &Config, dir: &Path) -> Result<(), Box<dyn Error>> {
    let amiga = amiga_files(config)?;
    let samples = crate::sound::export_samples(&amiga.match_memory, dir)?;
    println!(
        "Wrote {samples} raw instrument samples to {} (at {} Hz, which may not be their real pitch)",
        dir.display(),
        crate::sound::wav::SAMPLE_RATE
    );
    let rendered = dir.join("rendered");
    let count = crate::sound::export_sounds(amiga.match_memory, &rendered)?;
    println!(
        "Wrote {count} game sounds, played through the driver, to {}",
        rendered.display()
    );
    Ok(())
}

/// `--disk`, or whichever the data folder has.
fn amiga_files(config: &Config) -> Result<AmigaFiles, LoadError> {
    match &config.disk {
        Some(path) => read_amiga_disk(path),
        None => read_amiga_files(&config.data_dir),
    }
}

/// The originals the game needs: the Amiga disk always, and the ST's for
/// its graphics.
fn load_originals(config: &Config) -> Result<OriginalFiles, Box<dyn Error>> {
    let files = GameFiles {
        amiga: amiga_files(config)?,
        atari_disk: match config.platform {
            Platform::Atari => Some(read_atari_disk(&config.data_dir)?),
            Platform::Amiga => None,
        },
    };
    Ok(OriginalFiles::new(files, config.mode.is_none()))
}

/// The graphics, text and tables a game needs, from the originals or
/// `--assets`.
struct Content {
    lookups: Lookups,
    teams: Teams,
    animations: Animations,
    start: MatchStart,
    sound: Option<SoundContent>,
    matches: Assets,
    menus: Option<MenuContent>,
    intro: Option<IntroAssets>,
}

impl Content {
    fn load(
        config: &Config,
        originals: &Originals,
        with_menus: bool,
    ) -> Result<Self, Box<dyn Error>> {
        let pack = config.assets.as_deref().map(Pack::open).transpose()?;
        let source: &dyn ContentSource = match &pack {
            Some(pack) => pack,
            None => originals,
        };
        let lookups = source.lookups()?;
        let teams = source.teams()?;
        let animations = source.animations()?.lay_out()?;
        let start = source.match_start()?.resolve(&animations)?;
        let sound = match source.sound() {
            Ok(sound) => Some(sound),
            Err(content::ContentError::Unavailable(what)) => {
                eprintln!("sound off: needs {what}");
                None
            }
            Err(error) => return Err(error.into()),
        };
        let matches = source.match_graphics(config.platform)?;
        if !with_menus {
            return Ok(Self {
                lookups,
                teams,
                animations,
                start,
                sound,
                matches,
                menus: None,
                intro: None,
            });
        }
        let intro = source.intro_graphics()?.zip(source.intro_text()?);
        Ok(Self {
            lookups,
            teams,
            animations,
            start,
            sound,
            matches,
            menus: Some(content::menu_content(source)?),
            intro: intro.map(|(graphics, text)| IntroAssets { graphics, text }),
        })
    }
}

pub fn run(config: Config) -> Result<(), Box<dyn Error>> {
    let originals = load_originals(&config)?;
    let with_menus = config.mode.is_none();
    let content = Content::load(&config, &originals.originals(), with_menus)?;
    let sound = SoundBanks::new(
        &config,
        content.sound.as_ref(),
        &originals.amiga.match_memory,
        originals.menu_ram.as_ref().map(MenuRam::bytes),
        &originals.amiga.intro_memory,
    );
    let OriginalFiles {
        mut rom, menu_ram, ..
    } = originals;
    rom.set_lookups(content.lookups);
    rom.set_teams(content.teams);
    rom.set_animations(content.animations, content.start);
    let renderer = MatchRenderer::new(content.matches, &rom);
    let rom = Rc::new(rom);
    match (menu_ram, content.menus) {
        (Some(ram), Some(menus)) => {
            play_with_menus(&config, rom, renderer, ram, menus, content.intro, sound)
        }
        _ => play_one_match(&config, rom, renderer, sound),
    }
}

/// `--extract`: writes the tables and graphics as an asset pack.
pub fn extract(config: &Config, dir: &Path) -> Result<(), Box<dyn Error>> {
    // The Amiga disk, and the ST's graphics if there are any.
    let files = GameFiles {
        amiga: amiga_files(config)?,
        atari_disk: read_atari_disk(&config.data_dir)
            .map_err(|error| eprintln!("no ST graphics: {error}"))
            .ok(),
    };
    let originals = OriginalFiles::new(files, true);
    let extracted = content::extract(&originals.originals(), dir)?;
    let platforms: Vec<_> = extracted
        .platforms
        .iter()
        .map(|p| format!("{p:?}"))
        .collect();
    println!(
        "Wrote an asset pack to {}: match graphics ({}){}{}{}. Play with it using --assets.",
        dir.display(),
        platforms.join(", "),
        if extracted.menus { ", menus" } else { "" },
        if extracted.intro { ", intro" } else { "" },
        if extracted.sound { ", sound" } else { "" },
    );
    Ok(())
}

/// `--mode`: one match, as before the menus existed.
fn play_one_match(
    config: &Config,
    rom: Rc<Rom>,
    renderer: MatchRenderer,
    sound: Option<SoundBanks>,
) -> Result<(), Box<dyn Error>> {
    let mut game = Match::new(MatchSetup::from_config(&rom, config), Rc::clone(&rom));
    let title = format!(
        "{WINDOW_TITLE} - {} vs {}",
        game.teams.team1.full_name.to_display_string(),
        game.teams.team2.full_name.to_display_string()
    );
    println!("{title} (seed {})", config.seed);
    let mut host = WindowHost::open(config, &title, sound)?;
    let mut ui = Ui::new(&mut host);
    let mut sped_up = false;
    let controls = Controls {
        take_over_on_touch: true,
        hold_at_end: true,
        replay_saves: None,
        sped_up: &mut sped_up,
        may_speed_up: false,
    };
    // Escape or closing the window ends it either way.
    let _ = run_match(&mut ui, &mut game, &renderer, controls);
    Ok(())
}

fn play_with_menus(
    config: &Config,
    rom: Rc<Rom>,
    renderer: MatchRenderer,
    ram: MenuRam,
    menus: MenuContent,
    intro: Option<IntroAssets>,
    sound: Option<SoundBanks>,
) -> Result<(), Box<dyn Error>> {
    let mut host = WindowHost::open(config, WINDOW_TITLE, sound)?;
    let mut ui = Ui::new(&mut host);
    if let Some(intro) = &intro {
        if intro::run(&mut ui, intro).is_err() {
            return Ok(()); // The window was closed.
        }
    }
    let save_disk = SaveDisk::new(&config.save_disk);
    let mut game = Game::new(rom, ram, menus, renderer, save_disk, config.seed);
    game.cheat = config.cheat;
    flow::run(&mut ui, &mut game);
    Ok(())
}

/// The sound driver and the two sets of samples it switches between.
struct SoundBanks {
    output: SoundOutput,
    match_ram: Vec<u8>,
    menu_ram: Option<Vec<u8>>,
    intro_ram: Option<Vec<u8>>,
}

impl SoundBanks {
    /// The sound content laid over the original memory of the match, the
    /// menus (if they are played) and the intro. Without sound content (or
    /// without an audio device) the game is silent.
    fn new(
        config: &Config,
        content: Option<&SoundContent>,
        match_base: &[u8],
        menu_base: Option<&[u8]>,
        intro_base: &[u8],
    ) -> Option<Self> {
        if config.mute {
            return None;
        }
        let content = content?;
        let lay_out = |data: &SoundData, base: &[u8]| {
            data.lay_out(&content.tables, base)
                .map_err(|error| eprintln!("sound off: {error}"))
                .ok()
        };
        let match_ram = lay_out(&content.game, match_base)?;
        let menu_ram = match menu_base {
            Some(base) => Some(lay_out(content.menus.as_ref()?, base)?),
            None => None,
        };
        let intro_ram = match &content.intro {
            Some(data) => Some(lay_out(data, intro_base)?),
            None => None,
        };
        let output = start_sound(menu_ram.clone().unwrap_or_else(|| match_ram.clone()))?;
        Some(Self {
            output,
            match_ram,
            menu_ram,
            intro_ram,
        })
    }

    fn use_bank(&self, bank: SoundBank) {
        let ram = match bank {
            SoundBank::Match => &self.match_ram,
            SoundBank::Menu => match &self.menu_ram {
                Some(ram) => ram,
                None => return,
            },
            SoundBank::Intro => match &self.intro_ram {
                Some(ram) => ram,
                None => return,
            },
        };
        self.output.set_ram(ram.clone());
    }
}

fn start_sound(ram: Vec<u8>) -> Option<SoundOutput> {
    match SoundOutput::start(ram) {
        Ok(output) => Some(output),
        Err(error) => {
            eprintln!("sound off: {error}");
            None
        }
    }
}

/// A window paced to the game's clock.
struct WindowHost {
    window: Window,
    pads: Pads,
    sound: Option<SoundBanks>,
    title: String,
    status: String,
    next_frame: Instant,
}

impl WindowHost {
    fn open(config: &Config, title: &str, sound: Option<SoundBanks>) -> Result<Self, String> {
        let window = Window::open(window::Options {
            title: title.to_string(),
            scale: config.scale,
            fullscreen: config.fullscreen,
            look: config.look.clone(),
            soften_oranges: f32::from(config.soften_oranges) / 100.0,
        })?;
        Ok(Self {
            window,
            pads: if config.pads {
                Pads::open()
            } else {
                Pads::off()
            },
            sound,
            title: title.to_string(),
            status: String::new(),
            next_frame: Instant::now(),
        })
    }
}

/// A key's presses and release, as the buttons it stands for.
fn bound(event: KeyEvent<Key>) -> impl Iterator<Item = KeyEvent<Button>> {
    let (KeyEvent::Pressed { key, .. } | KeyEvent::Released(key)) = event;
    let buttons = BINDINGS.iter().filter(move |(k, _)| *k == key);
    buttons.map(move |&(_, button)| match event {
        KeyEvent::Pressed { repeat, .. } => KeyEvent::Pressed {
            key: button,
            repeat,
        },
        KeyEvent::Released(_) => KeyEvent::Released(button),
    })
}

fn button_event(event: KeyEvent<Button>) -> ButtonEvent {
    match event {
        KeyEvent::Pressed { key, repeat } => ButtonEvent {
            button: key,
            pressed: true,
            repeat,
        },
        KeyEvent::Released(button) => ButtonEvent::release(button),
    }
}

impl Host for WindowHost {
    fn show(&mut self, frame: &Canvas, wait: Duration) -> Result<Vec<ButtonEvent>, Closed> {
        self.next_frame += wait;
        let now = Instant::now();
        if self.next_frame < now {
            self.next_frame = now; // Running late: don't try to catch up.
        }
        let events = self
            .window
            .show(frame, self.next_frame)
            .map_err(|window::Closed| Closed)?;
        let pads = self.pads.events(self.window.has_focus(), Instant::now());
        let keys = events.into_iter().flat_map(bound);
        Ok(keys.chain(pads).map(button_event).collect())
    }

    fn play_sound(&mut self, sound: Sound) {
        if let Some(banks) = &self.sound {
            banks.output.play(sound);
        }
    }

    fn use_sound_bank(&mut self, bank: SoundBank) {
        if let Some(banks) = &self.sound {
            banks.use_bank(bank);
        }
    }

    fn set_status(&mut self, status: &str) {
        if status != self.status {
            self.status = status.to_string();
            let title = match status {
                "" => self.title.clone(),
                _ => format!("{} [{status}]", self.title),
            };
            self.window.set_title(&title);
        }
    }
}
