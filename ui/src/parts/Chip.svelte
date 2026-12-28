<script lang="ts">
  import { look } from '../lib/heat.ts'
  import Glyph from './Glyph.svelte'
  let { state }: { state: string } = $props()
</script>

<span class={['chip', { hot: look(state).shape === 'live', bad: state === 'failed' }]}><Glyph {state} />{look(state).word}</span>

<style>
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 22px;
    padding: 0 12px 0 8px;
    border: 1px solid var(--line);
    border-radius: 99px;
    color: var(--ink-2);
    font-size: 12.5px;
    white-space: nowrap;
  }
  .hot {
    border-color: color-mix(in srgb, var(--ember) 45%, var(--line));
    color: var(--ink);
  }
  .bad {
    border-color: color-mix(in srgb, var(--red) 50%, var(--line));
    color: var(--ink);
  }
</style>
