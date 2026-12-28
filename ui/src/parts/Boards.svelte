<script lang="ts">
  import { tick } from 'svelte'
  import { address, boards, fresh, local, widgetOrigin, type Board } from '../lib/boards.svelte.ts'
  import { route } from '../lib/route.svelte.ts'
  import Icon from './Icon.svelte'

  const base = widgetOrigin === location.origin ? '' : widgetOrigin + '/'
  let box: HTMLDialogElement
  let field = $state<HTMLInputElement>()
  let mode = $state<'choose' | 'make' | 'rename' | 'remove'>('choose')
  let was = $state.raw<Board | null>(null)
  let name = $state('')
  let error = $state('')
  async function show(next: typeof mode) {
    was = boards.current ?? null
    mode = next
    name = next === 'rename' ? was!.name : ''
    error = ''
    await tick()
    if (!box.open) box.showModal()
    field?.select()
  }
  async function save(board: Board | null) {
    try {
      await boards.save(mode === 'make' ? null : was, board)
      box.close()
      route.go(board ? address(board.id) : '#/board')
    } catch (e) {
      error = (e as Error).message
    }
  }
</script>

<button class="pill" aria-label="Boards" onclick={() => show('choose')}><Icon name="board" />Boards</button>
<dialog class="card" aria-label="Boards" bind:this={box}>
  <header><h1>Boards</h1><button class="pill push" aria-label="Close boards" onclick={() => box.close()}><Icon name="close" /></button></header>
  {#if mode === 'choose'}
    <div class="scroll">
      {#each boards.all as board (board.id)}
        <a class="row" href={base + address(board.id)} aria-current={board.id === boards.id ? 'page' : undefined} onclick={() => box.close()}>
          <Icon name="board" /><span class="cut">{board.name}</span>
        </a>
      {:else}
        <p class="quiet">No saved boards.</p>
      {/each}
    </div>
    {#if local}
      <div class="bar">
        <button class="pill on" onclick={() => show('make')}>New board</button>
        {#if was}
          <button class="pill" onclick={() => show('rename')}>Rename</button>
          <button class="pill" onclick={() => show('remove')}>Remove</button>
        {/if}
      </div>
      {#if was}
        <button class="row" aria-pressed={was.main} disabled={boards.saving} onclick={() => save({ ...was!, main: !was!.main })}>
          Open in main window <span class="push">{was.main ? 'On' : 'Off'}</span>
        </button>
      {/if}
    {/if}
  {:else if mode === 'remove'}
    <p>Remove {was?.name} and its arrangement?</p>
    <div class="bar">
      <button class="pill" onclick={() => show('choose')}>Cancel</button>
      <button class="pill on" disabled={boards.saving} onclick={() => save(null)}>Remove board</button>
    </div>
  {:else}
    <form onsubmit={(event) => { event.preventDefault(); save(mode === 'make' ? fresh(name) : { ...was!, name: name.trim() }) }}>
      <label>Board name<input class="field" required bind:this={field} bind:value={name} /></label>
      <div class="bar">
        <button type="button" class="pill" onclick={() => show('choose')}>Cancel</button>
        <button class="pill on" disabled={!name.trim() || boards.saving}>{mode === 'make' ? 'Create board' : 'Save name'}</button>
      </div>
    </form>
  {/if}
  {#if error || boards.error}<p role="alert">{error || boards.error}</p>{/if}
</dialog>

<style>
  dialog { width: min(420px, 94vw); color: var(--ink); padding: 20px; overflow-wrap: anywhere }
  dialog::backdrop { background: color-mix(in srgb, var(--ground) 72%, transparent) }
  .scroll { max-height: 44dvh }
  .row { display: flex; width: 100%; min-height: 44px; align-items: center; gap: 10px; border-radius: var(--radius-in); padding: 0 12px }
  .pill { height: 44px; flex: none }
  input { width: 100%; margin-top: 8px; height: 44px }
  .bar { margin-block: 18px 10px }
  p[role=alert] { color: var(--red) }
</style>
