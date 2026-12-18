import { describe, expect, it } from "vitest";
import { handoffText } from "./handoff";
import type { EndOfDay, Ticket } from "./types";

const now = new Date(2026, 11, 17, 17, 0).getTime();

const ticket = (over: Partial<Ticket>): Ticket => ({
  id: 1,
  title: "Call-off: Friday 8 AM, Ruth Alder",
  ticket_type: "call_off",
  client_ref: null,
  client_name: "Ruth Alder",
  shift_ref: null,
  shift_start: null,
  status: "blocked",
  waiting_on: "Dana Pruitt",
  follow_up_at: null,
  priority: 0,
  flagged: false,
  opened_at: new Date(now).toISOString(),
  closed_at: null,
  outcome_note: null,
  caused_by: null,
  cause_note: null,
  ...over,
});

describe("handoffText", () => {
  it("lists open and closed tickets", () => {
    const eod: EndOfDay = {
      open: [
        {
          ticket: ticket({}),
          column: "blocked",
          last_event: null,
          next_step: {
            id: 1,
            ticket_id: 1,
            text: "Text Dana Pruitt",
            due_at: null,
            done_at: null,
            made_by: "rule",
          },
        },
      ],
      closed_today: [ticket({ id: 2, title: "Call-off: today 10 AM", status: "resolved", outcome_note: "Covered by Omar" })],
    };
    const text = handoffText(eod, now);
    expect(text).toContain("Still open (1)");
    expect(text).toContain("waiting on Dana Pruitt");
    expect(text).toContain("Next: Text Dana Pruitt");
    expect(text).toContain("- Call-off: today 10 AM: Covered by Omar");
  });
});
