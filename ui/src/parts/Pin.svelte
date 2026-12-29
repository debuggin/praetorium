<script lang="ts">
  import { boards, local } from '../lib/boards.svelte.ts'
  import { route } from '../lib/route.svelte.ts'
  import Icon from './Icon.svelte'
  let { source }: { source: string } = $props()
  function pin(event: MouseEvent) {
    event.stopPropagation()
    event.preventDefault()
    boards.pin = source
  }
</script>

{#if local && !route.view.startsWith('board') && !boards.bare}
  <button class="pin" type="button" aria-label="Pin to a board" data-tip="Pin to a board" onclick={pin}><Icon name="pin" size={16} /></button>
{/if}

<style>
  .pin {
    display: inline-grid;
    place-items: center;
    flex: none;
    width: 30px;
    height: 26px;
    border-radius: 8px;
    color: var(--ink-3);
    vertical-align: middle;
  }
  .pin:hover { color: var(--ember); background: var(--raised) }
  :global(.hold) > .pin {
    position: absolute;
    top: 50%;
    right: 35px;
    translate: 0 -50%;
    background: var(--raised);
  }
  :global(.panel:has(.tools > .pin) .inner header > .bar:first-child) { padding-right: 150px }
  @media (pointer: coarse) {
    .pin { min-width: 44px; height: 44px }
    :global(.hold) > .pin { right: 48px }
    :global(#app .hold:has(> .pin) > .row) { padding-right: 96px !important }
    :global(#app .panel:has(.tools > .pin) .inner header > .bar:first-child) { padding-right: 200px }
  }
  @media (pointer: coarse) and (min-width: 641px) and (min-height: 501px) {
    /* In a narrow column the two buttons would cover the middle of the task link. */
    :global(#app .column .hold:has(> .pin) > .row) { margin-right: 92px; padding-right: 4px !important }
  }
  @media (max-width: 640px), (max-height: 500px) and (pointer: coarse) {
    :global(.hold:not(.large *)) > .pin, :global(.branch) > .pin { display: none }
    :global(#app .hold:not(.large *):has(> .pin) > .row) { padding-right: 12px !important }
    :global(#app .panel:has(.tools > .pin) .inner header > .bar:first-child) { padding-right: 150px }
  }
</style>
