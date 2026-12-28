<script lang="ts" module>
  export type Entry = { at: string; who: string; text: string }
</script>

<script lang="ts">
  // Comments and history: who, when and what, on one line down.
  import { data } from '../lib/data.svelte.ts'
  import { into } from '../lib/route.svelte.ts'
  import { when } from '../lib/words.ts'
  import Rich from './Rich.svelte'
  let { title, all, open = false }: { title: string; all: Entry[]; open?: boolean } = $props()
  const agent = (who: string) => who.split('/').slice(2).join('/')
  const name = (who: string) => data.names.get(agent(who)) ?? who.split('/').slice(0, 2).join(' ')
</script>

{#if all.length}
  <details {open}>
    <summary><h2>{title} <span class="quiet">{all.length}</span></h2></summary>
    <div class="line">
      {#each all as entry, n (n)}
        <div class="entry">
          <p class="small quiet">{when(Date.parse(entry.at.replace(' ', 'T')))}, {#if agent(entry.who)}<a {...into(`agent:${agent(entry.who)}`)}>{name(entry.who)}</a>{:else}{entry.who}{/if}</p>
          <p class="text"><Rich text={entry.text} /></p>
        </div>
      {/each}
    </div>
  </details>
{/if}

<style>
  h2 {
    display: inline;
  }
  details {
    margin-top: 20px;
  }
  .line {
    margin: 12px 0 0 4px;
    border-left: 1px solid var(--line-strong);
  }
  .entry {
    position: relative;
    padding: 0 0 12px 16px;
  }
  .entry::before {
    content: '';
    position: absolute;
    left: -3.5px;
    top: 6px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--ash);
  }
  a:hover {
    text-decoration: underline;
  }
</style>
