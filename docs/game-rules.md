# The game's rules

How the parts around a match work, as the original has them. There is no
choice of team: one-player games are always Brutal Deluxe.

## Knockout

Brutal Deluxe play the 15 other teams in turn. A draw replays the round, and a
defeat ends the game. Beating them all wins the trophy.

## League (`game/league.rs`, `menu/league.rs`)

- There are two divisions of eight. Brutal Deluxe start in division 2.
- A season is two halves of seven rounds: every team plays every other in its
  division, then again with ends swapped.
- You play Brutal Deluxe's matches. The others' results come from a table on
  the disk.
- Tables are sorted by league points, then goal difference.
- After a season in division 2, the top team swaps with the bottom of division
  1. Second place plays off against seventh in division 1.
- If Brutal Deluxe go up, there is another season. Otherwise the game ends. It
  also ends after a season in division 1, with the trophy for winning it.
- As team manager, the computer plays your matches, and you earn at least 300
  for each.

## Cup (`game/cup.rs`, `menu/cup.rs`)

- Sixteen teams are drawn into two-legged ties, with extra legs while the
  total is level. The winners are drawn again each round.
- Coins are worth double, and both sides start with 2000.
- Brutal Deluxe's money doubles after each round from the second.

## Two players

One match, or the best of three or five. Each match is two legs with ends
swapped, with extra legs while the total is level. Each player visits the gym
before every leg.

## The gym (`game/squad.rs`, `menu/manager/gym.rs`)

- There are eight upgrades. Each adds ten points to one skill, for a player, a
  group of three or the whole squad.
- A skill can be raised to 30 above the weakest group's average (rounded down
  to ten), or 40 above it as team manager.
- It can go no higher than 240 in a knockout, 230 for a team manager in
  division 1, or 220 otherwise.

## Transfers (`game/squad.rs`)

- Up to three of eighteen players are for sale at a time. Who is depends on
  their value and your division.
- A player costs the difference in value from the one they replace.
- They can play only in their own position, or on the bench, and can be
  trained back up to the skills they had on the market.

## Injuries (`game/medic.rs`)

An injured player goes to the end of the bench, with each skill rounded down
to ten, and the first substitute comes on. This lasts beyond the match. As the
bench is a queue, a team always has a full side.

## Prize money (`game/career.rs`)

- A team keeps what it picked up in coins, 100 each. It gets at least the
  game's starting amount: 300 as a team manager, otherwise nothing.
- It can keep no more than its cap: 1100 in a knockout, 2000 for two players,
  10000 in practice. Whatever it falls short by is added to its next cap.
- Coins stop appearing once team 1 reaches its cap, or both teams in a
  two-player game.
- Cash is reset at the main menu. Caps are not.

## Saving (`menu/saving.rs`, `game/save.rs`)

- Leagues and cups can be saved every fourth round, from the manager's screen.
- The save disk is an image, `saves/save-disk.adf` (`--save-disk` picks
  another). It is laid out as the original's, so a save disk from an emulator
  works.
- A loaded game carries on from the same round, or the second leg of a cup tie.
- Goal replays go on the same disk, in slots 1 to 9.
- If the disk can't be read or written, you get the original's "DISK ERROR":
  retry or cancel.

## Speeding up a match

F, in a league or cup match as team manager, runs it without drawing the
pitch and skips the goal replays. It stays on until you press F again or go
back to the main menu.
