# How it works

Each part below can be read on its own.

## Loading the disk

`data/ipf.rs` decodes the disk's sectors. `data/amiga.rs` then fills memory as
the Amiga's own loader did, so the rest of the code finds things at their
original addresses:

1. The packed program and the intro's data are read to 0x32000, and the
   program is unpacked down to 0x84. This is memory as the intro starts.
2. On European disks, the copy protection's key is added to three longs: a
   panel message and two pieces of code.
3. A match loads its sounds, graphics and pitch over that. The menus load
   theirs over the match's. Each is a numbered "overlay", listed on the disk.

Things the game filled in as it ran, such as squad names, the port fills in the
same way.

**The American disk** has the same data at other addresses. `data/american.rs`
moves it to where the European disks have it, and tests check that it is the
same, byte for byte. Only its intro differs, along with six bytes of one sound
sample.

## The match's data

Speeds, skills, teams, animations and starting positions come from memory
before any match is played.

The code names them by their addresses in the Atari ST version
(`data/addr.rs`). `data/amiga_memory.rs` finds each one where the Amiga has it.
Tests check that the two versions agree, except for these, where the port
follows the Amiga:

- The domes start on their hit frame, which shows three times and then hides.
- The player indicators are 16 pixels tall, not 10. They stay on screen for
  longer at the edges, so goal replays can be a few frames shorter.
- The lights of the two right-hand multiplier ramps are a pixel further right.
- The electrobounces are 32 by 32, drawn 4 pixels outwards.
- Reading past the end of the sprite origins finds the Amiga's memory, not the
  ST's.

The Amiga has no goal indicators, so their records are the ST's.

**Reading past a table's end** is something the original does, so the port has
to as well: a lookup outside a table reads the memory around it
(`data/lookups.rs`). Animation scripts are kept as one block for the same
reason, as a position can run on into the next script.

## The menus

`menu/` is written like the original: straight-line code that waits for the
next frame. It waits in `menu/host.rs`. The real window is one host, and the
tests' scripted player is another.

Screens are drawn as colour numbers and fade by changing the palette: 15 steps,
40 ms apart.

## Sound

`sound/` is the Amiga's sound driver, its sequencer and a small emulation of
its sound chip. It ticks 50 times a second. Channels 0 and 3 are on the left,
1 and 2 on the right.

- The match asks for sounds through `game/events.rs`, with the original's sound
  numbers and priorities.
- There are three banks: the intro's, the menus' and the match's. Each is laid
  out in memory exactly as the original had it, because some samples play on
  into the next one.
- `--export-sounds <folder>` saves the samples, and all 56 sounds as played.

## Goal replays

While the clock runs, `game/replay.rs` records the camera and the sprites on
screen into a ring buffer the size of the original's: 765 entries, or about
three seconds. It plays back at half speed.

Entries are packed as the original packed them, using the Amiga's sprite
numbers (`game/sprites.rs`). So a saved replay matches the original's format:
the 3K buffer, a serial number, the start and end, and "goal", in six sectors.

## The CRT look

`window/` draws on the graphics card with `winit` and `wgpu`.
[librashader](https://github.com/SnowflakePowered/librashader) runs the shader.

- **Presets:** the settings are in `shaders/tv-rf.slangp`, and the other
  `tv-*.slangp` build on it. They keep the picture about as bright as a real
  CRT would.
- **Mask size:** from 1600 lines of picture, the `-4k` presets draw the mask
  twice the size, so it stays visible.
- **Colour:** oranges and reds are softened by 40% first
  (`window/oranges.rs`), as a CRT look deepens colours. On a Mac, the window
  has to say that its colours are sRGB, or a wide-gamut screen makes them too
  strong.
- **Shape:** pixels are square, as a PAL Amiga's nearly were.
- **If a shader fails,** the game says so and shows plain pixels.

The rest of `shaders/` is unchanged from libretro's
[slang-shaders](https://github.com/libretro/slang-shaders), commit `a02157c`.

The port repeats held keys itself (after half a second, then every 33 ms), so
the menus feel the same on every system.

## Asset packs

The game gets everything through one trait, `ContentSource` in `content/`. It
is either `Originals`, which reads the disk, or `Pack`, which reads a folder
made by `--extract`.

| Folder | Holds |
| --- | --- |
| `match/` | The match's graphics, as full-colour PNGs |
| `menus/`, `intro/` | Their graphics, as indexed PNGs, because the menus fade by palette |
| `text/` | The words |
| `tables/` | The numbers: skills, squads, prices, animations, starting positions |
| `sound/` | Sequences as text, and samples as WAV files |

- The pack's own `README.txt` has the rules for editing.
- A pack is checked as it loads, and mistakes are reported.
- A test extracts a pack and checks that everything loads back identical.
- The disk is still needed, as some reads go outside the tables.
- `SPEEDBALL_PACK=<folder>` makes the fingerprint test play from a pack.
- The match's panel messages ("GOAL", "HALF TIME") are in the code, in
  `game/text.rs`.
