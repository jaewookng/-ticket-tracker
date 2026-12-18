<script lang="ts" module>
  import type { EventKind, Outcome } from "../lib/types";

  export type Preset = "called" | "texted" | "voicemail" | "heard" | "shift" | "note";

  export const PRESETS: { key: Preset; label: string; kind: EventKind; outcome: Outcome | null }[] = [
    { key: "called", label: "Called", kind: "call_out", outcome: "no_answer" },
    { key: "voicemail", label: "Voicemail", kind: "call_out", outcome: "voicemail" },
    { key: "texted", label: "Texted", kind: "text_out", outcome: null },
    { key: "heard", label: "Heard back", kind: "text_in", outcome: null },
    { key: "shift", label: "Shift change", kind: "shift_change", outcome: null },
    { key: "note", label: "Note", kind: "note", outcome: null },
  ];
</script>

<script lang="ts">
  import type { Api } from "../lib/api";
  import { errorText } from "../lib/api";
  import { fromLocalInput, OUTCOME_LABEL, toLocalInput } from "../lib/format";
  import type { Candidate, NewEvent, TicketDetail } from "../lib/types";

  let {
    api,
    ticketId,
    preset,
    candidates,
    onsaved,
    oncancel,
  }: {
    api: Api;
    ticketId: number;
    preset: Preset;
    candidates: Candidate[];
    onsaved: (d: TicketDetail) => void;
    oncancel: () => void;
  } = $props();

  const p = $derived(PRESETS.find((x) => x.key === preset)!);
  const firstUntried = $derived(
    candidates.find((c) => c.status === "trying") ?? candidates.find((c) => c.status === "untried"),
  );

  let who = $state("");
  let outcome = $state<Outcome | "">("");
  let note = $state("");
  let when = $state(toLocalInput(new Date().toISOString()));
  let nextStep = $state("");
  let error = $state("");
  let saving = $state(false);
  let lastPreset: Preset | null = null;

  $effect.pre(() => {
    if (preset !== lastPreset) {
      lastPreset = preset;
      outcome = p.outcome ?? "";
      if (!who && preset !== "note") who = firstUntried?.caregiver_name ?? "";
    }
  });

  const isCall = $derived(p.kind === "call_out");
  let heardKind = $state<EventKind>("text_in");

  async function save(e: SubmitEvent) {
    e.preventDefault();
    saving = true;
    error = "";
    const match = candidates.find((c) => c.caregiver_name.toLowerCase() === who.trim().toLowerCase());
    const event: NewEvent = {
      ticket_id: ticketId,
      at: fromLocalInput(when),
      kind: preset === "heard" ? heardKind : p.kind,
      contact_ref: match?.caregiver_ref ?? null,
      contact_name: who.trim() || null,
      phone: match?.phone ?? null,
      outcome: isCall && outcome ? outcome : null,
      note: note.trim() || null,
      source: "manual",
      transcript: null,
      follow_up_at: null,
      next_step: nextStep.trim() || null,
    };
    try {
      onsaved(await api.logEvent(event));
    } catch (err) {
      error = errorText(err);
    } finally {
      saving = false;
    }
  }
</script>

<form class="quick" onsubmit={save}>
  <div class="row">
    <label class="field who">
      <span>{preset === "note" ? "About (optional)" : "Who"}</span>
      <input type="text" list="qlog-people" bind:value={who} placeholder="Name" />
      <datalist id="qlog-people">
        {#each candidates as c (c.id)}
          <option value={c.caregiver_name}></option>
        {/each}
      </datalist>
    </label>
    {#if isCall}
      <label class="field">
        <span>What happened</span>
        <select bind:value={outcome}>
          {#each Object.entries(OUTCOME_LABEL) as [key, label] (key)}
            <option value={key}>{label}</option>
          {/each}
        </select>
      </label>
    {:else if preset === "heard"}
      <label class="field">
        <span>By</span>
        <select bind:value={heardKind}>
          <option value="text_in">Text</option>
          <option value="call_in">Call</option>
        </select>
      </label>
    {/if}
    <label class="field">
      <span>When</span>
      <input type="datetime-local" bind:value={when} />
    </label>
  </div>
  <label class="field">
    <span>Note</span>
    <input type="text" bind:value={note} placeholder="Optional" />
  </label>
  <label class="field">
    <span>Next step (optional)</span>
    <input type="text" bind:value={nextStep} placeholder="Rules add the usual one for you" />
  </label>
  {#if error}<p class="error">{error}</p>{/if}
  <div class="actions">
    <button type="button" class="btn ghost" onclick={oncancel}>Cancel</button>
    <button type="submit" class="btn primary" disabled={saving}>Log {p.label.toLowerCase()}</button>
  </div>
</form>

<style>
  .quick {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface-2);
  }
  .row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 10px;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .error {
    color: var(--red);
    font-size: 13px;
  }
</style>
