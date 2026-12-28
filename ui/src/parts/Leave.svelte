<script lang="ts">
  // While a board is arranged: that lies over the board, and whoever leaves with something moved is asked first.
  import { boards } from '../lib/boards.svelte.ts'
  import { onTop } from '../lib/layers.svelte.ts'
  let box = $state<HTMLDialogElement>()
  onTop('arrange', () => true, { hide: () => boards.cancel(), loses: () => boards.changed, ask: (go) => boards.leave(go) })
  onTop('leave', () => !!boards.leaving, { hide: () => (boards.leaving = null) })
  $effect(() => box?.showModal())
  function leave() {
    const go = boards.leaving?.go
    boards.cancel()
    go?.()
  }
  async function save() {
    const go = boards.leaving?.go
    if (await boards.done()) go?.()
    else boards.leaving = null
  }
</script>

<svelte:window onbeforeunload={(event) => boards.changed && event.preventDefault()} />

{#if boards.leaving}
  <dialog class="card" bind:this={box} aria-label="Leave without saving?" onclose={() => (boards.leaving = null)}>
    <h1>Leave without saving?</h1>
    <p>The new arrangement of {boards.draft?.name} is not saved yet.</p>
    <div class="bar">
      <button class="pill" onclick={() => (boards.leaving = null)}>Go on arranging</button>
      <button class="pill" disabled={boards.saving} onclick={leave}>Discard</button>
      <button class="pill on" disabled={boards.saving} onclick={save}>Save</button>
    </div>
  </dialog>
{/if}

<style>
  dialog { width: min(420px, 94vw); padding: 20px; color: var(--ink); overflow-wrap: anywhere }
  dialog::backdrop { background: color-mix(in srgb, var(--ground) 72%, transparent) }
  p { margin-top: 8px }
  .bar { margin-top: 18px }
  .pill { height: 44px }
</style>
