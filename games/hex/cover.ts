// The computer against itself, some way in.

import type { Cover } from "../../sdk/testing/cover.ts";
import { harness } from "../../sdk/testing/harness.ts";
import { rustGame } from "../../scripts/rust.ts";

const game = rustGame("hex");

export default {
  play() {
    // The types can't tell which options a game in Rust has.
    const options = { swap: "off", level: "hard" } as never;
    const h = harness(game, { seed: 3, options });
    for (let stone = 0; stone < 34; stone++) {
      const seat = h.active[0]!;
      const move = h.bot(seat);
      if (move?.kind !== "move" || !h.move(seat, move.object, move.to).ok) throw new Error(`stone ${stone}: it has no move`);
    }
    return h;
  },
  camera: { at: [0, 1, 0], distance: 47, side: 12 },
} satisfies Cover;
