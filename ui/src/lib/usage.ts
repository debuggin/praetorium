// What the page on usage is told, and how its numbers are said.
import type { Agent } from './data.svelte.ts'
import { tones } from './tones.ts'
import { further, startOf } from './progress.ts'

export type About = Pick<Agent, 'id' | 'app' | 'account' | 'project' | 'name' | 'role' | 'model' | 'prompt' | 'started' | 'file'>
export type Share = { agent: string; about: About | null; cpu: number; memory: number; gpu: number; programs: number; most: [name: string, n: number] | null }
export type Point = { at: number; cpu: number | null; memory: number | null; /** By name; one that was not there has none. */ disks: Record<string, number>; gpu: number | null; /** Of the processors and of the memory. */ agents: [number, number] }
export type Load = {
  /** 0 until something was measured. */
  at: number
  whole: {
    threads: number
    cpu: number | null
    memory: [used: number, all: number] | null
    disks: { name: string; busy: number; read: number; written: number }[]
    gpu: { busy: number; memory: number | null } | null
  }
  agents: Share[]
  hour: Point[]
  untold: string[]
}
export type Limit = { name: string; minutes: number; used: number; until: number | null; plan: string | null; at: number; /** What it holds for, in the words of the app. */ about: string | null }
export type Allowance = { app: string; account: string; /** The folders that stand for this account: of Antigravity the app has one, and the command line. */ homes: string[]; keys?: string[]; limits: Limit[]; why: string | null }
/** In a picture the folders can all have the same name. */
export const homeKeys = ({ app, homes, keys }: Allowance) => keys ?? homes.map((home) => `${app}/${home}`)
/** An account as the tokens are asked for by it: all its folders. */
export const keyOf = (one: Allowance) => homeKeys(one).join('|')
export type Sum = { fresh: number; cached: number; written: number; output: number; answers: number }
export type Named = { name: string; key?: string; sum: Sum; about?: About | null; variants?: Named[] }
export type List = { count: number; all: Named[]; /** The sum of those that are not in it. */ more: Sum }
export type Used = { whole: Sum; first: number | null; days: { at: number; of: Named[] }[] } & Record<'account' | 'model' | 'project' | 'task' | 'agent', List>

/** The three parts that tokens are shown by, wherever they are counted. */
export const THREE = ['output', 'uncached', 'cached'] as const
export const NAMES = { output: 'Output', uncached: 'Input, uncached', cached: 'Input, cached' }
export type Three = Record<(typeof THREE)[number], number>
export const three = (sum: Sum): Three => ({ output: sum.output, uncached: sum.fresh + sum.written, cached: sum.cached })
/** All tokens: the three parts together. */
export const total = (sum: Sum) => THREE.reduce((all, part) => all + three(sum)[part], 0)
/** A number as `large` shows it, and how much its last figure stands for. */
function seen(n: number) {
  const { value, digits } = large(n)
  const unit = n / (value || 1)
  return { shown: Number(value.toFixed(digits)) * unit, step: unit * 10 ** -digits }
}
/** The three parts as they are shown: whoever adds them up comes to the sum as it is shown. Each is rounded by itself, so the
    largest is rounded the other way where they would not. */
export function briefly(parts: Three): Record<keyof Three, string> {
  const all = { ...parts }
  const most = THREE.reduce((a, b) => (parts[b] > parts[a] ? b : a))
  const whole = seen(THREE.reduce((sum, part) => sum + parts[part], 0))
  const { shown, step } = seen(parts[most])
  const fits = (n: number) => Math.abs(THREE.reduce((sum, part) => sum + seen(part === most ? n : parts[part]).shown, 0) - whole.shown) <= (whole.step / 2) * 1.000001
  all[most] = [parts[most], shown + step, shown - step].find(fits) ?? parts[most]
  return { output: brief(all.output), uncached: brief(all.uncached), cached: brief(all.cached) }
}
/** The three parts by their names, a line for each. */
export const told = (parts: Three) => THREE.map((part) => `${NAMES[part]}: ${briefly(parts)[part]}`).join('\n')
/** The sums of all numbers up to each. */
export function sums(numbers: number[]) {
  let sum = 0
  return numbers.map((n) => (sum += n))
}
/** The powers of ten that a scale has lines at, from the last one under the smallest number to the last one within the largest. */
export function tens(numbers: number[]) {
  const some = numbers.filter((n) => n > 0)
  if (!some.length) return []
  const low = Math.ceil(Math.log10(Math.min(...some)) - 1e-9) - 1
  return Array.from({ length: Math.floor(Math.log10(Math.max(...some)) + 1e-9) - low + 1 }, (_, k) => 10 ** (low + k))
}

const steps: [number, string, string][] = [
  [1e9, 'bn', 'billion'],
  [1e6, 'M', 'million'],
  [1e3, 'k', 'thousand'],
]
/** A large number in three figures: its value, how many decimals it needs, and the step as a letter and as a word. */
export function large(n: number) {
  // 999,600 is said as 1.00 million and not as 1,000 thousand.
  const [step, short, word] = steps.find(([step]) => n >= step * 0.9995) ?? [1, '', '']
  const value = n / step
  return { value, digits: step === 1 || value >= 99.95 ? 0 : value >= 9.995 ? 1 : 2, short, word }
}
export function brief(n: number) {
  const { value, digits, short } = large(n)
  return `${value.toFixed(digits)}${short && ` ${short}`}`
}
export const bytes = (n: number) => (n >= 1e12 / 2 ? `${(n / 2 ** 40).toFixed(1)} TB` : n >= 2 ** 30 / 2 ? `${(n / 2 ** 30).toFixed(1)} GB` : `${Math.round(n / 2 ** 20)} MB`)
export const percent = (n: number) => (n > 0 && n < 0.95 ? `${n < 0.05 ? '<0.1' : n.toFixed(1)}%` : `${Math.round(n)}%`)

/** The disks' lines of the last hour, one for each that was there at any time, in the order of their names. */
export function linesOf(hour: Point[], now: string[] = []) {
  const names = [...new Set([...now, ...hour.flatMap((point) => Object.keys(point.disks))])].sort()
  const own = tones(names.length)
  return names.map((name, n) => ({ name, colour: `var(--${own[n]})`, points: hour.map((point) => ({ at: point.at, value: point.disks[name] ?? null })) }))
}
/** The parts of a line that hang together: where nothing was told there is a gap. */
export function parts<T extends { value: number | null }>(points: T[]) {
  const found: (T & { value: number })[][] = [[]]
  for (const point of points) {
    if (point.value !== null) found.at(-1)!.push(point as T & { value: number })
    else if (found.at(-1)!.length) found.push([])
  }
  return found.filter((part) => part.length)
}
/** So long a limit counts, in words. */
export function span(limit: Pick<Limit, 'minutes' | 'name'>) {
  const { minutes } = limit
  if (!minutes) return limit.name.replaceAll('_', ' ')
  if (minutes % 1440 === 0) return minutes === 1440 ? '1 day' : `${minutes / 1440} days`
  return minutes % 60 === 0 ? `${minutes / 60} hours` : `${minutes} minutes`
}
/** How a limit stands: how much of its time is over, and whether it has begun anew since it was told. */
export function stands(limit: Limit, now: number) {
  if (limit.until === null) return { passed: null, over: false }
  if (limit.until <= now) return { passed: null, over: true }
  return { passed: limit.minutes ? Math.max(0, Math.min(100, 100 - ((limit.until - now) / 60_000 / limit.minutes) * 100)) : null, over: false }
}
/** How long until then, in the two largest steps. */
export function until(ms: number) {
  const minutes = Math.max(0, Math.round(ms / 60_000))
  const [days, hours] = [Math.floor(minutes / 1440), Math.floor(minutes / 60) % 24]
  if (days) return `${days} ${days === 1 ? 'day' : 'days'}${hours ? ` ${hours} h` : ''}`
  return hours ? `${hours} h ${minutes % 60} min` : `${minutes} min`
}

/** As many days as were asked for in a field or an address: a whole number from 1 to all that there are, or the nearest that is
    one. What is no number is what was there before. */
export function daysOf(text: string, most: number, before: number) {
  const n = text.trim() ? Math.round(Number(text.trim().replace(',', '.'))) : NaN
  return Number.isNaN(n) ? before : Math.max(1, Math.min(most, n))
}
/** The beginnings of the last days, that of today last. */
export const lastDays = (now: number, n: number) => Array.from({ length: n }, (_, k) => further(startOf(now, 'day'), 'day', k + 1 - n))

/** Only the days before the first record are unknown, however long that local day was. */
export function unknownDays(days: { at: number }[], first: number | null) {
  if (first === null) return days.length
  const start = startOf(first, 'day')
  return days.filter((day) => day.at < start).length
}
