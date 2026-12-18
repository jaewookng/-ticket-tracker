<script lang="ts">
  import type { Api } from "../lib/api";
  import { errorText } from "../lib/api";
  import { fromLocalInput, TYPE_LABEL } from "../lib/format";
  import type { Ticket, TicketType } from "../lib/types";

  let { api, onclose, oncreated }: { api: Api; onclose: () => void; oncreated: (t: Ticket) => void } = $props();

  let ticketType = $state<TicketType>("call_off");
  let client = $state("");
  let shift = $state("");
  let title = $state("");
  let titleTouched = $state(false);
  let callList = $state("");
  let error = $state("");
  let saving = $state(false);

  const suggested = $derived.by(() => {
    const who = client.trim();
    const when = shift ? new Date(shift) : null;
    const whenText = when
      ? when.toLocaleString("en-US", { weekday: "long", hour: "numeric", minute: "2-digit" }).replace(":00", "")
      : "";
    const base = ticketType === "call_off" ? "Call-off" : TYPE_LABEL[ticketType];
    return [base, [whenText, who].filter(Boolean).join(", ")].filter(Boolean).join(": ");
  });
  const finalTitle = $derived(titleTouched ? title : suggested);

  async function create(e: SubmitEvent) {
    e.preventDefault();
    if (!finalTitle.trim()) return;
    saving = true;
    error = "";
    try {
      const t = await api.createTicket({
        title: finalTitle.trim(),
        ticket_type: ticketType,
        client_ref: null,
        client_name: client.trim() || null,
        shift_ref: null,
        shift_start: fromLocalInput(shift),
        priority: 0,
        candidates: callList
          .split(/[\n,]/)
          .map((n) => n.trim())
          .filter(Boolean)
          .map((caregiver_name) => ({ caregiver_ref: null, caregiver_name, phone: null })),
      });
      oncreated(t);
    } catch (err) {
      error = errorText(err);
    } finally {
      saving = false;
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose()} />

<div class="scrim"></div>
<form class="modal" onsubmit={create} aria-labelledby="new-title">
  <header><h2 id="new-title">New ticket</h2></header>
  <div class="body">
    <div class="grid-2">
      <label class="field">
        <span>Kind</span>
        <select bind:value={ticketType}>
          {#each Object.entries(TYPE_LABEL) as [key, label] (key)}
            <option value={key}>{label}</option>
          {/each}
        </select>
      </label>
      <label class="field">
        <span>Client</span>
        <input type="text" bind:value={client} placeholder="Name" />
      </label>
    </div>
    <label class="field">
      <span>Shift starts (if there is one)</span>
      <input type="datetime-local" bind:value={shift} />
    </label>
    <label class="field">
      <span>Title</span>
      <input
        type="text"
        value={finalTitle}
        oninput={(e) => {
          titleTouched = true;
          title = e.currentTarget.value;
        }}
      />
    </label>
    {#if ticketType === "call_off"}
      <label class="field">
        <span>Call list, in order</span>
        <textarea rows="3" bind:value={callList} placeholder="One caregiver per line"></textarea>
      </label>
    {/if}
    {#if error}<p class="error">{error}</p>{/if}
  </div>
  <footer>
    <span class="spacer"></span>
    <button class="btn ghost" type="button" onclick={onclose}>Cancel</button>
    <button class="btn primary" type="submit" disabled={saving || !finalTitle.trim()}>Create</button>
  </footer>
</form>

<style>
  .error {
    color: var(--red);
  }
</style>
