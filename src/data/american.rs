//! The American release (Konami's, for NTSC machines), whose program is the
//! European one's rebuilt: the same data, moved, with the pointers in it
//! following. [`to_european`] puts the data back where the European release
//! has it, so that everything else reads only one layout.
//!
//! The intro differs for real, and stays where the American release has it
//! (see [`crate::menu::intro`]).

/// Each run of the program: where it starts in the European release, and
/// how much further on the American one has it.
const RUNS: [(usize, isize); 19] = [
    (0x00084, 10),
    (0x039D2, -2),
    (0x08008, -4),
    (0x08054, -12),
    (0x081EA, -16),
    (0x0837E, -42),
    (0x08442, -48),
    (0x084CD, -60),
    (0x0A486, -58),
    (0x0E162, -60),
    (0x0E192, -62),
    (0x1101A, -64),
    (0x14F47, -62),
    (0x15065, 962),
    (0x159C6, -142),
    (0x15A36, -116),
    (0x15A44, -114),
    (0x15E3C, -100),
    // The graphics in the program, the sound bank and the overlays.
    (0x16B2E, -98),
];

/// Where the runs end and the intro begins.
const INTRO: usize = 0x49640;

/// The pointers in the data the port reads, in the European release: the
/// first, how many follow on from it, and how far on and how many times
/// that repeats.
const POINTERS: [(usize, usize, usize, usize); 83] = [
    (0x008C, 1, 0, 1),
    (0x0196, 8, 0, 1),
    (0x01C2, 2, 0, 1),
    (0x01D2, 4, 0, 1),
    (0x2710, 1, 0, 1),
    (0x2834, 32, 0, 1),
    (0x2916, 8, 0, 1),
    (0x293A, 1, 8, 8),
    (0x32C0, 21, 0, 1),
    (0x3316, 16, 0, 1),
    (0x3358, 20, 0, 1),
    (0x33AA, 21, 0, 1),
    (0x3400, 21, 0, 1),
    (0x3456, 19, 0, 1),
    (0x3500, 3, 0, 1),
    (0x3550, 3, 0, 1),
    (0x359A, 3, 0, 1),
    (0x35EA, 3, 0, 1),
    (0x3618, 3, 0, 1),
    (0x3700, 4, 0, 1),
    (0x388A, 34, 0, 1),
    (0x3932, 1, 0, 1),
    (0x3940, 2, 18, 8),
    (0x3A7C, 1, 190, 2),
    (0x3A3C, 1, 8, 8),
    (0x3A84, 1, 8, 15),
    (0x3B0C, 1, 8, 3),
    (0x3B42, 1, 0, 1),
    (0x3B4A, 17, 0, 1),
    (0x3C00, 2, 0, 1),
    (0x3C0C, 2, 0, 1),
    (0x3C18, 6, 0, 1),
    (0x3C34, 2, 12, 3),
    (0x3C58, 1, 336, 3),
    (0x3C60, 1, 0, 1),
    (0x3C6E, 3, 0, 1),
    (0x3C88, 1, 324, 3),
    (0x3D00, 3, 0, 1),
    (0x3D40, 3, 0, 1),
    (0x3D50, 3, 0, 1),
    (0x3D64, 15, 0, 1),
    (0x3DB4, 1, 84, 6),
    (0x3DC0, 1, 84, 4),
    (0x3DD8, 1, 12, 4),
    (0x3E20, 10, 0, 1),
    (0x3E50, 1, 36, 3),
    (0x3E80, 1, 0, 1),
    (0x3E8C, 1, 0, 1),
    (0x3EA4, 1, 0, 1),
    (0x3EC8, 10, 0, 1),
    (0x3F1C, 1, 12, 5),
    (0x3F64, 1, 0, 1),
    (0x3F70, 1, 0, 1),
    (0x3FB0, 12, 0, 1),
    (0x4616, 31, 0, 1),
    (0x5290, 3, 0, 1),
    (0x5762, 36, 0, 1),
    (0x594E, 25, 0, 1),
    (0x59BC, 1, 14, 12),
    (0x5A64, 13, 0, 1),
    (0x5AA2, 1, 14, 11),
    (0x5B3C, 12, 0, 1),
    (0x5C32, 2, 18, 18),
    (0x5D76, 18, 0, 1),
    (0x5E8E, 2, 40, 11),
    (0x5FDA, 1, 40, 3),
    (0x6046, 4, 40, 4),
    (0x60E6, 3, 40, 3),
    (0x615E, 2, 40, 8),
    (0x6282, 1, 42, 4),
    (0x62A0, 2, 42, 3),
    (0x631E, 4, 114, 18),
    (0x637A, 1, 114, 19),
    (0x6B22, 2, 0, 1),
    (0x6B2E, 1, 0, 1),
    (0x6B4A, 2, 0, 1),
    (0x6B56, 1, 0, 1),
    (0x6BDA, 22, 0, 1),
    (0x75A2, 129, 0, 1),
    (0x77B2, 1, 16, 3),
    (0x77E2, 8, 0, 1),
    (0x7B10, 2, 64, 17),
    (0x7F50, 1, 0, 1),
];

/// Moves the program's data in `ram` to where the European release has it.
pub fn to_european(ram: &mut [u8]) {
    let american = ram.to_vec();
    let ends = RUNS.iter().skip(1).map(|&(start, _)| start).chain([INTRO]);
    for (&(start, shift), end) in RUNS.iter().zip(ends) {
        let from = start.wrapping_add_signed(shift);
        ram[start..end].copy_from_slice(&american[from..from + (end - start)]);
    }
    for at in pointers() {
        let pointer = u32::from_be_bytes([ram[at], ram[at + 1], ram[at + 2], ram[at + 3]]);
        ram[at..at + 4].copy_from_slice(&european(pointer).to_be_bytes());
    }
}

fn pointers() -> impl Iterator<Item = usize> {
    POINTERS
        .into_iter()
        .flat_map(|(first, count, every, times)| {
            (0..times).flat_map(move |time| (0..count).map(move |i| first + time * every + i * 4))
        })
}

/// The European address of what the American release has at `address`.
fn european(address: u32) -> u32 {
    RUNS.iter()
        .rev()
        .map(|&(start, shift)| (start as i64, i64::from(address) - shift as i64))
        .find(|(start, moved)| moved >= start)
        .map_or(address, |(_, moved)| moved as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::content::{ContentSource, OriginalFiles};
    use crate::data::amiga::Edition;
    use crate::data::files::{read_amiga_edition, GameFiles};
    use crate::graphics::ilbm::Picture;
    use crate::menu::ui::{SCREEN_HEIGHT, SCREEN_WIDTH};

    #[test]
    fn addresses_move_with_their_run() {
        assert_eq!(european(0x84 + 10), 0x84);
        assert_eq!(european(0x39D2 - 2), 0x39D2);
        // Graphics in the overlays, which are past the program.
        assert_eq!(european(0x4DCF4), 0x4DD56);
        assert_eq!(european(0), 0);
    }

    fn both() -> Option<[OriginalFiles; 2]> {
        let dir = Config::default().data_dir;
        let load = |edition| {
            let amiga = read_amiga_edition(&dir, edition)?;
            let files = GameFiles {
                amiga,
                atari_disk: None,
            };
            Some(OriginalFiles::new(files, true))
        };
        let both = load(Edition::European).zip(load(Edition::American));
        if both.is_none() {
            eprintln!("skipping: needs both editions' disks");
        }
        both.map(|(european, american)| [european, american])
    }

    /// The runs of data the port reads, byte for byte.
    #[test]
    fn the_data_is_the_european_releases() {
        let Some([european, american]) = both() else {
            return;
        };
        for range in [
            0x84..0x39C6,
            0x39D2..0x7F54,
            0x13958..0x13AA8,
            0x13B5A..0x13D00,
            0x14A90..0x14E78,
            0x16F00..INTRO - 98,
        ] {
            let (ours, theirs) = (&european.amiga.intro_memory, &american.amiga.intro_memory);
            let differs = range.clone().find(|&at| ours[at] != theirs[at]);
            assert_eq!(differs.map(|at| format!("{at:#X}")), None, "{range:X?}");
        }
    }

    #[test]
    fn only_the_intro_is_different() {
        let Some([european, american]) = both() else {
            return;
        };
        let (e, a) = (european.originals(), american.originals());
        assert_eq!(e.lookups().unwrap(), a.lookups().unwrap());
        assert_eq!(e.teams().unwrap(), a.teams().unwrap());
        assert_eq!(e.animations().unwrap(), a.animations().unwrap());
        assert_eq!(e.match_start().unwrap(), a.match_start().unwrap());
        assert_eq!(e.menu_text().unwrap(), a.menu_text().unwrap());
        assert_eq!(e.menu_tables().unwrap(), a.menu_tables().unwrap());
        assert_eq!(e.manager_tables().unwrap(), a.manager_tables().unwrap());
        assert!(e.menu_graphics().unwrap() == a.menu_graphics().unwrap());
        let amiga = crate::config::Platform::Amiga;
        assert!(e.match_graphics(amiga).unwrap() == a.match_graphics(amiga).unwrap());

        let (ours, theirs) = (e.intro_text().unwrap(), a.intro_text().unwrap());
        let (ours, theirs) = (ours.unwrap(), theirs.unwrap());
        assert_eq!(ours.presents, theirs.presents);
        assert_eq!(ours.credits, theirs.credits);
        assert_eq!(ours.loading_game, theirs.loading_game);
        // "REORGANISED", with a Z.
        let changed: Vec<_> = (0..ours.story.len())
            .filter(|&i| ours.story[i] != theirs.story[i])
            .collect();
        assert_eq!(changed, [4]);

        let (ours, theirs) = (e.intro_graphics().unwrap(), a.intro_graphics().unwrap());
        let (ours, theirs) = (ours.unwrap(), theirs.unwrap());
        assert!(ours.font == theirs.font);
        // The pictures are not the same size, but are where they show.
        let differing = |ours: &Picture, theirs: &Picture| {
            assert_eq!(ours.palette, theirs.palette);
            let row = |picture: &Picture, y: usize| {
                let start = y * picture.image.width();
                picture.image.pixels()[start..start + SCREEN_WIDTH].to_vec()
            };
            (0..SCREEN_HEIGHT)
                .filter(|&y| row(ours, y) != row(theirs, y))
                .collect::<Vec<_>>()
        };
        assert!(differing(&ours.backdrop, &theirs.backdrop).is_empty());
        // The trademark sign.
        let sign: Vec<_> = (151..=157).collect();
        assert_eq!(differing(&ours.title, &theirs.title), sign);
        assert!(ours.logos.is_none() && theirs.logos.is_some());
    }
}
