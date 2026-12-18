<script lang="ts">
  import { onMount } from "svelte";
  import Board from "./components/Board.svelte";
  import ConfirmCard from "./components/ConfirmCard.svelte";
  import EndOfDay from "./components/EndOfDay.svelte";
  import PlanLanes from "./components/PlanLanes.svelte";
  import Icon from "./components/Icon.svelte";
  import ListeningBar from "./components/ListeningBar.svelte";
  import NewTicket from "./components/NewTicket.svelte";
  import SettingsDialog from "./components/Settings.svelte";
  import TicketDetail from "./components/TicketDetail.svelte";
  import TypeMemo from "./components/TypeMemo.svelte";
  import { errorText, getApi, type Api } from "./lib/api";
  import { fmtTime } from "./lib/format";
  import type { Board as BoardData, BoardCard, MemoDraft, Settings, VoiceStatus } from "./lib/types";

  let api = $state<Api | null>(null);
  let board = $state<BoardData | null>(null);
  let settings = $state<Settings | null>(null);
  let now = $state(Date.now());
  let query = $state("");
  let selectedId = $state<number | null>(null);
  let dialog = $state<"new" | "type" | "settings" | "eod" | null>(null);
  let draft = $state<{ memo: MemoDraft; source: "voice" | "manual"; key: number } | null>(null);
  let voice = $state<VoiceStatus | null>(null);
  let level = $state(0);
  let toasts = $state<{ id: number; text: string; tone: "ok" | "error" }[]>([]);
  let loadError = $state("");
  let searchEl: HTMLInputElement | undefined = $state();
  let toastId = 0;
  let view = $state<"board" | "plans">(localStorage.getItem("tt-view") === "plans" ? "plans" : "board");
  let version = $state(0);
  let settingsTab = $state<"followups" | "voice" | "recording" | "ai" | "wellsky" | "privacy">("followups");

  const allCards = $derived<BoardCard[]>(
    board ? [...board.overdue, ...board.ready, ...board.blocked, ...board.working] : [],
  );
  const nextShift = $derived(
    allCards
      .map((c) => c.ticket.shift_start)
      .filter((s): s is string => !!s && new Date(s).getTime() > now)
      .sort()[0] ?? null,
  );
  const recordingCall = $derived(voice?.active && voice.mode === "call");

  function toast(text: string, tone: "ok" | "error" = "ok") {
    const id = ++toastId;
    toasts.push({ id, text, tone });
    setTimeout(() => (toasts = toasts.filter((t) => t.id !== id)), tone === "error" ? 7000 : 3500);
  }

  async function refresh() {
    if (!api) return;
    try {
      board = await api.getBoard();
      version++;
      loadError = "";
    } catch (e) {
      loadError = errorText(e);
    }
  }

  onMount(() => {
    const offs: (() => void)[] = [];
    const tick = setInterval(() => {
      if (api) now = api.now();
    }, 15_000);
    const fast = setInterval(() => {
      if (api && voice?.active) now = api.now();
    }, 1000);
    getApi().then(async (a) => {
      api = a;
      now = a.now();
      await refresh();
      settings = await a.getSettings().catch(() => null);
      voice = await a.voiceStatus().catch(() => null);
      offs.push(await a.on("board-changed", () => refresh()));
      offs.push(await a.on<VoiceStatus>("voice-state", (s) => (voice = s)));
      offs.push(await a.on<number>("voice-level", (l) => (level = l)));
      offs.push(
        await a.on<MemoDraft>("memo-draft", (memo) => {
          dialog = null;
          draft = { memo, source: "voice", key: Date.now() };
        }),
      );
      offs.push(await a.on<{ message: string }>("voice-error", (p) => toast(p.message, "error")));
      offs.push(await a.on("voice-discarded", () => toast("Recording thrown away. Nothing was saved.")));
      offs.push(await a.on("open-type-memo", () => (dialog = "type")));
      if (a.demo) showScene(new URLSearchParams(location.search).get("scene"));
    });
    return () => {
      clearInterval(tick);
      clearInterval(fast);
      offs.forEach((f) => f());
    };
  });

  function onkeydown(e: KeyboardEvent) {
    const typing = ["INPUT", "TEXTAREA", "SELECT"].includes((e.target as HTMLElement).tagName);
    if (typing || dialog || draft || e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.key === "n" || e.key === "N") {
      e.preventDefault();
      dialog = "new";
    } else if (e.key === "v" || e.key === "V") {
      e.preventDefault();
      setView(view === "board" ? "plans" : "board");
    } else if (e.key === "/") {
      e.preventDefault();
      searchEl?.focus();
    }
  }

  function setView(v: "board" | "plans") {
    view = v;
    localStorage.setItem("tt-view", v);
  }

  async function toggleCall() {
    if (!api) return;
    try {
      if (recordingCall) await api.stopRecording(true);
      else await api.startCallRecording();
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  async function stopVoice(keep: boolean) {
    try {
      await api?.stopRecording(keep);
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  /** Browser preview only: opens a screen by name, for screenshots. */
  function showScene(scene: string | null) {
    if (!scene) return;
    const [name, arg] = scene.split(":");
    const hook = (window as unknown as { __tt: { sampleDraft(t: string): MemoDraft } }).__tt;
    if (name === "plans") {
      view = "plans";
      if (arg) selectedId = Number(arg);
    } else if (name === "detail") selectedId = Number(arg);
    else if (name === "confirm")
      draft = {
        memo: hook.sampleDraft(
          "Called Omar about Mrs. Alder's Friday 8 AM, left a voicemail, try Keisha next, check back at 3",
        ),
        source: "voice",
        key: 1,
      };
    else if (name === "settings") {
      settingsTab = (arg as typeof settingsTab) || "followups";
      dialog = "settings";
    } else if (name === "eod" || name === "type" || name === "new") dialog = name;
  }

  const overdueCount = $derived(board?.overdue.length ?? 0);
</script>

<svelte:window {onkeydown} />

<div class="shell">
  <header class="topbar">
    <div class="brand">
      <span class="logo" aria-hidden="true"><Icon name="check" size={14} /></span>
      <h1>Ticket Tracker</h1>
      {#if api?.demo}<span class="chip orange">Sample data</span>{/if}
    </div>

    <div class="views" role="tablist" aria-label="View">
      <button role="tab" aria-selected={view === "board"} class:on={view === "board"} onclick={() => setView("board")}>
        <Icon name="board" size={15} /> Board
      </button>
      <button role="tab" aria-selected={view === "plans"} class:on={view === "plans"} onclick={() => setView("plans")}>
        <Icon name="plan" size={15} /> Plans
      </button>
    </div>

    <div class="summary">
      {#if board}
        <span><strong>{allCards.length}</strong> open</span>
        {#if overdueCount}<span class="red"><strong>{overdueCount}</strong> overdue</span>{/if}
        {#if nextShift}<span class="next">Next shift {fmtTime(nextShift)}</span>{/if}
      {/if}
    </div>

    <label class="search">
      <Icon name="search" size={15} />
      <input type="search" placeholder="Search tickets" bind:value={query} bind:this={searchEl} />
      {#if !query}<kbd>/</kbd>{/if}
    </label>

    <div class="actions">
      <button class="btn primary" onclick={() => (dialog = "new")} title="New ticket (N)">
        <Icon name="plus" /> New ticket
      </button>
      <button class="btn" onclick={() => (dialog = "type")} title="Type memo">
        <Icon name="keyboard" /> <span class="label">Type memo</span>
      </button>
      <button class="btn" class:recording={recordingCall} onclick={toggleCall}>
        <Icon name={recordingCall ? "stop" : "record"} fill={!recordingCall} />
        {recordingCall ? "Stop recording" : "Record call"}
      </button>
      <button class="btn" onclick={() => (dialog = "eod")} title="End of day">
        <Icon name="moon" /> <span class="label">End of day</span>
      </button>
      <button class="btn icon" onclick={() => ((settingsTab = "followups"), (dialog = "settings"))} aria-label="Settings" title="Settings">
        <Icon name="settings" />
      </button>
    </div>
  </header>

  <main>
    {#if loadError}
      <div class="problem">
        <p>{loadError}</p>
        <button class="btn" onclick={refresh}>Try again</button>
      </div>
    {:else if board}
      {#if view === "plans" && api}
        <PlanLanes {api} {now} {query} {selectedId} {version} onopen={(id) => (selectedId = id)} onchange={refresh} />
      {:else}
        <Board {board} {now} {query} {selectedId} onopen={(id) => (selectedId = id)} />
      {/if}
    {/if}
  </main>

  <footer class="hint">
    <span><kbd>{settings?.ptt_shortcut ?? "Ctrl+Alt+Space"}</kbd> hold to log by voice</span>
    <span><kbd>{settings?.type_shortcut ?? "Ctrl+Alt+Shift+Space"}</kbd> type a memo</span>
    <span><kbd>N</kbd> new ticket</span>
    <span><kbd>V</kbd> board or plans</span>
  </footer>
</div>

{#if api && selectedId !== null}
  <TicketDetail
    {api}
    id={selectedId}
    {now}
    onclose={() => (selectedId = null)}
    onchanged={refresh}
    onopen={(id) => (selectedId = id)}
  />
{/if}

{#if api && dialog === "new"}
  <NewTicket
    {api}
    onclose={() => (dialog = null)}
    oncreated={(t) => {
      dialog = null;
      refresh();
      selectedId = t.id;
    }}
  />
{/if}
{#if api && dialog === "type"}
  <TypeMemo
    {api}
    onclose={() => (dialog = null)}
    ondraft={(memo) => {
      dialog = null;
      draft = { memo, source: "manual", key: Date.now() };
    }}
  />
{/if}
{#if api && dialog === "settings"}
  <SettingsDialog
    {api}
    initialTab={settingsTab}
    onclose={() => (dialog = null)}
    onsaved={(s) => {
      settings = s;
      dialog = null;
      toast("Settings saved");
    }}
  />
{/if}
{#if api && dialog === "eod"}
  <EndOfDay {api} onclose={() => (dialog = null)} />
{/if}

{#if api && draft}
  {#key draft.key}
    <ConfirmCard
      {api}
      draft={draft.memo}
      source={draft.source}
      cards={allCards}
      onclose={() => (draft = null)}
      onsaved={(msg) => {
        draft = null;
        toast(msg);
        refresh();
      }}
    />
  {/key}
{/if}

<!-- A call recording shows in the red badge window and the top bar instead. -->
{#if voice && ((voice.active && voice.mode === "memo") || voice.transcribing)}
  <ListeningBar status={voice} {level} {now} onstop={stopVoice} />
{/if}

<div class="toasts" aria-live="polite">
  {#each toasts as t (t.id)}
    <div class="toast" class:error={t.tone === "error"}>{t.text}</div>
  {/each}
</div>

<style>
  .shell {
    height: 100%;
    display: grid;
    grid-template-rows: auto 1fr auto;
    grid-template-columns: minmax(0, 1fr);
  }
  .topbar {
    display: flex;
    align-items: center;
    gap: 18px;
    padding: 10px 20px;
    background: var(--surface);
    border-bottom: 1px solid var(--line);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .logo {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 6px;
    background: var(--teal);
    color: #fff;
  }
  h1 {
    font-size: 15px;
    font-weight: 600;
    white-space: nowrap;
  }
  .views {
    display: flex;
    padding: 2px;
    gap: 2px;
    border-radius: var(--radius-sm);
    background: var(--paper);
    border: 1px solid var(--line);
  }
  .views button {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 10px;
    border: 0;
    border-radius: 5px;
    background: transparent;
    font: inherit;
    font-size: 13px;
    color: var(--ink-2);
    white-space: nowrap;
    cursor: pointer;
  }
  .views button.on {
    background: var(--surface);
    color: var(--ink);
    font-weight: 600;
    box-shadow: var(--shadow);
  }
  .summary {
    display: flex;
    gap: 14px;
    font-size: 13px;
    color: var(--ink-2);
    white-space: nowrap;
  }
  .summary strong {
    color: var(--ink);
  }
  .summary .red,
  .summary .red strong {
    color: var(--red);
  }
  .search {
    flex: 1 1 320px;
    min-width: 120px;
    max-width: 320px;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 8px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
    background: var(--surface-2);
    color: var(--ink-3);
  }
  .search:focus-within {
    border-color: var(--teal-2);
    background: var(--surface);
  }
  .search input {
    flex: 1;
    border: 0;
    height: 28px;
    padding: 0;
    background: transparent;
    color: var(--ink);
    box-shadow: none;
  }
  .actions {
    margin-left: auto;
    display: flex;
    gap: 8px;
  }
  main {
    min-height: 0;
  }
  /* Narrower windows: drop the extras before anything gets cut off. */
  @media (max-width: 1480px) {
    .summary .next {
      display: none;
    }
  }
  @media (max-width: 1380px) {
    .actions .label {
      display: none;
    }
  }
  .problem {
    margin: 40px auto;
    max-width: 480px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 12px;
  }
  .hint {
    display: flex;
    gap: 20px;
    padding: 7px 20px;
    border-top: 1px solid var(--line);
    font-size: 12px;
    color: var(--ink-3);
    background: var(--surface-2);
  }
  .toasts {
    position: fixed;
    right: 20px;
    bottom: 48px;
    z-index: 60;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .toast {
    padding: 10px 14px;
    border-radius: var(--radius-sm);
    background: var(--ink);
    color: #fff;
    box-shadow: var(--shadow-lg);
    max-width: 360px;
  }
  .toast.error {
    background: var(--red);
  }
</style>
