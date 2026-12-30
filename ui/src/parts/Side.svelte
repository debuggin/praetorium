<script lang="ts" module>
  import { visits } from '../lib/store.ts'
  import { MediaQuery } from 'svelte/reactivity'
  import { phone } from '../lib/phone.ts'
  export type Part = { key: string; name: string; count?: number; on?: boolean; depth?: number; /** A quiet name on one line: whose the part above it is. */ short?: boolean; state?: string; mark?: string; pick: () => void; title?: string }
  export type Group = { name?: string; parts: Part[] }
  const narrow = new MediaQuery('max-width: 760px')
  /** Beside an open panel the view needs the room in such a window; the way back brings the menu again. */
  const little = new MediaQuery('max-width: 1800px')
  /** Whether the menu's second column is open, and whether the view that is there has one. */
  export const side = $state({ open: visits.getItem('side') !== 'shut', there: 0 })
  /** Whether it can be shown or hidden now: the view has one, and the window has room for it. */
  export const turns = () => side.there > 0 && !narrow.current
  /** Whether it comes over the view, by a button of its own. */
  export const besides = () => side.there > 0 && phone.current
  /** Whether it stands there now, `chosen` when a panel is open. */
  export const stands = (chosen: boolean) => turns() && !phone.current && side.open && !(chosen && little.current)
  export function turn() {
    side.open = !side.open
    visits.setItem('side', side.open ? 'open' : 'shut')
  }
</script>

<script lang="ts">
  // The second column of the menu: the parts of the view that is open, on the line that joins them.
  import { untrack, type Snippet } from 'svelte'
  import { popover } from '../lib/layers.svelte.ts'
  import { keep } from '../lib/route.svelte.ts'
  import { count } from '../lib/words.ts'
  import Glyph from './Glyph.svelte'
  import Mark from './Mark.svelte'
  let { name, groups, first, children }: { name: string; groups: Group[]; /** What stands above the groups. */ first?: Snippet; children?: Snippet } = $props()
  let sheet = $state<HTMLElement>()
  // Each view that has one tells so by having it.
  $effect(() => {
    untrack(() => side.there++)
    return () => side.there--
  })
</script>

{#snippet inside()}
    {@render first?.()}
    {#each groups as group, g (g)}
      {#if group.parts.length}
        {#if group.name}<h2 class="small quiet">{group.name}</h2>{/if}
        <div class="line">
          {#each group.parts as part (part.key)}
            <button class="part" aria-pressed={!!part.on} onclick={() => (part.pick(), sheet?.hidePopover())} data-tip={part.title} style:--d={part.depth ?? 0}>
              {#if part.on}<i data-move="side {g}"></i>{/if}
              {#if part.mark}<Mark name={part.mark} size={15} />{/if}
              {#if part.state}<Glyph state={part.state} />{/if}
              <span class={part.short ? 'cut small quiet' : 'lines'}>{part.name}</span>
              {#if part.count !== undefined}<span class="small quiet push">{count(part.count)}</span>{/if}
            </button>
          {/each}
        </div>
      {/if}
    {/each}
    {@render children?.()}
{/snippet}

{#if phone.current}
  <aside class="card over" id="side" popover aria-label="Parts of {name}" bind:this={sheet} {@attach popover('side')}>{@render inside()}</aside>
{:else if side.open && !narrow.current}
  <aside class="scroll" aria-label="Parts of {name}" {@attach keep(`side ${name}`)}>
    {@render inside()}
  </aside>
{/if}

<style>
  aside {
    flex: none;
    width: var(--side-width);
    padding: 2px 12px 16px 2px;
  }
  .over {
    position: fixed;
    inset: 8px 8px 8px auto;
    width: min(320px, calc(100% - 56px));
    height: auto;
    max-height: none;
    margin: 0;
    padding: 12px;
    overflow: auto;
    color: var(--ink);
  }
  .over::backdrop {
    background: color-mix(in srgb, var(--ground) 60%, transparent);
  }
  h2 {
    padding: 6px 8px 4px;
  }
  .line + h2 {
    padding-top: 16px;
  }
  .line {
    margin-left: 12px;
    border-left: 1px solid var(--line);
  }
  .part {
    position: relative;
    display: flex;
    align-items: center;
    gap: 8px;
    width: calc(100% - 6px);
    min-height: 30px;
    margin-left: 6px;
    padding: 4px 8px 4px calc(8px + var(--d) * 12px);
    border-radius: var(--radius-in);
    color: var(--ink-2);
  }
  .part:hover {
    background: var(--raised);
    color: var(--ink);
  }
  :global(#app) aside:not(.over) .part {
    min-height: var(--side-row);
  }
  aside:not(.over) .part > .lines {
    display: block;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  aside:not(.over) .part > :global(svg),
  aside:not(.over) .part > .push {
    flex: none;
  }
  .part[aria-pressed='true'] {
    background: var(--raised);
    color: var(--ink);
  }
  i {
    position: absolute;
    left: -10px;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ember);
  }
  /* As `little` says. */
  @media (max-width: 1800px) {
    :global(.chosen) aside:not(.over) {
      display: none;
    }
  }
  @media (max-width: 1000px) {
    aside:not(.over) {
      width: 170px;
    }
  }
</style>
