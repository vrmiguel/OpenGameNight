// How the computer chooses a card, and the suit to name for an eight. Easy plays
// anything. Medium plays from the suit it has most of, and keeps its eights until there's
// nothing else. Hard does too, but also counts the cards: it leaves the others a suit and
// a rank that there are few more of, as whoever can't follow has to draw.
//
// Having it play out hundreds of imagined deals, as Arcana's does, was tried too: it won
// no more often than by counting.
//
// Only numbers in and out, so it can be tried without a table.

import type { Random } from "../../sdk/src/index.ts";

/** A card is its place on the sheet of faces: 13 ranks for each suit. */
export type CardNumber = number;

const EIGHT = 7;
const suitOf = (card: CardNumber) => Math.floor(card / 13);
const rankOf = (card: CardNumber) => card % 13;
const DECK: readonly CardNumber[] = Array.from({ length: 52 }, (_, card) => card);

export type Level = "easy" | "medium" | "hard";

/** What a player can see on their turn. */
export interface Seen {
  hand: readonly CardNumber[];
  discard: readonly CardNumber[];
}

/** How many of the cards are of this suit. Eights are of none: they go on anything. */
const inSuit = (cards: readonly CardNumber[], suit: number) => cards.filter((c) => suitOf(c) === suit && rankOf(c) !== EIGHT).length;

/** The cards in the stock or with the others. */
const unseen = ({ hand, discard }: Seen) => DECK.filter((c) => !hand.includes(c) && !discard.includes(c));

/** How good it is for this to be the suit to follow. */
function worthOfSuit(seen: Seen, suit: number, level: Level): number {
  const mine = inSuit(seen.hand, suit);
  return level === "hard" ? mine - inSuit(unseen(seen), suit) : mine;
}

function worthOfCard(seen: Seen, card: CardNumber, level: Level): number {
  if (rankOf(card) === EIGHT) return -Infinity;
  const same = level === "hard" ? unseen(seen).filter((c) => rankOf(c) === rankOf(card)).length : 0;
  return worthOfSuit(seen, suitOf(card), level) - same;
}

/** The one that's worth the most; the first of equals. */
const best = (from: readonly number[], worth: (n: number) => number) => from.reduce((a, b) => (worth(b) > worth(a) ? b : a));

/** Which of the cards that it can play the computer plays. */
export function chooseCard(seen: Seen, playable: readonly CardNumber[], level: Level, random: Random): CardNumber {
  return level === "easy" ? random.pick(playable) : best(playable, (card) => worthOfCard(seen, card, level));
}

/** The suit the computer names for its eight: one that it can follow, if it has any. */
export function chooseSuit(seen: Seen, level: Level, random: Random): number {
  if (level === "easy") return random.int(0, 3);
  const held = [0, 1, 2, 3].filter((suit) => inSuit(seen.hand, suit));
  return best(held.length ? held : [0, 1, 2, 3], (suit) => worthOfSuit(seen, suit, level));
}
