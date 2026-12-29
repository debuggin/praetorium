<script lang="ts">
  import { above, counted, last, plain, type Found } from '../lib/code.ts'
  import { data } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { to } from '../lib/route.svelte.ts'
  import { thing } from '../lib/things.svelte.ts'
  import Head from '../parts/Head.svelte'
  import Lines from '../parts/Lines.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Sites from '../parts/Sites.svelte'

  let { id }: { id: string } = $props()
  const [file, rest] = $derived(id.split('#'))
  const [name, line] = $derived(rest.split(':'))
  const whole = thing<Found>(() => 'code', () => ({ pattern: `\\b${name}\\b`, path: file }), () => data.code)
  // Several may have the name: the one at the line that was meant, or else the first.
  const far = (part: { from: number; to: number }) => (line ? Math.max(0, part.from - Number(line), Number(line) - part.to) : part.from)
  const root = $derived(above(file, data.roots))
  const part = $derived(whole.is?.files.flatMap((one) => one.parts).filter((part) => part.name && last(part.name) === name).sort((a, b) => far(a) - far(b))[0])
  const ways = $derived([{ name: 'Its objects', href: to('objects', { from: `code:${id}` }) }, { name: 'Search this file', href: to('code', { pattern: `\\b${name}\\b`, path: file }) }])
</script>

{#if whole.wrong}
  <Nothing kind="failed" says={whole.wrong} />
{:else}
  <Head line={() => write.code(root.split('/').at(-1)!, plain(file).slice(root.length + 1), part?.from ?? (Number(line) || null), part?.name ?? name)} id={plain(file).slice(root.length + 1) || file} title={part?.name ?? name} {ways}>
    {#snippet facts()}{#if part}{[`Lines ${part.from} to ${part.to}`, ...counted(part)].join(', ')}{/if}{/snippet}
  </Head>
  {#if part}
    {#each part.told as told, n (n)}<Sites {told} {root} file={plain(file)} />{/each}
    <h2>Its lines</h2>
    <div class="said"><Lines lines={part.lines} /></div>
  {:else}
    <Nothing kind={whole.is ? 'empty' : 'loading'} says={whole.is ? `Forma finds no function ${name} in this file.` : 'Asking forma'} />
  {/if}
{/if}
