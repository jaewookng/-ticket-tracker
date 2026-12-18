<script lang="ts">
  import type { Api } from "../lib/api";
  import { errorText } from "../lib/api";
  import { fmtWhen, relative } from "../lib/format";
  import { isCustom } from "../lib/plan";
  import { layout, type PlacedLane } from "../lib/planGraph";
  import { flowLane, type FlowEdge, type FlowLane } from "../lib/planFlow";
  import type { PlanBoard, PlanLane, PlanLink, PlanMark, PlanStep, Ticket } from "../lib/types";
  import Icon from "./Icon.svelte";

  let {
    api,
    now,
    query,
    selectedId,
    version,
    onopen,
    onchange,
  }: {
    api: Api;
    now: number;
    query: string;
    selectedId: number | null;
    /** Bumped when tickets change, so the view reloads. */
    version: number;
    onopen: (id: number) => void;
    /** Called after a step changes, so the rest of the app can reload. */
    onchange: () => void;
  } = $props();

  let board = $state<PlanBoard>({ lanes: [], links: [] });
  let loaded = $state(false);
  let error = $state("");
  let busy = $state<number | null>(null);

  $effect(() => {
    void version;
    api
      .getPlans()
      .then((b) => {
        board = b;
        loaded = true;
        error = "";
      })
      .catch((e) => (error = errorText(e)));
  });

  const terms = $derived(query.toLowerCase().split(/\s+/).filter(Boolean));
  const shown = $derived(
    board.lanes.filter((l) => {
      if (!terms.length) return true;
      const t = l.ticket;
      const hay = [t.title, t.client_name, t.waiting_on, ...l.plan.map((s) => s.text), ...l.actions.map((a) => a.text)]
        .filter(Boolean)
        .join(" ")
        .toLowerCase();
      return terms.every((w) => hay.includes(w));
    }),
  );
  const graph = $derived(layout(shown, board.links));
  /** Tickets that an arrow runs into or out of. */
  const linked = $derived(new Set(graph.links.flatMap((l) => [l.from_ticket, l.to_ticket])));
  /** "Call-off: Friday 8 AM" from "Call-off: Friday 8 AM, Ruth Alder". */
  function what(t: Ticket): string {
    const c = t.client_name;
    if (c && t.title.endsWith(`, ${c}`)) return t.title.slice(0, -(c.length + 2));
    return t.title;
  }

  function stateChip(l: PlanLane): { text: string; tone: string } {
    const t = l.ticket;
    if (l.column === "overdue" && t.follow_up_at)
      return { text: `Follow-up was due ${relative(t.follow_up_at, now)}`, tone: "red" };
    if (t.flagged) return { text: "Call list ran out", tone: "red" };
    if (l.column === "blocked")
      return { text: t.waiting_on ? `Waiting on ${t.waiting_on}` : "Waiting", tone: "amber" };
    if (l.column === "ready") return { text: "Your move", tone: "teal" };
    return { text: "In progress", tone: "" };
  }

  async function mark(step: PlanStep, m: PlanMark) {
    busy = step.id;
    try {
      await api.setPlanStep(step.id, m);
      onchange();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = null;
    }
  }

  const HEAD = 204;

  // Zoom, like a workflow canvas. "Fit" makes the widest case fit the window.
  let zoom = $state(1);
  let scroller = $state<HTMLElement>();
  const ZOOMS = [0.5, 0.6, 0.7, 0.8, 0.9, 1, 1.15, 1.3];
  function step(dir: 1 | -1) {
    const i = ZOOMS.findIndex((z) => z >= zoom - 0.001);
    zoom = ZOOMS[Math.max(0, Math.min(ZOOMS.length - 1, (i < 0 ? ZOOMS.length - 1 : i) + dir))];
  }
  function fit() {
    const w = (scroller?.clientWidth ?? boardW) - 40;
    zoom = Math.max(0.5, Math.min(1, Math.floor((w / boardW) * 100) / 100));
  }
  const ROW_GAP = 12;
  const GROUP_GAP = 26;
  const LINK_GAP = 90;

  /** Every step you added, in any case: a link into one of these is a call. */
  const custom = $derived(new Set(board.lanes.flatMap((l) => l.plan.filter((x) => isCustom(x.key)).map((x) => x.id))));

  /** A link into the first step of a case that a move opened starts that case. */
  function target(l: PlanLink): string {
    const lane = board.lanes.find((x) => x.ticket.id === l.to_ticket);
    const first = lane?.plan.find((x) => x.key !== "close");
    if (lane?.ticket.caused_by != null && first?.id === l.to_step) return `t${l.to_ticket}`;
    return `s${l.to_step}`;
  }

  interface Row {
    pl: PlacedLane;
    flow: FlowLane;
    /** How far right this case starts, so it begins after the step that led to it. */
    offset: number;
    top: number;
    height: number;
  }
  const rows = $derived.by((): Row[] => {
    const flows = graph.lanes.map((pl) => flowLane(pl.lane, graph.links, custom));
    const at = new Map(graph.lanes.map((pl, i) => [pl.lane.ticket.id, i]));
    const node = (i: number, id: string) => flows[i].nodes.find((n) => n.id === id);
    // A case that a step elsewhere feeds into starts to the right of that step.
    const offset = flows.map(() => 0);
    for (let round = 0; round < flows.length; round++) {
      let moved = false;
      for (const l of graph.links) {
        const a = at.get(l.from_ticket);
        const b = at.get(l.to_ticket);
        if (a === undefined || b === undefined || a === b) continue;
        const src = node(a, `s${l.from_step}`);
        const dst = node(b, target(l));
        if (!src || !dst) continue;
        const want = Math.min(1600, offset[a] + src.x + src.w + LINK_GAP - dst.x);
        if (want > offset[b]) {
          offset[b] = want;
          moved = true;
        }
      }
      if (!moved) break;
    }
    let top = 0;
    return graph.lanes.map((pl, i) => {
      const prev = graph.lanes[i - 1];
      if (prev) top += linked.has(prev.lane.ticket.id) !== linked.has(pl.lane.ticket.id) ? GROUP_GAP : ROW_GAP;
      const row = { pl, flow: flows[i], offset: offset[i], top, height: Math.max(flows[i].height, 150) };
      top += row.height;
      return row;
    });
  });
  const boardW = $derived(HEAD + Math.max(600, ...rows.map((r) => r.offset + r.flow.width)));
  const boardH = $derived(rows.length ? rows[rows.length - 1].top + rows[rows.length - 1].height : 0);

  /** Where each node sits on the whole board. */
  const where = $derived.by(() => {
    const m = new Map<string, { x: number; y: number; w: number; h: number }>();
    for (const r of rows)
      for (const n of r.flow.nodes) m.set(n.id, { x: HEAD + r.offset + n.x, y: r.top + n.y, w: n.w, h: n.h });
    return m;
  });

  const crossLinks = $derived(
    graph.links.flatMap((l) => {
      const a = where.get(`s${l.from_step}`);
      const b = where.get(target(l));
      if (!a || !b) return [];
      const x1 = a.x + a.w;
      const y1 = a.y + a.h / 2;
      const x2 = b.x;
      const y2 = b.y + b.h / 2;
      const c = Math.max(70, Math.abs(x2 - x1) / 2);
      const src = board.lanes.find((x) => x.ticket.id === l.from_ticket)?.plan.find((x) => x.id === l.from_step);
      return [
        {
          key: `${l.from_step}-${l.to_step}`,
          d: `M${x1} ${y1}C${x1 + c} ${y1} ${x2 - c} ${y2} ${x2 - 4} ${y2}`,
          lit: !!src?.done_at,
          title: `${l.from_client ?? "Another case"}: ${l.from_text} → ${l.to_client ?? "another case"}: ${l.to_text}`,
        },
      ];
    }),
  );

  /** Path and label spot for a line inside one case. */
  function edgePath(flow: FlowLane, e: FlowEdge) {
    const a = flow.nodes.find((n) => n.id === e.from)!;
    const b = flow.nodes.find((n) => n.id === e.to)!;
    if (e.kind === "spine") {
      const y = a.y + a.h / 2;
      const x1 = a.x + a.w;
      const x2 = b.x;
      return { d: `M${x1} ${y}H${x2 - 4}`, lx: (x1 + x2) / 2, ly: y - 14, sx: x1, sy: y };
    }
    const kids = flow.edges.filter((x) => x.from === e.from && x.kind === "call");
    const i = kids.indexOf(e);
    const x1 = a.x + ((i + 1) * a.w) / (kids.length + 1);
    const y1 = a.y + a.h;
    const x2 = b.x + b.w / 2;
    const y2 = b.y;
    const m = (y1 + y2) / 2;
    return { d: `M${x1} ${y1}C${x1} ${m} ${x2} ${m} ${x2} ${y2 - 3}`, lx: x2, ly: y2 - 22, sx: x1, sy: y1 };
  }
</script>
<section class="plans" aria-label="Plans" bind:this={scroller}>
  <header class="intro">
    <div>
      <h2>Plans</h2>
      <p class="muted">
        Each case as a flow: main steps left to right, calls under the step they serve with how they went, and orange
        lines where a caregiver moves between cases.
      </p>
    </div>
    <div class="side">
    <div class="zoom" role="group" aria-label="Zoom">
      <button class="btn small" onclick={() => step(-1)} aria-label="Zoom out">−</button>
      <span class="pct">{Math.round(zoom * 100)}%</span>
      <button class="btn small" onclick={() => step(1)} aria-label="Zoom in">+</button>
      <button class="btn small" onclick={fit}>Fit</button>
    </div>
    <div class="key" aria-hidden="true">
      <span><i class="swatch done"></i> Done</span>
      <span><i class="swatch current"></i> You're here</span>
      <span class="skipfade"><i class="swatch skipped"></i> Skipped</span>
      <span class="faded"><i class="swatch later"></i> Later</span>
      <span><i class="swatch link"></i> Caregiver moves</span>
    </div>
    </div>
  </header>

  {#if error}
    <p class="problem" role="alert">{error}</p>
  {/if}

  {#if loaded && !shown.length}
    <p class="empty">{query ? "No open tickets match your search." : "No open tickets. Nice."}</p>
  {/if}

  <div class="board" style="width: {boardW}px; height: {boardH}px; zoom: {zoom};">
    {#each rows as { pl, flow, offset, top, height } (pl.lane.ticket.id)}
      {@const l = pl.lane}
      {@const t = l.ticket}
      {@const chip = stateChip(l)}
      <div
        class="row"
        class:selected={selectedId === t.id}
        class:overdue={l.column === "overdue"}
        style="top: {top}px; height: {height}px;"
      >
        <button class="head" onclick={() => onopen(t.id)} title="Open the ticket">
          <span class="client">{t.client_name ?? t.title}</span>
          {#if t.client_name}<span class="what">{what(t)}</span>{/if}
          <span class="facts">
            <span class="chip {chip.tone}">{chip.text}</span>
            {#if t.caused_by}
              <span class="chip orange" title={t.cause_note ?? ""}><Icon name="branch" size={12} /> Cascade</span>
            {/if}
          </span>
          {#if t.shift_start}
            <span class="shift"><Icon name="calendar" size={13} /> {fmtWhen(t.shift_start, now)}</span>
          {/if}
        </button>

        <div class="canvas" style="width: {flow.width}px; margin-left: {offset}px;">
          <svg class="lines" width={flow.width} height={height} aria-hidden="true">
            {#each flow.edges as e (e.from + e.to)}
              {@const p = edgePath(flow, e)}
              <path d={p.d} class="edge {e.kind} {e.tone}" marker-end="url(#tip-{e.tone})" />
              <circle cx={p.sx} cy={p.sy} r="3.2" class="port {e.tone}" />
            {/each}
          </svg>
          {#each flow.edges as e (e.from + e.to)}
            {#if e.label}
              {@const p = edgePath(flow, e)}
              <span class="pill {e.tone}" style="left: {p.lx}px; top: {p.ly}px;">{e.label}</span>
            {/if}
          {/each}

          {#each flow.nodes as n (n.id)}
            {@const s = n.step}
            <div
              class="node {n.kind} {n.state}"
              class:wide={n.wide}
              class:active={n.active}
              data-node={n.id}
              style="left: {n.x}px; top: {n.y}px; width: {n.w}px; height: {n.h}px;"
            >
              {#if n.kind === "trigger"}
                <button class="tile" onclick={() => onopen(t.id)} title="Open the ticket" aria-label={n.label}>
                  <Icon name={n.icon} size={22} />
                </button>
              {:else if n.kind === "end"}
                <div class="tile"><Icon name={n.state === "finished" ? "check" : "flag"} size={20} /></div>
              {:else if n.wide}
                <div class="tile">
                  <span class="wicon"><Icon name={n.icon} size={20} /></span>
                  <span class="wtext">
                    <span class="label">{n.label}</span>
                    {#if n.note}<span class="note">{n.note}</span>{/if}
                  </span>
                </div>
              {:else}
                <div class="tile"><Icon name={n.icon} size={n.kind === "call" ? 17 : 21} /></div>
              {/if}

              {#if s && n.state === "done"}
                <span class="badge done"><Icon name="check" size={10} /></span>
              {:else if s && n.state === "later"}
                <span class="badge later"><Icon name="lock" size={9} /></span>
              {/if}

              {#if !n.wide}
                <span class="under" class:small={n.kind === "call"}>
                  <span class="label">{n.label}</span>
                  {#if n.note}<span class="note">{n.note}</span>{/if}
                </span>
              {/if}

              {#if s}
                <span class="tools" class:shown={n.state === "current"}>
                  {#if n.state === "current"}
                    <button class="btn small primary" disabled={busy === s.id} onclick={() => mark(s, "done")}>
                      <Icon name="check" size={13} /> Done
                    </button>
                    <button class="btn small" disabled={busy === s.id} onclick={() => mark(s, "skipped")}>Skip</button>
                  {:else if n.state === "later"}
                    <button class="btn small" disabled={busy === s.id} onclick={() => mark(s, "jump")}>Jump here</button>
                  {:else}
                    <button class="btn small" disabled={busy === s.id} onclick={() => mark(s, "open")}>
                      {n.state === "done" ? "Undo" : "Put back"}
                    </button>
                  {/if}
                </span>
              {:else if n.kind === "end" && n.state === "finished"}
                <span class="tools shown">
                  <button class="btn small primary" onclick={() => onopen(t.id)}>Resolve…</button>
                </span>
              {/if}
            </div>
          {/each}
        </div>
      </div>
    {/each}

    <svg class="links" width={boardW} height={boardH} aria-hidden="true">
      <defs>
        {#each ["lit", "dim", "yes", "no", "wait", "link"] as k (k)}
          <marker id="tip-{k}" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="7" markerHeight="7" orient="auto">
            <path d="M1 1 9 5 1 9" class="tipline {k}" />
          </marker>
        {/each}
      </defs>
      {#each crossLinks as c (c.key)}
        <path d={c.d} class="cross" class:lit={c.lit} marker-end="url(#tip-link)"><title>{c.title}</title></path>
      {/each}
    </svg>
  </div>
</section>

<style>
  .plans {
    height: 100%;
    overflow: auto;
    padding: 16px 20px 24px;
  }
  .intro {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 12px;
  }
  h2 {
    font-size: 16px;
    font-weight: 600;
  }
  .intro p {
    font-size: 13px;
    margin-top: 2px;
  }
  .side {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 8px;
  }
  .zoom {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .pct {
    min-width: 40px;
    text-align: center;
    font-size: 12px;
    color: var(--ink-2);
    font-variant-numeric: tabular-nums;
  }
  .key {
    display: flex;
    flex-wrap: wrap;
    gap: 14px;
    font-size: 12px;
    color: var(--ink-2);
  }
  .key span {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .key .faded {
    opacity: 0.45;
  }
  .key .skipfade {
    opacity: 0.7;
  }
  .problem {
    margin-bottom: 10px;
    color: var(--red);
  }
  .empty {
    padding: 40px 0;
    text-align: center;
    color: var(--ink-3);
  }

  .board {
    position: relative;
  }
  .row {
    position: absolute;
    left: 0;
    right: 0;
    display: flex;
    background-color: var(--surface);
    background-image: radial-gradient(circle, var(--line) 1px, transparent 1.2px);
    background-size: 18px 18px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    box-shadow: var(--shadow);
  }
  .row.selected {
    border-color: var(--teal-2);
    box-shadow: 0 0 0 1px var(--teal-2);
  }
  .row.overdue {
    border-left: 3px solid var(--red);
  }
  .head {
    flex: none;
    width: 203px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
    padding: 12px 14px;
    border: 0;
    border-right: 1px solid var(--line);
    background: var(--surface-2);
    border-radius: var(--radius) 0 0 var(--radius);
    text-align: left;
    cursor: pointer;
  }
  .head:hover {
    background: var(--paper);
  }
  .client {
    font-weight: 600;
    font-size: 14px;
  }
  .what {
    font-size: 12.5px;
    color: var(--ink-2);
    line-height: 1.3;
  }
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 3px;
  }
  .shift {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12px;
    color: var(--ink-2);
    margin-top: 2px;
  }

  .canvas {
    position: relative;
    flex: none;
  }
  .lines {
    position: absolute;
    inset: 0;
    overflow: visible;
  }
  .links {
    position: absolute;
    inset: 0;
    z-index: 1;
    pointer-events: none;
    overflow: visible;
  }

  .edge {
    fill: none;
    stroke-width: 1.8;
  }
  .edge.dim {
    stroke: var(--line-strong);
  }
  .edge.lit,
  .edge.yes {
    stroke: var(--green);
  }
  .edge.no {
    stroke: var(--red);
  }
  .edge.wait {
    stroke: var(--amber);
  }
  .edge.call {
    stroke-dasharray: 5 4;
  }
  .edge.call.yes,
  .edge.call.no {
    stroke-dasharray: none;
  }
  .port {
    stroke: none;
    fill: var(--line-strong);
  }
  .port.lit,
  .port.yes {
    fill: var(--green);
  }
  .tipline {
    fill: none;
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
    stroke: var(--line-strong);
  }
  .tipline.lit,
  .tipline.yes {
    stroke: var(--green);
  }
  .tipline.no {
    stroke: var(--red);
  }
  .tipline.wait {
    stroke: var(--amber);
  }
  .tipline.link {
    stroke: var(--orange);
  }
  .cross {
    fill: none;
    stroke: var(--orange);
    stroke-width: 2;
    stroke-dasharray: 6 4;
    pointer-events: stroke;
  }
  .cross.lit {
    stroke-dasharray: none;
  }

  .pill {
    position: absolute;
    z-index: 2;
    transform: translateX(-50%);
    padding: 1px 7px;
    border-radius: 999px;
    font-size: 11px;
    line-height: 16px;
    white-space: nowrap;
    background: var(--surface);
    border: 1px solid var(--line-strong);
    color: var(--ink-3);
  }
  .pill.yes,
  .pill.lit {
    border-color: #b9d8c3;
    color: var(--green);
    background: #f3f9f4;
  }
  .pill.no {
    border-color: var(--red);
    color: var(--red);
  }
  .pill.wait {
    border-color: #ecd3a4;
    color: var(--amber);
    background: #fdf7ea;
  }

  .node {
    position: absolute;
    z-index: 2;
  }
  .tile {
    width: 100%;
    height: 100%;
    display: grid;
    place-items: center;
    padding: 0;
    border: 1px solid var(--line-strong);
    border-radius: 14px;
    background: var(--surface);
    color: var(--ink-2);
    box-shadow: 0 1px 2px rgba(24, 30, 27, 0.06);
  }
  button.tile {
    cursor: pointer;
  }
  .node.trigger .tile {
    border-radius: 30px 14px 14px 30px;
    background: var(--surface-2);
  }
  .node.call .tile {
    border-radius: 50%;
  }
  .node.end .tile {
    border-radius: 14px 30px 30px 14px;
  }
  .node.wide .tile {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    text-align: left;
  }
  .wicon {
    flex: none;
    display: grid;
    place-items: center;
  }
  .wtext {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .wtext .label {
    font-size: 13px;
    line-height: 1.25;
    color: var(--ink);
  }

  .node.done .tile {
    border-color: #9ccaa9;
    background: #f3f9f4;
    color: var(--green);
  }
  .node.current .tile {
    border: 2px solid var(--teal);
    background: var(--teal-soft);
    color: var(--teal);
  }
  .node.active.later {
    opacity: 1;
  }
  .node.active.later .tile {
    border: 2px solid var(--teal-2);
    border-style: solid;
    background: var(--surface);
  }
  .node.current .label {
    font-weight: 600;
    color: var(--teal);
  }
  .node.skipped {
    opacity: 0.6;
  }
  .node.skipped .tile,
  .node.later .tile,
  .node.pending .tile {
    border-style: dashed;
    background: var(--surface-2);
  }
  .node.later,
  .node.pending {
    opacity: 0.42;
  }
  .node.finished .tile {
    border-color: #9ccaa9;
    background: #f3f9f4;
    color: var(--green);
  }
  .node.skipped:hover,
  .node.skipped:focus-within,
  .node.later:hover,
  .node.later:focus-within {
    opacity: 1;
  }

  .badge {
    position: absolute;
    top: -6px;
    right: -6px;
    display: grid;
    place-items: center;
    width: 17px;
    height: 17px;
    border-radius: 50%;
    border: 2px solid var(--surface);
  }
  .badge.done {
    background: var(--green);
    color: #fff;
  }
  .badge.later {
    background: var(--surface-2);
    color: var(--ink-3);
  }
  .node.call .badge {
    top: -4px;
    right: -4px;
  }

  .under {
    position: absolute;
    top: calc(100% + 6px);
    left: 50%;
    width: 132px;
    transform: translateX(-50%);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 1px;
    text-align: center;
  }
  .under.small {
    width: 112px;
  }
  .label {
    font-size: 12.5px;
    line-height: 1.25;
    color: var(--ink-2);
  }
  .note {
    font-size: 11.5px;
    line-height: 1.25;
    color: var(--ink-3);
  }
  .node.done .note,
  .node.finished .note {
    color: var(--green);
  }

  .tools {
    position: absolute;
    bottom: calc(100% + 8px);
    left: 50%;
    transform: translateX(-50%);
    display: none;
    gap: 5px;
    white-space: nowrap;
  }
  .tools.shown,
  .node:hover .tools,
  .node:focus-within .tools {
    display: flex;
  }
  .node.call .tools {
    bottom: auto;
    left: calc(100% + 10px);
    top: 50%;
    transform: translateY(-50%);
    z-index: 3;
  }

  .swatch {
    display: inline-block;
    width: 18px;
    height: 12px;
    border-radius: 3px;
    border: 1px solid var(--line-strong);
    background: var(--surface);
  }
  .swatch.done {
    border-color: #9ccaa9;
    background: #f3f9f4;
  }
  .swatch.current {
    border: 2px solid var(--teal);
    background: var(--teal-soft);
  }
  .swatch.skipped,
  .swatch.later {
    border-style: dashed;
    background: var(--surface-2);
  }
  .swatch.link {
    height: 0;
    border: 0;
    border-top: 2px dashed var(--orange);
    border-radius: 0;
  }
</style>
