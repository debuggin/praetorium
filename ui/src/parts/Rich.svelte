<script lang="ts">
  // Text as it was written, where the ids of tasks and memories lead to them.
  import { data } from '../lib/data.svelte.ts'
  import { into } from '../lib/route.svelte.ts'
  let { text }: { text: string } = $props()
  const parts = $derived(
    text.split(/\b([a-z]{1,8}-[a-z0-9]{4,6})\b/).map((word, n) => {
      if (n % 2 === 0) return { word }
      const item = data.byId.get(word)
      if (item) return { word, thing: `task:${word}`, title: item.title }
      const memory = data.memoryById.get(word)
      return memory ? { word, thing: `memory:${word}`, title: memory.text.slice(0, 300) } : { word }
    }),
  )
</script>

<span class="rich">{#each parts as part, n (n)}{#if part.thing}<a {...into(part.thing)} data-tip={part.title}>{part.word}</a>{:else}{part.word}{/if}{/each}</span>

<style>
  .rich {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  a {
    font-family: var(--mono);
    font-size: 0.9em;
    color: var(--steel);
  }
  a:hover {
    text-decoration: underline;
  }
</style>
