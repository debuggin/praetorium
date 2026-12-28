<script lang="ts">
  // Lines of code with their numbers; the hits of a search are underlined with ember.
  import { coloured, marked, type Part } from '../lib/code.ts'
  let { lines, pattern = '', ignoreCase = false }: { lines: Part['lines']; pattern?: string; ignoreCase?: boolean } = $props()
  function bits(text: string, hit: boolean) {
    const marks = hit && pattern ? marked(text, pattern, ignoreCase) : []
    let start = 0
    return coloured(text).flatMap((bit) => {
      const [from, till] = [start, (start += bit.text.length)]
      const cuts = [from, ...marks.flat().filter((cut) => cut > from && cut < till), till]
      return cuts.slice(1).map((end, n) => ({ text: text.slice(cuts[n], end), as: bit.as, hit: marks.some(([a, b]) => cuts[n] >= a && end <= b) }))
    })
  }
</script>

<pre>{#each lines as line (line.number)}<span class={['line', line.hit && 'hit']}><i>{line.number}</i>{#each bits(line.text, line.hit) as bit, n (n)}<span class={[bit.as, bit.hit && 'mark']}>{bit.text}</span>{/each}</span>{/each}</pre>

<style>
  pre {
    margin: 0;
    overflow-x: auto;
    font: 12.5px/1.6 var(--mono);
    color: var(--ink-2);
  }
  .line {
    display: block;
    min-width: max-content;
    min-height: 20px;
  }
  .hit {
    color: var(--ink);
  }
  i {
    display: inline-block;
    width: 44px;
    padding-right: 14px;
    text-align: right;
    font-style: normal;
    color: var(--ink-3);
  }
  .word {
    color: var(--steel);
  }
  .aside {
    color: var(--ink-3);
  }
  .text,
  .digits {
    color: var(--ink);
  }
  .mark {
    border-bottom: 2px solid var(--ember);
    color: var(--ink);
  }
</style>
