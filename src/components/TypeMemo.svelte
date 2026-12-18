<script lang="ts">
  import type { Api } from "../lib/api";
  import { errorText } from "../lib/api";
  import type { MemoDraft } from "../lib/types";

  let {
    api,
    onclose,
    ondraft,
  }: { api: Api; onclose: () => void; ondraft: (d: MemoDraft) => void } = $props();

  let text = $state("");
  let busy = $state(false);
  let error = $state("");

  async function read() {
    const t = text.trim();
    if (!t || busy) return;
    busy = true;
    error = "";
    try {
      ondraft(await api.parseMemo(t));
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape") onclose();
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      read();
    }
  }
</script>

<div class="scrim"></div>
<div class="modal" role="dialog" aria-modal="true" aria-labelledby="type-title">
  <header><h2 id="type-title">Type a memo</h2></header>
  <div class="body">
    <!-- svelte-ignore a11y_autofocus -->
    <textarea
      rows="3"
      bind:value={text}
      {onkeydown}
      autofocus
      placeholder="Called Dana about Mrs. Alder's Friday shift, left voicemail, try Omar next"
    ></textarea>
    <small class="muted">Write it the way you'd say it. You'll check the fields before anything is saved.</small>
    {#if error}<p class="error">{error}</p>{/if}
  </div>
  <footer>
    <span class="spacer"></span>
    <button class="btn ghost" onclick={onclose}>Cancel</button>
    <button class="btn primary" onclick={read} disabled={busy || !text.trim()}>{busy ? "Reading…" : "Read it"}</button>
  </footer>
</div>

<style>
  .error {
    color: var(--red);
  }
</style>
