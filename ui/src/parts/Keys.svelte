<script lang="ts">
  import { fine } from '../lib/phone.ts'
  let { keys }: { keys: string } = $props()
</script>

{#if fine.current}
  <span class="keys">{#each keys.split(' ') as key}<kbd>{key}</kbd>{/each}</span>
{/if}

<style>
  .keys {
    display: flex;
    flex: none;
    gap: 4px;
  }
  kbd {
    min-width: 22px;
    padding: 2px 5px;
    border: 1px solid var(--line-strong);
    border-bottom-width: 2px;
    border-radius: 5px;
    background: var(--card);
    color: var(--ink-2);
    font: 12px/16px var(--mono);
    text-align: center;
  }
</style>
