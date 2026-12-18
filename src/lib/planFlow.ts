// Draws one case as a flow, the way a workflow editor would: what started it,
// then the main steps left to right, with the calls hanging below the step
// they serve and their result on the line. Space follows the logic, not time.
import { CLOSE, isCustom, stageState, type StageState } from "./plan";
import type { IconName } from "../components/Icon.svelte";
import type { PlanLane, PlanLink, PlanStep } from "./types";

export type NodeKind = "trigger" | "main" | "call" | "end";
export type NodeState = StageState | "start" | "finished" | "pending";

export interface FlowNode {
  /** "t<ticket>" for the start, "s<step>" for a step, "e<ticket>" for the end. */
  id: string;
  kind: NodeKind;
  step: PlanStep | null;
  state: NodeState;
  label: string;
  /** A short second line: a call's result, a step's note, a summary. */
  note: string | null;
  icon: IconName;
  /** Wide nodes hold their calls, and show their label inside. */
  wide: boolean;
  /** A step whose call is the one you're on: drawn live, though not done yet. */
  active: boolean;
  /** Top-left corner of the tile, in the lane. */
  x: number;
  y: number;
  w: number;
  h: number;
}

export type EdgeTone = "lit" | "dim" | "yes" | "no" | "wait";

export interface FlowEdge {
  from: string;
  to: string;
  /** "spine" runs left to right; "call" drops from a step to one of its calls. */
  kind: "spine" | "call";
  tone: EdgeTone;
  label: string | null;
}

export interface FlowLane {
  nodes: FlowNode[];
  edges: FlowEdge[];
  width: number;
  height: number;
}

// Sizes, in pixels.
export const TILE = 60;
export const WIDE_W = 216;
export const WIDE_H = 72;
export const CALL = 50;
const LABEL_W = 128;
const CALL_SLOT = 118;
const TOP = 40; // room for a step's buttons above its tile
const SPINE_GAP = 60; // between a label's edge and the next
const CALL_ROW = TOP + TILE + 70;
const SPINE_H = TOP + TILE + 62;
const CALL_H = CALL + 66;
const PAD = 24;

const open = (s: PlanStep) => !s.done_at && !s.skipped;

/** "Maria Ortiz" from "Call Maria Ortiz" or "Ask Dana Pruitt to take a shift". */
export function callName(text: string): string {
  return text
    .replace(/^(call|ask|text|try)\s+/i, "")
    .replace(/\s+(to take|about|for|if)\b.*$/i, "")
    .trim();
}

/** How a call went, for the line that leads to it. */
export function callTone(s: PlanStep): { tone: EdgeTone; label: string } {
  if (s.done_at) {
    if (s.note?.toLowerCase().startsWith("said no")) return { tone: "no", label: "No" };
    return { tone: "yes", label: "Yes" };
  }
  const n = s.note?.toLowerCase() ?? "";
  if (n.includes("voicemail")) return { tone: "wait", label: "Voicemail" };
  if (n.includes("no answer")) return { tone: "wait", label: "No answer" };
  if (n.includes("call back")) return { tone: "wait", label: "Calling back" };
  if (s.skipped) return { tone: "wait", label: "Skipped" };
  return { tone: "dim", label: "Not called" };
}

function icon(s: PlanStep): IconName {
  const t = `${s.key} ${s.text}`.toLowerCase();
  if (/wellsky/.test(t)) return "board";
  if (/family|client/.test(t) && /alert|tell|confirm|check|hear|follow/.test(t)) return "user";
  if (/offer|branch/.test(t)) return "branch";
  if (/cover|caregivers?|find/.test(t)) return "search";
  if (/tell|confirm|caregiver/.test(t)) return "message";
  if (/note|write/.test(t)) return "note";
  if (/meet|schedule|hours|time/.test(t)) return "calendar";
  return "plan";
}

function triggerIcon(lane: PlanLane): IconName {
  if (lane.ticket.caused_by != null) return "branch";
  switch (lane.ticket.ticket_type) {
    case "call_off":
      return "phone";
    case "schedule_change":
    case "client_pause":
      return "calendar";
    case "new_client":
      return "user";
    default:
      return "flag";
  }
}

const TRIGGER_LABEL: Record<string, string> = {
  call_off: "Shift opened up",
  schedule_change: "Family asked for a change",
  client_pause: "Family paused care",
  new_client: "New client",
  caregiver_issue: "Caregiver raised it",
  client_issue: "Client raised it",
  other: "Opened",
};

/** Lays out one case. `custom` says which step ids anywhere are added steps. */
export function flowLane(lane: PlanLane, links: PlanLink[], custom: Set<number>): FlowLane {
  const drawn = lane.plan.filter((s) => s.key !== CLOSE);
  const isOffer = (s: PlanStep) =>
    links.some((l) => l.from_step === s.id && l.to_ticket !== lane.ticket.id && custom.has(l.to_step));
  const onLine = drawn.filter((s) => !isCustom(s.key) || isOffer(s));
  const calls = new Map<number, PlanStep[]>();
  for (let i = 0; i < drawn.length; i++) {
    const s = drawn[i];
    if (onLine.includes(s)) continue;
    const parent = drawn.slice(i + 1).find((x) => onLine.includes(x)) ?? onLine[onLine.length - 1];
    if (!parent) continue;
    calls.set(parent.id, [...(calls.get(parent.id) ?? []), s]);
  }

  const state = (s: PlanStep): StageState => stageState(lane.plan, lane.plan.indexOf(s));
  const nodes: FlowNode[] = [];
  const edges: FlowEdge[] = [];
  const t = lane.ticket;
  const finished = drawn.every((s) => !open(s));

  // Each item on the line takes a slot as wide as it or its calls need.
  interface Slot {
    width: number;
    make: (cx: number) => void;
  }
  const slots: Slot[] = [];

  slots.push({
    width: LABEL_W,
    make: (cx) =>
      nodes.push({
        id: `t${t.id}`,
        kind: "trigger",
        step: null,
        state: "start",
        label: t.caused_by != null ? "Caregiver moved away" : (TRIGGER_LABEL[t.ticket_type] ?? "Opened"),
        note: t.caused_by != null ? t.cause_note : null,
        icon: triggerIcon(lane),
        wide: false,
        active: false,
        x: cx - TILE / 2,
        y: TOP,
        w: TILE,
        h: TILE,
      }),
  });

  for (const s of onLine) {
    const kids = calls.get(s.id) ?? [];
    const wide = kids.length > 0;
    const width = Math.max(wide ? WIDE_W : LABEL_W, kids.length * CALL_SLOT);
    slots.push({
      width,
      make: (cx) => {
        let note = s.note;
        if (wide) {
          const yes = kids.filter((k) => callTone(k).tone === "yes").length;
          const no = kids.filter((k) => callTone(k).tone === "no").length;
          const waiting = kids.length - yes - no;
          note = [yes && `${yes} said yes`, no && `${no} said no`, waiting && `${waiting} not settled`]
            .filter(Boolean)
            .join(", ");
        } else if (s.skipped && !note) note = "Skipped";
        nodes.push({
          id: `s${s.id}`,
          kind: "main",
          step: s,
          state: state(s),
          label: s.text,
          note,
          icon: icon(s),
          wide,
          active: kids.some((k) => state(k) === "current"),
          x: cx - (wide ? WIDE_W : TILE) / 2,
          y: wide ? TOP + TILE / 2 - WIDE_H / 2 : TOP,
          w: wide ? WIDE_W : TILE,
          h: wide ? WIDE_H : TILE,
        });
        kids.forEach((k, i) => {
          const kx = cx + (i - (kids.length - 1) / 2) * CALL_SLOT;
          const tone = callTone(k);
          nodes.push({
            id: `s${k.id}`,
            kind: "call",
            step: k,
            state: state(k),
            label: callName(k.text),
            note: k.note ?? (k.skipped ? "Skipped" : null),
            icon: "phone",
            wide: false,
            active: false,
            x: kx - CALL / 2,
            y: CALL_ROW,
            w: CALL,
            h: CALL,
          });
          edges.push({ from: `s${s.id}`, to: `s${k.id}`, kind: "call", tone: tone.tone, label: tone.label });
        });
      },
    });
  }

  slots.push({
    width: LABEL_W,
    make: (cx) =>
      nodes.push({
        id: `e${t.id}`,
        kind: "end",
        step: null,
        state: finished ? "finished" : "pending",
        label: finished ? "All steps done" : "Resolved",
        note: null,
        icon: "check",
        wide: false,
        active: false,
        x: cx - TILE / 2,
        y: TOP,
        w: TILE,
        h: TILE,
      }),
  });

  let x = PAD;
  slots.forEach((slot, i) => {
    if (i > 0) x += SPINE_GAP;
    slot.make(x + slot.width / 2);
    x += slot.width;
  });

  // The main line, start to end.
  const line = nodes.filter((n) => n.kind !== "call");
  for (let i = 1; i < line.length; i++) {
    const a = line[i - 1];
    const s = a.step;
    const passed = a.kind === "trigger" || (s != null && !open(s));
    edges.push({
      from: a.id,
      to: line[i].id,
      kind: "spine",
      tone: passed ? "lit" : "dim",
      label: s?.skipped ? (line[i].state === "current" ? "Skipped ahead" : "Skipped") : null,
    });
  }

  const hasCalls = nodes.some((n) => n.kind === "call");
  return { nodes, edges, width: x + PAD, height: hasCalls ? CALL_ROW + CALL_H : SPINE_H };
}
