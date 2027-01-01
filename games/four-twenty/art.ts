// The mats that hands lie on, and the labels with the players' names. `npm run art`
// writes these into assets/. The tray is a model: see art/tray.py.

const svg = (w: number, h: number, body: string) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">\n${body}\n</svg>\n`;

/** As in src/lib.rs: the players' colours, and a mat's and a label's size in hundredths of a centimetre. */
const COLORS = ["#c5302b", "#2760c4", "#e5a91c", "#23814a", "#7a45b5", "#3a404c"];
const [W, H] = [1180, 540];
const [LABEL_W, LABEL_H] = [560, 120];

const GOLD = "#f6c544";

/** The board a mat is printed on, its edge, and how strong its colour is, by how the mat looks. */
const LOOKS = [
  { paper: "#d8ccb2", edge: "#b9ab8c", ink: 0.75 }, // waiting
  { paper: "#fdf4dd", edge: GOLD, ink: 1 }, // their turn
  { paper: GOLD, edge: "#fff3c4", ink: 1 }, // has 20
] as const;

/** A beer mat: four places for dice, and a band in its player's colour that the label lies on. */
function mat(color: string, { paper, edge, ink }: (typeof LOOKS)[number], done: boolean): string {
  const places = [0, 1, 2, 3].map((i) => {
    const x = W / 2 + (i - 1.5) * 275;
    return `<rect x="${x - 118}" y="67" width="236" height="236" rx="34" fill="${color}" fill-opacity=".13" stroke="${color}" stroke-opacity=".6" stroke-width="7" stroke-dasharray="22 15"/>`;
  });
  // Rays behind the dice of a hand that won.
  const rays = Array.from({ length: 24 }, (_, i) => {
    const [a, b] = [i, i + 0.5].map((n) => (n / 24) * 2 * Math.PI) as [number, number];
    const at = (angle: number) => `${(W / 2 + 900 * Math.cos(angle)).toFixed(0)},${(185 + 900 * Math.sin(angle)).toFixed(0)}`;
    return `M${W / 2},185L${at(a)}L${at(b)}Z`;
  });
  return [
    `<rect x="5" y="5" width="${W - 10}" height="${H - 10}" rx="46" fill="${edge}"/>`,
    `<clipPath id="paper"><rect x="24" y="24" width="${W - 48}" height="${H - 48}" rx="32"/></clipPath>`,
    `<g clip-path="url(#paper)"><rect width="${W}" height="${H}" fill="${paper}"/>`,
    ...(done ? [`<path d="${rays.join("")}" fill="#fff6cf" fill-opacity=".7"/>`] : []),
    `<rect y="358" width="${W}" height="200" fill="${color}" fill-opacity="${ink}"/>`,
    `<rect y="346" width="${W}" height="7" fill="${color}" fill-opacity="${ink}"/></g>`,
    ...places,
  ].join("\n");
}

const mats = () =>
  svg(
    W * LOOKS.length,
    H * COLORS.length,
    COLORS.flatMap((color, row) => LOOKS.map((look, col) => `<g transform="translate(${col * W} ${row * H})">\n${mat(color, look, col === 2)}\n</g>`)).join("\n"),
  );

const label = () =>
  svg(
    LABEL_W,
    LABEL_H,
    `<rect width="${LABEL_W}" height="${LABEL_H}" fill="#cdb98d"/><rect x="7" y="7" width="${LABEL_W - 14}" height="${LABEL_H - 14}" fill="#fbf1d9"/>`,
  );

export const fourTwentyArt = (): Record<string, string> => ({ "mats.svg": mats(), "label.svg": label() });
