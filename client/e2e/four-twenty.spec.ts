// 420 with the mouse and with a finger: dice go to the tray to be rolled again, the rest
// stay on their mat, and only if they're good enough. What the dice show is up to the
// physics, so these roll on until there's a hand with something to keep.

import { type Player, type Thing, expect, inZone, test, whoseTurn } from "./table";

const SEATS: Record<string, string> = { Ana: "p1", Ben: "p2" };

const mat = (of: Player) => `hand-${SEATS[of.name]}`;
const idsIn = async (p: Player, zone: string) => inZone(await p.things(), zone).map((t) => t.id).sort();
const good = (die: Thing) => die.value! >= 5;

/** Has whoever's turn it is roll all four, until someone has a hand under 20 with a die to keep and one to roll. */
async function untilAChoice(players: readonly Player[], press: (p: Player) => Promise<void>) {
  const host = players[0]!;
  const over = host.page.locator(".result");
  for (let i = 0; i < 20; i++) {
    await expect.poll(async () => (await over.isVisible()) || (await host.myTurn()) || (await players[1]!.myTurn())).toBe(true);
    // Whoever rolls exactly 20 has won already: on to another game.
    if (await over.isVisible()) {
      await host.button("Play again").click();
      await expect(over).toHaveCount(0);
    }
    const p = await whoseTurn(players);
    const hand = inZone(await p.things(), mat(p));
    const sum = hand.reduce((sum, die) => sum + die.value!, 0);
    if (hand.length === 4 && sum < 20 && hand.some(good)) return { p, hand };
    await press(p);
    await expect.poll(() => p.myTurn(), { timeout: 20_000 }).toBe(false);
    await expect.poll(async () => (await idsIn(p, mat(p))).length).toBe(4);
  }
  throw new Error("nothing to keep in twenty hands");
}

/** Rolls what's in the tray; everyone sees it come back to the mat, and what was kept is as it was. */
async function rollAgain(players: readonly Player[], p: Player, kept: Thing, press: () => Promise<void>) {
  await press();
  await expect.poll(() => p.myTurn(), { timeout: 20_000 }).toBe(false);
  for (const each of players) await expect.poll(async () => (await idsIn(each, mat(p))).length).toBe(4);
  expect((await p.thing(kept.id)).value).toBe(kept.value);
}

test("420: pick dice to roll again, put them back, and roll", async ({ table }) => {
  test.slow();
  const players = await table.sitDown("420");
  const { p, hand } = await untilAChoice(players, (p) => p.button(/^Roll/).click());
  await expect(p.button("Roll all four")).toBeEnabled();

  // Without its good die, the other three are too little to stay.
  const kept = hand.find(good)!;
  await p.choose(kept.id);
  await expect.poll(() => idsIn(p, "tray")).toEqual([kept.id]);
  await expect(p.button("Roll 1 die")).toBeDisabled();
  await expect(p.status).toHaveText(/to stay, those have to be at least 15/);
  await p.choose(kept.id);
  await expect.poll(() => idsIn(p, "tray")).toEqual([]);

  // The other three go: one is dragged there.
  const [first, ...others] = hand.filter((die) => die.id !== kept.id);
  await p.dragTo(first!.id, { zone: "tray" });
  for (const die of others) await p.choose(die.id);
  for (const each of players) await expect.poll(async () => (await idsIn(each, "tray")).length).toBe(3);
  await expect(p.status).toHaveText(`You keep ${kept.value} and need ${20 - kept.value!}`);
  await rollAgain(players, p, kept, () => p.button("Roll 3 dice").click());
});

test("420 on a phone: all of the table is in view, and a tap picks a die", async ({ table }) => {
  test.slow();
  const players = await table.sitDown("420", 2, { phone: true });
  const { p, hand } = await untilAChoice(players, (p) => p.button(/^Roll/).tap());
  await p.settle();
  for (const thing of await p.things()) {
    expect(thing.at[0]).toBeGreaterThan(0);
    expect(thing.at[0]).toBeLessThan(390);
  }
  const kept = hand.find(good)!;
  for (const die of hand.filter((die) => die.id !== kept.id)) {
    await p.settle();
    await p.page.touchscreen.tap(...(await p.pointAt(die.id)));
    await expect.poll(() => idsIn(p, "tray")).toContain(die.id);
  }
  await rollAgain(players, p, kept, () => p.button("Roll 3 dice").tap());
});
