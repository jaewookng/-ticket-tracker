// Lays out the plans view as a graph: one row per open case, each step a box
// in a column, and arrows between rows where a caregiver moves from one case
// to another. Rows that are linked sit together, ordered so the arrows cross
// as little as possible; cases on their own keep their place by urgency.
import { CLOSE } from "./plan";
import type { PlanLane, PlanLink, PlanStep } from "./types";

export interface PlacedStep {
  step: PlanStep;
  /** Column, counted from 0, so linked steps line up left to right. */
  col: number;
}

export interface PlacedLane {
  lane: PlanLane;
  /** The steps drawn, without "Close the ticket", which resolving does. */
  steps: PlacedStep[];
  /** Column of the end box shown once every drawn step is finished, or null. */
  endCol: number | null;
}

export interface PlanLayout {
  lanes: PlacedLane[];
  /** Links whose two ends are both drawn. */
  links: PlanLink[];
  /** How many step columns the widest row needs. */
  cols: number;
}

const open = (s: PlanStep) => !s.done_at && !s.skipped;

/** The steps a row draws: all but the closing stage. */
export const drawn = (plan: PlanStep[]) => plan.filter((s) => s.key !== CLOSE);

/** Columns for every drawn step: one after the step before it in its row,
 * and after any step in another row that has an arrow into it. */
export function columns(lanes: PlanLane[], links: PlanLink[]): Map<number, number> {
  const col = new Map<number, number>();
  const rows = lanes.map((l) => drawn(l.plan));
  rows.forEach((r) => r.forEach((s, i) => col.set(s.id, i)));
  const into = new Map<number, number[]>();
  for (const l of links) {
    if (!col.has(l.from_step) || !col.has(l.to_step)) continue;
    into.set(l.to_step, [...(into.get(l.to_step) ?? []), l.from_step]);
  }
  // Longest path; a loop of links can't push forever.
  const limit = col.size + 1;
  for (let round = 0; round < limit; round++) {
    let changed = false;
    for (const r of rows) {
      r.forEach((s, i) => {
        let c = col.get(s.id)!;
        if (i > 0) c = Math.max(c, col.get(r[i - 1].id)! + 1);
        for (const from of into.get(s.id) ?? []) c = Math.max(c, col.get(from)! + 1);
        if (c !== col.get(s.id)) {
          col.set(s.id, c);
          changed = true;
        }
      });
    }
    if (!changed) break;
  }
  return col;
}

interface Edge {
  a: number;
  b: number;
  x1: number;
  x2: number;
}

/** Arrows that cross, for rows in this order. Each arrow runs from the right
 * of its first box to the left of its second. */
export function crossings(order: number[], edges: Edge[]): number {
  const row = new Map(order.map((lane, i) => [lane, i]));
  let n = 0;
  for (let i = 0; i < edges.length; i++)
    for (let j = i + 1; j < edges.length; j++) {
      const p = edges[i];
      const q = edges[j];
      const lo = Math.max(p.x1, q.x1);
      const hi = Math.min(p.x2, q.x2);
      if (hi <= lo) continue;
      const y = (e: Edge, x: number) => {
        const ya = row.get(e.a)!;
        const yb = row.get(e.b)!;
        return e.x2 === e.x1 ? ya : ya + ((yb - ya) * (x - e.x1)) / (e.x2 - e.x1);
      };
      const start = y(p, lo) - y(q, lo);
      const end = y(p, hi) - y(q, hi);
      if (start * end < 0) n++;
    }
  return n;
}

function cost(order: number[], edges: Edge[]): number {
  const row = new Map(order.map((lane, i) => [lane, i]));
  const span = edges.reduce((sum, e) => sum + Math.abs(row.get(e.a)! - row.get(e.b)!), 0);
  // A crossing confuses more than a long arrow.
  return crossings(order, edges) * 3 + span;
}

function* permutations(items: number[]): Generator<number[]> {
  if (items.length <= 1) {
    yield items;
    return;
  }
  for (let i = 0; i < items.length; i++) {
    const rest = [...items.slice(0, i), ...items.slice(i + 1)];
    for (const p of permutations(rest)) yield [items[i], ...p];
  }
}

/** Orders one group of linked rows. `members` are row numbers by urgency. */
function arrange(members: number[], edges: Edge[]): number[] {
  if (members.length <= 2) return members;
  let best = members;
  let bestCost = cost(members, edges);
  if (members.length <= 7) {
    // Small groups: try every order; ties keep the most urgent row first.
    for (const p of permutations(members)) {
      const c = cost(p, edges);
      if (c < bestCost) {
        best = p;
        bestCost = c;
      }
    }
    return best;
  }
  // Big groups: move each row toward the rows it links to, a few times over.
  let order = members;
  for (let round = 0; round < 8; round++) {
    const at = new Map(order.map((lane, i) => [lane, i]));
    const pull = (lane: number) => {
      const near = edges.flatMap((e) => (e.a === lane ? [e.b] : e.b === lane ? [e.a] : []));
      return near.length ? near.reduce((s, x) => s + at.get(x)!, 0) / near.length : at.get(lane)!;
    };
    order = [...order].sort((x, y) => pull(x) - pull(y) || at.get(x)! - at.get(y)!);
    const c = cost(order, edges);
    if (c < bestCost) {
      best = order;
      bestCost = c;
    }
  }
  return best;
}

/** Lays out the open cases, given most urgent first. */
export function layout(lanes: PlanLane[], links: PlanLink[]): PlanLayout {
  const col = columns(lanes, links);
  const index = new Map(lanes.map((l, i) => [l.ticket.id, i]));
  const shown = links.filter((l) => col.has(l.from_step) && col.has(l.to_step) && l.from_ticket !== l.to_ticket);
  const edges: Edge[] = shown
    .filter((l) => index.has(l.from_ticket) && index.has(l.to_ticket))
    .map((l) => ({
      a: index.get(l.from_ticket)!,
      b: index.get(l.to_ticket)!,
      x1: col.get(l.from_step)! + 0.8,
      x2: col.get(l.to_step)!,
    }));

  // Group linked rows together.
  const group = lanes.map((_, i) => i);
  const find = (i: number): number => (group[i] === i ? i : (group[i] = find(group[i])));
  for (const e of edges) group[find(e.a)] = find(e.b);
  const groups = new Map<number, number[]>();
  lanes.forEach((_, i) => groups.set(find(i), [...(groups.get(find(i)) ?? []), i]));

  // Each group takes the place of its most urgent row.
  const order = [...groups.values()]
    .sort((x, y) => x[0] - y[0])
    .flatMap((members) => arrange(members, edges.filter((e) => members.includes(e.a))));

  let cols = 0;
  const placed = order.map((i): PlacedLane => {
    const lane = lanes[i];
    const steps = drawn(lane.plan).map((step) => ({ step, col: col.get(step.id)! }));
    const last = steps.length ? steps[steps.length - 1].col : -1;
    const endCol = steps.every((s) => !open(s.step)) ? last + 1 : null;
    cols = Math.max(cols, (endCol ?? last) + 1);
    return { lane, steps, endCol };
  });
  return { lanes: placed, links: shown, cols };
}
