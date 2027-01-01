// The home page: opening a room from the list of games.

import type { Page } from "@playwright/test";
import { expect, test } from "./table";

const openRoomFor = (page: Page, game: string) =>
  page
    .locator("li.game")
    .filter({ has: page.getByRole("heading", { name: game, exact: true }) })
    .getByRole("button", { name: "Open a room" });

test("someone new is asked for a name where they are, then gets the game they picked", async ({ table }) => {
  const page = await table.newPage("Ana");
  await page.goto("/");
  await openRoomFor(page, "Hex").click();
  const popup = page.getByRole("dialog", { name: "What should we call you?" });
  const name = popup.getByRole("textbox");
  await expect(popup).toContainText("A room for Hex");
  await expect(name).toBeFocused();
  await expect(popup.getByRole("button", { name: "Open a room" })).toBeDisabled();

  // Closed by Escape, by its own button or by a press outside, which all leave the page as it was.
  await name.fill("An");
  await page.keyboard.press("Escape");
  await expect(popup).toHaveCount(0);
  await expect(page.getByPlaceholder("What should we call you?")).toHaveValue("");
  await openRoomFor(page, "Hex").click();
  await popup.getByRole("button", { name: "Not now" }).click();
  await expect(popup).toHaveCount(0);
  await openRoomFor(page, "Hex").click();
  await page.mouse.click(5, 5);
  await expect(popup).toHaveCount(0);

  await openRoomFor(page, "Hex").click();
  await name.fill("Ana");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: /^Play as / }).first()).toBeVisible();
  await expect(page.locator("body")).toContainText("Hex");

  // Known from then on: no pop-up.
  await page.goto("/");
  await expect(page.getByPlaceholder("What should we call you?")).toHaveValue("Ana");
  await openRoomFor(page, "Chess").click();
  await expect(page.getByRole("button", { name: /^Play as / }).first()).toBeVisible();
});

test("what goes wrong opening a game's room is said in a pop-up, and can be tried again", async ({ page }) => {
  await page.goto("/");
  await openRoomFor(page, "Hex").click();
  const popup = page.getByRole("dialog");
  // A name the server won't have: another can be given at once.
  await popup.getByRole("textbox").fill("<Ana>");
  await page.keyboard.press("Enter");
  await expect(popup.getByRole("alert")).toContainText("Use letters, digits and spaces");
  await popup.getByRole("textbox").fill("Ana");

  // Nothing to do with the name, which isn't asked for again.
  await page.route("**/api/rooms", (route) => route.abort());
  await page.keyboard.press("Enter");
  await expect(popup.getByRole("heading", { name: "The room couldn't be opened" })).toBeVisible();
  await expect(popup.getByRole("alert")).toHaveText("The server can't be reached.");
  await expect(popup.getByRole("textbox")).toHaveCount(0);

  await page.unroute("**/api/rooms");
  await popup.getByRole("button", { name: "Try again" }).click();
  await expect(page.getByRole("button", { name: /^Play as / }).first()).toBeVisible();
});
