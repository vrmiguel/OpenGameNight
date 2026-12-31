// Last Twig's cards, drawn as if cut in wood: a magpie, its eggs and its nest. Two number
// cards side by side make a nest between them, half on each, and one branch goes along
// them all. `npm run art` writes these into assets/.

type Spot = readonly [x: number, y: number];

const [W, H] = [500, 700];

const INK = "#1c2536";
const PAPER = "#f7f3e8";
const SKY = "#c9dce2";
const BLUE = "#3f82a8";
const GOLD = "#f4b321";
const STRAW = "#c9861a";
const EGG = "#8fcbd6";
/** Each number has a colour of its own, so that two of a kind are seen from afar. */
const GROUND = ["#5b616c", "#98591f", "#0e8b76", "#dc3757", "#2674d6", "#76921c", "#8a68cc", "#dd5716", "#1c693b", "#d05cae", "#a0213c", "#4841a6", "#7a3a73"];

// ---------------------------------------------------------------- lines and shapes

const n1 = (n: number) => String(+n.toFixed(1));
const mix = (a: Spot, b: Spot, t: number): Spot => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
const apart = (a: Spot, b: Spot) => Math.hypot(a[0] - b[0], a[1] - b[1]);
const loopOf = (spots: readonly Spot[]) => `M${spots.map(([x, y]) => `${n1(x)},${n1(y)}`).join("L")}Z`;
const part = (d: string, color: string, more = "") => `<path d="${d}" fill="${color}" fill-rule="evenodd"${more}/>`;
const at = (x: number, y: number, turn: number, size: number, body: string) =>
  `<g transform="translate(${n1(x)} ${n1(y)}) rotate(${n1(turn)}) scale(${size})">${body}</g>`;
const mirrored = (body: string) => `${body}<g transform="translate(${W} 0) scale(-1 1)">${body}</g>`;
/** A colour, part of the way to white. */
const paler = (hex: string, t: number) =>
  "#" + [1, 3, 5].map((i) => Math.round(parseInt(hex.slice(i, i + 2), 16) * (1 - t) + 255 * t).toString(16).padStart(2, "0")).join("");

/** Numbers from 0 to 1, the same ones for the same seed. */
function dice(seed: number): () => number {
  let n = seed * 7919 + 17;
  for (let i = 0; i < 5; i++) n = (n * 48271) % 2147483647;
  return () => (n = (n * 48271) % 2147483647) / 2147483647;
}

function fromLine(p: Spot, a: Spot, b: Spot): number {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const t = Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy || 1)));
  return Math.hypot(p[0] - a[0] - t * dx, p[1] - a[1] - t * dy);
}

/** A line in as few straight strokes as stay within `off` of it. */
function straighten(line: readonly Spot[], off: number): Spot[] {
  if (line.length < 3) return [...line];
  const [a, b] = [line[0]!, line.at(-1)!];
  let [far, most] = [0, 0];
  line.forEach((p, i) => {
    const d = fromLine(p, a, b);
    if (d > most) [far, most] = [i, d];
  });
  return most <= off ? [a, b] : [...straighten(line.slice(0, far + 1), off).slice(0, -1), ...straighten(line.slice(far), off)];
}

/** How a knife wanders: slow waves, their size about 1. */
function wander(seed: number): (p: Spot) => number {
  const next = dice(seed);
  const waves = [70, 44, 27, 17].map((long) => {
    const a = next() * 6.283;
    return [Math.cos(a) / long, Math.sin(a) / long, next() * 7] as const;
  });
  return ([x, y]) => waves.reduce((sum, [kx, ky, from]) => sum + Math.sin((x * kx + y * ky) * 3.2 + from), 0) / 2;
}

/** An SVG path (M L Q C Z, absolute) as loops of points. */
function flatten(d: string): Spot[][] {
  const words = d.match(/[MLQCZ]|-?[\d.]+/g)!;
  const loops: Spot[][] = [];
  let [i, command] = [0, ""];
  let loop: Spot[] = [];
  const spot = (): Spot => [+words[i++]!, +words[i++]!];
  while (i < words.length) {
    if (/[A-Z]/.test(words[i]!)) command = words[i++]!;
    if (command === "Z") continue;
    if (command === "M") {
      loops.push((loop = [spot()]));
      command = "L";
    } else if (command === "L") {
      const [from, to] = [loop.at(-1)!, spot()];
      const steps = Math.max(1, Math.round(apart(from, to) / 9));
      for (let k = 1; k <= steps; k++) loop.push(mix(from, to, k / steps));
    } else {
      const curve = [loop.at(-1)!, spot(), spot(), ...(command === "C" ? [spot()] : [])];
      const long = curve.slice(1).reduce((sum, p, k) => sum + apart(curve[k]!, p), 0);
      const steps = Math.max(3, Math.round(long / 9));
      for (let k = 1; k <= steps; k++) {
        let left = curve;
        while (left.length > 1) left = left.slice(1).map((p, j) => mix(left[j]!, p, k / steps));
        loop.push(left[0]!);
      }
    }
  }
  return loops;
}

/** A shape's outlines as a knife leaves them: a little off, in short straight strokes. `size`: how slowly it wanders. */
function whittled(d: string, seed: number, rough: number, off: number, size = 1): Spot[][] {
  const [wx, wy] = [wander(seed), wander(seed + 50)];
  return flatten(d).map((loop) => {
    const moved = loop.map((p): Spot => {
      const q: Spot = [p[0] / size, p[1] / size];
      return [p[0] + wx(q) * rough, p[1] + wy(q) * rough];
    });
    const half = Math.floor(moved.length / 2);
    return [...straighten(moved.slice(0, half + 1), off).slice(0, -1), ...straighten([...moved.slice(half), moved[0]!], off).slice(0, -1)];
  });
}
const knife = (d: string, seed: number, rough = 1.6, off = 1.7) => whittled(d, seed, rough, off).map(loopOf).join("");

/** The mark one push of a gouge leaves: thin where it starts, and wide where it lifts. */
function gouge([x, y]: Spot, angle: number, long: number, wide: number, bend = 0): string {
  const [c, s] = [Math.cos(angle), Math.sin(angle)];
  const p = (a: number, b: number) => `${n1(x + c * a - s * b)},${n1(y + s * a + c * b)}`;
  const l = long / 2;
  return `M${p(-l, bend)}Q${p(l * 0.3, -wide - bend)} ${p(l, bend - wide * 0.3)}L${p(l * 0.94, bend + wide * 0.5)}Q${p(l * 0.2, wide - bend)} ${p(-l, bend)}Z`;
}

/** Such marks, one by one: where, which way, and how long if not `long`. */
const marks = (list: readonly (readonly [x: number, y: number, angle: number, long?: number])[], long: number, wide: number, color: string) =>
  part(list.map(([x, y, a, l = long]) => gouge([x, y], a, l, wide, 1.5)).join(""), color);

/** Points along a mark, to keep others off it. */
const along = ([x, y]: Spot, angle: number, long: number, places: readonly number[]) =>
  places.map((t): Spot => [x + Math.cos(angle) * long * t, y + Math.sin(angle) * long * t]);
const FIFTHS = [-0.5, -0.25, 0, 0.25, 0.5];
const touches = (line: readonly Spot[], others: readonly (readonly Spot[])[], near: number) =>
  others.some((other) => other.some((q) => line.some((p) => apart(p, q) < near)));

type Field = (p: Spot) => number;

/** How far a spot is from an outline: less than 0 inside it. */
function field(loops: readonly (readonly Spot[])[]): Field {
  const edges = loops.flatMap((l) => l.map((p, i) => [p, l[(i + 1) % l.length]!] as const));
  return (p) => {
    let [near, inside] = [Infinity, false];
    for (const [a, b] of edges) {
      near = Math.min(near, fromLine(p, a, b));
      if (a[1] > p[1] !== b[1] > p[1] && p[0] < ((b[0] - a[0]) * (p[1] - a[1])) / (b[1] - a[1]) + a[0]) inside = !inside;
    }
    return inside ? -near : near;
  };
}

/** Which way a field grows, as a vector 1 long. */
function slope(f: Field, p: Spot): Spot {
  const x = f([p[0] + 2, p[1]]) - f([p[0] - 2, p[1]]);
  const y = f([p[0], p[1] + 2]) - f([p[0], p[1] - 2]);
  const l = Math.hypot(x, y) || 1;
  return [x / l, y / l];
}

interface Rows {
  /** How far the first row is from the shape's edge (inside it, below 0), and each next one from the last. */
  first: number;
  step: number;
  count: number;
  long: (row: number) => number;
  wide: (row: number) => number;
  keep?: (p: Spot, slope: Spot, row: number) => boolean;
  tries: number;
  gap?: number;
}

/** Marks that go round a shape in rows. */
function rows(f: Field, seed: number, { first, step, count, long, wide, keep = () => true, tries, gap = 14 }: Rows): string {
  const next = dice(seed);
  const sign = Math.sign(first);
  const lines: Spot[][] = [];
  let d = "";
  for (let i = 0; i < tries; i++) {
    const from: Spot = [next() * W, next() * H];
    const far = f(from);
    const row = Math.round((far * sign - Math.abs(first)) / step);
    if (row < 0 || row >= count) continue;
    const by = far - sign * (Math.abs(first) + row * step);
    const [gx, gy] = slope(f, from);
    const p: Spot = [from[0] - gx * by, from[1] - gy * by];
    if (!keep(p, [gx, gy], row)) continue;
    const l = long(row) * (0.6 + next() * 0.7);
    const angle = Math.atan2(gx, -gy) + (next() - 0.5) * 0.1;
    const line = along(p, angle, l, FIFTHS);
    const here = f(p);
    if (line.some((q) => Math.abs(f(q) - here) > step * 0.42 || q[0] < 12 || q[0] > W - 12 || q[1] < 12) || touches(line, lines, gap)) continue;
    lines.push(line);
    d += gouge(p, angle, l, wide(row) * (0.8 + next() * 0.4), (next() - 0.5) * 2);
  }
  return d;
}

/** Marks all over the card, going round a spot. */
function sky(cx: number, cy: number, seed: number, clear: number, color: string, keep: (p: Spot) => boolean = () => true): string {
  const next = dice(seed);
  const spots: Spot[] = [];
  let d = "";
  for (let i = 0; i < 1500; i++) {
    const p: Spot = [16 + next() * (W - 32), 16 + next() * (H - 32)];
    if (apart(p, [cx, cy]) < clear || !keep(p) || spots.some((m) => apart(m, p) < 31)) continue;
    spots.push(p);
    d += gouge(p, Math.atan2(p[0] - cx, -(p[1] - cy)) + (next() - 0.5) * 0.25, 20 + next() * 20, 2.6 + next() * 1.6, 1);
  }
  return part(d, color);
}

const card = (ground: string, body: string) => `<rect width="${W}" height="${H}" rx="30" fill="${ground}"/>${body}`;

// ---------------------------------------------------------------- letters and numbers, 140 high

type Glyph = readonly [wide: number, d: string];

const LETTERS: Record<string, Glyph> = {
  A: [100, "M34,0L68,0L100,140L68,140L62,112L38,112L32,140L0,140Z M50,40L42,86L58,86Z"],
  E: [80, "M0,0L78,0L78,28L32,28L32,55L70,55L70,82L32,82L32,112L80,112L80,140L0,140Z"],
  F: [78, "M0,0L78,0L78,28L32,28L32,58L70,58L70,86L32,86L32,140L0,140Z"],
  G: [98, "M94,42L64,48Q62,27 49,27Q34,27 34,70Q34,113 50,113Q64,113 65,94L48,94L48,68L96,68L96,140L74,140L70,128Q60,141 44,141Q2,138 2,70Q2,0 49,0Q90,0 94,42Z"],
  I: [32, "M0,0L32,0L32,140L0,140Z"],
  O: [100, "M50,0Q98,0 98,70Q98,140 50,140Q2,140 2,70Q2,0 50,0Z M50,28Q34,28 34,70Q34,112 50,112Q66,112 66,70Q66,28 50,28Z"],
  P: [90, "M0,0L50,0Q90,2 90,44Q90,88 50,89L32,89L32,140L0,140Z M32,27L32,62L46,62Q58,60 58,44Q58,28 46,27Z"],
  R: [96, "M0,0L50,0Q90,2 90,42Q90,70 70,80L96,140L62,140L42,88L32,88L32,140L0,140Z M32,27L32,62L46,62Q58,60 58,44Q58,28 46,27Z"],
  S: [90, "M86,40L56,46Q55,26 44,26Q33,26 33,37Q33,47 52,56Q88,70 88,100Q88,140 45,140Q2,140 0,96L31,92Q32,114 45,114Q57,114 57,102Q57,91 38,83Q3,70 3,38Q4,0 45,0Q82,0 86,40Z"],
  T: [90, "M0,0L90,0L90,29L61,29L61,140L29,140L29,29L0,29Z"],
  U: [90, "M0,0L32,0L32,90Q32,112 45,112Q58,112 58,90L58,0L90,0L90,94Q90,140 45,140Q0,140 0,94Z"],
  W: [140, "M0,0L32,0L44,84L58,14L82,14L96,84L108,0L140,0L116,140L84,140L70,66L56,140L24,140Z"],
};

/** A card's name at its top, each letter a little crooked. */
function title(word: string, y: number, high: number, gap: number): string {
  const size = high / 140;
  const next = dice(3);
  let left = 0;
  const out: string[] = [];
  for (const c of word) {
    if (c === " ") {
      left += 46;
      continue;
    }
    const [wide, d] = LETTERS[c]!;
    out.push(`<g transform="translate(${n1(left)} ${n1((next() - 0.5) * 5)}) rotate(${n1((next() - 0.5) * 2.4)} ${wide / 2} 70)">${part(knife(d, 3 + left, 1.5), PAPER)}</g>`);
    left += wide + gap;
  }
  return `<g transform="translate(${n1(W / 2 - ((left - gap) * size) / 2)} ${y}) scale(${size})">${out.join("")}</g>`;
}

/** Heavy and a little crooked, no two strokes quite alike; `n` marks narrow ones, for numbers with two figures. */
const FIGURES = {
  "0": [100, "M48,0Q99,1 98,68Q99,139 50,140Q1,141 2,72Q0,1 48,0Z M51,32Q36,31 35,70Q35,109 49,109Q64,110 64,70Q65,32 51,32Z"],
  "1": [80, "M28,0L64,2L62,110L80,108L79,140L6,138L7,110L27,111L29,46L7,54L0,24Z"],
  "2": [98, "M2,46Q3,0 51,0Q98,2 96,42Q95,64 72,84L48,110L98,106L96,140L0,138L1,110L46,68Q62,52 61,41Q60,30 50,30Q38,30 38,50Z"],
  "3": [97, "M5,8L90,2L92,30L66,54Q97,60 96,96Q94,139 46,140Q8,139 0,108L31,97Q36,111 47,111Q61,110 61,95Q60,80 44,81L30,82L27,60L50,34L7,38Z"],
  "4": [106, "M48,2L86,0L85,79L106,77L104,108L86,109L88,140L51,138L52,110L2,112L0,84Z M53,46L33,82L53,81Z"],
  "5": [97, "M10,2L92,0L90,31L43,33L41,50Q97,40 97,92Q95,139 47,140Q8,139 0,107L32,97Q36,111 47,111Q62,110 62,92Q61,76 46,76Q38,76 34,83L6,79Z"],
  "6": [98, "M84,3L88,34Q44,30 38,56Q97,42 97,94Q96,140 50,140Q1,139 2,80Q4,-2 84,3Z M50,80Q36,80 36,95Q36,111 50,111Q63,111 63,95Q63,80 50,80Z"],
  "7": [100, "M2,5L100,0L98,33Q74,78 68,140L24,137Q30,86 57,36L33,38L31,54L0,51Z"],
  "8": [100, "M49,0Q93,0 92,37Q92,57 78,67Q98,78 98,101Q97,140 49,140Q1,140 2,102Q2,79 22,68Q7,57 8,37Q9,0 49,0Z M51,27Q39,27 39,41Q40,54 50,54Q62,54 61,40Q61,27 51,27Z M49,83Q34,84 35,99Q35,113 50,113Q65,113 65,98Q64,83 49,83Z"],
  "9": [98, "M14,137L10,106Q54,110 60,84Q1,98 1,46Q2,0 48,0Q97,1 96,60Q94,142 14,137Z M48,60Q62,60 62,45Q62,29 48,29Q35,29 35,45Q35,60 48,60Z"],
  "n0": [80, "M39,0Q80,1 79,68Q80,139 41,140Q0,141 1,72Q-1,1 39,0Z M41,30Q31,30 30,70Q31,110 40,110Q51,110 50,70Q50,30 41,30Z"],
  "n1": [54, "M22,0L52,3L49,138L15,140L18,45L4,53L0,24Z"],
  "n1b": [52, "M19,2L50,0L51,139L16,138L18,48L3,51L0,22Z"],
  "n2": [80, "M1,47Q1,0 41,0Q80,2 79,40Q78,62 58,86L42,109L80,105L78,140L0,137L1,110L35,66Q46,51 45,39Q44,28 39,28Q32,28 34,50Z"],
  "+": [72, "M23,38L49,36L48,60L72,58L71,85L49,86L50,110L22,108L23,86L0,87L1,60L23,61Z"],
  "x": [82, "M20,30L40,50L58,28L80,48L61,70L82,92L60,112L41,92L21,113L0,91L20,70L1,50Z"],
} satisfies Record<string, Glyph>;
type Figure = keyof typeof FIGURES;

const figuresOf = (n: number): Figure[] => (n === 10 ? ["n1", "n0"] : n === 11 ? ["n1", "n1b"] : n === 12 ? ["n1", "n2"] : [String(n) as Figure]);

/** A row of figures with its middle at x, y, as outlines. */
function figures(list: readonly Figure[], x: number, y: number, high: number, seed: number, gap: number): Spot[][] {
  const size = high / 140;
  const next = dice(seed);
  let left = -(list.reduce((sum, c) => sum + FIGURES[c][0], gap * (list.length - 1))) / 2;
  return list.flatMap((c) => {
    const [wide, d] = FIGURES[c];
    const turn = (next() - 0.5) * 0.05;
    const [cos, sin] = [Math.cos(turn), Math.sin(turn)];
    const up = (next() - 0.5) * 4;
    const from = left;
    const placed = d.replace(/(-?[\d.]+),(-?[\d.]+)/g, (_, a: string, b: string) => {
      const [u, v] = [+a - wide / 2, +b - 70];
      return `${n1((u * cos - v * sin + wide / 2 + from) * size + x)},${n1((u * sin + v * cos + up) * size + y)}`;
    });
    left += wide + gap;
    return whittled(placed, seed + from, 2.2, 1.6, 2);
  });
}
const filled = (loops: readonly (readonly Spot[])[], color: string, more = "") => part(loops.map(loopOf).join(""), color, more);

// ---------------------------------------------------------------- the number cards

/** A nest from the side with three eggs in it, its middle at 0,0: half goes on each of two cards. `tint`: some of its twigs. */
const nest = (() => {
  const next = dice(77);
  const [wide, deep] = [132, 104];
  const lip = (x: number) => -6 + 16 * Math.cos((x / wide) * 1.5);
  const under = (x: number) => deep * Math.sqrt(Math.max(0, 1 - (x / wide) ** 2)) ** 1.15;
  const leaning = (x: number) => Math.atan2(under(x + 4) - under(x - 4), 8);
  const across = Array.from({ length: 23 }, (_, i) => -wide + (i / 22) * wide * 2);
  const outline: Spot[] = [...across.map((x): Spot => [x, lip(x)]), ...across.map((x): Spot => [-x, under(-x)])];
  let loose = "";
  for (let i = 0; i < 46; i++) {
    const x = (next() * 2 - 1) * wide * 0.96;
    const top = next() < 0.55;
    const y = top ? lip(x) + 5 : under(x) - 5;
    loose += gouge([x, y], (top ? 0 : leaning(x)) + (next() - 0.5) * 1.1, 46 + next() * 40, 4 + next() * 2.4, (next() - 0.5) * 8);
  }
  const lines: Spot[][] = [];
  let [light, tinted] = ["", ""];
  for (let i = 0; i < 6000; i++) {
    const x = (next() * 2 - 1) * wide;
    const [top, low] = [lip(x) + 9, under(x) - 9];
    if (low - top < 6) continue;
    const v = next();
    const y = top + (low - top) * v;
    const angle = leaning(x) * v + (next() - 0.5) * 0.55;
    const long = 30 + next() * 34;
    const line = along([x, y], angle, long, FIFTHS);
    if (line.some(([a, b]) => Math.abs(a) > wide || b < lip(a) + 6 || b > under(a) - 5) || touches(line, lines, 10)) continue;
    lines.push(line);
    const isLight = next() < 0.3;
    const twig = gouge([x, y], angle, long, 3.6 + next() * 2, (next() - 0.5) * 6);
    if (isLight) light += twig;
    else tinted += twig;
  }
  const small = (x: number, y: number, turn: number, seed: number) => {
    const pick = dice(seed);
    const loops = whittled("M0,-50C18,-50 37,-17 37,9C37,32 21,46 0,46C-21,46 -37,32 -37,9C-37,-17 -18,-50 0,-50Z", seed, 0.8, 0.5, 2);
    const f = field(loops);
    const dots: (readonly [Spot, number])[] = [];
    for (let i = 0; i < 400 && dots.length < 15; i++) {
      const p: Spot = [(pick() - 0.5) * 74, -50 + pick() * 74];
      const q = 1.3 + pick() ** 2 * 2.6;
      if (-f(p) < q + 5 || dots.some(([o, k]) => apart(o, p) < q + k + 4)) continue;
      dots.push([p, q]);
    }
    const speck = ([[a, b], q]: readonly [Spot, number]) => loopOf([[a - q, b], [a, b - q], [a + q, b + q * 0.2], [a - q * 0.1, b + q]]);
    const shell = filled(loops, EGG, ` stroke="${INK}" stroke-width="6" stroke-linejoin="round" paint-order="stroke"`);
    return at(x, y, turn, 1, shell + part(gouge([-17, -14], -1.15, 34, 4, 2), PAPER) + part(dots.map(speck).join(""), INK));
  };
  const eggs = small(-58, -22, -17, 4) + small(60, -20, 15, 9) + small(1, -34, 3, 6);
  return (tint: string) => eggs + part(loopOf(outline), INK) + `<path d="${loose}" fill="${INK}"/>` + part(light, PAPER) + part(tinted, tint);
})();

/** The branch the nests sit on: it leaves each card where the next one picks it up. */
function limb(seed: number): string {
  const next = dice(seed);
  const [top, low]: [Spot[], Spot[]] = [[], []];
  for (let i = 0; i <= 14; i++) {
    const [x, e] = [(i / 14) * W, Math.sin((i / 14) * Math.PI)];
    top.push([x, 640 + e * (next() - 0.5) * 12]);
    low.push([x, 668 + e * (next() - 0.5) * 12]);
  }
  let cuts = "";
  for (let i = 0; i < 9; i++) cuts += gouge([30 + i * 55, 650 + next() * 10], (next() - 0.5) * 0.12, 34 + next() * 20, 3, 1);
  return part(loopOf([...top, ...low.reverse()]), INK) + part(cuts, BLUE);
}

const NEST_Y = 548;

function numberCard(n: number): string {
  const ground = GROUND[n]!;
  const loops = figures(figuresOf(n), 250, n < 10 ? 252 : 248, n < 10 ? 424 : 416, n + 5, n === 11 ? 14 : 7);
  const fromNests = (p: Spot) => Math.min(apart(p, [0, NEST_Y + 20]), apart(p, [W, NEST_Y + 20])) - 150;
  const cuts = rows(field(loops), n + 60, {
    first: 24,
    step: 25,
    count: 14,
    long: (r) => 46 - Math.min(r, 6) * 2,
    wide: () => 3.6,
    keep: (p) => fromNests(p) > 6 && p[1] <= 612,
    tries: 9000,
  });
  const half = nest(paler(ground, 0.42));
  return card(ground, part(cuts, paler(ground, 0.3)) + limb(n + 3) + at(0, NEST_Y, 0, 1, half) + at(W, NEST_Y, 0, 1, half) + filled(loops, PAPER));
}

// ---------------------------------------------------------------- the golden cards

/** The front of a nest across the foot of the card, its rim higher at the ends. */
function nestFront(seed: number): string {
  const next = dice(seed);
  const top = (x: number) => 556 - ((x - 250) / 250) ** 2 * 62;
  const lean = (x: number) => -Math.atan((2 * (x - 250) * 62) / 62500);
  const sticks: string[] = [];
  const stick = (x: number, dy: number, turn: number, long: number, wide: number) =>
    sticks.push(gouge([x, top(x) + dy], lean(x) + turn + (next() < 0.5 ? Math.PI : 0), long, wide, (next() - 0.5) * 9));
  for (let i = 0; i < 34; i++) stick(-10 + (i / 33) * 520 + (next() - 0.5) * 16, 6 + next() * 14, (next() - 0.5) * 0.5, 100 + next() * 80, 6.5 + next() * 4);
  for (let i = 0; i < 22; i++) stick(-6 + (i / 21) * 512 + (next() - 0.5) * 14, 10 + next() * 12, (next() < 0.5 ? 1 : -1) * (0.35 + next() * 0.6), 74 + next() * 52, 5 + next() * 3);
  const edge = Array.from({ length: 41 }, (_, i): Spot => [-20 + i * 13.5, top(-20 + i * 13.5) + 8]);
  const cuts: Record<string, string> = { [PAPER]: "", [STRAW]: "", [SKY]: "" };
  const lines: Spot[][] = [];
  for (let i = 0; i < 5000; i++) {
    const p: Spot = [next() * W, 380 + next() * 320];
    const deep = p[1] - top(p[0]);
    if (deep < 16) continue;
    const long = 40 + next() * 60;
    const angle = lean(p[0]) * (1 - Math.min(1, deep / 260) * 0.5) + (next() < 0.3 ? (next() < 0.5 ? 1 : -1) * (0.45 + next() * 0.4) : (next() - 0.5) * 0.5);
    const line = along(p, angle, long, [-0.5, -0.36, -0.24, -0.12, 0, 0.12, 0.24, 0.36, 0.5]);
    if (line.some((q) => q[1] - top(q[0]) < 12) || touches(line, lines, 12.5)) continue;
    lines.push(line);
    const c = next();
    cuts[c < 0.3 ? PAPER : c < 0.42 ? SKY : STRAW] += gouge(p, angle, long, 3.4 + next() * 2.6, (next() - 0.5) * 6);
  }
  const front = part(`M${edge.map((p) => p.map(n1).join()).join("L")}L520,720L-20,720Z`, INK) + `<path d="${sticks.join("")}" fill="${INK}"/>`;
  return front + Object.entries(cuts).map(([color, d]) => part(d, color)).join("");
}

/** A magpie's egg round 0,0, about 380 by 500 at size 1, with something on it; no speck goes where `quiet` is below 0. */
function egg(x: number, y: number, size: number, turn: number, seed: number, on: string, quiet: Field, near: Field = () => 99): string {
  const next = dice(seed);
  const loops = whittled("M0,-262C92,-262 188,-86 188,52C188,170 106,238 0,238C-106,238 -188,170 -188,52C-188,-86 -92,-262 0,-262Z", seed, 2, 0.9, 2);
  const f = field(loops);
  const specks: (readonly [Spot, number])[] = [];
  for (let i = 0; i < 3000 && specks.length < 96; i++) {
    const p: Spot = [(next() - 0.5) * 380, -262 + next() * 500];
    const q = 2.2 + next() ** 3 * 9;
    if (-f(p) < q + 7 || quiet(p) < q + 18) continue;
    if (next() > 0.3 + ((p[1] + 262) / 500) * 0.4) continue;
    if (specks.some(([o, k]) => apart(o, p) < q + k + 6)) continue;
    specks.push([p, q]);
  }
  const blot = ([[px, py], q]: readonly [Spot, number]) => {
    const sides = 6 + Math.floor(next() * 3);
    const turned = next() * 6;
    const long = 1 + next() * 0.5;
    return loopOf(
      Array.from({ length: sides }, (_, k) => {
        const a = turned + (k / sides) * 6.2832;
        const z = q * (0.75 + next() * 0.5);
        return [px + Math.cos(a) * z, py + Math.sin(a) * z * long];
      }),
    );
  };
  // Its side that's turned from the light: rows of marks, closer and heavier to the edge.
  const inEgg = (p: Spot): Spot => [p[0] - W / 2, p[1] - 330];
  const placed: Field = (p) => f(inEgg(p));
  const shade = rows(placed, seed + 3, {
    first: -13,
    step: 14,
    count: 4,
    long: (r) => 58 - r * 9,
    wide: (r) => 5.2 - r,
    keep: (p, [gx, gy], r) => gx * 0.8 + gy * 0.6 > 0.35 + r * 0.16 && near(inEgg(p)) > 16,
    tries: 14000,
    gap: 12.5,
  });
  const shine = rows(placed, seed + 4, {
    first: -24,
    step: 16,
    count: 2,
    long: (r) => 92 - r * 46,
    wide: (r) => 7 - r * 2.6,
    keep: (_, [gx, gy]) => gx * -0.8 + gy * -0.6 > 0.86,
    tries: 9000,
    gap: 15,
  });
  const line = ` stroke="${INK}" stroke-width="8" stroke-linejoin="round"`;
  return (
    `<g transform="translate(9 10)">${at(x, y, turn, size, filled(loops, INK, line))}</g>` +
    at(
      x,
      y,
      turn,
      size,
      filled(loops, SKY, `${line} paint-order="stroke"`) +
        `<g transform="translate(${-W / 2} -330)">${part(shade, BLUE)}${part(shine, PAPER)}</g>` +
        part(specks.filter((_, i) => i % 4 !== 1).map(blot).join(""), INK) +
        part(specks.filter((_, i) => i % 4 === 1).map(blot).join(""), BLUE) +
        on,
    )
  );
}

/** An egg with figures on it, and calm around them. */
function eggSaying(list: readonly Figure[], [fx, fy, high, gap]: readonly [number, number, number, number], x: number, y: number, size: number, turn: number, seed: number): string {
  const loops = figures(list, fx, fy, high, seed + 1, gap);
  const f = field(loops);
  return egg(x, y, size, turn, seed, filled(loops, INK), (p) => Math.min(f(p) - 6, Math.hypot(p[0] / 1.2, p[1] - 20) - 122), f);
}

const glow = (seed: number) =>
  part(rows((p) => apart(p, [250, 330]), seed, { first: 262, step: 25, count: 12, long: () => 44, wide: () => 3.8, tries: 9000, gap: 17 }), PAPER);

const plusCard = (n: number, seed: number) =>
  card(GOLD, glow(seed) + eggSaying(["+", ...figuresOf(n)], n < 10 ? [-2, 26, 204, 13] : [-4, 26, 184, 9], 250, 316, 1.1, 0, seed) + nestFront(seed + 30));

/** Two eggs, for twice as much. */
const twiceCard = (seed: number) =>
  card(
    GOLD,
    glow(seed) +
      egg(362, 300, 0.84, 13, seed + 1, "", (p) => Math.hypot(p[0] + 60, p[1] - 60) - 60) +
      eggSaying(["x", "2"], [-2, 28, 214, 10], 206, 340, 0.98, -5, seed) +
      nestFront(seed + 30),
  );

// ---------------------------------------------------------------- the magpie

/** Side on, looking left; its feet at about 262,500. */
const perched = () =>
  part(knife("M268,372L330,360C366,398 392,446 414,496L470,640L446,652L420,628L404,640L350,520L296,440Z", 21, 2), INK) +
  part(knife("M78,262L140,236C148,196 186,172 226,184C262,194 278,228 296,262C330,306 362,346 380,402C372,440 330,470 286,474C222,478 172,436 158,378C150,344 158,312 148,286L104,280Z", 22, 2), INK) +
  part(knife("M166,372L178,358L188,368L200,356L212,368L226,358L240,374C254,402 280,426 312,440C296,462 268,466 246,460C206,450 176,414 166,372Z", 23, 1.4), PAPER) +
  part(knife("M222,268C246,268 286,300 318,346L300,344L306,358L284,350L288,364L262,348C240,328 224,300 222,268Z", 24, 1.4), PAPER) +
  marks([[330, 372, 0.95], [316, 384, 0.92], [342, 396, 1.0], [300, 380, 0.85], [326, 410, 0.98], [346, 424, 1.1]], 52, 4.6, BLUE) +
  marks([[384, 486, 1.13], [398, 520, 1.17], [414, 560, 1.18], [376, 520, 1.15], [396, 566, 1.17], [430, 604, 1.18], [418, 610, 1.18]], 50, 4.2, BLUE) +
  marks([[176, 206, -0.55], [196, 196, -0.2], [218, 200, 0.4], [238, 218, 0.8], [204, 262, 1.2], [188, 300, 1.35], [252, 246, 0.95], [178, 332, 1.45]], 20, 2.8, SKY) +
  part(knife("M172,216C186,208 202,216 202,230C202,243 188,250 176,244C164,238 162,224 172,216Z", 25, 0.8, 1), PAPER) +
  part(knife("M176,222C185,218 195,223 194,232C192,240 182,242 176,237C171,232 171,226 176,222Z", 26, 0.5, 0.8), INK) +
  part("M179,225L185,223L184,229L179,230Z", PAPER) +
  part(gouge([116, 264], -0.2, 58, 2.4), SKY) +
  part(knife("M250,462L258,460L262,496L280,506L278,512L256,504L236,514L234,508L252,496Z M288,464L296,460L302,496L320,504L318,511L296,504L278,514L276,508L292,496Z", 27, 1, 1), INK);

function branch(y: number, seed: number): string {
  const next = dice(seed);
  const bark = `M-10,${y + 2}L120,${y - 8}L250,${y}L390,${y - 6}L510,${y - 14}L510,${y + 22}L400,${y + 26}L300,${y + 34}L160,${y + 28}L-10,${y + 38}Z`;
  const cuts = Array.from({ length: 15 }, (_, i) => gouge([20 + i * 33 + next() * 14, y + 8 + next() * 13], (next() - 0.5) * 0.2, 26 + next() * 22, 2.8));
  return part(knife(bark, seed, 3, 2.2), INK) + part(cuts.join(""), BLUE);
}

/** From the front, puffed up against the cold; its feet at 250,470. */
function huddled(): string {
  const next = dice(77);
  const breast = Array.from({ length: 11 }, (_, i) => gouge([196 + (i % 6) * 21 + (i > 5 ? 10 : 0), i > 5 ? 432 : 402], 1.57 + (next() - 0.5) * 0.3, 18, 2.4));
  return (
    part(knife("M222,440L284,440L300,560L292,640L262,654L236,644L212,560Z", 31, 2), INK) +
    marks([[240, 540, 1.6], [262, 548, 1.55], [282, 540, 1.5], [250, 598, 1.6], [274, 600, 1.52]], 56, 4.2, BLUE) +
    part(knife("M250,176C300,174 336,204 342,248C384,286 402,344 392,398C380,452 322,482 250,482C178,482 120,452 108,398C98,344 116,286 158,248C164,204 200,174 250,176Z", 32, 2.6), INK) +
    part(knife("M164,374L180,356L192,370L208,350L222,366L238,348L252,364L268,348L282,366L296,350L310,370L324,356L338,376C338,428 304,466 250,466C196,466 164,428 164,374Z", 33, 1.8), PAPER) +
    mirrored(
      part(knife("M134,300C146,284 162,278 170,284C174,306 164,338 142,360C128,346 126,320 134,300Z", 34, 1.4), PAPER) +
        marks([[126, 382, 1.35], [140, 394, 1.3], [132, 420, 1.15], [150, 424, 1.1], [154, 446, 0.9]], 36, 4, BLUE),
    ) +
    part(breast.join(""), SKY) +
    marks([[196, 316, 1.3], [222, 328, 1.45], [250, 332, 1.57], [278, 328, 1.7], [304, 316, 1.84], [210, 294, 1.35], [290, 294, 1.8]], 20, 2.8, SKY) +
    mirrored(
      part(knife("M186,244C190,228 210,224 222,234C232,246 224,264 208,266C194,266 184,258 186,244Z", 35, 0.9, 1), PAPER) +
        part(knife("M194,247C198,238 210,237 215,245C217,254 210,259 203,258C197,257 193,253 194,247Z", 36, 0.5, 0.8), INK) +
        part(knife("M180,236L226,226L232,240L206,240L186,248Z", 37, 0.8, 1), INK) +
        part("M200,246L206,244L205,250L200,251Z", PAPER),
    ) +
    part(knife("M234,262L250,254L266,262L258,280L250,300L242,280Z", 38, 0.8, 1), SKY) +
    part("M238,264L262,265L251,270Z", INK) +
    // Snow on its head.
    part(knife("M176,212C172,196 188,186 200,188C206,168 232,160 248,166C264,154 292,160 298,178C316,178 330,194 324,212C312,204 304,216 294,206C282,198 274,212 262,204C250,196 240,210 228,204C214,198 206,216 194,208Z", 39, 1.6), PAPER) +
    part(knife("M214,470L222,468L226,492L240,496L238,503L206,503L205,497L216,492Z M278,468L286,470L284,492L296,497L294,503L262,503L261,496L274,492Z", 40, 0.8, 1), INK)
  );
}

/** A snowflake, 52 across. */
const FLAKE = part(
  [0, 1, 2]
    .map((k) => k * 1.0472)
    .map((a) => gouge([0, 0], a, 52, 4.4) + [1, -1].map((s) => gouge([Math.cos(a) * 17 * s, Math.sin(a) * 17 * s], a + 1.5708, 17, 3)).join(""))
    .join(""),
  PAPER,
);
const FLAKES = [[66, 208, 0.9], [434, 196, 1.05], [52, 360, 0.7], [452, 330, 0.8], [92, 610, 0.8], [408, 636, 0.9], [440, 440, 0.55]] as const;
const SNOW =
  "M-10,492C30,470 70,472 110,476C150,468 190,484 206,488L300,490C340,472 380,468 420,474C460,462 490,466 510,468L510,490C480,500 460,486 430,498C400,504 380,490 350,500" +
  "C310,506 290,494 250,502C210,508 190,494 150,500C110,506 90,490 60,500C40,504 10,494 -10,500Z";
const ICICLES = [[40, 58], [66, 34], [128, 72], [156, 40], [336, 50], [366, 82], [392, 40], [448, 64], [472, 30]] as const;

const frostCard = () =>
  card(
    BLUE,
    sky(250, 330, 5, 200, SKY, ([, y]) => y < 480 && y > 150) +
      FLAKES.map(([x, y, size], i) => at(x, y, i * 23, size, FLAKE)).join("") +
      branch(494, 6) +
      part(ICICLES.map(([x, l], i) => knife(`M${x - 9},518L${x + 9},517L${x + 3},${522 + l * 0.6}L${x},${522 + l}L${x - 4},${522 + l * 0.6}Z`, 50 + i, 1, 1)).join(""), PAPER) +
      huddled() +
      part(knife(SNOW, 41, 1.6), PAPER) +
      title("FROST", 44, 86, 16),
  );

const TWIG =
  part(knife("M-122,8L-40,-4L-52,-34L-44,-37L-28,-6L30,-9L52,-38L60,-33L44,-9L118,-14L120,-4L30,5L-38,9L-120,18Z", 60, 1.6), GOLD) +
  part(knife("M54,-36C48,-52 58,-66 72,-68C78,-54 72,-40 60,-33Z M-50,-35C-66,-40 -72,-54 -66,-66C-52,-64 -44,-50 -45,-37Z", 61, 1, 1), GOLD) +
  part(gouge([-60, 5], -0.1, 60, 2.2) + gouge([60, -5], -0.05, 60, 2.2), INK);

const spareCard = () =>
  card(
    BLUE,
    sky(240, 340, 8, 0, SKY, ([x, y]) => y > 150 && y < 660 && !(x > 44 && x < 430 && y < 505)) +
      branch(506, 9) +
      perched() +
      at(98, 272, -66, 0.84, TWIG) +
      title("SPARE TWIG", 52, 60, 14),
  );

/** A small feather, 100 long, pointing up. */
function feather(): string {
  let barbs = "";
  for (let i = 0; i < 9; i++) {
    const t = i / 8;
    const wide = 23 * Math.sin((0.12 + t * 0.8) * Math.PI) ** 0.6;
    for (const side of [-1, 1]) if (!(i === 5 && side > 0)) barbs += gouge([side * wide * 0.5, 28 - t * 74], side > 0 ? -0.85 : -2.29, wide * 1.3 + 6, 5.4, 1);
  }
  return part(barbs, PAPER) + part(gouge([0, 4], -1.62, 100, 2.6), GOLD);
}

/** A line of wind through these points: thin, thick and thin again. */
function wind(points: readonly Spot[], wide: number): string {
  const line: Spot[] = [];
  for (let i = 0; i < points.length - 1; i++) {
    const [b, c] = [points[i]!, points[i + 1]!];
    const [a, d] = [points[i - 1] ?? b, points[i + 2] ?? c];
    const smooth = (o: 0 | 1, t: number) => 0.5 * (2 * b[o] + (c[o] - a[o]) * t + (2 * a[o] - 5 * b[o] + 4 * c[o] - d[o]) * t * t + (3 * b[o] - a[o] - 3 * c[o] + d[o]) * t ** 3);
    for (let k = 0; k < 8; k++) line.push([smooth(0, k / 8), smooth(1, k / 8)]);
  }
  line.push(points.at(-1)!);
  const edge = (side: number) =>
    line.map((p, i): Spot => {
      const [a, b] = [line[Math.max(0, i - 1)]!, line[Math.min(line.length - 1, i + 1)]!];
      const l = apart(a, b) || 1;
      const w = wide * Math.sin(Math.min(1, 0.06 + i / line.length) * Math.PI) ** 0.7 * side;
      return [p[0] - ((b[1] - a[1]) / l) * w, p[1] + ((b[0] - a[0]) / l) * w];
    });
  return loopOf([...straighten(edge(1), 1), ...straighten(edge(-1), 1).reverse()]);
}
/** How the wind ends: rolled up. */
const curl = (x: number, y: number, r: number): Spot[] => [
  [x, y],
  [x + r * 0.8, y - r * 0.25],
  [x + r * 1.15, y - r],
  [x + r * 0.6, y - r * 1.55],
  [x, y - r * 1.2],
  [x + r * 0.05, y - r * 0.68],
  [x + r * 0.5, y - r * 0.72],
];

const disc = (r: number) => {
  const a = r * 0.55;
  return `M${r},0C${r},${a} ${a},${r} 0,${r}C${-a},${r} ${-r},${a} ${-r},0C${-r},${-a} ${-a},${-r} 0,${-r}C${a},${-r} ${r},${-a} ${r},0Z`;
};

/** Thrown back by the wind from the left, its wings up. */
const blown = () =>
  part(knife("M214,350L172,226L186,212L176,186L200,196L200,162L222,186L230,150L248,190L266,170L268,214L300,340Z", 71, 1.8), INK) +
  marks([[196, 232, -1.95, 62], [216, 222, -1.8, 72], [240, 226, -1.62, 66]], 60, 7, PAPER) +
  part(knife("M336,396L372,392C410,420 446,446 470,486L486,548L464,540L456,560L432,530C400,486 366,452 326,430Z", 72, 2), INK) +
  marks([[398, 442, 0.75], [424, 474, 0.9], [444, 508, 1.05], [386, 456, 0.75]], 46, 4.4, BLUE) +
  part(knife("M136,316C142,282 178,266 210,280C262,300 326,344 376,398C390,420 380,446 352,456C296,474 232,460 190,424C154,398 140,358 136,340Z", 73, 2), INK) +
  part(knife("M60,316L138,304L142,326L92,332Z M80,350L128,334L146,338L142,352Z", 74, 1, 1), INK) +
  part("M92,333L138,327L140,336L128,335Z", GOLD) +
  part(knife("M194,398L212,390L222,402L240,392L252,406L272,396L284,410L306,402L330,416L352,440C322,462 258,456 222,434C208,424 198,410 194,398Z", 75, 1.4), PAPER) +
  part(knife("M236,350C262,280 306,232 356,196L404,158L402,190L436,172L424,206L454,202L436,234L460,238L434,262C420,318 392,364 356,396C314,398 262,388 236,350Z", 76, 2), INK) +
  marks([[366, 236, -0.86, 84], [388, 256, -0.78, 84], [394, 288, -0.72, 70]], 80, 9.5, PAPER) +
  part(knife("M250,346C266,326 296,320 326,330L312,338L334,346L312,352L328,364L300,364C276,364 260,358 250,346Z", 77, 1.2), PAPER) +
  marks([[318, 268, -0.95, 56], [340, 296, -0.9, 60], [356, 330, -0.85, 54], [300, 296, -1.0, 36]], 50, 4.6, BLUE) +
  marks([[206, 298, 0.35], [228, 316, 0.6], [176, 372, 1.1], [198, 370, 0.9]], 20, 2.8, SKY) +
  part(knife(disc(18), 78, 0.8, 1), PAPER, ' transform="translate(174 312)"') +
  part(knife(disc(9), 79, 0.5, 0.8), INK, ' transform="translate(171 313)"') +
  part("M168,308L173,307L172,312L168,312Z", PAPER) +
  part(knife("M276,456L282,454L300,478L316,476L317,482L302,486L296,498L291,496L293,482Z M306,450L312,448L330,468L346,464L347,470L332,476L328,488L322,486L324,474Z", 80, 0.8, 1), INK);

const gustCard = () =>
  card(
    BLUE,
    part(
      wind([[-10, 236], [60, 228], [120, 240], [150, 232]], 5) +
        wind([[-10, 582], [110, 592], [230, 576], ...curl(312, 590, 40)], 6) +
        wind([[60, 662], [160, 672], [280, 656], ...curl(384, 664, 30)], 5.4) +
        wind([[-10, 446], [50, 438], [110, 452], [150, 472]], 4.6) +
        wind([[-10, 196], [80, 186], ...curl(130, 196, 30)], 4.6),
      PAPER,
    ) +
      part(wind([[-10, 640], [70, 634], [130, 642]], 4) + wind([[-10, 384], [40, 380], [90, 392]], 4) + wind([[400, 610], [450, 602], [510, 610]], 3.6), SKY) +
      blown() +
      at(72, 520, -58, 1, feather()) +
      at(214, 626, 66, 1, feather()) +
      at(444, 350, 24, 1, feather()) +
      title("GUST", 44, 86, 16),
  );

// ---------------------------------------------------------------- the back

/** One feather, in the dark. */
function backCard(): string {
  const shaft = (t: number): Spot => [250 + Math.sin(t * 2.4 - 0.4) * 34 - 6, 560 - t * 430];
  const barbs: string[] = [];
  for (let i = 0; i < 25; i++) {
    const t = 0.16 + (i / 24) * 0.8;
    const [x, y] = shaft(t);
    const wide = 92 * Math.sin(Math.min(1, (t - 0.08) * 1.12) * Math.PI) ** 0.6;
    for (const side of [-1, 1]) barbs.push(gouge([x + side * wide * 0.5, y - 20], side > 0 ? -0.85 : -2.29, wide * 1.12 + 8, 9, 3));
  }
  const stem = Array.from({ length: 21 }, (_, i) => [shaft((i / 20) * 0.98), 5.5 * (1 - i / 26)] as const);
  const edge = (side: number) => stem.map(([[x, y], w]): Spot => [x + w * side, y]);
  return card(INK, sky(250, 340, 12, 178, BLUE) + part(barbs.filter((_, i) => i % 9 !== 4).join(""), PAPER) + part(loopOf([...edge(-1), ...edge(1).reverse()]), GOLD));
}

// ---------------------------------------------------------------- all of it

const drawing = (w: number, h: number, body: string) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">\n${body}\n</svg>\n`;
const corners = (w: number, h: number, r: number) => `<defs><clipPath id="card"><rect width="${w}" height="${h}" rx="${r}"/></clipPath></defs>`;

/** In the order that `src/lib.rs` counts them in, six to a line. */
const FACES = [
  ...GROUND.map((_, n) => () => numberCard(n)),
  ...[2, 4, 6, 8, 10].map((n, i) => () => plusCard(n, 21 + i)),
  () => twiceCard(26),
  frostCard,
  gustCard,
  spareCard,
];
const COLS = 6;

function cardSheet(): string {
  const cells = FACES.map((face, i) => `<g transform="translate(${(i % COLS) * W} ${Math.floor(i / COLS) * H})"><g clip-path="url(#card)">${face()}</g></g>`);
  return drawing(W * COLS, H * Math.ceil(FACES.length / COLS), `${corners(W, H, 30)}\n${cells.join("\n")}`);
}

/** A strip of bark to write a player's name on, and how it looks as their round goes: see `Look` in `src/lib.rs`. */
const [LONG, HIGH] = [860, 190];
const STICKS: { wood: string; cut: string; broken?: boolean }[] = [
  { wood: INK, cut: BLUE },
  { wood: GOLD, cut: PAPER },
  { wood: "#0e8b76", cut: EGG },
  { wood: SKY, cut: BLUE },
  { wood: "#a0213c", cut: "#d9707f", broken: true },
];

function stick({ wood, cut, broken = false }: (typeof STICKS)[number], seed: number): string {
  const next = dice(seed);
  const lines: Spot[][] = [];
  let cuts = "";
  // Along its edges and at its ends, clear of the name.
  for (let i = 0; i < 1500; i++) {
    const p: Spot = [30 + next() * (LONG - 60), 14 + next() * (HIGH - 28)];
    if (p[0] > 90 && p[0] < LONG - 90 && p[1] > 26 && p[1] < HIGH - 26) continue;
    const [angle, long] = [(next() - 0.5) * 0.12, 30 + next() * 30];
    const line = along(p, angle, long, FIFTHS);
    if (touches(line, lines, 15)) continue;
    lines.push(line);
    cuts += gouge(p, angle, long, 3.4, 1);
  }
  const edge = [0, 1, 2, 3, 4, 5, 6].map((i): Spot => [LONG * 0.86 + (i % 2 ? 16 : -16) - i * 6, i * 31.7]);
  const crack = broken ? part(loopOf([...edge, ...edge.map(([x, y]): Spot => [x + 13, y]).reverse()]), INK) : "";
  return `<rect width="${LONG}" height="${HIGH}" rx="28" fill="${wood}"/>${part(cuts, cut)}${crack}`;
}

const stickSheet = () => drawing(LONG, HIGH * STICKS.length, STICKS.map((s, i) => `<g transform="translate(0 ${i * HIGH})">${stick(s, 90 + i)}</g>`).join("\n"));

export const lastTwigArt = (): Record<string, string> => ({
  "cards.svg": cardSheet(),
  "back.svg": drawing(W, H, `${corners(W, H, 30)}<g clip-path="url(#card)">${backCard()}</g>`),
  "names.svg": stickSheet(),
});
