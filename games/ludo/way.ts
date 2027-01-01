// How far along its way a piece is, as a number: its step. Every seat counts from its
// own start square.

/** A piece in its yard, as a step. */
export const IN_YARD = -1;
/** The last square that others pass too; from there a piece turns up its own column. */
export const LAST_SHARED = 50;
export const HOME = 56;
/** On the way of each seat, the squares nobody is sent home from: starts and stars. */
export const SAFE_STEPS = [0, 8, 13, 21, 26, 34, 39, 47];

/** The squares once round the board. */
const ROUND = 52;

/** Whether nobody can be sent home from there: safe squares, and one's own column. */
export const isSafe = (step: number) => step > LAST_SHARED || SAFE_STEPS.includes(step);

/**
 * The step at which another seat passes the square that's `step` on one's own way,
 * with its start that many quarters of the board further on. None if it never does.
 */
export function passedAt(step: number, quarters: number): number | null {
  if (step < 0 || step > LAST_SHARED) return null;
  const theirs = (step - (ROUND / 4) * quarters + 2 * ROUND) % ROUND;
  return theirs > LAST_SHARED ? null : theirs;
}
