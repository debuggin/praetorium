<script lang="ts">
  // The one tooltip. A text that is cut shows itself whole, and what has something more to say in `data-tip` says it:
  // under the pointer, for what the keyboard is on, and after a long touch. It stands below what the hand is on.
  import { tip } from '../lib/tip.svelte.ts'
  import Keys from './Keys.svelte'
  let element: HTMLElement
  let high = $state(0)
  let wide = $state(0)
  const place = $derived.by(() => {
    if (!tip.box) return { x: 0, y: 0 }
    const { x, y, h } = tip.box
    const below = y + h + 6
    return { x: Math.max(8, Math.min(x, innerWidth - wide - 8)), y: below + high + 8 <= innerHeight || y - high - 6 < 8 ? below : y - high - 6 }
  })
  // In the top layer it also stands over the search, which is a dialog.
  $effect(() => {
    element.hidePopover()
    if (tip.box) element.showPopover()
  })
</script>

<svelte:document
  onpointerover={tip.over} onpointerdown={tip.down} onpointerup={tip.up} onpointercancel={tip.gone} onpointermove={tip.move}
  onfocusin={tip.focus} onfocusout={tip.gone} onkeydown={(event) => event.key === 'Escape' && tip.gone()} onscrollcapture={tip.gone} oncontextmenucapture={tip.instead} onclickcapture={tip.instead} />
<div bind:this={element} popover="manual" role="tooltip" class="tip" bind:offsetHeight={high} bind:offsetWidth={wide} style:left="{place.x}px" style:top="{place.y}px">
  {#if tip.shortcut}
    {const [name, ...more] = $derived(tip.text.split('\n'))}
    <span>{name}</span><Keys keys={tip.shortcut} />{#if more.length}<span>{more.join('\n')}</span>{/if}
  {:else}{tip.text}{/if}
</div>

<style>
  .tip {
    position: fixed;
    inset: auto;
    margin: 0;
    max-width: min(560px, calc(100vw - 16px));
    max-height: 60vh;
    overflow: hidden;
    padding: 8px 12px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-in);
    background: var(--raised);
    color: var(--ink);
    font-size: 12.5px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    pointer-events: none;
  }
  .tip:popover-open {
    display: grid;
    gap: 5px;
  }
</style>
