import { test } from "node:test";
import assert from "node:assert/strict";
import { harness } from "../../sdk/testing/harness.ts";
import game from "./game.ts";
import type { Level } from "./think.ts";

type Seat = "p1" | "p2" | "p3" | "p4";
type H = ReturnType<typeof newGame>;

const newGame = (seats: Seat[] = ["p1", "p2"], seed = 7) => harness(game, { seats, seed });

const id = (h: H, card: string) => h.table.objects({ proto: card as never })[0]!.id;

/** Lays the cards out exactly: hands, the discard pile (last on top), the stock (rest). */
function arrange(h: H, layout: { hands: Partial<Record<Seat, string[]>>; discard: string[]; stock?: string[] }) {
  for (const o of h.table.objects()) h.table.move(o.id, { zone: "stock" });
  for (const [seat, cards] of Object.entries(layout.hands)) for (const c of cards!) h.table.move(id(h, c), { zone: `hand-${seat as Seat}` });
  for (const c of layout.discard) h.table.move(id(h, c), { zone: "discard" });
  if (layout.stock) {
    const keep = new Set(layout.stock);
    for (const o of h.table.pile("stock").objects) if (!keep.has(o.proto)) h.table.remove(o.id);
  }
}

const play = (h: H, seat: Seat, card: string) => h.move(seat, id(h, card), { zone: "discard" });
const draw = (h: H, seat: Seat) => h.move(seat, h.table.pile("stock").top()!.id, { zone: `hand-${seat}` });
const reason = (v: { ok: boolean }) => (v as { reason?: string }).reason ?? "";

test("the deal", () => {
  const h = newGame();
  assert.equal(h.table.pile("hand-p1").objects.length, 7);
  assert.equal(h.table.pile("hand-p2").objects.length, 7);
  assert.equal(h.table.pile("discard").objects.length, 1);
  assert.notEqual(h.table.pile("discard").top()!.proto[0], "8", "an eight never starts the pile");
  assert.equal(h.table.pile("stock").objects.length, 52 - 15);
  assert.ok(h.table.pile("stock").objects.every((c) => !c.faceUp));

  const four = newGame(["p1", "p2", "p3", "p4"]);
  assert.equal(four.table.pile("hand-p4").objects.length, 5);
});

test("each seat sees only its own hand", () => {
  const h = newGame();
  const seen = (seat: Seat | null, zone: string) =>
    h.view(seat as never).filter((o) => "zone" in o.location && o.location.zone === zone);

  assert.ok(seen("p1", "hand-p1").every((o) => o.proto !== null), "p1 sees their cards");
  assert.ok(seen("p2", "hand-p1").every((o) => o.proto === null), "p2 sees only backs");
  assert.ok(seen(null, "hand-p2").every((o) => o.proto === null), "spectators see no hands");
  assert.ok(seen("p1", "stock").every((o) => o.proto === null), "nobody sees the stock");
  assert.ok(seen("p2", "discard").every((o) => o.proto !== null), "everyone sees the discard pile");
  assert.equal(seen("p2", "hand-p1").length, 7, "but everyone sees how many cards p1 holds");

  // Aliases are per seat, so ids say nothing across seats either.
  const card = h.table.pile("hand-p1").objects[0]!.id;
  assert.notEqual(h.aliasOf("p1", card), h.aliasOf("p2", card));
});

test("playing by suit or rank, in turn, from your own hand", () => {
  const h = newGame();
  arrange(h, { hands: { p1: ["5H", "9C", "KS"], p2: ["2D", "3D"] }, discard: ["9H"] });
  assert.match(reason(play(h, "p2", "2D")), /isn't your turn/);
  assert.match(reason(h.move("p1", id(h, "2D"), { zone: "hand-p1" })), /someone else's hand/);
  assert.match(reason(play(h, "p1", "KS")), /same suit or rank/);
  assert.ok(play(h, "p1", "9C").ok, "same rank");
  assert.equal(h.state.turn, "p2");
  assert.deepEqual(h.log, ["Player 1 plays 9♣"]);
});

test("you may only draw when you can't play, and the draw stays secret", () => {
  const h = newGame();
  arrange(h, { hands: { p1: ["5H", "KS"], p2: ["2D"] }, discard: ["9H"], stock: ["7C", "4S"] });
  assert.match(reason(draw(h, "p1")), /card you can play/);
  assert.deepEqual(h.hints("p1", id(h, "5H")), [{ zone: "discard" }]);
  h.edit((s) => (s.turn = "p2"));

  assert.ok(draw(h, "p2").ok);
  assert.equal(h.state.turn, "p2", "drawing doesn't end the turn");
  const drawn = h.table.pile("hand-p2").top()!;
  assert.ok(["7C", "4S"].includes(drawn.proto));
  assert.equal(h.view("p1").find((o) => o.id === h.aliasOf("p1", drawn.id))!.proto, null);
  assert.equal(h.view("p2").find((o) => o.id === h.aliasOf("p2", drawn.id))!.proto, drawn.proto);
  assert.deepEqual(h.log, ["Player 2 draws a card"], "the log doesn't name the card");
});

test("an eight is wild and names the next suit", () => {
  const h = newGame();
  arrange(h, { hands: { p1: ["8C", "2H"], p2: ["3D", "4S", "KS"] }, discard: ["9H"] });
  assert.ok(play(h, "p1", "8C").ok);
  assert.equal(h.state.turn, "p1", "p1 still has to name a suit");

  const modal = h.ui("p1").find((p) => p.place === "modal");
  assert.equal(modal?.id, "choose-suit");
  assert.equal(h.ui("p2").find((p) => p.place === "modal"), undefined, "only p1 is asked");
  assert.match(reason(play(h, "p1", "2H")), /Name a suit/);
  assert.equal(h.press("p2", "suit:S").ok, false, "p2 can't answer for p1");

  assert.ok(h.press("p1", "suit:S").ok);
  assert.equal(h.status("p2"), "Your turn: play a card (suit: ♠)");
  assert.match(reason(play(h, "p2", "3D")), /same suit or rank/);
  assert.ok(play(h, "p2", "4S").ok);
  assert.equal(h.state.suit, null, "the named suit lasts one card");
});

test("an empty stock is rebuilt from the discard pile, under new ids", () => {
  const h = newGame();
  arrange(h, { hands: { p1: ["2C", "3C"], p2: ["4C"] }, discard: ["5H", "6H", "7H", "9H"], stock: ["KS"] });
  const old = ["5H", "6H", "7H"].map((c) => id(h, c));
  const before = old.map((o) => h.aliasOf("p2", o));

  assert.ok(draw(h, "p1").ok, "p1 can't play, so draws the last card");
  assert.deepEqual(h.table.pile("discard").objects.map((c) => c.proto), ["9H"]);
  assert.equal(h.table.pile("stock").objects.length, 3);
  assert.ok(h.table.pile("stock").objects.every((c) => !c.faceUp), "the new stock is face down");
  assert.ok(old.every((o, i) => h.aliasOf("p2", o) !== before[i]), "nobody can follow those cards into the stock");
  assert.equal(h.log.at(-1), "The discard pile is shuffled into a new stock");
});

test("with nothing to play or draw, you pass", () => {
  const h = newGame();
  arrange(h, { hands: { p1: ["2C"], p2: ["9C"] }, discard: ["9H"], stock: [] });
  assert.equal(h.status("p1"), "You can't play or draw: pass");
  assert.ok(h.press("p1", "pass").ok);
  assert.equal(h.state.turn, "p2");
  assert.equal(h.press("p2", "pass").ok, false, "p2 can play, so gets no pass button");
});

test("playing your last card wins", () => {
  const h = newGame();
  arrange(h, { hands: { p1: ["8D"], p2: ["4C"] }, discard: ["9H"] });
  assert.ok(play(h, "p1", "8D").ok);
  assert.deepEqual(h.result?.winners, ["p1"], "an eight wins too, with no suit to name");
  assert.equal(h.ui("p1").find((p) => p.place === "modal"), undefined);
  assert.equal(h.status("p2"), "Player 1 wins");
});

test("the drawer alone is told which card they drew", () => {
  const h = newGame();
  arrange(h, { hands: { p1: ["5H", "KS"], p2: ["2D"] }, discard: ["9H"], stock: ["4S"] });
  h.edit((s) => (s.turn = "p2"));
  assert.ok(draw(h, "p2").ok);
  assert.deepEqual(h.logFor("p2"), ["Player 2 draws a card", "You drew 4♠"]);
  assert.deepEqual(h.logFor("p1"), ["Player 2 draws a card"]);
  assert.deepEqual(h.log, ["Player 2 draws a card"], "spectators too");
});

test("you can sort your own hand any time, without the rules", () => {
  const h = newGame();
  arrange(h, { hands: { p1: ["5H", "KS"], p2: ["2D", "3D"] }, discard: ["9H"] });
  const first = h.table.pile("hand-p2").objects[0]!.id;
  assert.ok(h.move("p2", first, { zone: "hand-p2", index: 1 }).ok, "even though it's p1's turn");
  assert.deepEqual(h.table.pile("hand-p2").objects.map((c) => c.proto), ["3D", "2D"]);
  assert.equal(h.state.turn, "p1");
  assert.deepEqual(h.log, []);
});

/** What the computer in `seat` does, in short: the card it plays, "draw", or a button. */
function does(h: H, seat: Seat, level: Level): string {
  const move = h.bot(seat, { level });
  assert.ok(move?.kind === "move" || move?.kind === "button");
  if (move.kind === "button") return move.button;
  return "zone" in move.to && move.to.zone === "discard" ? h.table.object(move.object)!.proto : "draw";
}

/** Plays a whole game between computers, each at its seat's level. */
function computers(seed: number, levels: Partial<Record<Seat, Level>>): H {
  const h = newGame(Object.keys(levels) as Seat[], seed);
  for (let step = 0; !h.result; step++) {
    assert.ok(step < 2000, `seed ${seed} never ends`);
    const seat = h.state.turn;
    const move = h.bot(seat, { level: levels[seat]! })!;
    const verdict = move.kind === "button" ? h.press(seat, move.button) : move.kind === "move" ? h.move(seat, move.object, move.to) : null;
    assert.ok(verdict?.ok, `seed ${seed}, step ${step}: ${JSON.stringify(move)}`);
  }
  return h;
}

test("computers play to the end, at every level and size of table", () => {
  for (const level of ["easy", "medium", "hard"] as const) {
    for (const seats of [["p1", "p2"], ["p1", "p2", "p3"], ["p1", "p2", "p3", "p4"]] as const) {
      for (const seed of [1, 2, 3]) computers(seed, Object.fromEntries(seats.map((s) => [s, level])));
    }
  }
});

test("each level mostly beats the one below it", () => {
  // It's a game of luck, so it takes many to tell.
  const games = 600;
  for (const [better, worse] of [["medium", "easy"], ["hard", "medium"]] as const) {
    let won = 0;
    for (let g = 0; g < games; g++) {
      const mine = g % 2 ? "p1" : "p2";
      if (computers(g + 1, { p1: worse, p2: worse, [mine]: better }).result!.winners[0] === mine) won++;
    }
    assert.ok(won > 0.54 * games, `${better} won ${won} of ${games} against ${worse}`);
  }
});

test("the computer draws when it can't play, and passes when there's nothing to draw", () => {
  for (const level of ["easy", "medium", "hard"] as const) {
    const h = newGame();
    arrange(h, { hands: { p1: ["KS"], p2: ["2D"] }, discard: ["9H"], stock: ["7C"] });
    assert.equal(does(h, "p1", level), "draw");
    arrange(h, { hands: { p1: ["KS"], p2: ["2D"] }, discard: ["9H"], stock: [] });
    assert.equal(does(h, "p1", level), "pass");
    assert.equal(h.bot("p2"), null, "not its turn");
  }
});

test("the computer keeps its eights, and names a suit that it has", () => {
  for (const level of ["medium", "hard"] as const) {
    const h = newGame();
    arrange(h, { hands: { p1: ["8C", "9D", "4S", "5S"], p2: ["3D", "KS"] }, discard: ["9H"] });
    assert.equal(does(h, "p1", level), "9D");
    arrange(h, { hands: { p1: ["8C", "4S", "5S"], p2: ["3D", "KS"] }, discard: ["9H"] });
    assert.equal(does(h, "p1", level), "8C");
    assert.ok(play(h, "p1", "8C").ok);
    assert.equal(does(h, "p1", level), "suit:S");
  }
});

test("hard leaves the others a suit that there are few more of", () => {
  // One card of each suit to play, and one more of each to keep; but most of the clubs are gone.
  const h = newGame();
  arrange(h, {
    hands: { p1: ["9S", "2S", "9C", "3C"], p2: ["4D", "5D"] },
    discard: ["AC", "4C", "5C", "6C", "7C", "10C", "JC", "9H"],
  });
  assert.equal(does(h, "p1", "medium"), "9S", "the first of equals");
  assert.equal(does(h, "p1", "hard"), "9C");
});

test("the computer can't tell what the others hold, or what's next in the stock", () => {
  const choice = (theirs: string[], stock: string[]) => {
    const h = newGame();
    arrange(h, { hands: { p1: ["9S", "2S", "9C", "3H"], p2: theirs }, discard: ["9H"], stock });
    return does(h, "p1", "hard");
  };
  assert.equal(choice(["KC", "QC"], ["KS", "QS"]), choice(["KS", "QS"], ["KC", "QC"]));
});
