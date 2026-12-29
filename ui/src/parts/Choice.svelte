<script lang="ts">
  // Which project a view shows. It stands first in the bar of every view that can be narrowed to one, and says what is
  // shown now.
  import { route } from '../lib/route.svelte.ts'
  import { count } from '../lib/words.ts'
  let { of, all = '', name = 'project', every = 'All projects' }: {
    of: { key: string; n: number }[]
    /** What the address says for all of them. */
    all?: string
    name?: string
    every?: string
  } = $props()
  const own = $derived(route.ask(name) || all)
</script>

<select class="field choice" aria-label="Project" value={own} onchange={(event) => route.set({ [name]: event.currentTarget.value, epic: '' })}>
  <option value={all} data-all>{every}</option>
  {#if own !== all && !of.some(({ key }) => key === own)}<option value={own}>{own}</option>{/if}
  <!-- On private pages several may have the same name. -->
  {#each of as { key, n }, at (at)}<option value={key}>{key} <span>({count(n)})</span></option>{/each}
</select>
