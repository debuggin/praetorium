<script lang="ts">
  // Light or dark, of the pages or of the boards, wherever one is. The button shows what is set and opens the three that
  // there are.
  import Icon from './Icon.svelte'
  import { popover } from '../lib/layers.svelte.ts'
  import { light, ways } from '../lib/light.svelte.ts'
  let { named = false }: { /** With its name beside the sign, as the other buttons in the bar of a board. */ named?: boolean } = $props()
  let menu: HTMLDivElement
  function choose(key: string) {
    light.choose(key)
    menu.hidePopover()
  }
  const name = $derived(ways.find(({ key }) => key === light.set)!.name)
</script>

<button class={named ? 'pill' : 'open'} popovertarget="light" data-tip="Light or dark: {name}" aria-label="Light or dark: {name}"><Icon name={light.set} size={named ? 16 : 20} />{#if named}{name}{/if}</button>
<div class="card menu" id="light" popover bind:this={menu} {@attach popover('light')} role="group" aria-label="Light or dark">
  {#each ways as { key, name } (key)}
    <button class="row" aria-pressed={light.set === key} aria-current={light.set === key || undefined} onclick={() => choose(key)}><Icon name={key} size={16} />{name}</button>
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
  .pill { anchor-name: --light }
  .pill + .menu { position-anchor: --light }
  .menu {
    width: 176px;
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
