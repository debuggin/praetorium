// How times, sizes and names are said.

const day = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short' })
const clock = new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' })
const full = new Intl.DateTimeFormat('en-GB', { dateStyle: 'medium', timeStyle: 'medium' })
const numbers = new Intl.NumberFormat('en-GB')

export const count = (n: number) => numbers.format(n)
export const many = (n: number, one: string, more = `${one}s`) => `${count(n)} ${n === 1 ? one : more}`
export const dayOf = (at: number) => day.format(at)
export const timeOf = (at: number) => clock.format(at)
export const whole = (at: number) => full.format(at)

/** Today by the clock, before that by the day. */
export function when(at: number | null, now = Date.now()) {
  if (!at) return 'Time unknown'
  return new Date(at).toDateString() === new Date(now).toDateString() ? timeOf(at) : `${dayOf(at)}, ${timeOf(at)}`
}

/** Words as they begin a label. */
export const capital = (word: string) => word.charAt(0).toUpperCase() + word.slice(1)

/** A text on one line. */
export const line = (text: string | null | undefined) => (text ?? '').replace(/\s+/g, ' ').trim()
/** What was asked, without the marks of JSON; it may be cut off in the middle. */
export const asked = (args: string) =>
  line(args.replace(/^\{|\}$/g, '').replace(/(^|,)\s*"([\w-]+)":/g, (_, comma, name) => `${comma ? '   ' : ''}${name}: `).replace(/\\n/g, ' ').replace(/\\(.)/g, '$1').replace(/(^|[\s[:,(])"|"(?=$|[\s\]:,)])/g, '$1'))
/** A step as it is read at a glance: a command without the folder it goes to first. */
export const step = (doing: { text: string }) => line(doing.text.replace(/^\s*cd\s+("[^"]*"|'[^']*'|\S+?)\s*(&&|;|\n)\s*/, ''))

export function lasting(ms: number | null) {
  if (ms === null) return ''
  // It began after the page last looked at its clock.
  if (ms < 0) return 'a moment'
  if (ms < 1000) return `${ms} ms`
  const seconds = Math.round(ms / 1000)
  if (seconds < 60) return `${seconds} s`
  const minutes = Math.floor(seconds / 60)
  if (minutes < 60) return `${minutes} min`
  const hours = Math.floor(minutes / 60)
  return hours < 48 ? `${hours} h ${minutes % 60} min` : `${Math.floor(hours / 24)} days`
}

export const apps: Record<string, string> = { claude: 'Claude Code', codex: 'Codex', antigravity: 'Antigravity' }
export const priorities = ['Broken, or stops somebody', 'Its stage needs it', 'Missed every day', 'Better with it', 'Hardly matters']
export const app = (key: string) => apps[key] ?? key
type Home = { app: string; account: string; homes: string[]; called: string | null }
/** The name of an account: as whom its app says that one is signed in, or else that of its folder. When two accounts of an app
    are called the same, the folder tells them apart. */
export function nameOf(homes: Home[], key: string, account: string | null) {
  if (!account || account === '?') return 'Account unknown'
  const own = homes.find((home) => home.app === key && home.homes.includes(account))
  if (!own?.called) return own?.account ?? account
  return homes.some((home) => home.account !== own.account && home.app === key && home.called === own.called) ? `${own.called}, ${own.account}` : own.called
}
export const model = (name: string | null) => name ?? 'Model unknown'
/** The model of an agent. One that has none and made no call has had no answer from any model, which is nothing unknown. */
export const modelOf = (agent: { model: string | null; calls: number; state: string }) =>
  agent.model || agent.calls ? model(agent.model) : agent.state === 'ended' ? 'No answer' : 'No answer yet'
/** Which kind of thing an id names. */
export const isMemory = (id: string) => /^t-[a-z0-9]{4,}$/.test(id)
