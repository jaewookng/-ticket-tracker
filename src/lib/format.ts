import type {
  CandidateStatus,
  EventKind,
  Outcome,
  Status,
  TicketEvent,
  TicketType,
} from "./types";

export const KIND_LABEL: Record<EventKind, string> = {
  call_out: "Call out",
  call_in: "Call in",
  text_out: "Text out",
  text_in: "Text in",
  voicemail_left: "Voicemail left",
  shift_change: "Shift change",
  email: "Email",
  note: "Note",
};

export const OUTCOME_LABEL: Record<Outcome, string> = {
  reached_yes: "Said yes",
  reached_no: "Said no",
  voicemail: "Voicemail",
  no_answer: "No answer",
  will_call_back: "Will call back",
  wrong_number: "Wrong number",
};

export const STATUS_LABEL: Record<Status, string> = {
  open: "Open",
  working: "Working",
  blocked: "Blocked",
  ready: "Ready",
  resolved: "Resolved",
  cancelled: "Cancelled",
};

export const TYPE_LABEL: Record<TicketType, string> = {
  call_off: "Call-off / open shift",
  new_client: "New client start",
  schedule_change: "Schedule change",
  caregiver_issue: "Caregiver issue",
  client_issue: "Client issue",
  client_pause: "Client pause or cancel",
  other: "Other",
};

export const CANDIDATE_LABEL: Record<CandidateStatus, string> = {
  untried: "Not tried",
  trying: "Trying",
  declined: "Declined",
  accepted: "Accepted",
  no_response: "No response",
};

const MINUTE = 60_000;

function sameDay(a: Date, b: Date): boolean {
  return (
    a.getFullYear() === b.getFullYear() &&
    a.getMonth() === b.getMonth() &&
    a.getDate() === b.getDate()
  );
}

/** "2:15 PM" */
export function fmtTime(iso: string): string {
  return new Date(iso).toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" });
}

/** "Today", "Tomorrow", "Yesterday" or "Thu, Dec 17". */
export function fmtDay(iso: string, now: number): string {
  const d = new Date(iso);
  const today = new Date(now);
  const offset = (n: number) => new Date(today.getFullYear(), today.getMonth(), today.getDate() + n);
  if (sameDay(d, today)) return "Today";
  if (sameDay(d, offset(1))) return "Tomorrow";
  if (sameDay(d, offset(-1))) return "Yesterday";
  return d.toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric" });
}

/** "Today 4:00 PM" or "Thu, Dec 17 8:00 AM". */
export function fmtWhen(iso: string, now: number): string {
  return `${fmtDay(iso, now)} ${fmtTime(iso)}`;
}

/** "in 12 min", "15 min ago", "in 2 h 5 min", "now". */
export function relative(iso: string, now: number): string {
  const diff = new Date(iso).getTime() - now;
  const mins = Math.round(Math.abs(diff) / MINUTE);
  if (mins < 1) return "now";
  let text: string;
  if (mins < 60) text = `${mins} min`;
  else if (mins < 48 * 60) {
    const h = Math.floor(mins / 60);
    const m = mins % 60;
    text = m ? `${h} h ${m} min` : `${h} h`;
  } else text = `${Math.round(mins / (24 * 60))} days`;
  return diff > 0 ? `in ${text}` : `${text} ago`;
}

/** One line about an event: "Voicemail to Dana Pruitt" */
export function eventSummary(e: Pick<TicketEvent, "kind" | "outcome" | "contact_name">): string {
  const who = e.contact_name ?? "";
  const to = who ? ` to ${who}` : "";
  const from = who ? ` from ${who}` : "";
  const with_ = who ? ` with ${who}` : "";
  if (e.outcome === "voicemail" || e.kind === "voicemail_left") return `Voicemail${to}`;
  switch (e.outcome) {
    case "no_answer":
      return `No answer${from}`;
    case "reached_yes":
      return who ? `${who} said yes` : "Said yes";
    case "reached_no":
      return who ? `${who} said no` : "Said no";
    case "will_call_back":
      return who ? `${who} will call back` : "Will call back";
    case "wrong_number":
      return `Wrong number${who ? ` for ${who}` : ""}`;
    default:
      break;
  }
  switch (e.kind) {
    case "call_out":
      return `Called${who ? ` ${who}` : ""}`;
    case "call_in":
      return `Call${from}`;
    case "text_out":
      return `Texted${who ? ` ${who}` : ""}`;
    case "text_in":
      return `Text${from}`;
    case "shift_change":
      return `Shift change${with_}`;
    case "email":
      return `Email${with_}`;
    default:
      return "Note";
  }
}

/** Turns a datetime-local input value into an ISO string, or null. */
export function fromLocalInput(value: string): string | null {
  if (!value) return null;
  const d = new Date(value);
  return Number.isNaN(d.getTime()) ? null : d.toISOString();
}

/** Turns an ISO string into a datetime-local input value. */
export function toLocalInput(iso: string | null): string {
  if (!iso) return "";
  const d = new Date(iso);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** "today 3 PM", "tomorrow 8:30 AM" or "Mon 9 AM", for new ticket titles. */
export function shiftLabel(iso: string, now: number): string {
  const d = new Date(iso);
  const today = new Date(now);
  const tomorrow = new Date(today.getFullYear(), today.getMonth(), today.getDate() + 1);
  const day = sameDay(d, today)
    ? "today"
    : sameDay(d, tomorrow)
      ? "tomorrow"
      : d.toLocaleDateString("en-US", { weekday: "short" });
  const time = d.toLocaleTimeString("en-US", {
    hour: "numeric",
    minute: d.getMinutes() ? "2-digit" : undefined,
  });
  return `${day} ${time}`;
}
