import { describe, expect, it } from "vitest";
import { eventSummary, fmtDay, fromLocalInput, relative, toLocalInput } from "./format";

const now = new Date(2026, 11, 17, 14, 40).getTime();

describe("relative", () => {
  it("reads naturally", () => {
    expect(relative(new Date(now + 12 * 60_000).toISOString(), now)).toBe("in 12 min");
    expect(relative(new Date(now - 15 * 60_000).toISOString(), now)).toBe("15 min ago");
    expect(relative(new Date(now + 125 * 60_000).toISOString(), now)).toBe("in 2 h 5 min");
    expect(relative(new Date(now + 20_000).toISOString(), now)).toBe("now");
  });
});

describe("fmtDay", () => {
  it("names nearby days", () => {
    expect(fmtDay(new Date(2026, 11, 17, 8).toISOString(), now)).toBe("Today");
    expect(fmtDay(new Date(2026, 11, 18, 8).toISOString(), now)).toBe("Tomorrow");
    expect(fmtDay(new Date(2026, 11, 16, 8).toISOString(), now)).toBe("Yesterday");
  });
});

describe("eventSummary", () => {
  it("leads with the outcome", () => {
    expect(eventSummary({ kind: "call_out", outcome: "voicemail", contact_name: "Dana Pruitt" })).toBe(
      "Voicemail to Dana Pruitt",
    );
    expect(eventSummary({ kind: "text_out", outcome: null, contact_name: "Omar" })).toBe("Texted Omar");
    expect(eventSummary({ kind: "note", outcome: null, contact_name: null })).toBe("Note");
  });
});

describe("local inputs", () => {
  it("round-trip", () => {
    const iso = new Date(2026, 11, 17, 9, 5).toISOString();
    expect(fromLocalInput(toLocalInput(iso))).toBe(iso);
    expect(fromLocalInput("")).toBeNull();
  });
});
