<script lang="ts">
  // The always-on-top window shown while a call is being recorded.
  import { onMount } from "svelte";
  import { getApi, type Api } from "../lib/api";
  import type { VoiceStatus } from "../lib/types";
  import Icon from "./Icon.svelte";

  let api = $state<Api | null>(null);
  let status = $state<VoiceStatus | null>(null);
  let level = $state(0);
  let now = $state(0);

  onMount(() => {
    document.body.classList.add("badge-body");
    const offs: (() => void)[] = [];
    const tick = setInterval(() => (now = api ? api.now() : Date.now()), 500);
    getApi().then(async (a) => {
      api = a;
      now = a.now();
      status = await a.voiceStatus();
      offs.push(await a.on<VoiceStatus>("voice-state", (s) => (status = s)));
      offs.push(await a.on<number>("voice-level", (l) => (level = l)));
    });
    return () => {
      clearInterval(tick);
      offs.forEach((f) => f());
    };
  });

  const elapsed = $derived.by(() => {
    if (!status?.started_at) return "0:00";
    const secs = Math.max(0, Math.floor((now - new Date(status.started_at).getTime()) / 1000));
    return `${Math.floor(secs / 60)}:${String(secs % 60).padStart(2, "0")}`;
  });
  const bars = $derived([0.35, 0.7, 1, 0.6, 0.3].map((f) => Math.max(0.15, Math.min(1, level * 6 * f))));
</script>

<div class="badge" data-tauri-drag-region>
  <span class="dot"></span>
  <div class="text" data-tauri-drag-region>
    <strong>Recording</strong>
    <span>{status?.transcribing ? "Transcribing…" : elapsed}</span>
  </div>
  <div class="meter" aria-hidden="true">
    {#each bars as b, i (i)}<span style:transform="scaleY({b})"></span>{/each}
  </div>
  <button class="stop" onclick={() => api?.stopRecording(true)} title="Stop and transcribe">
    <Icon name="stop" size={14} fill /> Stop
  </button>
  <button class="discard" onclick={() => api?.stopRecording(false)} title="Throw it away">Discard</button>
</div>

<style>
  :global(body.badge-body) {
    background: transparent;
  }
  .badge {
    height: 100vh;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 10px 0 14px;
    background: #2a1715;
    color: #fff;
    border-radius: 12px;
    border: 1px solid #5a2a25;
    user-select: none;
  }
  .dot {
    flex: none;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: #ff4b3e;
    box-shadow: 0 0 0 4px rgba(255, 75, 62, 0.25);
  }
  .text {
    display: flex;
    flex-direction: column;
    line-height: 1.15;
    min-width: 76px;
  }
  .text strong {
    font-weight: 600;
    color: #ff8a80;
  }
  .text span {
    font-variant-numeric: tabular-nums;
    font-size: 13px;
    color: #f1d6d3;
  }
  .meter {
    display: flex;
    align-items: center;
    gap: 3px;
    height: 22px;
    flex: 1;
  }
  .meter span {
    width: 4px;
    height: 22px;
    border-radius: 2px;
    background: #ff8a80;
    transform-origin: center;
    transition: transform 0.12s;
  }
  button {
    height: 30px;
    border-radius: 6px;
    font-weight: 600;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 0 10px;
  }
  .stop {
    border: 0;
    background: #fff;
    color: #b3261e;
  }
  .discard {
    border: 1px solid #7a3a33;
    background: transparent;
    color: #f1d6d3;
  }
</style>
