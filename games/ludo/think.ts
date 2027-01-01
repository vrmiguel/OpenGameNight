// How the computer chooses which piece to move. Hard looks at how each move would leave
// the board: how far everyone's pieces are, and how likely each is to be sent back
// before its owner's next turn. Medium goes by a list of what's good to do. Easy does
// that half the time, and otherwise moves anything.
//
// Only numbers in and out, so it can be tried without a table.

import type { Random } from "../../sdk/src/index.ts";
import { HOME, IN_YARD, isSafe, passedAt } from "./way.ts";

export type Level = "easy" | "medium" | "hard";

export interface Side {
  /** How many quarters of the board its start is clockwise from red's. */
  quarter: number;
  /** How far along its way each of its pieces is. */
  steps: readonly number[];
}

export interface Position {
  me: Side;
  others: readonly Side[];
  /** What was rolled. */
  rolled: number;
  /** The house rules: see the game's options. */
  outOnOne: boolean;
  bonus: boolean;
  blocks: boolean;
}

/** A piece goes from one step to another. */
export interface Step {
  readonly from: number;
  readonly to: number;
}

// ---------------------------------------------------------------- the board

type Sides = Pick<Position, "me" | "others">;

/** Whether `side` has pieces that would be sent back by one of `by` landing on `step` of its way. */
function caughtBy(by: Side, step: number, side: Side): boolean {
  const at = passedAt(step, side.quarter - by.quarter);
  return !isSafe(step) && at !== null && side.steps.includes(at);
}

const catches = ({ me, others }: Sides, to: number) => others.some((o) => caughtBy(me, to, o));

/** The board after a move. */
function after({ me, others }: Sides, { from, to }: Step): Sides {
  const steps = [...me.steps];
  steps[steps.indexOf(from)] = to;
  return {
    me: { ...me, steps },
    others: others.map((o) => {
      if (!caughtBy(me, to, o)) return o;
      const at = passedAt(to, o.quarter - me.quarter);
      return { ...o, steps: o.steps.map((s) => (s === at ? IN_YARD : s)) };
    }),
  };
}

// ---------------------------------------------------------------- rules of thumb

/** A capture, else a piece home, out or to safety, else the one furthest on. */
function byRule<M extends Step>(position: Position, moves: readonly M[]): M {
  const worth = ({ from, to }: Step) =>
    (catches(position, to) ? 1000 : 0) + (to === HOME ? 500 : 0) + (from === IN_YARD ? 400 : 0) + (isSafe(to) ? 200 : 0) + from;
  return moves.reduce((best, m) => (worth(m) > worth(best) ? m : best));
}

// ---------------------------------------------------------------- weighing the board

// What things are worth, in steps. Tuned by having it play itself many thousands of times.

/** Being in the yard: that much worse than on the start square, for the wait for a 6. */
const YARD = -20;
/** Standing on a safe square. */
const SAFE = 3;
/** What a piece stands to lose counts for this much of what it would lose on average: it may yet get away. */
const RISK = 0.67;
/** The same for what the others stand to lose to the computer, which has to roll it first. */
const CHANCE = 0.35;
/** To roll again. */
const AGAIN = 8;

const worthOf = (step: number) => (step === IN_YARD ? YARD : step + (isSafe(step) ? SAFE : 0));

/** How likely `by` is to land on `step` of `side`'s way in one turn. A second 6 in a row is too rare to count. */
function danger(by: Side, step: number, side: Side): number {
  const at = passedAt(step, by.quarter - side.quarter);
  if (at === null) return 0;
  /** What it can roll to land there at once, and after a 6. */
  const now = new Set<number>();
  const next = new Set<number>();
  for (const s of by.steps) {
    const far = at - s;
    // Out of the yard takes the 6.
    if (s === IN_YARD) next.add(at);
    else if (far > 6) next.add(far - 6);
    else if (far > 0) now.add(far);
  }
  let rolls = now.size;
  if (!now.has(6)) for (let n = 1; n <= 6; n++) if (now.has(n) || next.has(n)) rolls += 1 / 6;
  return rolls / 6;
}

/** How good the board is for the computer, with the others to play. */
function judge({ me, others }: Sides, blocks: boolean): number {
  /** What `side` loses on average to `by`. */
  const atStake = (side: Side, by: readonly Side[]) =>
    side.steps.reduce((sum, step, i) => {
      if (step === IN_YARD || isSafe(step)) return sum;
      // Two together can't be landed on.
      if (blocks && side.steps.some((s, j) => s === step && j !== i)) return sum;
      const stays = by.reduce((p, other) => p * (1 - danger(other, step, side)), 1);
      return sum + (1 - stays) * (worthOf(step) - YARD);
    }, 0);
  const total = (side: Side) => side.steps.reduce((sum, s) => sum + worthOf(s), 0);
  const theirs = others.reduce((sum, o) => sum + total(o) - CHANCE * atStake(o, [me]), 0);
  return total(me) - RISK * atStake(me, others) - theirs / others.length;
}

/** How good the board is after a move; if it rolls again, on average over what it could do with each roll. */
function outcome(position: Position, move: Step, ahead = true): number {
  const { rolled, outOnOne, bonus, blocks } = position;
  const sides = after(position, move);
  const again = rolled === 6 || (bonus && (move.to === HOME || catches(position, move.to)));
  if (!again) return judge(sides, blocks);
  if (!ahead) return judge(sides, blocks) + AGAIN;
  let sum = 0;
  for (let roll = 1; roll <= 6; roll++) {
    const moves = [...new Set(sides.me.steps)].flatMap((from) => {
      const out = from === IN_YARD;
      const can = out ? roll === 6 || (outOnOne && roll === 1) : from + roll <= HOME;
      return can ? [{ from, to: out ? 0 : from + roll }] : [];
    });
    const next = { ...position, ...sides, rolled: roll };
    sum += moves.length ? Math.max(...moves.map((m) => outcome(next, m, false))) : judge(sides, blocks);
  }
  return sum / 6;
}

function byWeighing<M extends Step>(position: Position, moves: readonly M[]): M {
  const worth = moves.map((m) => outcome(position, m));
  return moves[worth.indexOf(Math.max(...worth))]!;
}

/** Which of its moves the computer plays. */
export function choose<M extends Step>(level: Level, position: Position, moves: readonly M[], random: Random): M {
  if (level === "hard") return byWeighing(position, moves);
  if (level === "easy" && random.int(1, 2) === 1) return random.pick(moves);
  return byRule(position, moves);
}
