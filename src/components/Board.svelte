<script lang="ts">
  import type { Board, BoardCard, Column } from "../lib/types";
  import TicketCard from "./TicketCard.svelte";

  let {
    board,
    now,
    query,
    selectedId,
    onopen,
  }: {
    board: Board;
    now: number;
    query: string;
    selectedId: number | null;
    onopen: (id: number) => void;
  } = $props();

  const COLUMNS: { key: Column; title: string; hint: string }[] = [
    { key: "overdue", title: "Overdue", hint: "Follow-up time has passed" },
    { key: "ready", title: "Ready for you", hint: "Your move" },
    { key: "blocked", title: "Waiting", hint: "On someone else, with a follow-up set" },
    { key: "working", title: "In progress", hint: "Moving, nothing due" },
  ];

  function matches(card: BoardCard, q: string): boolean {
    if (!q) return true;
    const t = card.ticket;
    const hay = [t.title, t.client_name, t.waiting_on, card.next_step?.text, card.last_event?.contact_name]
      .filter(Boolean)
      .join(" ")
      .toLowerCase();
    return q
      .toLowerCase()
      .split(/\s+/)
      .every((w) => hay.includes(w));
  }
</script>

<div class="board">
  {#each COLUMNS as col (col.key)}
    {@const cards = board[col.key].filter((c) => matches(c, query.trim()))}
    <section class="column {col.key}">
      <header>
        <h2>{col.title}</h2>
        <span class="count">{cards.length}</span>
        <p>{col.hint}</p>
      </header>
      <div class="cards">
        {#each cards as card (card.ticket.id)}
          <TicketCard {card} {now} selected={card.ticket.id === selectedId} {onopen} />
        {:else}
          <div class="empty">{query ? "No matches" : "Nothing here"}</div>
        {/each}
      </div>
    </section>
  {/each}
</div>

<style>
  .board {
    display: grid;
    grid-template-columns: repeat(4, minmax(220px, 1fr));
    gap: 16px;
    padding: 16px 20px 20px;
    height: 100%;
    min-height: 0;
  }
  .column {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  header {
    display: grid;
    grid-template-columns: auto 1fr;
    align-items: baseline;
    column-gap: 8px;
    padding: 0 2px 10px;
  }
  h2 {
    font-size: 14px;
    font-weight: 600;
  }
  .overdue h2 {
    color: var(--red);
  }
  .count {
    justify-self: start;
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-3);
  }
  header p {
    grid-column: 1 / -1;
    font-size: 12px;
    color: var(--ink-3);
  }
  .cards {
    display: flex;
    flex-direction: column;
    gap: 10px;
    overflow-y: auto;
    padding: 2px 2px 12px;
    min-height: 0;
  }
  .empty {
    padding: 18px 12px;
    border: 1px dashed var(--line-strong);
    border-radius: var(--radius);
    color: var(--ink-3);
    font-size: 13px;
    text-align: center;
  }
</style>
