<script lang="ts">
  import type { Api } from "../lib/api";
  import { errorText } from "../lib/api";
  import {
    CANDIDATE_LABEL,
    eventSummary,
    fmtWhen,
    fromLocalInput,
    relative,
    STATUS_LABEL,
    toLocalInput,
    TYPE_LABEL,
  } from "../lib/format";
  import { CLOSE, stageState } from "../lib/plan";
  import type { CandidateStatus, EventKind, PlanMark, PlanStep, Status, Ticket, TicketDetail } from "../lib/types";
  import Icon, { type IconName } from "./Icon.svelte";
  import QuickLog, { PRESETS, type Preset } from "./QuickLog.svelte";

  let {
    api,
    id,
    now,
    onclose,
    onchanged,
    onopen,
  }: {
    api: Api;
    id: number;
    now: number;
    onclose: () => void;
    onchanged: () => void;
    /** Opens another ticket in this panel. */
    onopen: (id: number) => void;
  } = $props();

  let detail = $state<TicketDetail | null>(null);
  let error = $state("");
  let preset = $state<Preset | null>(null);
  let newStep = $state("");
  let newCandidate = $state("");
  let resolving = $state(false);
  let resolveNote = $state("");
  let openTranscripts = $state<Record<number, boolean>>({});
  let forking = $state(false);
  let newPlanStep = $state("");
  let offering = $state(false);
  let offer = $state<{ caregiver: string; targets: number[] }>({ caregiver: "", targets: [] });
  let others = $state<Ticket[]>([]);
  let fork = $state({ caregiver: "", fromClient: "", shift: "", note: "" });

  async function load() {
    try {
      detail = await api.getTicket(id);
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  $effect(() => {
    void id;
    preset = null;
    resolving = false;
    forking = false;
    offering = false;
    load();
  });

  async function run(action: () => Promise<unknown>) {
    try {
      await action();
      await load();
      onchanged();
    } catch (e) {
      error = errorText(e);
    }
  }

  const t = $derived(detail?.ticket);
  const openSteps = $derived(detail?.steps.filter((s) => !s.done_at) ?? []);
  const doneSteps = $derived(detail?.steps.filter((s) => s.done_at) ?? []);
  const closed = $derived(t?.status === "resolved" || t?.status === "cancelled");
  const overdue = $derived(t?.follow_up_at ? new Date(t.follow_up_at).getTime() <= now : false);

  const KIND_ICON: Record<EventKind, IconName> = {
    call_out: "phone",
    call_in: "phone",
    text_out: "message",
    text_in: "message",
    voicemail_left: "voicemail",
    shift_change: "swap",
    email: "message",
    note: "note",
  };

  const CAND_TONE: Record<CandidateStatus, string> = {
    untried: "",
    trying: "amber",
    declined: "red",
    accepted: "green",
    no_response: "red",
  };

  function changeStatus(e: Event) {
    const status = (e.currentTarget as HTMLSelectElement).value as Status;
    run(() => api.setStatus(id, status));
  }

  function changeFollowUp(e: Event) {
    if (!t) return;
    const value = fromLocalInput((e.currentTarget as HTMLInputElement).value);
    run(() => api.updateTicket({ ...t, follow_up_at: value }));
  }

  async function markStage(s: PlanStep, mark: PlanMark) {
    try {
      detail = await api.setPlanStep(s.id, mark);
      error = "";
      onchanged();
    } catch (e) {
      error = errorText(e);
    }
  }

  function addStep(e: SubmitEvent) {
    e.preventDefault();
    const text = newStep.trim();
    if (!text) return;
    newStep = "";
    run(() => api.addStep(id, text));
  }

  const planShown = $derived(detail?.plan.filter((s) => s.key !== CLOSE) ?? []);

  async function addPlanStep(e: SubmitEvent) {
    e.preventDefault();
    const text = newPlanStep.trim();
    if (!text) return;
    try {
      detail = await api.addPlanStep(id, text);
      newPlanStep = "";
      error = "";
      onchanged();
    } catch (err) {
      error = errorText(err);
    }
  }

  async function startOffer() {
    offer = { caregiver: "", targets: [] };
    offering = true;
    try {
      others = (await api.getPlans()).lanes.map((l) => l.ticket).filter((x) => x.id !== id);
    } catch (err) {
      error = errorText(err);
    }
  }

  async function submitOffer(e: SubmitEvent) {
    e.preventDefault();
    try {
      detail = await api.offerCaregiver(id, { caregiver_name: offer.caregiver.trim(), to_tickets: offer.targets });
      offering = false;
      error = "";
      onchanged();
    } catch (err) {
      error = errorText(err);
    }
  }

  function addCandidate(e: SubmitEvent) {
    e.preventDefault();
    const name = newCandidate.trim();
    if (!name) return;
    newCandidate = "";
    run(() => api.addCandidate(id, { caregiver_ref: null, caregiver_name: name, phone: null }));
  }

  function resolve(e: SubmitEvent) {
    e.preventDefault();
    run(() => api.setStatus(id, "resolved", resolveNote.trim() || null)).then(() => {
      resolving = false;
      resolveNote = "";
    });
  }

  const parentTicket = $derived(t?.caused_by != null ? detail?.related.find((r) => r.id === t.caused_by) : undefined);
  const ledTo = $derived(detail?.related.filter((r) => r.caused_by === id) ?? []);

  function stateOf(r: Ticket) {
    if (r.status === "resolved" || r.status === "cancelled") return STATUS_LABEL[r.status];
    if (r.follow_up_at && new Date(r.follow_up_at).getTime() <= now) return "Overdue";
    return STATUS_LABEL[r.status];
  }

  function startFork() {
    const accepted = detail?.candidates.find((c) => c.status === "accepted");
    fork = { caregiver: accepted?.caregiver_name ?? "", fromClient: "", shift: toLocalInput(t?.shift_start ?? null), note: "" };
    forking = true;
  }

  function submitFork(e: SubmitEvent) {
    e.preventDefault();
    const cand = detail?.candidates.find((c) => c.caregiver_name.toLowerCase() === fork.caregiver.trim().toLowerCase());
    run(() =>
      api.forkTicket(id, {
        caregiver_name: fork.caregiver.trim(),
        caregiver_ref: cand?.caregiver_ref ?? null,
        from_client_name: fork.fromClient.trim(),
        from_client_ref: null,
        shift_start: fromLocalInput(fork.shift),
        shift_ref: null,
        note: fork.note.trim() || null,
      }),
    ).then(() => {
      if (!error) forking = false;
    });
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape" && offering) offering = false;
    else if (e.key === "Escape" && forking) forking = false;
    else if (e.key === "Escape" && !preset && !resolving) onclose();
  }
</script>

<svelte:window {onkeydown} />

<button class="scrim-light" aria-label="Close ticket" onclick={onclose}></button>
<aside class="drawer" aria-label="Ticket">
  {#if !t}
    <div class="loading">{error || "Loading…"}</div>
  {:else}
    <header>
      <div class="top">
        <span class="type">{TYPE_LABEL[t.ticket_type]}</span>
        <button class="btn ghost icon" onclick={onclose} aria-label="Close"><Icon name="x" /></button>
      </div>
      <h2>{t.title}</h2>
      <div class="facts">
        {#if t.client_name}<span><Icon name="user" size={13} /> {t.client_name}</span>{/if}
        {#if t.shift_start}
          <span><Icon name="calendar" size={13} /> Shift {fmtWhen(t.shift_start, now)} ({relative(t.shift_start, now)})</span>
        {/if}
        <span class="muted">Opened {fmtWhen(t.opened_at, now)}</span>
      </div>
    </header>

    <div class="scroll">
      {#if error}<p class="error">{error}</p>{/if}

      {#if planShown.length}
        <section>
          <h3 class="section-title">Plan</h3>
          <ol class="plan">
            {#each planShown as s, i (s.id)}
              {@const state = stageState(planShown, i)}
              {#if i > 0}
                {@const before = stageState(planShown, i - 1)}
                <li class="down" class:lit={before === "done" || before === "skipped"} aria-hidden="true">
                  <svg viewBox="0 0 14 18" width="14" height="18"><path d="M7 1v14M2 10.5 7 16l5-5.5" /></svg>
                </li>
              {/if}
              <li class="pnode {state}">
                <div class="pnode-row">
                  <span class="stage-text">{s.text}</span>
                  {#if state === "done"}
                    <button
                      class="pbadge"
                      disabled={closed}
                      title="Mark not done"
                      aria-label="Mark “{s.text}” not done"
                      onclick={() => markStage(s, "open")}><Icon name="check" size={11} /></button>
                  {:else if state === "skipped" && !closed}
                    <button class="plink" onclick={() => markStage(s, "open")}>Put back</button>
                  {:else if state === "later" && !closed}
                    <span class="later-end">
                      <button class="plink" onclick={() => markStage(s, "jump")} title="Skip the steps before it">Jump here</button>
                      <span class="plock"><Icon name="lock" size={10} /></span>
                    </span>
                  {:else if state === "current" && !closed}
                    <span class="stage-buttons">
                      <button class="btn small primary" onclick={() => markStage(s, "done")}><Icon name="check" size={13} /> Done</button>
                      <button class="btn small" onclick={() => markStage(s, "skipped")}>Skip</button>
                    </span>
                  {/if}
                </div>
                {#if state === "done" && s.note}<span class="stage-note">{s.note}</span>{/if}
                {#if state === "skipped"}<span class="stage-note">{s.note ?? "Skipped"}</span>{/if}
                {#if state === "current" && s.note}<span class="stage-note">{s.note}</span>{/if}
                {#each detail!.links.filter((l) => l.to_step === s.id && l.from_ticket !== id) as l (l.from_step)}
                  <button class="plinked" onclick={() => onopen(l.from_ticket)}>
                    <Icon name="branch" size={12} /> From {l.from_client ?? "another case"}: {l.from_text}
                  </button>
                {/each}
                {#each detail!.links.filter((l) => l.from_step === s.id && l.to_ticket !== id) as l (l.to_step)}
                  <button class="plinked" onclick={() => onopen(l.to_ticket)}>
                    <Icon name="arrow" size={12} /> To {l.to_client ?? "another case"}: {l.to_text}
                  </button>
                {/each}
              </li>
            {/each}
            {#if !closed && planShown.every((s) => s.done_at || s.skipped)}
              <li class="down lit" aria-hidden="true">
                <svg viewBox="0 0 14 18" width="14" height="18"><path d="M7 1v14M2 10.5 7 16l5-5.5" /></svg>
              </li>
              <li class="pnode done">
                <div class="pnode-row">
                  <span class="stage-text">All steps done</span>
                  <button class="btn small primary" onclick={() => (resolving = true)}>Resolve…</button>
                </div>
              </li>
            {/if}
          </ol>
          {#if !closed}
            <form class="add-plan" onsubmit={addPlanStep}>
              <input bind:value={newPlanStep} placeholder="Add a call to the plan, like Call Maria Ortiz" aria-label="Add a step to the plan" />
              <button class="btn small" type="submit" disabled={!newPlanStep.trim()}>Add</button>
            </form>
            {#if offering}
              <form class="fork" onsubmit={submitOffer}>
                <p class="muted">For a caregiver this case frees up. Adds a step to ask them about a shift in each case you tick, with an arrow from here.</p>
                <label class="field">
                  <span>Caregiver</span>
                  <input bind:value={offer.caregiver} required placeholder="Name" />
                </label>
                <fieldset class="targets">
                  <legend>Ask about shifts in</legend>
                  {#each others as o (o.id)}
                    <label class="check">
                      <input type="checkbox" bind:group={offer.targets} value={o.id} />
                      <span>{o.title}</span>
                    </label>
                  {:else}
                    <p class="muted">No other open cases.</p>
                  {/each}
                </fieldset>
                <div class="row-end">
                  <button type="button" class="btn small" onclick={() => (offering = false)}>Cancel</button>
                  <button type="submit" class="btn small primary" disabled={!offer.targets.length}>
                    <Icon name="branch" size={14} /> Offer to {offer.targets.length || ""} case{offer.targets.length === 1 ? "" : "s"}
                  </button>
                </div>
              </form>
            {:else}
              <button class="btn small" onclick={startOffer}>
                <Icon name="branch" size={14} /> Offer a freed-up caregiver to other cases
              </button>
            {/if}
          {/if}
        </section>
      {/if}

      {#if closed}
        <div class="closed">
          <strong>{STATUS_LABEL[t.status]}</strong>
          {#if t.closed_at}<span class="muted">{fmtWhen(t.closed_at, now)}</span>{/if}
          {#if t.outcome_note}<p>{t.outcome_note}</p>{/if}
          <button class="btn small" onclick={() => run(() => api.setStatus(id, "working"))}>Reopen</button>
        </div>
      {:else}
        <div class="state">
          <label class="field">
            <span>Status</span>
            <select value={t.status} onchange={changeStatus}>
              {#each ["open", "working", "blocked", "ready"] as s (s)}
                <option value={s}>{STATUS_LABEL[s as Status]}</option>
              {/each}
            </select>
          </label>
          <label class="field">
            <span>Follow up at {#if overdue}<em class="late">overdue</em>{/if}</span>
            <input type="datetime-local" value={toLocalInput(t.follow_up_at)} onchange={changeFollowUp} />
          </label>
          <div class="field">
            <span>Snooze</span>
            <div class="snooze">
              {#each [15, 30, 60] as m (m)}
                <button class="btn small" onclick={() => run(() => api.snooze(id, m))}>{m}m</button>
              {/each}
            </div>
          </div>
        </div>
        {#if t.waiting_on || t.flagged}
          <div class="chips">
            {#if t.waiting_on}<span class="chip amber">Waiting on {t.waiting_on}</span>{/if}
            {#if t.flagged}<span class="chip red"><Icon name="flag" size={12} /> Call list ran out</span>{/if}
          </div>
        {/if}

        <section>
          <h3 class="section-title">Log what happened</h3>
          <div class="presets">
            {#each PRESETS as p (p.key)}
              <button class="btn small" class:active={preset === p.key} onclick={() => (preset = preset === p.key ? null : p.key)}>
                {p.label}
              </button>
            {/each}
          </div>
          {#if preset}
            <QuickLog
              {api}
              ticketId={id}
              {preset}
              candidates={detail!.candidates}
              oncancel={() => (preset = null)}
              onsaved={(d) => {
                detail = d;
                preset = null;
                onchanged();
              }}
            />
          {/if}
        </section>
      {/if}

      {#if parentTicket || ledTo.length || (!closed && t.ticket_type === "call_off")}
        <section class="cascade">
          <h3 class="section-title">Cascade</h3>
          {#if parentTicket}
            <button class="rel" onclick={() => onopen(parentTicket.id)}>
              <span class="rel-kind">Started from</span>
              <span class="rel-title">{parentTicket.title}</span>
              <span class="rel-state">{stateOf(parentTicket)}</span>
            </button>
            {#if t.cause_note}<p class="muted cause">{t.cause_note}.</p>{/if}
          {/if}
          {#each ledTo as r (r.id)}
            <button class="rel" onclick={() => onopen(r.id)}>
              <span class="rel-kind">Led to</span>
              <span class="rel-title">{r.title}</span>
              <span class="rel-state">{stateOf(r)}</span>
            </button>
          {/each}
          {#if !closed}
            {#if forking}
              <form class="fork" onsubmit={submitFork}>
                <p class="muted">
                  Logs the move here and opens a new ticket for the shift the caregiver leaves behind.
                </p>
                <div class="grid-2">
                  <label class="field">
                    <span>Caregiver who moves</span>
                    <input list="fork-cands" bind:value={fork.caregiver} required placeholder="Name" />
                    <datalist id="fork-cands">
                      {#each detail!.candidates as c (c.id)}<option value={c.caregiver_name}></option>{/each}
                    </datalist>
                  </label>
                  <label class="field">
                    <span>Taken from client</span>
                    <input bind:value={fork.fromClient} required placeholder="Client whose shift opens up" />
                  </label>
                  <label class="field">
                    <span>That client's shift starts</span>
                    <input type="datetime-local" bind:value={fork.shift} />
                  </label>
                  <label class="field">
                    <span>Note</span>
                    <input bind:value={fork.note} placeholder="Optional" />
                  </label>
                </div>
                <div class="row-end">
                  <button type="button" class="btn small" onclick={() => (forking = false)}>Cancel</button>
                  <button type="submit" class="btn small primary"><Icon name="branch" size={14} /> Move and open ticket</button>
                </div>
              </form>
            {:else}
              <button class="btn small" onclick={startFork}>
                <Icon name="branch" size={14} /> Cover with a caregiver from another client
              </button>
            {/if}
          {/if}
        </section>
      {/if}

      <section>
        <h3 class="section-title">Next steps</h3>
        <ul class="steps">
          {#each openSteps as s (s.id)}
            <li>
              <label class="check">
                <input type="checkbox" onchange={() => run(() => api.setStepDone(s.id, true))} />
                <span>
                  {s.text}
                  {#if s.due_at && !closed}<span class="due" class:late={new Date(s.due_at).getTime() <= now}>{relative(s.due_at, now)}</span>{/if}
                  {#if s.made_by === "rule"}<span class="by">auto</span>{/if}
                </span>
              </label>
            </li>
          {:else}
            <li class="muted">No open steps.</li>
          {/each}
          {#each doneSteps.slice(0, 3) as s (s.id)}
            <li class="done">
              <label class="check">
                <input type="checkbox" checked onchange={() => run(() => api.setStepDone(s.id, false))} />
                <span>{s.text}</span>
              </label>
            </li>
          {/each}
        </ul>
        {#if !closed}
          <form class="add" onsubmit={addStep}>
            <input type="text" bind:value={newStep} placeholder="Add a step" />
            <button class="btn small" type="submit">Add</button>
          </form>
        {/if}
      </section>

      {#if t.ticket_type === "call_off" || detail!.candidates.length}
        <section>
          <h3 class="section-title">Call list</h3>
          <ol class="cands">
            {#each detail!.candidates as c (c.id)}
              <li>
                <span class="rank">{c.rank}</span>
                <span class="name">{c.caregiver_name}</span>
                <select
                  class="pill {CAND_TONE[c.status]}"
                  value={c.status}
                  onchange={(e) =>
                    run(() => api.setCandidateStatus(c.id, (e.currentTarget as HTMLSelectElement).value as CandidateStatus))}
                >
                  {#each Object.entries(CANDIDATE_LABEL) as [key, label] (key)}
                    <option value={key}>{label}</option>
                  {/each}
                </select>
              </li>
            {:else}
              <li class="muted">No one on the list yet.</li>
            {/each}
          </ol>
          {#if !closed}
            <form class="add" onsubmit={addCandidate}>
              <input type="text" bind:value={newCandidate} placeholder="Add a caregiver" />
              <button class="btn small" type="submit">Add</button>
            </form>
          {/if}
        </section>
      {/if}

      <section>
        <h3 class="section-title">Activity</h3>
        <ol class="log">
          {#each detail!.events as e (e.id)}
            <li>
              <span class="dot"><Icon name={KIND_ICON[e.kind]} size={14} /></span>
              <div class="entry">
                <div class="what">
                  <strong>{eventSummary(e)}</strong>
                  <span class="muted">{fmtWhen(e.at, now)}</span>
                  {#if e.source === "voice"}<span class="chip teal">Voice memo</span>{/if}
                  {#if e.source === "call_recording"}<span class="chip teal">Call recording</span>{/if}
                </div>
                {#if e.note}<p>{e.note}</p>{/if}
                {#if e.transcript}
                  <button class="link" onclick={() => (openTranscripts[e.id] = !openTranscripts[e.id])}>
                    {openTranscripts[e.id] ? "Hide transcript" : "Show transcript"}
                  </button>
                  {#if openTranscripts[e.id]}<blockquote>{e.transcript}</blockquote>{/if}
                {/if}
              </div>
            </li>
          {:else}
            <li class="muted">Nothing logged yet.</li>
          {/each}
        </ol>
      </section>
    </div>

    {#if !closed}
      <footer>
        {#if resolving}
          <form class="resolve" onsubmit={resolve}>
            <input type="text" bind:value={resolveNote} placeholder="How it ended, e.g. Omar covered it" />
            <button class="btn ghost" type="button" onclick={() => (resolving = false)}>Back</button>
            <button class="btn primary" type="submit"><Icon name="check" /> Resolve</button>
          </form>
        {:else}
          <button class="btn danger" onclick={() => run(() => api.setStatus(id, "cancelled"))}>Cancel ticket</button>
          <span class="spacer"></span>
          <button class="btn primary" onclick={() => (resolving = true)}><Icon name="check" /> Resolve…</button>
        {/if}
      </footer>
    {/if}
  {/if}
</aside>

<style>
  .cascade {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
  }
  .rel {
    width: 100%;
    display: grid;
    grid-template-columns: 96px 1fr auto;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    border: 1px solid var(--line);
    border-left: 3px solid var(--orange);
    border-radius: var(--radius-sm);
    background: var(--surface-2);
    font: inherit;
    text-align: left;
    color: var(--ink);
    cursor: pointer;
  }
  .rel:hover {
    border-color: var(--line-strong);
    border-left-color: var(--orange);
    background: var(--surface);
  }
  .rel-kind {
    font-size: 12px;
    color: var(--ink-3);
  }
  .rel-title {
    font-weight: 500;
  }
  .rel-state {
    font-size: 12px;
    color: var(--ink-2);
  }
  .cause {
    margin-top: -2px;
    font-size: 12.5px;
  }
  .fork {
    width: 100%;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    background: var(--surface-2);
  }
  .fork p {
    font-size: 12.5px;
  }
  .row-end {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .scrim-light {
    position: fixed;
    inset: 0;
    border: 0;
    background: rgba(24, 30, 27, 0.18);
    z-index: 20;
    cursor: default;
  }
  .drawer {
    position: fixed;
    top: 0;
    right: 0;
    bottom: 0;
    width: min(600px, 100vw);
    z-index: 21;
    display: flex;
    flex-direction: column;
    background: var(--surface);
    border-left: 1px solid var(--line);
    box-shadow: var(--shadow-lg);
  }
  .loading {
    padding: 24px;
    color: var(--ink-3);
  }
  header {
    padding: 14px 20px 14px;
    border-bottom: 1px solid var(--line);
  }
  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin: -4px -8px 2px 0;
  }
  .type {
    font-size: 12px;
    font-weight: 500;
    color: var(--teal);
  }
  h2 {
    font-size: 19px;
    font-weight: 600;
    line-height: 1.25;
  }
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
    margin-top: 6px;
    font-size: 13px;
    color: var(--ink-2);
  }
  .facts span {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .scroll {
    flex: 1;
    overflow-y: auto;
    padding: 16px 20px 24px;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .state {
    display: grid;
    grid-template-columns: 0.8fr 1.3fr auto;
    gap: 12px;
    align-items: end;
  }
  .snooze {
    display: flex;
    gap: 4px;
    height: 32px;
    align-items: center;
  }
  .late {
    font-style: normal;
    color: var(--red);
    font-weight: 600;
    margin-left: 4px;
  }
  .chips {
    display: flex;
    gap: 6px;
    margin-top: -8px;
  }
  .presets {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .presets .active {
    background: var(--teal);
    border-color: var(--teal);
    color: #fff;
  }
  .steps,
  .cands,
  .log {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
  }
  .steps {
    gap: 8px;
  }

  .plan {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
  }
  .down {
    display: grid;
    place-items: center;
    height: 22px;
    color: var(--line-strong);
  }
  .down.lit {
    color: var(--green);
  }
  .down path {
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .pnode {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 8px 10px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
    background: var(--surface);
  }
  .pnode.done {
    border-color: #b9d8c3;
    background: #f3f9f4;
  }
  .pnode.current {
    border: 2px solid var(--teal);
    background: var(--teal-soft);
  }
  .pnode.skipped,
  .pnode.later {
    border-style: dashed;
    background: var(--surface-2);
  }
  .pnode.skipped {
    opacity: 0.65;
  }
  .pnode.later {
    opacity: 0.45;
  }
  .pnode.later:hover,
  .pnode.later:focus-within {
    opacity: 1;
  }
  .later-end {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .pnode.later .plink {
    visibility: hidden;
  }
  .pnode.later:hover .plink,
  .pnode.later:focus-within .plink {
    visibility: visible;
  }
  .plinked {
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 0;
    border: 0;
    background: none;
    font-size: 12px;
    color: var(--orange);
    cursor: pointer;
    text-align: left;
  }
  .plinked:hover {
    text-decoration: underline;
  }
  .add-plan {
    display: flex;
    gap: 6px;
    margin: 10px 0 8px;
  }
  .add-plan input {
    flex: 1;
  }
  .targets {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: 0;
    padding: 0;
    border: 0;
    font-size: 13px;
  }
  .targets legend {
    margin-bottom: 4px;
    font-size: 12px;
    color: var(--ink-2);
  }
  .pnode-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: 24px;
  }
  .stage-text {
    color: var(--ink-2);
  }
  .pnode.current .stage-text {
    font-weight: 600;
    color: var(--teal);
  }
  .pnode.later .stage-text {
    color: var(--ink-3);
  }
  .pnode.skipped .stage-text {
    color: var(--ink-3);
  }
  .pbadge {
    flex: none;
    display: inline-grid;
    place-items: center;
    width: 18px;
    height: 18px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: var(--green);
    color: #fff;
    cursor: pointer;
  }
  .pbadge:disabled {
    cursor: default;
  }
  .plock {
    flex: none;
    color: var(--ink-3);
  }
  .plink {
    flex: none;
    padding: 0;
    border: 0;
    background: none;
    font-size: 12px;
    color: var(--teal-2);
    cursor: pointer;
  }
  .stage-note {
    font-size: 12px;
    color: var(--green);
  }
  .pnode.skipped .stage-note {
    color: var(--ink-3);
  }
  .stage-buttons {
    display: flex;
    flex: none;
    gap: 6px;
  }
  .steps .done {
    color: var(--ink-3);
    text-decoration: line-through;
  }
  .due {
    margin-left: 6px;
    font-size: 12px;
    color: var(--ink-3);
  }
  .due.late {
    color: var(--red);
  }
  .by {
    margin-left: 6px;
    font-size: 11px;
    color: var(--ink-3);
    border: 1px solid var(--line);
    border-radius: 4px;
    padding: 0 4px;
  }
  .add {
    display: flex;
    gap: 6px;
  }
  .add input {
    flex: 1;
    height: 28px;
  }
  .cands {
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  .cands li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 10px;
    border-top: 1px solid var(--line);
  }
  .cands li:first-child {
    border-top: 0;
  }
  .rank {
    width: 18px;
    color: var(--ink-3);
    font-size: 12px;
  }
  .name {
    flex: 1;
  }
  .pill {
    height: 24px;
    border-radius: 12px;
    font-size: 12px;
    font-weight: 500;
    border-color: transparent;
    background: #efece4;
    padding: 0 6px;
  }
  .pill.amber {
    background: var(--amber-soft);
    color: var(--amber);
  }
  .pill.red {
    background: var(--red-soft);
    color: var(--red);
  }
  .pill.green {
    background: var(--green-soft);
    color: var(--green);
  }
  .log li {
    display: flex;
    gap: 10px;
    padding: 0 0 14px;
    position: relative;
  }
  .log li:not(:last-child)::before {
    content: "";
    position: absolute;
    left: 13px;
    top: 28px;
    bottom: 2px;
    width: 1px;
    background: var(--line);
  }
  .dot {
    flex: none;
    width: 27px;
    height: 27px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--teal-soft);
    color: var(--teal);
  }
  .entry {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding-top: 3px;
  }
  .what {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 8px;
  }
  .what strong {
    font-weight: 600;
  }
  .what .muted {
    font-size: 12.5px;
  }
  .entry p {
    color: var(--ink-2);
  }
  .link {
    align-self: flex-start;
    border: 0;
    background: none;
    padding: 0;
    color: var(--teal-2);
    font-size: 12.5px;
    cursor: pointer;
  }
  blockquote {
    margin: 2px 0 0;
    padding: 6px 10px;
    border-left: 2px solid var(--line-strong);
    background: var(--surface-2);
    color: var(--ink-2);
    font-size: 13px;
  }
  .closed {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    padding: 12px;
    border-radius: var(--radius);
    background: var(--green-soft);
  }
  .closed p {
    width: 100%;
  }
  footer {
    display: flex;
    gap: 8px;
    padding: 12px 20px;
    border-top: 1px solid var(--line);
  }
  footer .spacer {
    flex: 1;
  }
  .resolve {
    display: flex;
    gap: 8px;
    width: 100%;
  }
  .resolve input {
    flex: 1;
  }
  .error {
    color: var(--red);
  }
</style>
