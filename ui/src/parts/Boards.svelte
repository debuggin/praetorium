<script lang="ts">
  import { tick } from 'svelte'
  import { address, boards, cardAddress, fresh, local, widgetOrigin, type Board } from '../lib/boards.svelte.ts'
  import { alone, titles } from '../lib/grid.ts'
  import { onTop } from '../lib/layers.svelte.ts'
  import { copied, copy } from '../lib/picks.svelte.ts'
  import { label } from '../lib/pins.ts'
  import { isPlugin, plugins } from '../lib/plugins.svelte.ts'
  import { route } from '../lib/route.svelte.ts'
  import Icon from './Icon.svelte'

  const base = widgetOrigin === location.origin ? '' : widgetOrigin + '/'
  let box: HTMLDialogElement
  let field = $state<HTMLInputElement>()
  let open = $state(false)
  onTop('boards', () => open, { show: () => show('choose'), hide: () => box.close() })
  let mode = $state<'choose' | 'make' | 'rename' | 'remove' | 'widgets'>('choose')
  let was = $state.raw<Board | null>(null)
  let name = $state('')
  let error = $state('')
  /** Those of plugins, and with what was chosen for them those that the open board has. */
  const cards = $derived([...new Set([...plugins.cards, ...boards.cards.map(({ source }) => source).filter(isPlugin)])])
  /** The board that is open, and each card by itself. */
  const widgets = $derived([
    { name: boards.current?.name ?? 'The six cards', hash: boards.current ? '#/widget/' + boards.id : '#/widget' },
    ...Object.entries(alone).map(([name, source]) => ({ name: titles[source], hash: '#/card/' + name })),
    ...cards.map((source) => ({ name: label(source), hash: cardAddress(source) })),
  ].map(({ name, hash }) => ({ name, href: `${widgetOrigin}/${hash}` })))
  async function show(next: typeof mode) {
    was = boards.current ?? null
    mode = next
    name = next === 'rename' ? was!.name : ''
    error = ''
    await tick()
    if (!box.open) box.showModal()
    open = true
    field?.select()
  }
  async function save(board: Board | null) {
    error = ''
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
<dialog class="card" aria-label="Boards" bind:this={box} onclose={() => (open = false)}>
  <header><h1>Boards</h1><button class="pill push" aria-label="Close boards" onclick={() => box.close()}><Icon name="close" /></button></header>
  {#if mode === 'choose'}
    <div class="scroll">
      {#each boards.all as board (board.id)}
        {const command = $derived(boards.command.replaceAll('{id}', board.id))}
        {const done = $derived(copied.text === command)}
        <div class="board">
          <a class="row" href={base + address(board.id)} aria-current={board.id === boards.id ? 'page' : undefined} onclick={() => box.close()}>
            <Icon name="board" /><span class="cut">{board.name}</span>
          </a>
          {#if local && boards.command}
            <button class={['pill', { done }]} aria-label="Copy command line of {board.name}" onclick={() => copy(command)}>{done ? 'Copied' : 'Copy command'}</button>
          {/if}
        </div>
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
        <button class="pill" onclick={() => show('widgets')}>Widget addresses</button>
      </div>
    {/if}
  {:else if mode === 'widgets'}
    <p class="quiet">For a program that shows a web page as a widget, such as Corsair iCUE. They stay the same.</p>
    <div class="scroll">
    {#each widgets as { name, href } (href)}
      {const done = $derived(copied.text === href)}
      <button class="row widget" aria-label="Copy widget address of {name}" onclick={() => copy(href)}>
        <span class="cut">{name}</span><span class="cut quiet">{href}</span><span class={['push', { on: done }]}>{done ? 'Copied' : 'Copy'}</span>
      </button>
    {/each}
    </div>
    <div class="bar"><button class="pill" onclick={() => show('choose')}>Back</button></div>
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
  .board { display: flex; align-items: center; gap: 6px }
  .board .row { flex: 1; min-width: 0 }
  .board .done { color: var(--ember) }
  .widget { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 0 12px; padding-block: 6px }
  .widget .quiet { grid-area: 2 / 1; font-size: 12.5px }
  .widget .push { grid-area: 1 / 2 / 3 / 3; align-self: center }
  .widget .on { color: var(--ember) }
  .widget:hover { background: var(--raised) }
  .pill { height: 44px; flex: none }
  input { width: 100%; margin-top: 8px; height: 44px }
  .bar { margin-block: 18px 10px; flex-wrap: wrap }
  p[role=alert] { color: var(--red) }
</style>
