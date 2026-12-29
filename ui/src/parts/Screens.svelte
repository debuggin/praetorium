<script lang="ts">
  // The screens of this computer, in the bar of a board in Praetorium's own window: a tap on one sends the window there. Only
  // that window knows them, and it says anew what there is whenever that changes.
  /** `key` is what the window calls it, and is not shown. */
  type Screen = { key: string; name: string; width: number; height: number; here: boolean }
  const { praetoriumScreens: ask, praetoriumSend: send } = window as { praetoriumScreens?: () => void; praetoriumSend?: (key: string) => void }
  const hidden = new URLSearchParams(location.search).get('private') === '1'
  let all = $state.raw<Screen[]>([])
  let menu = $state<HTMLDivElement>()
  $effect(() => {
    const told = (event: Event) => (all = (event as CustomEvent<Screen[]>).detail)
    addEventListener('praetoriumscreens', told)
    ask?.()
    return () => removeEventListener('praetoriumscreens', told)
  })
  /** What a monitor calls itself, and its size. Those alike in both are counted, in the order in which they stand. */
  const named = $derived.by(() => {
    const of = (screen: Screen, n: number) => (hidden ? `Screen ${n + 1}` : `${screen.name}, ${screen.width} × ${screen.height}`)
    const names = all.map(of)
    return all.map((screen, n) => {
      const alike = names.filter((name) => name === names[n]).length > 1
      return { ...screen, name: alike ? `${names[n]}, number ${names.slice(0, n + 1).filter((name) => name === names[n]).length}` : names[n] }
    })
  })
  function choose(key: string) {
    menu!.hidePopover()
    send!(key)
  }
</script>

{#if all.length > 1}
  <button class="pill" popovertarget="screens" aria-label="Move to another screen">Screens</button>
  <div class="card menu" id="screens" popover bind:this={menu} role="group" aria-label="Screens" onbeforetoggle={(event) => event.newState === 'open' && ask!()}>
    {#each named as { key, name, here } (key)}
      <button class="row" aria-current={here || undefined} onclick={() => choose(key)}><span class="cut">{name}</span>{#if here}<span class="quiet push">Here</span>{/if}</button>
    {/each}
  </div>
{/if}

<style>
  .pill { height: 44px; flex: none }
  #screens { inset: calc(52px + var(--float)) calc(14px + var(--float)) auto auto; width: min(400px, 94vw) }
  .row { display: flex; align-items: center; gap: 12px; width: 100%; min-height: 44px; padding: 0 12px; border-radius: var(--radius-in) }
</style>
