<script lang="ts">
  // The app of an account and, in brackets and fainter, the account's name: the same form wherever both stand in one line.
  import { data } from '../lib/data.svelte.ts'
  import { app } from '../lib/words.ts'
  let { of, account, under = false }: { of: string; account: string | null; /** The name below the app, where a line is too short for both. */ under?: boolean } = $props()
</script>

<span class={['account', { under }]}><span>{app(of)}</span><span class="cut">({data.nameOf(of, account)})</span></span>

<style>
  .account {
    display: inline-flex;
    align-items: baseline;
    gap: 0.35em;
    min-width: 0;
    max-width: 100%;
    vertical-align: bottom;
  }
  .under {
    display: inline-grid;
    line-height: 1.35;
  }
  .account > span:first-child {
    flex: none;
  }
  .cut {
    color: var(--ink-3);
    font-size: 0.88em;
  }
</style>
