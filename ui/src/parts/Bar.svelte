<script lang="ts">
  // The menu of a phone, where the thumb is: the first views, and behind the last button, which is always More, all
  // others. The page itself says at its top which it is.
  import type { Snippet } from 'svelte'
  import { outlined } from '../lib/boards.svelte.ts'
  import { popover } from '../lib/layers.svelte.ts'
  import { intoView } from '../lib/route.svelte.ts'
  import { fine } from '../lib/phone.ts'
  import Icon from './Icon.svelte'
  let { views, now, running, children }: { views: { key: string; name: string; icon?: string; shortcut: string }[]; now: string; running: number; /** What stands below the views. */ children: Snippet } = $props()
  const FIRST = 4
  const further = $derived(views.slice(FIRST))
  const other = $derived(further.some(({ key }) => key === now))
  let sheet = $state<HTMLDivElement>()
  let open = $state(false)
</script>

{#snippet inside(key: string, name: string)}<Icon name={key} size={22} /><span>{name}</span>{#if key === 'agents' && running}<b>{running}</b>{/if}{/snippet}

<nav class="bar" aria-label="Views" inert={outlined}>
  {#each views.slice(0, FIRST) as { key, name, shortcut } (key)}<a class="to" {...intoView(key)} data-tip={fine.current ? name : undefined} data-shortcut={shortcut} aria-current={now === key ? 'page' : undefined}>{@render inside(key, name)}</a>{/each}
  <button class="to" popovertarget="more" aria-current={other ? 'page' : undefined} aria-expanded={open}>{@render inside('dots', 'More')}</button>
</nav>
<div class="card sheet" id="more" popover bind:this={sheet} {@attach popover('more')} ontoggle={(event) => (open = event.newState === 'open')}>
  <nav aria-label="More views">
    {#each further as { key, name, icon, shortcut } (key)}<a class="row" {...intoView(key)} data-tip={fine.current ? name : undefined} data-shortcut={shortcut} aria-current={now === key ? 'page' : undefined} onclick={() => sheet!.hidePopover()}><Icon name={key} size={20} d={icon} />{name}</a>{/each}
  </nav>
  <div class="below">{@render children()}</div>
</div>

<style>
  .bar {
    display: flex;
    flex: none;
    border-top: 1px solid var(--line);
    background: var(--ground);
    padding: 0 max(4px, env(safe-area-inset-right)) env(safe-area-inset-bottom) max(4px, env(safe-area-inset-left));
  }
  .to {
    position: relative;
    display: flex;
    flex: 1 1 0;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 2px;
    min-width: 0;
    height: 58px;
    color: var(--ink-3);
    line-height: 18px;
  }
  .to[aria-current] {
    color: var(--ink);
  }
  .to[aria-current]::before {
    content: '';
    position: absolute;
    top: -1px;
    width: 34px;
    height: 2px;
    border-radius: 2px;
    background: var(--ember);
  }
  .to b {
    position: absolute;
    top: 3px;
    left: calc(50% + 5px);
    min-width: 19px;
    padding: 0 5px;
    border-radius: 99px;
    background: var(--ember);
    color: var(--on-ember);
    font-size: 14px;
    font-weight: 600;
    line-height: 19px;
    text-align: center;
  }
  .sheet {
    position: fixed;
    inset: auto 8px var(--page-below) var(--page-left);
    width: auto;
    max-height: calc(100% - 82px);
    margin: 0;
    padding: 8px;
    overflow: auto;
    color: var(--ink);
  }
  .sheet::backdrop {
    background: color-mix(in srgb, var(--ground) 60%, transparent);
  }
  .sheet nav {
    display: grid;
    grid-template-columns: 1fr 1fr;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 52px;
    padding: 0 14px;
    border-radius: var(--radius-in);
  }
  .below {
    display: flex;
    justify-content: end;
    gap: 8px;
    margin-top: 8px;
    padding-top: 8px;
    border-top: 1px solid var(--line);
  }
  /* On its side a phone has no height to give: the bar stands at the left. */
  @media (min-width: 641px) {
    .bar {
      flex-direction: column;
      padding-inline: env(safe-area-inset-left) 0;
      width: calc(72px + env(safe-area-inset-left));
      border: 0;
      border-right: 1px solid var(--line);
    }
    .to {
      flex: 0 1 62px;
      align-self: stretch;
      min-height: 44px;
    }
    .to[aria-current]::before {
      top: calc(50% - 17px);
      left: 0;
      width: 2px;
      height: 34px;
    }
    .sheet {
      inset: 8px auto var(--page-below) var(--page-left);
      width: 400px;
      max-height: none;
    }
  }
</style>
