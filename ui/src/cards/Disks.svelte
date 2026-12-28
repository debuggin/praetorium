<script lang="ts">
  // The disks of the machine, each with its own numbers and its own line.
  import { clock } from '../lib/clock.svelte.ts'
  import { bytes, linesOf, percent } from '../lib/usage.ts'
  import { usage } from '../lib/usage.svelte.ts'
  import Hour, { DASHES } from '../parts/Hour.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Card from './Card.svelte'
  const load = $derived(usage.load?.at ? usage.load : null)
  const now = $derived(load?.whole.disks ?? [])
  const lines = $derived(linesOf(load?.hour ?? [], now.map(({ name }) => name)).map((line, n) => ({ ...line, dash: DASHES[n % DASHES.length] })))
</script>

<Card title="Disks">
  {#if lines.length}
    <div class="both">
      <div class="disks">
        {#each lines as line (line.name)}
          {const own = $derived(now.find((one) => one.name === line.name))}
          <svg width="22" height="12" aria-hidden="true"><path d="M0 6h22" stroke="var(--ink-3)" stroke-width="1.5" stroke-dasharray={line.dash} /></svg>
          <span class="cut">{line.name}</span>
          <span class="value">{own ? percent(own.busy) : '–'}</span>
          <span class="value small quiet">{own ? `${bytes(own.read)}/s read` : ''}</span>
          <span class="value small quiet">{own ? `${bytes(own.written)}/s written` : 'not there now'}</span>
        {/each}
      </div>
      <Hour {lines} now={Math.max(clock.now, load?.at ?? 0)} says="Disks" height={74} />
    </div>
  {:else}<Nothing kind={load ? 'empty' : 'loading'} says={load ? 'This is not told here.' : 'Measuring'} />{/if}
</Card>

<style>
  .both {
    display: grid;
    align-content: space-between;
    gap: 8px;
    min-height: 100%;
  }
  .disks {
    display: grid;
    grid-template-columns: 22px minmax(0, 1fr) 40px 104px 112px;
    align-items: center;
    gap: 2px 12px;
  }
  .value {
    text-align: right;
    white-space: nowrap;
  }
  @container list (max-width: 400px) {
    .disks {
      grid-template-columns: 22px minmax(0, 1fr) 1fr 40px;
    }
    .value.small {
      grid-column: span 2;
      padding-bottom: 4px;
    }
    .value:not(.small) {
      grid-column: 3 / -1;
    }
  }
  @container list (min-width: 760px) {
    .both {
      grid-template-columns: 5fr 6fr;
      gap: 32px;
      align-content: center;
      align-items: center;
    }
  }
</style>
