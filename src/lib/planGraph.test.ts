import { describe, expect, it } from "vitest";
import { columns, crossings, layout } from "./planGraph";
import type { PlanLane, PlanLink, PlanStep, Ticket } from "./types";

let nextId = 1;
const lane = (ticketId: number, client: string, keys: string[]): PlanLane => ({
  ticket: { id: ticketId, client_name: client, title: client } as Ticket,
  column: "ready",
  plan: keys.map(
    (key, i): PlanStep => ({
      id: nextId++,
      ticket_id: ticketId,
      position: i,
      key,
      text: key,
      done_at: key.endsWith("!") ? "2026-12-17T20:00:00Z" : null,
      skipped: false,
      note: null,
    }),
  ),
  actions: [],
  last_event: null,
});

const link = (from: PlanLane, i: number, to: PlanLane, j: number): PlanLink => ({
  from_step: from.plan[i].id,
  to_step: to.plan[j].id,
  from_ticket: from.ticket.id,
  to_ticket: to.ticket.id,
  from_client: from.ticket.client_name,
  to_client: to.ticket.client_name,
  from_text: from.plan[i].text,
  to_text: to.plan[j].text,
});

describe("plan graph", () => {
  it("lines up a linked step after the step that leads to it", () => {
    const a = lane(1, "Carol", ["a0!", "a1!", "a2", "close"]);
    const b = lane(2, "Nora", ["b0!", "b1!", "b2!", "b3", "close"]);
    const col = columns([a, b], [link(b, 2, a, 2)]);
    expect(col.get(a.plan[2].id)).toBe(3);
    expect(col.has(a.plan[3].id)).toBe(false);
    expect(col.get(b.plan[3].id)).toBe(3);
  });

  it("keeps going when links make a loop", () => {
    const a = lane(1, "A", ["a0", "a1"]);
    const b = lane(2, "B", ["b0", "b1"]);
    const col = columns([a, b], [link(a, 1, b, 0), link(b, 1, a, 0)]);
    expect(col.size).toBe(4);
  });

  it("counts arrows that cross", () => {
    // Row 0 to row 1 and row 1 to row 0 over the same gap cross once.
    const edges = [
      { a: 0, b: 1, x1: 1, x2: 2 },
      { a: 1, b: 0, x1: 1, x2: 2 },
    ];
    expect(crossings([0, 1], edges)).toBe(1);
    expect(crossings([0, 1], [edges[0], { a: 1, b: 0, x1: 3, x2: 4 }])).toBe(0);
  });

  it("puts linked rows together and leaves the rest by urgency", () => {
    const carol = lane(1, "Carol", ["c0!", "c1!", "c2!", "c3", "close"]);
    const mae = lane(2, "Mae", ["m0", "close"]);
    const walter = lane(3, "Walter", ["w0!", "w1!", "w2", "close"]);
    const ann = lane(4, "Ann", ["a0", "close"]);
    const ruth = lane(5, "Ruth", ["r0", "r1", "close"]);
    const out = layout(
      [carol, mae, walter, ann, ruth],
      [link(carol, 1, ann, 0), link(walter, 1, carol, 2), link(walter, 1, ruth, 0)],
    );
    const names = out.lanes.map((l) => l.lane.ticket.client_name);
    // Mae has no links, so she comes after the group that Carol leads.
    expect(names[4]).toBe("Mae");
    const at = (n: string) => names.indexOf(n);
    expect(Math.abs(at("Carol") - at("Ann"))).toBe(1);
    expect(Math.abs(at("Carol") - at("Walter"))).toBe(1);
    expect(Math.abs(at("Walter") - at("Ruth"))).toBe(1);
    expect(out.links).toHaveLength(3);
    expect(out.cols).toBeGreaterThanOrEqual(4);
  });

  it("adds an end box once every drawn step is finished", () => {
    const done = lane(1, "Lou", ["a!", "b!", "close"]);
    const out = layout([done], []);
    expect(out.lanes[0].endCol).toBe(2);
    expect(layout([lane(2, "Joan", ["a", "close"])], []).lanes[0].endCol).toBeNull();
  });
});
