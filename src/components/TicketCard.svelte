<script lang="ts">
  import { eventSummary, fmtTime, fmtWhen, relative } from "../lib/format";
  import type { BoardCard } from "../lib/types";
  import Icon from "./Icon.svelte";

  let {
    card,
    now,
    selected = false,
    onopen,
  }: { card: BoardCard; now: number; selected?: boolean; onopen: (id: number) => void } = $props();

  const t = $derived(card.ticket);
  const overdue = $derived(card.column === "overdue");
  const followUp = $derived(t.follow_up_at ? new Date(t.follow_up_at).getTime() : null);
  const shiftSoon = $derived(
    t.shift_start !== null && new Date(t.shift_start).getTime() - now < 4 * 3_600_000,
  );
</script>

<button class="card" class:overdue class:flagged={t.flagged} class:selected onclick={() => onopen(t.id)}>
  <div class="title">{t.title}</div>

  {#if t.shift_start}
    <div class="meta" class:soon={shiftSoon}>
      <Icon name="calendar" size={13} />
      Shift {fmtWhen(t.shift_start, now)}
      <span class="muted">· {relative(t.shift_start, now)}</span>
    </div>
  {:else if t.client_name && !t.title.includes(t.client_name)}
    <div class="meta"><Icon name="user" size={13} /> {t.client_name}</div>
  {/if}

  {#if card.last_event}
    <div class="line">
      <span class="label">Last</span>
      <span>{eventSummary(card.last_event)}, {fmtTime(card.last_event.at)}</span>
    </div>
  {/if}
  {#if card.next_step}
    <div class="line next">
      <span class="label">Next</span>
      <span>{card.next_step.text}</span>
    </div>
  {/if}

  <div class="chips">
    {#if t.flagged}
      <span class="chip red"><Icon name="flag" size={12} /> Call list ran out</span>
    {/if}
    {#if followUp !== null}
      {#if overdue}
        <span class="chip red"><Icon name="clock" size={12} /> Follow-up {relative(t.follow_up_at!, now)}</span>
      {:else}
        <span class="chip"><Icon name="clock" size={12} /> Follow up {relative(t.follow_up_at!, now)}</span>
      {/if}
    {/if}
    {#if t.waiting_on}
      <span class="chip amber">Waiting on {t.waiting_on}</span>
    {/if}
    {#if t.caused_by != null}
      <span class="chip orange" title={t.cause_note ?? ""}><Icon name="branch" size={12} /> Cascade</span>
    {/if}
  </div>
</button>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 100%;
    padding: 11px 12px 10px;
    text-align: left;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    box-shadow: var(--shadow);
    cursor: pointer;
  }
  .card:hover {
    border-color: var(--line-strong);
  }
  .card.selected {
    border-color: var(--teal-2);
    box-shadow: 0 0 0 1px var(--teal-2);
  }
  .card.overdue {
    border-left: 3px solid var(--red);
    padding-left: 10px;
  }
  .card.flagged:not(.overdue) {
    border-left: 3px solid var(--orange);
    padding-left: 10px;
  }
  .title {
    font-weight: 600;
    line-height: 1.3;
  }
  .meta {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 12.5px;
    color: var(--ink-2);
  }
  .meta.soon {
    color: #b4502a;
    font-weight: 500;
  }
  .line {
    display: flex;
    gap: 8px;
    font-size: 13px;
    color: var(--ink-2);
  }
  .line.next {
    color: var(--ink);
  }
  .label {
    flex: none;
    width: 32px;
    color: var(--ink-3);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 2px;
  }
  .chips:empty {
    display: none;
  }
</style>
