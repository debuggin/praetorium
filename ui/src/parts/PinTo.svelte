<script lang="ts">
  import { onMount } from 'svelte'
  import { boards, fresh, type Board } from '../lib/boards.svelte.ts'
  import Icon from './Icon.svelte'
  let box: HTMLDialogElement
  let name = $state('')
  let error = $state('')
  onMount(() => box.showModal())
  async function put(board: Board, make = false) {
    try {
      await boards.put(board, make)
    } catch (e) {
      error = (e as Error).message
    }
  }
</script>

<dialog class="card" bind:this={box} aria-label="Pin to a board" onclose={() => (boards.pin = '')}>
  <header><h1>Pin to a board</h1><button class="pill push" aria-label="Cancel pin" onclick={() => box.close()}><Icon name="close" /></button></header>
  <div class="scroll">
    {#each boards.all as board (board.id)}
      {const there = $derived(board.cards?.some((c) => c.source === boards.pin))}
      <button class="row" disabled={there || boards.saving} onclick={() => put(board)}>
        <Icon name={there ? 'done' : 'board'} /><span class="cut">{board.name}</span>{#if there}<span class="quiet push">Pinned</span>{/if}
      </button>
    {/each}
  </div>
  <form onsubmit={(e) => { e.preventDefault(); put(fresh(name), true) }}>
    <input class="field" bind:value={name} placeholder="New board name" aria-label="New board name" required />
    <button class="pill on" disabled={!name.trim() || boards.saving}>Make and pin</button>
  </form>
  {#if error || boards.error}<p role="alert">{error || boards.error}</p>{/if}
</dialog>

<style>
  dialog { color: var(--ink); width: min(420px, 94vw); padding: 20px }
  dialog::backdrop { background: color-mix(in srgb, var(--ground) 72%, transparent) }
  .scroll { max-height: 45dvh }
  form, .row { display: flex; gap: 10px; align-items: center }
  .row { width: 100%; padding: 0 10px; border-radius: var(--radius-in) }
  .row, .pill, .field { height: 44px }
  form { margin-top: 16px }
  .field { flex: 1 }
  p { color: var(--red); padding-top: 10px }
</style>
