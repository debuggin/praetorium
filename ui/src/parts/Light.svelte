<script lang="ts">
  // Light or dark: as the system has it, unless one of the two is chosen. The button shows what is set and opens the
  // three that there are.
  import Icon from './Icon.svelte'
  const ways = [
    { key: 'system', name: 'System' },
    { key: 'light', name: 'Light' },
    { key: 'dark', name: 'Dark' },
  ]
  // What was chosen is remembered under this name. Under `theme` the first version wrote light or dark by itself, which nobody
  // had chosen.
  const KEPT = 'light-or-dark'
  localStorage.removeItem('theme')
  const kept = localStorage.getItem(KEPT)
  let set = $state(ways.some(({ key }) => key === kept) ? kept! : 'system')
  const machine = matchMedia('(prefers-color-scheme: light)')
  let light = $state(machine.matches)
  $effect(() => {
    const turn = () => (light = machine.matches)
    machine.addEventListener('change', turn)
    return () => machine.removeEventListener('change', turn)
  })
  $effect(() => {
    document.documentElement.dataset.theme = set === 'system' ? (light ? 'light' : 'dark') : set
  })
  let menu: HTMLDivElement
  function choose(key: string) {
    set = key
    localStorage.setItem(KEPT, key)
    menu.hidePopover()
  }
  const name = $derived(ways.find(({ key }) => key === set)!.name)
</script>

<button class="open" popovertarget="light" data-tip="Light or dark: {name}" aria-label="Light or dark: {name}"><Icon name={set} size={20} /></button>
<div class="card menu" id="light" popover bind:this={menu} role="group" aria-label="Light or dark">
  {#each ways as { key, name } (key)}
    <button class="row" aria-pressed={set === key} aria-current={set === key || undefined} onclick={() => choose(key)}><Icon name={key} size={16} />{name}</button>
  {/each}
</div>

<style>
  .open {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: var(--radius-in);
    color: var(--ink-3);
  }
  .open:hover {
    color: var(--ink);
  }
  .menu {
    position: fixed;
    inset: auto auto 16px 54px;
    width: 176px;
    margin: 0;
    padding: 8px;
    color: var(--ink);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    height: 36px;
    padding: 0 12px;
    border-radius: var(--radius-in);
  }
</style>
