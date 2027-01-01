# Oddities and differences

## Where the port differs on purpose

- Player 2 has keyboard controls; the original only wired player 1.
- The menus differ from the Amiga's in a few ways: Escape on the main menu
  quits (the original had nowhere to go); each match gets a seed from
  `--seed` instead of random numbers stirred while the menus wait for
  input; and the "insert disk" prompts are gone, except before saving and
  loading.
- In a match, the original paused on any key without a job until the next
  key; the port has P instead, and F is its fast forward wherever the
  original's F does nothing.
- A sped-up match ran as fast as the Amiga could compute it; the port runs
  eight steps a frame.
- A saved replay's buffer holds zeros where the replay doesn't reach; the
  original's held whatever earlier matches had left there.

## Oddities kept on purpose

These look like mistakes, but they are how the original behaves. Please don't
"fix" them.

### Gameplay

- Score multipliers are never reset during a match, so one-sided games can
  produce big scores.
- Hitting an opponent's lit wall star takes 2 points straight off their
  score, ignoring multipliers, though lighting it earned them 2 to 4 with a
  multiplier. (So a score never goes below zero.)
- When a jump lands, player 1's fire button is always cleared, whichever
  team jumped; player 2's never is.

### Crowd and sound

- Several crowd sounds depend on which team *started the match* attacking up,
  not which way they attack now, so after half time they follow the other
  end.
- After a completed star row, a multiplier change and an electrobounce, the
  crowd cheers when the last thrower's team started attacking *up*, even
  when the other team completed the star row.
- An injury makes the crowd cheer only when the injured player's team started
  attacking down.
- The "knocked down" grunt is picked by the *victim's* AI random byte, and the
  "ice cream" coin flip reads the random seed without advancing it.
- The goal replay leaves the camera where the replay ended; play resumes
  from there and the camera scrolls back to the ball. The replay is not
  consumed, so a goal scored soon after another replays the end of the
  previous one too.
- During a replay, the crowd shouts "ice cream" when the panel counter
  reaches 64 if bit 5 of the random seed is set. The seed doesn't change
  during a replay, so it is the same for the whole replay.
- Sound 43 is silence: it just stops channel 0. It plays when a new panel
  message appears, when a player gets up from a tackle and when someone is
  injured.

### Menus and results

- In a two-player series, the deciding match is not added to the records;
  only matches that leave the series open are.
- A new league numbers the teams 16 (Brutal Deluxe) down to 1, then sorts
  the tables before the first match. With everyone on no points nothing
  moves, so Brutal Deluxe start the season top of division 2.
- The league ends unless Brutal Deluxe are promoted: finishing a season in
  division 1 ends the game whatever the placing, with the trophy for first.
- Play-off matches are not added to the records.
- A bought market player's value keeps the market premium (a quarter, or
  half in the cup or for a team manager), so trading that player in
  counts for more than the same skills on a squad player.
- The gym's group and team purchases check the cash for the whole group
  first, then buy for each player in turn; players already at their limit
  are skipped without a message, and the money for them is not spent.
- The save key shows as a blank key except every fourth management round,
  the only rounds the original let you save.
- A save doesn't keep the round's results so far, the player-2 squad or the
  random numbers. So after loading part way
  through a league round, the results screen shows zeros for the matches
  played before the save, and the tables are sorted again from the saved
  fixture order (at the start of a season, with every team level, that
  reorders the placings).
- A loaded cup round always starts again from its first tie, which is
  Brutal Deluxe's (they are always drawn first), so nothing is replayed.
- The statistics are bytes per player, so a player's possession count wraps
  after 255 frames. A substitute takes over the injured player's slot with
  its counters reset, so the injured player's goals and tackles drop out of
  the team's statistics screen (the score is unaffected); only the
  substitution count carries over.

### Replays and the intro

- The domes are pitch tiles on the Amiga except for the frame when one is
  hit, so only that frame is recorded.
- A 32x32 sprite records whether it came from the launcher's bank, but
  not which of the others, so the big ball (its own bank) replays as the
  player frame with the same index.
- The replay viewer shows the status bar as the last match left it, since
  the Amiga only draws it once at boot; before any match, it is blank.
- Keys 1-9 work in the viewer when the last game was a one-player game
  outside manager mode: the flags that allow it outlast the game.
- The intro's typing sound was meant to differ for spaces, but the
  character is compared before it is converted, so every letter gets the
  same sound (0x36); the cursor's blinks get the other (0x37). Only the
  "presents" screens make these sounds, and they cannot be skipped.
- Fire skips the intro only when it is held as the intro checks it: a press
  and release within a fade goes unnoticed.

### Sound driver

- Sound priorities are only checked on channels 0-2; anything can interrupt
  channel 3.
- `repeat N ... next` runs its body N + 1 times.
- A channel's transposition survives into the next sound: starting a sound
  clears the rest of the channel's state, but not that.
- At each note, a sample with no loop point is cut by pointing the channel at
  the default instrument, where the zero sample may have been meant. Both
  are silent in practice.
- Vibrato does not reset its pitch adjustment when it ends; tremolo does reset
  its volume adjustment.
- An envelope release time of 0xFF is compared as a signed byte, so it means
  "never release".
- Refused sounds are recorded in a table nothing ever reads.
