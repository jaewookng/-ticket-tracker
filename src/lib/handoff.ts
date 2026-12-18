import { eventSummary, fmtTime, fmtWhen, STATUS_LABEL } from "./format";
import type { EndOfDay } from "./types";

/** Plain-text handoff note for after-hours or tomorrow. */
export function handoffText(eod: EndOfDay, now: number): string {
  const lines: string[] = [];
  const day = new Date(now).toLocaleDateString("en-US", {
    weekday: "long",
    month: "long",
    day: "numeric",
  });
  lines.push(`Handoff, ${day}`);
  lines.push("");
  lines.push(`Still open (${eod.open.length})`);
  for (const card of eod.open) {
    const t = card.ticket;
    const parts = [STATUS_LABEL[t.status]];
    if (t.shift_start) parts.push(`shift ${fmtWhen(t.shift_start, now)}`);
    if (t.waiting_on) parts.push(`waiting on ${t.waiting_on}`);
    if (t.follow_up_at) parts.push(`follow up ${fmtWhen(t.follow_up_at, now)}`);
    lines.push(`- ${t.title} (${parts.join(", ")})`);
    if (card.last_event) {
      lines.push(`  Last: ${eventSummary(card.last_event)}, ${fmtTime(card.last_event.at)}`);
    }
    if (card.next_step) lines.push(`  Next: ${card.next_step.text}`);
  }
  if (eod.closed_today.length) {
    lines.push("");
    lines.push(`Closed today (${eod.closed_today.length})`);
    for (const t of eod.closed_today) {
      lines.push(`- ${t.title}${t.outcome_note ? `: ${t.outcome_note}` : ""}`);
    }
  }
  return lines.join("\n");
}
