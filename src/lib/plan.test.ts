import { describe, expect, it } from "vitest";
import { callResult, currentIndex, finishedBy, isCustom, keyForStep, names, progress, stageState } from "./plan";
import type { PlanStep } from "./types";

const step = (i: number, key: string, done = false, skipped = false): PlanStep => ({
  id: i + 1,
  ticket_id: 1,
  position: i,
  key,
  text: key,
  done_at: done ? "2026-12-17T20:00:00Z" : null,
  skipped,
  note: null,
});

describe("plan stages", () => {
  const plan = [step(0, "cover", true), step(1, "wellsky", false, true), step(2, "tell_client"), step(3, "close")];

  it("finds the first open stage", () => {
    expect(currentIndex(plan)).toBe(2);
    expect(currentIndex([step(0, "close", true)])).toBe(-1);
  });

  it("fades only what comes after the current stage", () => {
    expect(plan.map((_, i) => stageState(plan, i))).toEqual(["done", "skipped", "current", "later"]);
  });

  it("counts skipped stages as finished", () => {
    expect(progress(plan)).toEqual({ done: 2, total: 4 });
  });

  it("matches rule steps to stages and log entries to the cover", () => {
    expect(keyForStep(" Notify the client ")).toBe("tell_client");
    expect(keyForStep("Alert the family")).toBe("tell_client");
    expect(keyForStep("Call Dana back")).toBeNull();
    const yes = { kind: "call_out" as const, outcome: "reached_yes" as const, contact_name: "Rosa Delgado", note: null };
    expect(finishedBy("call_off", yes)).toEqual([["cover", "Rosa Delgado said yes"]]);
    // One yes doesn't fill a case with many shifts.
    expect(finishedBy("schedule_change", yes)).toEqual([]);
    expect(finishedBy("call_off", { ...yes, outcome: "voicemail" })).toEqual([]);
  });

  it("settles the call you added for the person on the line", () => {
    const yes = { kind: "call_out" as const, outcome: "reached_yes" as const, contact_name: "Maria Ortiz", note: "Dec 25" };
    expect(callResult(yes)).toEqual([true, "Dec 25"]);
    expect(callResult({ ...yes, outcome: "voicemail" })).toEqual([false, "Left a voicemail"]);
    expect(callResult({ ...yes, contact_name: " " })).toBeNull();
    expect(names("Call Maria Ortiz", "maria ortiz ")).toBe(true);
    expect(isCustom("x3")).toBe(true);
    expect(isCustom("cover")).toBe(false);
  });
});
