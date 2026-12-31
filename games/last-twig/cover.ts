// The computer against itself, with a row that's nearly full.

import type { Cover } from "../../sdk/testing/cover.ts";
import { harness } from "../../sdk/testing/harness.ts";
import { rustGame } from "../../scripts/rust.ts";

const game = rustGame("last-twig");
const SEED = 46;

/** Plays until somebody has six numbers. */
export function play(seed = SEED) {
  // The types can't tell which options a game in Rust has.
  const h = harness(game, { seats: ["p1", "p2"], seed, options: { level: "hard" } as never });
  const numbers = (seat: string) => h.table.objects({ zone: `row-${seat}` } as never).filter((o) => o.proto?.startsWith("number")).length;
  while (!["p1", "p2"].some((seat) => numbers(seat) === 6)) {
    if (h.result) throw new Error(`seed ${seed}: nobody got that far`);
    const seat = h.active[0];
    const move = seat === undefined ? null : h.bot(seat);
    if (seat === undefined) h.clock(500);
    else if (move?.kind !== "button" || !h.press(seat, move.button).ok) throw new Error(`${seat} has no move`);
  }
  return h;
}

export default {
  play: () => play(),
  camera: { at: [-9, 1, -18], distance: 41, side: 8 },
} satisfies Cover;
