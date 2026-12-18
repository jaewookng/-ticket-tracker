<script lang="ts">
  import type { VoiceStatus } from "../lib/types";
  import Icon from "./Icon.svelte";

  let { status, level, now, onstop }: { status: VoiceStatus; level: number; now: number; onstop: (keep: boolean) => void } =
    $props();

  const elapsed = $derived.by(() => {
    if (!status.started_at) return "";
    const secs = Math.max(0, Math.floor((now - new Date(status.started_at).getTime()) / 1000));
    return `${Math.floor(secs / 60)}:${String(secs % 60).padStart(2, "0")}`;
  });
  const bars = $derived([0.3, 0.6, 0.9, 1, 0.8, 0.5, 0.3].map((f) => Math.max(0.12, Math.min(1, level * 6 * f))));
</script>

<div class="bar" class:call={status.mode === "call"} role="status">
  {#if status.transcribing}
    <span class="spin"></span>
    <span>Turning that into text…</span>
  {:else if status.mode === "call"}
    <span class="rec"></span>
    <strong>Recording call</strong>
    <span class="time">{elapsed}</span>
    <div class="meter">{#each bars as b, i (i)}<span style:transform="scaleY({b})"></span>{/each}</div>
    <button class="btn small" onclick={() => onstop(true)}><Icon name="stop" size={12} fill /> Stop</button>
    <button class="btn small ghost" onclick={() => onstop(false)}>Discard</button>
  {:else}
    <Icon name="mic" />
    <strong>Listening</strong>
    <div class="meter">{#each bars as b, i (i)}<span style:transform="scaleY({b})"></span>{/each}</div>
    <span class="muted">Let go of the keys when you're done</span>
  {/if}
</div>

<style>
  .bar {
    position: fixed;
    left: 50%;
    bottom: 20px;
    transform: translateX(-50%);
    z-index: 30;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 44px;
    padding: 0 10px 0 16px;
    border-radius: 22px;
    background: var(--ink);
    color: #fff;
    box-shadow: var(--shadow-lg);
  }
  .bar .muted {
    color: #b8c0bb;
    padding-right: 6px;
  }
  .call strong {
    color: #ff8a80;
  }
  .rec {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: #ff4b3e;
  }
  .time {
    font-variant-numeric: tabular-nums;
    color: #d6dcd8;
  }
  .meter {
    display: flex;
    align-items: center;
    gap: 3px;
    height: 20px;
  }
  .meter span {
    width: 3px;
    height: 20px;
    border-radius: 2px;
    background: #9fd6cf;
    transform-origin: center;
    transition: transform 0.12s;
  }
  .call .meter span {
    background: #ff8a80;
  }
  .btn.ghost {
    color: #d6dcd8;
  }
  .spin {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    border: 2px solid #5d6b64;
    border-top-color: #fff;
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
