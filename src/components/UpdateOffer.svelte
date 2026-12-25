<script lang="ts">
  import { onMount } from "svelte";
  import type { Api } from "../lib/api";
  import type { About, Update } from "../lib/types";

  // A button in the status bar when there is a newer version, and a dialog that installs it.
  let { api }: { api: Api } = $props();
  let about = $state<About | null>(null);
  let found = $state<Update | null>(null);
  let open = $state(false);
  let installing = $state(false);
  let status = $state("");
  const HOUR = 3_600_000;

  async function look(asked: boolean) {
    try {
      if (asked) status = "Looking…";
      found = await api.checkUpdate(asked);
      if (asked) status = found ? "" : "This is the newest version.";
    } catch (e) {
      // Only said when the user asked: being offline is not news.
      if (asked) status = String(e);
    }
  }

  async function install() {
    installing = true;
    try {
      await api.installUpdate((percent) => (status = percent == null ? "Downloading…" : `Downloading ${percent}%`));
    } catch (e) {
      status = String(e);
      installing = false;
    }
  }

  onMount(() => {
    void api.aboutUpdates().then(async (a) => {
      about = a;
      await look(false);
    });
    const timer = setInterval(() => void look(false), HOUR);
    return () => clearInterval(timer);
  });
</script>

<button class="quiet" onclick={() => (open = true)}>
  {found ? `Update to ${found.version}` : `Version ${about?.version ?? ""}`}
</button>

{#if open}
  <div class="backdrop">
    <div class="panel" role="dialog" aria-modal="true" aria-label="Updates">
      <h2>Updates</h2>
      {#if !about?.able}
        <p>This build can't update itself.</p>
      {:else}
        {#if found}
          <p><strong>Version {found.version} is available.</strong></p>
          <pre>{found.notes}</pre>
          <p class="muted">Signal Desk closes and starts again.</p>
          <button class="primary" disabled={installing} onclick={install}>Install and Restart</button>
        {:else}
          <button onclick={() => look(true)}>Look now</button>
        {/if}
        <p>
          <label>
            <input type="checkbox" checked={about.auto} onchange={(e) => api.setAutoUpdate(e.currentTarget.checked)} />
            Look for updates once a day
          </label>
        </p>
        <p role="status">{status}</p>
      {/if}
      <button disabled={installing} onclick={() => (open = false)}>Close</button>
    </div>
  </div>
{/if}

<style>
  .backdrop { position: fixed; inset: 0; display: grid; place-items: center; background: rgb(0 0 0 / 0.5); z-index: 10; }
  .panel { width: 420px; max-height: 80vh; white-space: normal; font-size: 13px; }
  pre { white-space: pre-wrap; max-height: 200px; overflow: auto; }
</style>
