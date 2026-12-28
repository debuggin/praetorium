<script lang="ts" module>
  /** Sizes of the columns, the same for all rows of a list. */
  export type Column = { text: string; tip?: string }
</script>

<script lang="ts">
  // A row that says how much of something is one's: its name, the numbers, and the part as a line with a joint at its
  // end. It opens the thing it speaks of, or chooses it for the whole page.
  import type { Snippet } from 'svelte'
  import { into } from '../lib/route.svelte.ts'
  import Hold from './Hold.svelte'
  let { thing, line, pick, on = false, part, hot = false, tone, lead, name, note, columns, under }: {
    /** What it opens, and how that is written for an agent. */
    thing?: string
    line?: () => string
    pick?: () => void
    on?: boolean
    /** From 0 to 1; null for what stands beside the scale. */
    part: number | null
    hot?: boolean
    /** The tone of the line, when what it speaks of has one of its own. */
    tone?: string
    lead?: Snippet
    name: string
    note?: string
    columns: Column[]
    /** A part of the row of this name. */
    under?: string
  } = $props()
  const width = $derived(Math.max(0, Math.min(1, part ?? 0)))
</script>

{#snippet inside()}
  <span class="lead">{@render lead?.()}</span>
  <span class="names"><span class="lines">{name}</span>{#if note}<span class="cut small quiet">{note}</span>{/if}</span>
  {#each columns as column, n (n)}<span class={['value', n && 'small quiet']} data-tip={column.tip}>{column.text}</span>{/each}
  <span class={['part', { hot: hot || on }]} style:--own={tone && `var(--${tone})`}>{#if part !== null}<i style:transform="scaleX({width})"></i><b style:transform="translateX({width * 100}%)"></b>{/if}</span>
{/snippet}

{#if thing && line}
  <Hold {thing} {line}><a class="row share" {...into(thing)} style:--c={columns.length}>{@render inside()}</a></Hold>
{:else if pick}
  <button class="row share" aria-pressed={on} aria-current={on || undefined} onclick={pick} style:--c={columns.length} data-move="share {name}">{@render inside()}</button>
{:else}
  <div class={['row share', under && 'under small quiet']} style:--c={columns.length} data-move={under ? `under ${under} ${name}` : `share ${name}`}>{@render inside()}</div>
{/if}

<style>
  .share {
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) repeat(var(--c), 62px);
    align-items: center;
    gap: 0 12px;
    width: calc(100% + 20px);
    margin: 0 -10px;
    min-height: 44px;
    padding: 6px 38px 6px 12px;
    border-radius: var(--radius-in);
  }
  :global(.hold) > .share {
    width: 100%;
    margin: 0;
  }
  div.share:hover {
    background: none;
  }
  .under {
    padding: 3px 38px 3px 30px;
  }
  .lead {
    display: grid;
    place-items: center;
  }
  .names {
    display: grid;
    min-width: 0;
  }
  .value {
    text-align: right;
    white-space: nowrap;
  }
  .part {
    position: relative;
    grid-column: 2 / -1;
    height: 7px;
    overflow: hidden;
  }
  .part i,
  .part b {
    position: absolute;
    left: 0;
    right: 7px;
    transition: transform var(--travel) var(--ease);
  }
  .part i {
    top: 3px;
    height: 1.5px;
    background: var(--own, var(--ash));
    transform-origin: 0 0;
  }
  .part b::before {
    content: '';
    position: absolute;
    top: 0;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--own, var(--ash));
  }
  .hot i,
  .hot b::before {
    background: var(--own, var(--ember));
  }
  @container list (max-width: 460px) {
    .share {
      grid-template-columns: 16px minmax(0, 1fr) repeat(2, 58px);
      gap: 0 8px;
    }
    .value ~ .value ~ .value {
      display: none;
    }
  }
</style>
