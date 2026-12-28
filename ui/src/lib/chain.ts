// Ways through the links of "depends on".

export type Needing = { id: string; needs: string[] }

/** With the root first, link the starts of visible chains in each project. A prerequisite
 * from another project cannot lead back to this one's root.
 * With the root last, follow the ends up to it. Neither counts for reach or longest. */
export function epicLinks<T extends Needing & { project: string; kind: string; place: string | null }>(shown: T[], byId: Map<string, T>, rootLast = false) {
  const visible = new Map(shown.map((item) => [item.id, item.project]))
  const needed = new Set(rootLast ? shown.flatMap((item) => item.needs) : [])
  const epics = new Map<string, T>()
  const links: { from: string; to: string }[] = []
  for (let item of shown) {
    if (needed.has(item.id)) continue
    while (item.place) {
      const parent = byId.get(item.place)
      if (parent?.kind !== 'epic') break
      if (rootLast) links.push({ from: item.id, to: parent.id })
      else if (epics.has(item.id) || !item.needs.some((need) => visible.get(need) === item.project)) links.push({ from: parent.id, to: item.id })
      if (visible.has(parent.id) || epics.has(parent.id)) break
      epics.set(parent.id, parent)
      item = parent
    }
  }
  return { epics: [...epics.values()], links }
}

/** All that is reached from an id by following `next`, with itself. */
export function reach(id: string, next: (id: string) => string[]) {
  const found = new Set([id])
  const open = [id]
  while (open.length) for (const to of next(open.pop()!)) if (!found.has(to)) found.add(to), open.push(to)
  return found
}

/** The longest row of items of which each waits for the one before it; the first to be done comes first. */
export function longest(items: Needing[]): string[] {
  const byId = new Map(items.map((item) => [item.id, item]))
  const best = new Map<string, { length: number; before: string | null }>()
  for (const { id: root } of items) {
    const path = best.has(root) ? [] : [root]
    while (path.length) {
      const id = path.at(-1)!
      const needs = byId.get(id)!.needs.filter((need) => byId.has(need))
      const missing = needs.find((need) => !best.has(need) && !path.includes(need))
      if (missing) {
        path.push(missing)
        continue
      }
      path.pop()
      const before = needs.filter((need) => best.has(need)).sort((a, b) => best.get(b)!.length - best.get(a)!.length)[0] ?? null
      best.set(id, { length: before ? best.get(before)!.length + 1 : 1, before })
    }
  }
  const chain: string[] = []
  let end: string | null = [...best].sort((a, b) => b[1].length - a[1].length)[0]?.[0] ?? null
  for (; end; end = best.get(end)!.before) chain.unshift(end)
  return chain
}
