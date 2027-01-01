// A throw of exactly 20, with the other player's hand on their mat behind it.

import { rustGame } from "../../scripts/rust.ts";
import type { Cover } from "../../sdk/testing/cover.ts";
import { harness } from "../../sdk/testing/harness.ts";

const game = rustGame("four-twenty");

export default {
  play() {
    const h = harness(game, { seats: ["p1", "p2"] });
    const roll = (seat: string, ...values: number[]) => {
      h.rig(...values);
      if (!h.press(seat, "roll").ok) throw new Error("the dice weren't thrown");
    };
    roll("p1", 2, 1, 3, 1);
    h.clock(1000);
    roll("p2", 6, 3, 6, 2);
    h.clock(1000);
    roll("p1", 6, 5, 4, 5);
    return h;
  },
  // In the order a spectator has them: Player 1's in the tray, and Player 2's on their mat.
  dice: [
    { x: -4.1, z: 0.4, turn: 15 },
    { x: -1.375, z: -12.2, turn: 180 },
    { x: 1.375, z: -12.2, turn: 180 },
    { x: -0.9, z: -2.3, turn: 50 },
    { x: 0.6, z: 2.5, turn: -25 },
    { x: 4.125, z: -12.2, turn: 180 },
    { x: 3.9, z: -0.3, turn: 70 },
    { x: -4.125, z: -12.2, turn: 180 },
  ],
  camera: { at: [0.4, 0.5, -2.2], distance: 27, side: 12 },
} satisfies Cover;
