<script lang="ts">
  // The kinds of things alone, and how many links there are between them: one below the other on the one line, with every
  // word in free room to its right. Each kind and each link is a button that lists what one can begin from.
  import { data, get, turns } from '../lib/data.svelte.ts'
  import { lists, type Kind, type Way } from '../lib/begin.ts'
  import { touch } from '../lib/phone.ts'
  import { capital, count } from '../lib/words.ts'
  let { on, pick, light }: { /** The list that is shown. */ on: string; pick: (list: string) => void; /** Told the kind that is pointed at. */ light: (kind: string) => void } = $props()
  type Counts = { agents: number; calls: number; callers: number; started: number; starters: number }
  let counts = $state.raw<Counts | null>(null)
  const turn = turns()
  $effect(() => {
    void data.agents
    const isNewer = turn()
    get<Counts>('counts').then((all) => isNewer() && (counts = all), console.warn)
  })
  const sum = (all: Iterable<{ length: number }>) => [...all].reduce((sum, one) => sum + one.length, 0)
  const epics = $derived(data.tasks.filter((item) => item.kind === 'epic').length)
  type Link = { way: Way; says: string }
  /** Each kind with its links to others of its own kind, and the link that leads to the kind below it. */
  const rows = $derived<{ name: Kind; n: number; own?: Link; next?: Link }[]>([
    { name: 'project', n: data.projects.length, next: { way: 'holds', says: 'Holds epics' } },
    { name: 'epic', n: epics, next: { way: 'contains', says: `Holds ${count(data.tasks.filter((item) => item.place && item.kind !== 'epic').length)}` } },
    { name: 'item', n: data.tasks.length - epics, own: { way: 'depends', says: `Depends on ${count(sum(data.tasks.map((item) => item.needs)))}` }, next: { way: 'rests', says: `Rests on ${count(sum(data.tasks.map((item) => item.memories)))}` } },
    { name: 'memory', n: data.memories.length, own: { way: 'linked', says: `Linked ${count(sum(Object.values(data.links)))}` }, next: { way: 'claimed', says: `Assigned ${count(data.tasks.filter((item) => item.state === 'claimed').length)}` } },
    { name: 'agent', n: counts?.agents ?? 0, own: { way: 'started', says: `Started ${count(counts?.started ?? 0)}` }, next: { way: 'made', says: `Made ${count(counts?.calls ?? 0)}` } },
    { name: 'call', n: counts?.calls ?? 0 },
  ])
  const [L, W] = [14, 104]
  /** How high a kind and a link are, and from one kind to the next. */
  const [H, LINK, STEP] = touch ? [44, 44, 88] : [28, 22, 54]
  const tip = (list: Kind | Way) => (on === list ? 'Click to close the list' : `List: ${lists[list].says}`)
</script>

{#snippet link({ way, says }: Link, x: number, y: number)}
  <button class="link" aria-pressed={on === way} style:left="{x}px" style:top="{y}px" style:height="{LINK}px" onclick={() => pick(way)} data-tip={tip(way)}>{says}</button>
{/snippet}

<div class="kinds" role="group" aria-label="Kinds of things and the links between them" style:height="{5 * STEP + H + 2}px">
  <svg width="218" height={5 * STEP + H + 2} aria-hidden="true" stroke="var(--line-strong)" stroke-width="1.5" fill="none">
    {#each rows as { own, next }, n (n)}
      <!-- The one below the memories comes from the items, past them. -->
      {#if next && next.way !== 'claimed'}<path d="M{L + 18} {n * STEP + H + 1}V{(n + 1) * STEP + 1}" />{/if}
      {#if own}<path d="M{L + W} {n * STEP + H / 2 - 5}c14 -3 14 15 0 12" />{/if}
    {/each}
    <path d="M{L} {2 * STEP + H / 2 + 1}H8a6 6 0 0 0-6 6V{4 * STEP + H / 2 - 5}a6 6 0 0 0 6 6H{L}" />
  </svg>
  {#each rows as { name, n, own, next }, k (name)}
    <button class="kind" aria-pressed={on === name} style:left="{L}px" style:top="{k * STEP + 1}px" style:width="{W}px" style:height="{H}px" onclick={() => pick(name)} data-tip={tip(name)}
      onpointerenter={() => light(name)} onpointerleave={() => light('')} onfocus={() => light(name)} onblur={() => light('')}>{capital(name)}<b>{count(n)}</b></button>
    {#if own}{@render link(own, L + W + 12, k * STEP + (H - LINK) / 2 + 1)}{/if}
    {#if next}{@render link(next, next.way === 'claimed' ? L - 6 : L + 21, k * STEP + H + (STEP - H - LINK) / 2 + 1)}{/if}
  {/each}
</div>

<style>
  .kinds {
    position: relative;
    margin: 8px 0 16px;
  }
  svg {
    position: absolute;
    inset: 0;
  }
  button {
    position: absolute;
    color: var(--ink-3);
    font-size: 11.5px;
    white-space: nowrap;
  }
  .kind {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 10px;
    border: 1px solid var(--line-strong);
    border-radius: 8px;
    background: var(--card);
  }
  b {
    color: var(--ink);
    font-size: 12.5px;
    font-weight: 500;
  }
  .link {
    padding: 0 6px;
    border-radius: 6px;
  }
  button:hover {
    background: var(--raised);
    color: var(--ink);
  }
  button[aria-pressed='true'] {
    background: var(--raised);
    color: var(--ink);
  }
  .kind[aria-pressed='true'] {
    border-color: var(--ember);
  }
  .link[aria-pressed='true'] {
    box-shadow: inset 0 -1.5px var(--ember);
  }
</style>
