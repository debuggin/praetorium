<script lang="ts" module>
  export type Cell = { thing: string; title: string; colour: string; /** From 0 to 1: how much it stands out. */ strong: number }
  export type Mass = { name: string; cells: Cell[] }
</script>

<script lang="ts">
  // Very many like things seen at once from above: a small cell for each, in groups. The shape shows where it is hot and
  // where it stands still; a cell is a way in like any row.
  import { route } from '../lib/route.svelte.ts'
  import { tip } from '../lib/tip.svelte.ts'
  import { many } from '../lib/words.ts'
  let { groups, what, height = 92 }: { groups: Mass[]; what: string; height?: number } = $props()
  let canvas: HTMLCanvasElement
  let width = $state(0)
  let theme = $state(0)
  let over = $state<{ cell: Cell; group: string } | null>(null)
  const GAP = 10
  const LABEL = 16
  const total = $derived(groups.reduce((sum, group) => sum + group.cells.length, 0))
  /** The largest cells with which all groups fit beside each other. */
  const form = $derived.by(() => {
    for (let cell = 14; cell > 1; cell -= cell > 6 ? 1 : 0.5) {
      const rows = Math.max(1, Math.floor((height - LABEL) / cell))
      const wide = groups.reduce((sum, group) => sum + Math.ceil(group.cells.length / rows) * cell + GAP, 0)
      if (wide <= width) return { cell, rows }
    }
    return { cell: 1, rows: height - LABEL }
  })
  const lefts = $derived.by(() => {
    let left = 0
    return groups.map((group) => {
      const own = left
      left += Math.ceil(group.cells.length / form.rows) * form.cell + GAP
      return own
    })
  })
  $effect(() => {
    const themes = new MutationObserver(() => theme++)
    document.fonts.ready.then(() => theme++)
    document.fonts.load('11px "Hanken Grotesk Variable"').then(() => theme++)
    themes.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] })
    return () => themes.disconnect()
  })
  $effect(() => {
    void theme
    const c = canvas.getContext('2d')
    if (!c || !width) return
    const dense = Math.min(devicePixelRatio || 1, 2)
    canvas.width = width * dense
    canvas.height = height * dense
    c.scale(dense, dense)
    const style = getComputedStyle(document.documentElement)
    const colours = new Map<string, string>()
    const colour = (name: string) => colours.get(name) ?? (colours.set(name, style.getPropertyValue(`--${name}`).trim()), colours.get(name)!)
    const { cell, rows } = form
    const size = cell > 5 ? cell - 2 : cell > 2.5 ? cell - 1 : cell
    groups.forEach((group, g) => {
      group.cells.forEach((one, n) => {
        c.globalAlpha = 0.2 + 0.8 * one.strong
        c.fillStyle = colour(one.colour)
        c.beginPath()
        c.roundRect(lefts[g] + Math.floor(n / rows) * cell, (n % rows) * cell, size, size, size > 6 ? 2 : 0)
        c.fill()
      })
      c.globalAlpha = 1
      c.fillStyle = colour('ink-3')
      c.font = '11px "Hanken Grotesk Variable"'
      const room = (lefts[g + 1] ?? width) - lefts[g] - GAP
      let name = group.name
      while (name.length > 2 && c.measureText(name).width > room) name = `${name.replace(/…$/, '').slice(0, -1)}…`
      if (room > 30) c.fillText(name, lefts[g], height - 3)
    })
  })
  function at(event: MouseEvent) {
    const area = canvas.getBoundingClientRect()
    const [x, y] = [event.clientX - area.left, event.clientY - area.top]
    const g = lefts.findLastIndex((left) => left <= x)
    const row = Math.floor(y / form.cell)
    if (g < 0 || row >= form.rows) return null
    const cell = groups[g].cells[Math.floor((x - lefts[g]) / form.cell) * form.rows + row]
    return cell ? { cell, group: groups[g].name } : null
  }
  function hover(event: PointerEvent) {
    over = at(event)
    if (!over) return tip.gone()
    // Below the whole picture, so that it covers none of the cells one goes over.
    const area = canvas.getBoundingClientRect()
    tip.show(`${over.cell.title}\n${over.group}`, { x: event.clientX, y: area.top, w: 0, h: area.height })
  }
  function open(event: MouseEvent) {
    const hit = at(event)
    if (hit) route.open(hit.cell.thing, { x: event.clientX, y: event.clientY, w: form.cell, h: form.cell }, !!canvas.closest('.panel'))
  }
</script>

<div class="mass" bind:clientWidth={width} style:height="{height}px">
  <!-- Each cell stands as a row in the list below too, which the keyboard and a screen reader use. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions, a11y_no_interactive_element_to_noninteractive_role -->
  <canvas bind:this={canvas} class={{ over }} role="img" aria-label="{many(total, what, what === 'memory' ? 'memories' : undefined)} at once"
    onpointermove={hover} onpointerleave={() => ((over = null), tip.gone())} onclick={open}></canvas>
</div>

<style>
  .mass {
    flex: none;
    margin: 0 8px 12px;
  }
  canvas {
    display: block;
    width: 100%;
    height: 100%;
  }
  .over {
    cursor: pointer;
  }
</style>
