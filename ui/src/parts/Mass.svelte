<script lang="ts" module>
  export type Cell = { thing: string; title: string; colour: string; /** From 0 to 1: how much it stands out. */ strong: number }
  export type Mass = { name: string; cells: Cell[] }
</script>

<script lang="ts">
  // Very many like things seen at once from above: a small cell for each, in groups. The shape shows where it is hot and
  // where it stands still; a cell is a way in like any row.
  import { route } from '../lib/route.svelte.ts'
  import { phone, touch } from '../lib/phone.ts'
  import { tip } from '../lib/tip.svelte.ts'
  import { many } from '../lib/words.ts'
  let { groups, what, height = 92 }: { groups: Mass[]; what: string; height?: number } = $props()
  let canvas: HTMLCanvasElement
  let width = $state(0)
  let theme = $state(0)
  let over = $state<{ cell: Cell; group: string } | null>(null)
  const GAP = 10
  const LINE = 17
  const FONT = `${touch ? 14 : 11.5}px "Hanken Grotesk Variable"`
  const total = $derived(groups.reduce((sum, group) => sum + group.cells.length, 0))
  const NAMED = 132
  /** Where a finger can't point at a group to read its name, many of them would be fine lines without names. There each has
      room for its name, on two lines, and the picture is pushed to the side. */
  const long = $derived((phone.current || touch) && groups.length > (phone.current ? 6 : Math.max(6, width / (NAMED + GAP))))
  const LABEL = $derived(long ? 2 * LINE + 4 : touch ? 19 : 16)
  /** The largest cells with which all groups fit beside each other. */
  const form = $derived.by(() => {
    if (long) return { cell: 7, rows: Math.floor((height - LABEL) / 7) }
    for (let cell = 14; cell > 1; cell -= cell > 6 ? 1 : 0.5) {
      const rows = Math.max(1, Math.floor((height - LABEL) / cell))
      const wide = groups.reduce((sum, group) => sum + Math.ceil(group.cells.length / rows) * cell + GAP, 0)
      if (wide <= width) return { cell, rows }
    }
    return { cell: 1, rows: height - LABEL }
  })
  const wideOf = (group: Mass) => Math.max(long ? NAMED : 0, Math.ceil(group.cells.length / form.rows) * form.cell)
  /** How wide the whole picture is. */
  const all = $derived(long ? groups.reduce((sum, group) => sum + wideOf(group) + GAP, 0) : width)
  const lefts = $derived.by(() => {
    let left = 0
    return groups.map((group) => {
      const own = left
      left += wideOf(group) + GAP
      return own
    })
  })
  $effect(() => {
    const themes = new MutationObserver(() => theme++)
    document.fonts.ready.then(() => theme++)
    document.fonts.load(FONT).then(() => theme++)
    themes.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] })
    return () => themes.disconnect()
  })
  /** Cut at the end of a word. */
  function shorter(c: CanvasRenderingContext2D, name: string, room: number) {
    const words = name.split(' ')
    while (words.length > 1 && c.measureText(`${words.join(' ')} …`).width > room) words.pop()
    return `${words.join(' ')} …`
  }
  $effect(() => {
    void theme
    const c = canvas.getContext('2d')
    if (!c || !width) return
    // A canvas may only be so wide.
    const dense = Math.min(devicePixelRatio || 1, 2, 16_000 / all)
    canvas.width = all * dense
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
      c.font = FONT
      if (long) {
        const room = wideOf(group)
        const words = group.name.split(' ')
        let first = words.shift()!
        while (words.length && c.measureText(`${first} ${words[0]}`).width <= room) first += ` ${words.shift()}`
        const rest = words.join(' ')
        c.fillText(first, lefts[g], height - 3 - LINE)
        c.fillText(c.measureText(rest).width <= room ? rest : shorter(c, rest, room), lefts[g], height - 3)
        return
      }
      // A name that has no room is not cut to a few letters: how many there are stands there, and the name comes on
      // the line when one goes over the group.
      if (over) return
      const room = (lefts[g + 1] ?? width) - lefts[g] - GAP
      const [number] = group.name.split(' ')
      if (c.measureText(group.name).width <= room) c.fillText(group.name, lefts[g], height - 3)
      else if (room > 150) c.fillText(shorter(c, group.name, room), lefts[g], height - 3)
      else if (c.measureText(number).width <= room + 6) c.fillText(number, lefts[g], height - 3)
    })
    if (over && !long) {
      const g = groups.findIndex((group) => group.name === over!.group)
      if (g < 0) return
      c.fillStyle = colour('ink')
      c.font = FONT
      c.fillText(over.group, Math.max(0, Math.min(lefts[g], width - c.measureText(over.group).width)), height - 3)
    }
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
    tip.show(over.cell.title, { x: event.clientX, y: area.top, w: 0, h: area.height }, canvas)
  }
  function open(event: MouseEvent) {
    const hit = at(event)
    if (hit) route.open(hit.cell.thing, { x: event.clientX, y: event.clientY, w: form.cell, h: form.cell }, !!canvas.closest('.panel'))
  }
</script>

<div class={['mass', { long }]} bind:clientWidth={width} style:height="{height}px">
  <!-- Each cell stands as a row in the list below too, which the keyboard and a screen reader use. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions, a11y_no_interactive_element_to_noninteractive_role -->
  <canvas bind:this={canvas} style:width={long ? `${all}px` : undefined} class={{ over }} role="img" aria-label="{many(total, what, what === 'memory' ? 'memories' : undefined)} at once"
    onpointermove={hover} onpointerleave={() => ((over = null), tip.gone())} onclick={open}></canvas>
</div>

<style>
  .mass {
    flex: none;
    margin: 0 8px 12px;
  }
  .long {
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none;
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
