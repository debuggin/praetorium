<script lang="ts" module>
  import { MediaQuery } from 'svelte/reactivity'
  export type Part = { key: string; name: string; count?: number; on?: boolean; depth?: number; /** A quiet name on one line: whose the part above it is. */ short?: boolean; state?: string; mark?: string; pick: () => void; title?: string }
  export type Group = { name?: string; parts: Part[] }
  const narrow = new MediaQuery('max-width: 760px')
  /** Whether the menu's second column is open, and whether the view that is there has one. */
  export const side = $state({ open: localStorage.getItem('side') !== 'shut', there: 0 })
  /** Whether it can be shown or hidden now: the view has one, and the window has room for it. */
  export const turns = () => side.there > 0 && !narrow.current
  export function turn() {
    side.open = !side.open
    localStorage.setItem('side', side.open ? 'open' : 'shut')
  }
</script>

<script lang="ts">
  // The second column of the menu: the parts of the view that is open, on the line that joins them.
  import { untrack, type Snippet } from 'svelte'
  import { keep } from '../lib/route.svelte.ts'
  import { count } from '../lib/words.ts'
  import Glyph from './Glyph.svelte'
  import Mark from './Mark.svelte'
  let { name, groups, first, children }: { name: string; groups: Group[]; /** What stands above the groups. */ first?: Snippet; children?: Snippet } = $props()
  // Each view that has one tells so by having it.
  $effect(() => {
    untrack(() => side.there++)
    return () => side.there--
  })
</script>

{#if side.open && !narrow.current}
  <aside class="scroll" aria-label="Parts of {name}" {@attach keep(`side ${name}`)}>
    {@render first?.()}
    {#each groups as group, g (g)}
      {#if group.parts.length}
        {#if group.name}<h2 class="small quiet">{group.name}</h2>{/if}
        <div class="line">
          {#each group.parts as part (part.key)}
            <button class="part" aria-pressed={!!part.on} onclick={part.pick} data-tip={part.title} style:--d={part.depth ?? 0}>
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
  </aside>
{/if}

<style>
  aside {
    flex: 0 0 232px;
    padding: 2px 12px 16px 2px;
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
  /* Beside an open panel the view needs the room; the way back brings the menu again. */
  @media (max-width: 1800px) {
    :global(.chosen) aside {
      display: none;
    }
  }
  @media (max-width: 1000px) {
    aside {
      flex-basis: 170px;
    }
  }
</style>
