// Last Twig on a computer and on phones: cards are taken with the button and from
// the deck, and rounds go by, whatever comes up.

import { type Player, expect, inZone, test, whoseTurn } from "./table";

const seatOf = async (p: Player) => (await p.probe()).viewer!;
const inRow = async (p: Player, seat: string) => (await p.things()).filter((t) => "zone" in t.location && t.location.zone === `row-${seat}`);

for (const phone of [false, true]) {
  const [width, height] = phone ? [390, 844] : [1280, 800];

  test(`Last Twig${phone ? " on phones" : ""}: cards are taken and given, and the next round comes`, async ({ table }) => {
    test.slow();
    const players = await table.sitDown("Last Twig", 2, { phone });
    const [ana, ben] = players as [Player, Player];
    /** Whoever has a button to press, and which are there. */
    const asked = async () => {
      for (const p of players) {
        const buttons = await p.page.locator(".bottom button").allTextContents();
        if (buttons.length) return { p, buttons: buttons.map((b) => b.trim()) };
      }
      return null;
    };
    await (await whoseTurn(players)).button("Deal").click();

    // The names on the table are the players' own, and all of it is on the screen.
    const sticks = (await ana.things()).filter((t) => "zone" in t.location && t.location.zone.startsWith("name-"));
    expect(sticks).toHaveLength(2);
    await ana.settle();
    for (const { id, at } of await ana.things()) expect(at[0] > 0 && at[0] < width && at[1] > 0 && at[1] < height, `${id} is on the screen`).toBe(true);

    let dragged = false;
    // One round, and the start of the next: whoever has three cards stays.
    for (let i = 0; i < 60; i++) {
      const now = await asked();
      if (now?.buttons.includes("Next round")) break;
      if (!now) {
        await ana.page.waitForTimeout(200);
        continue;
      }
      const { p, buttons } = now;
      const seat = await seatOf(p);
      const cards = await inRow(p, seat);
      const stay = p.button(/^Stay with \d+$/);
      if (!buttons.includes("Take a card")) {
        // Someone gets what came up.
        await expect(p.status).toHaveText(/^Who gets the (Frost|Gust|Spare Twig)\?$/);
        await p.page.locator(".bottom button").first().click();
      } else if (cards.length >= 3 && (await stay.count())) {
        await stay.click();
      } else if (!dragged) {
        // The deck's top card can be dragged to the row, too.
        await p.settle();
        const top = inZone(await p.things(), "deck").at(-1)!;
        await p.dragTo(top.id, { zone: `row-${seat}`, cell: { col: 1, row: 0 } });
        await expect.poll(async () => inZone(await p.things(), "deck").some((t) => t.id === top.id)).toBe(false);
        dragged = true;
      } else {
        await p.button("Take a card").click();
      }
      await p.page.waitForTimeout(300);
    }
    expect(dragged).toBe(true);
    for (const p of players) await expect(p.status).toHaveText("Round 1 is over");
    // On a phone the log is in a drawer.
    if (!phone) await expect(ana.log.filter({ hasText: /^Round 1: Ana \d+, Ben \d+$/ })).toHaveCount(1);
    await ben.button("Next round").click();
    await expect(ben.button("Next round")).toHaveCount(0);
    await expect.poll(async () => inZone(await ana.things(), "discard").length).toBeGreaterThan(0);
  });
}
