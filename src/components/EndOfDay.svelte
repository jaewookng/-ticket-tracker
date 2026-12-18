<script lang="ts">
  import type { Api } from "../lib/api";
  import { errorText } from "../lib/api";
  import { handoffText } from "../lib/handoff";
  import Icon from "./Icon.svelte";

  let { api, onclose }: { api: Api; onclose: () => void } = $props();

  let text = $state("");
  let error = $state("");
  let copied = $state(false);

  $effect(() => {
    api
      .endOfDay()
      .then((eod) => (text = handoffText(eod, api.now())))
      .catch((e) => (error = errorText(e)));
  });

  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
      setTimeout(() => (copied = false), 2000);
    } catch (e) {
      error = errorText(e);
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose()} />

<div class="scrim"></div>
<div class="modal eod" role="dialog" aria-modal="true" aria-labelledby="eod-title">
  <header>
    <h2 id="eod-title">End of day handoff</h2>
    <button class="btn ghost icon" onclick={onclose} aria-label="Close"><Icon name="x" /></button>
  </header>
  <div class="body">
    <p class="muted">Paste this wherever after-hours or tomorrow's you will read it. Edit freely; nothing here is saved.</p>
    <textarea rows="16" bind:value={text}></textarea>
    {#if error}<p class="error">{error}</p>{/if}
  </div>
  <footer>
    <span class="spacer"></span>
    <button class="btn primary" onclick={copy}><Icon name="copy" /> {copied ? "Copied" : "Copy"}</button>
  </footer>
</div>

<style>
  .eod {
    width: min(680px, calc(100vw - 48px));
  }
  textarea {
    font-family: ui-monospace, "Cascadia Mono", Consolas, monospace;
    font-size: 12.5px;
    line-height: 1.5;
  }
  .error {
    color: var(--red);
  }
</style>
