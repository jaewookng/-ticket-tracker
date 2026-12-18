// Where each stage of a ticket's plan stands. The rules for what finishes a
// stage live in the Rust back end (src-tauri/src/plan.rs); the few here are
// only for the browser preview and for drawing.
import type { NewEvent, PlanStep, TicketType } from "./types";

export type StageState = "done" | "skipped" | "current" | "later";

export const COVER = "cover";
export const CLOSE = "close";

const open = (s: PlanStep) => !s.done_at && !s.skipped;

/** Index of the first stage that isn't done or skipped, or -1 when all are. */
export function currentIndex(plan: PlanStep[]): number {
  return plan.findIndex(open);
}

/** How a stage should look: done, skipped, the one you're on, or still to come. */
export function stageState(plan: PlanStep[], i: number): StageState {
  const s = plan[i];
  if (s.done_at) return "done";
  if (s.skipped) return "skipped";
  return i === currentIndex(plan) ? "current" : "later";
}

/** How many stages are finished, counting skipped ones. */
export function progress(plan: PlanStep[]): { done: number; total: number } {
  return { done: plan.filter((s) => !open(s)).length, total: plan.length };
}

/** Keys of steps you add yourself: "x" and a number (mirrors plan.rs). */
export const CUSTOM = "x";

export const isCustom = (key: string) => /^x\d+$/.test(key);

/** Whether a step's words name this person, ignoring case. */
export function names(text: string, person: string): boolean {
  const p = person.trim().toLowerCase();
  return p !== "" && text.toLowerCase().includes(p);
}

/** The stage a next step of the same meaning finishes (mirrors plan.rs). */
export function keyForStep(text: string): string | null {
  switch (text.trim().toLowerCase()) {
    case "update the shift in wellsky":
    case "update the shifts in wellsky":
    case "add the schedule in wellsky":
      return "wellsky";
    case "notify the client":
    case "confirm with the client":
    case "tell the client who's coming":
    case "alert the family":
      return "tell_client";
    case "notify the caregiver":
    case "confirm the time with the caregiver":
    case "tell the caregiver":
      return "tell_caregiver";
    case "close the ticket":
      return CLOSE;
    default:
      return null;
  }
}

type LogLike = Pick<NewEvent, "kind" | "outcome" | "contact_name" | "note">;

/** Stages a log entry finishes, with a short note on why (mirrors plan.rs). */
export function finishedBy(kind: TicketType, e: LogLike): [string, string][] {
  const who = e.contact_name?.trim() || null;
  if (e.outcome === "reached_yes" && kind === "call_off")
    return [[COVER, who ? `${who} said yes` : "Someone said yes"]];
  if (e.kind === "shift_change") {
    const out: [string, string][] = [["new_time", "Shift changed"]];
    if (kind === "call_off") out.push([COVER, who ? `${who} is covering` : "Shift changed"]);
    return out;
  }
  return [];
}

/** What a call does to the step you added that names the person called:
 * whether it's finished, and the note (mirrors plan.rs). */
export function callResult(e: LogLike): [boolean, string] | null {
  if (!e.contact_name?.trim() || !e.outcome) return null;
  const said = e.note?.trim() || null;
  switch (e.outcome) {
    case "reached_yes":
      return [true, said ?? "Said yes"];
    case "reached_no":
      return [true, said ? `Said no: ${said}` : "Said no"];
    case "voicemail":
      return [false, "Left a voicemail"];
    case "no_answer":
      return [false, "No answer"];
    case "will_call_back":
      return [false, "Will call back"];
    case "wrong_number":
      return [false, "Wrong number"];
  }
}
