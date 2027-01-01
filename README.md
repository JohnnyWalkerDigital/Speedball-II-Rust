# Speedball 2 (Rust)

A faithful port of the Bitmap Brothers' *Speedball 2: Brutal Deluxe* to
Rust: the matches, the computer players, the intro, the menus (knockout,
league, cup, practice and two-player games, the manager screens, saving and
loading), goal replays and the original sound. It looks and plays like the
original Amiga game.

The game's graphics, tables, words and sound are not included. It reads
them from your own copy of the original game, so you need its files before
it will run.

**No Speedball II assets are included in this repository. Speedball II
is copyright The Bitmap Brothers/Rebellion.**

## Getting started

This project is the game's engine. Your disk is the game. You need both.

**1. Get your game disk ready.** You need your own copy of the original Amiga
game, saved on your computer as a file ending in `.ipf`.

**2. Install Rust.** This is the free tool that builds the game. Follow the
steps at [rust-lang.org](https://www.rust-lang.org/tools/install), and say yes
to anything else it asks to install.

**3. Download this project.** Press the green **Code** button at the top of
this page, choose **Download ZIP**, and open the file to unpack it.

**4. Put your disk in.** Inside the project's folder is a folder called
`originals`. Put your `.ipf` file in it. Its name doesn't matter.

```
Speedball-II-Rust/
└── originals/
    └── your-disk.ipf
```

**5. Play!** Open the app called Terminal (on a Mac) or PowerShell (on
Windows). Type `cd` and a space, drag the project's folder onto the window,
and press Enter. Then type this and press Enter:

```bash
cargo run --release
```

The first time takes a while, as it builds the game. After that it's quick.

### How to play

| | Keyboard | Controller |
| --- | --- | --- |
| Move | Arrow keys | D-pad or left stick |
| Fire, or choose in a menu | Space | A (Cross) |
| Pause a match | P | Start |
| Go back, or quit from the main menu | Esc | Back (Share, Create, -) |

Press fire to skip the intro. A second player can use W A S D and Left Shift,
or a second controller.

### If it doesn't work

- **"command not found: cargo"**: close the terminal, open a new one, and try
  again. If that doesn't help, go back to step 2.
- **"could not find `Cargo.toml`"**: the terminal is in the wrong folder. Do
  the `cd` part of step 5 again.
- **"no Amiga disk image"** or **"cannot read"**: the game can't find your
  disk. Check step 4, and that the file ends in `.ipf`.
- **You'd rather have a window than the whole screen**: type
  `cargo run --release -- --window`.

## Options

To change how the game starts, add one or more of these to the end of
`cargo run --release --` (the last two dashes matter):

| To | Add |
| --- | --- |
| Play in a window | `--window` |
| Play without sound | `--mute` |
| Play as on an old TV's aerial socket | `--crt rf` |
| Play with plain, sharp pixels | `--crt off` |
| Change how soft the oranges and reds are | `--soften-oranges 40`, from 0 (strongest) to 100 (greyest) |
| Ignore controllers | `--no-gamepad` |
| Skip the menus and play one match | `--mode knockout`, `two-players`, `practice` or `demo` |

For example, a two-player match in a window:

```bash
cargo run --release -- --window --mode two-players
```

With `--mode knockout`, the computer plays both teams until you touch a team's
controls. `cargo run --release -- --help` lists every option.

### More controls

| | Keyboard | Controller |
| --- | --- | --- |
| Fast forward a match | F | Right shoulder (RB, R1) |
| Save a goal replay while it plays | 1 to 9 | |
| Step one frame while paused | N | |
| Switch fullscreen on or off | Ctrl+Cmd+F on a Mac, F11 elsewhere | |

Right Ctrl is fire too, and Left Ctrl for the second player. The first
controller used is player one's, and the next is player two's. You can plug
them in at any time. In a league or cup match as team manager, F is the
original's own speed-up.

### The CRT look

The game is shown as on a PAL television, with scanlines and a slot mask.
The visuals are designed to match the look approved by Dan Malone, the
game's artist, as seen in the book *The Bitmap Brothers Universe*.

It uses guest.r's `crt-guest-advanced-pal` shader. To try another, add
`--shader <file.slangp>` with any RetroArch preset, such as those in
[slang-shaders](https://github.com/libretro/slang-shaders).

### Change the art, words and sounds

You can unpack the game into ordinary PNG, text and WAV files:

```bash
cargo run --release -- --extract assets
```

Edit them, and play with your changes:

```bash
cargo run --release -- --assets assets
```

The `README.txt` it puts in the folder explains what you can edit. Please
don't share the folder: the art belongs to the game's owners.

---

## For developers

The rest of this page is a map of the code. You need Rust 1.90 or later. On
Linux, you also need the development files for ALSA and udev (`libasound2-dev`
and `libudev-dev` on Debian and Ubuntu).

### How it fits together

```
 your disk
     │
   data/       reads the disk, and loads memory as the Amiga did
     │
  content/     hands out art, words, tables and sounds
     │         (from the disk, or from an edited folder)
     │
     ├── game/      plays a match: rules, players, ball
     ├── menu/      everything around it: intro, menus, league, cup
     └── sound/     the Amiga's sound driver and sound chip
            │
  render.rs, graphics/     turn what happened into a picture
            │
   window/, pads.rs        show it, and read the controls
```

`app.rs` connects them all. **Start reading at `game/state.rs`**: `Match::step`
plays one frame of a match.

### Where to look

| To change | Look in |
| --- | --- |
| How players move, tackle, jump and throw | `game/actions.rs` |
| What computer players decide | `game/ai.rs` |
| The clock, camera, score and kick-off | `game/state.rs`, `game/state/` |
| Stars, multipliers, domes and bounces | `game/arena.rs` |
| Coins, equipment and power-ups | `game/items.rs`, `game/token.rs` |
| Injuries and substitutes | `game/medic.rs` |
| Goal replays | `game/replay.rs` |
| How sounds and music play | `sound/driver.rs` |
| The teams in each kind of match | `game/setup.rs` |
| League, cup, money, squad and transfer rules | `game/league.rs`, `cup.rs`, `career.rs`, `squad.rs` |
| Menu screens and the order they come in | `menu/flow.rs`, `menu/` |
| The manager's screens | `menu/manager/` |
| Saving and loading | `menu/saving.rs`, `game/save.rs` |
| The window, CRT look and keyboard | `window/` |
| Key bindings and command-line options | `app.rs`, `config.rs` |

### Four rules that keep it working

1. **Be faithful first.** If something looks wrong, check
   [the list of oddities](docs/oddities.md) before changing it. Many are the
   original's.
2. **`game/` never draws or plays a sound.** It only says what happened. So a
   match can run with no window, which is how the tests work.
3. **The same seed gives the same match.** Keep the order random numbers are
   used in, and the whole-number arithmetic, or matches will change.
4. **`Match` owns everything.** Parts refer to each other by `PlayerId` and
   `EntityRef`, not by shared references.

### Tests

```bash
cargo test
```

The tests play whole matches and work through the menus, with no window. Those
that need the game are skipped if there is no disk in `originals`.

A few are run by hand:

| To | Run |
| --- | --- |
| Check that a tidy-up changed nothing | `cargo test --release fingerprint -- --ignored --nocapture`, before and after: the output should be the same |
| Save pictures of matches and menus | `SPEEDBALL_FRAMES_DIR=<folder> cargo test dump_ -- --ignored` |
| Check the CRT look on your graphics card | `cargo test the_crt_look -- --ignored` |

### Disks it can read

| SPS release | Edition |
| --- | --- |
| 180, 1876, 2897 | European |
| 2006 | American: the same game, with a different intro |

With several disks in `originals`, it uses the first European one. `--disk
<file>` picks another. (The SPS is the Software Preservation Society, who made
the `.ipf` format.)

### Read more

- [How it works](docs/how-it-works.md): loading the disk, the data, sound,
  replays, the CRT look and asset packs.
- [The game's rules](docs/game-rules.md): the league, cup, gym, transfers and
  prize money, as the original has them.
- [Oddities and differences](docs/oddities.md): what looks wrong but isn't.

## Licence

The port's code is free software: you can redistribute it and change it
under the terms of the GNU General Public License, version 2 or (at your
option) any later version; see `LICENSE`. It comes with no warranty.

The shaders in `shaders/` are by guest.r and others, under the same
licence. The licence covers neither Speedball II itself nor anything the
port reads or extracts from your copy of it.
