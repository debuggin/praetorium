// A text from a chat taken apart: which of its words may name something, by their form alone, and what is left of them
// once it is known what they name. A wrong result is worse than a missing one, so a form that ordinary words have too
// counts only when the thing is really found, and only an id that can be nothing else is told to be missing.
import { spans, type Named } from './reference.ts'

export type Ask =
  | { what: 'named'; named: Named }
  | { what: 'id' | 'commit' | 'agent' | 'function' | 'project'; q: string }
  | { what: 'file'; q: string; line: number | null }
export type Token = Ask & {
  from: number
  to: number
  text: string
  /** It can hardly be anything but an id, so it is said when nothing has it. */
  sure: boolean
  /** It has the form of a commit, but digits alone or letters alone, as numbers and words are too. */
  plain?: boolean
}
/** What a word names: things by the names that praetorium uses. None and `lost` when it should be there and is not. */
export type Answer = { things: string[]; /** One name for what is written in several ways. */ key?: string; lost?: boolean; /** So many more have the name. */ more?: boolean }
/** A thing that a text names, with the first word that does. */
export type Spoken = { key: string; token: Token; answer: Answer }

const UUID = /(?<![\w-])[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}(?:\/[\w-]+)?(?![\w-])/g
const ID = /(?<![A-Za-z0-9_])[a-z]{1,8}-[a-z0-9]{4,6}(?![a-z0-9_])/g
const HASH = /(?<![\w/\\-]|\w\.)[0-9a-f]{7,40}(?![\w/\\-]|\.\w)/g
/** With a folder, a drive or an ending; a line may follow as `:12`, `:12-30`, `#L12` or `, line 12`. */
const beforePath = /(?<![\p{L}\p{M}\p{N}_./\\~:@%+#-])/u
const quotedPath = /(["'`])(?<quoted>(?:[A-Za-z]:)?[\p{L}\p{M}\p{N}_@.+~ -]*[\\/][\p{L}\p{M}\p{N}_@.+\\/ -]+)\1/u
const barePath = /(?<bare>(?:[A-Za-z]:[\\/]|~?[\\/]|\.[\\/])?(?:[\p{L}\p{M}\p{N}_@.+-]+[\\/])*[\p{L}\p{M}\p{N}_@.+-]*[\p{L}\p{M}\p{N}_])/u
const afterPath = /(?:(?::|#L)(?<line>\d+)(?:[-:]L?\d+)?)?(?![\p{L}\p{M}\p{N}_])(?:(?="?,? lines? (?<lines>\d+))|)/u
const FILE = new RegExp(`${beforePath.source}(?:${quotedPath.source}|${barePath.source})${afterPath.source}`, 'gu')
const QUALIFIED = /(?<![\w.$/\\:-])[A-Za-z_]\w*(?:(?:::|\.)~?[A-Za-z_]\w*)+/g
const CALLED = /(?<![\w.$/\\:-])[A-Za-z_]\w*(?=\((?!(?:s|es|ies|e|en|n|al|ly|d|ed|er|r)\)))/g
/** A word with an underscore or a capital in its middle; words of capitals alone are names of other things. */
const COMPOUND = /(?<![\w.$/\\:-])(?=\w*[a-z])[A-Za-z_]*(?:[a-z0-9]_+[A-Za-z0-9]|[a-z0-9][A-Z])\w*/g
/** Addresses are no paths. */
const ADDRESS = /\b[a-z][a-z+.-]*:\/\/[^\s<>"')]+|[\w.+-]+@[\w-]+\.[\w.-]+/gi

const escaped = (name: string) => name.replace(/[\\^$.*+?()[\]{}|]/g, '\\$&')
const isWord = (sign: string | undefined) => !!sign && /[\p{L}\p{N}_]/u.test(sign)
/** With letters and digits both, a word of these signs is hardly a word of any language or a number. */
const isMixed = (text: string) => /\d/.test(text) && /[a-f]/.test(text)

export type Known = { projects: string[]; /** Names of agents that no ordinary sentence has. */ names: Map<string, string[]> }

/** All that may name something. Tokens may lie over each other: what is found decides. */
export function tokens(text: string, { projects, names }: Known): Token[] {
  const found: Token[] = []
  const add = (from: number, length: number, ask: Ask, sure = false) => void found.push({ ...ask, from, to: from + length, text: text.slice(from, from + length), sure })
  const own = spans(text)
  for (const { from, to, named } of own) add(from, to - from, { what: 'named', named }, true)
  // The titles and files beside them say more of the same things.
  if (isReference(text)) return found
  // Within an address and a reference nothing is looked for again; a blank for each sign keeps all places.
  const blank = (all: { from: number; to: number }[], text: string) => all.reduce((rest, { from, to }) => rest.slice(0, from) + ' '.repeat(to - from) + rest.slice(to), text)
  const rest = blank([...own, ...[...text.matchAll(ADDRESS)].map((hit) => ({ from: hit.index, to: hit.index + hit[0].length }))], text)

  for (const hit of rest.matchAll(UUID)) add(hit.index, hit[0].length, { what: 'agent', q: hit[0] }, true)
  for (const hit of rest.matchAll(ID)) {
    const alone = !/[-/\\.]/.test(rest[hit.index - 1] ?? '') && !/^(?:[-/\\]|\.\w)/.test(rest.slice(hit.index + hit[0].length))
    add(hit.index, hit[0].length, { what: 'id', q: hit[0] }, alone)
  }
  for (const [word] of names) {
    for (let at = rest.indexOf(word); at >= 0; at = rest.indexOf(word, at + word.length))
      if (!isWord(rest[at - 1]) && !isWord(rest[at + word.length])) add(at, word.length, { what: 'agent', q: word })
  }
  for (const hit of rest.matchAll(HASH)) {
    const [word] = hit
    const mixed = isMixed(word)
    add(hit.index, word.length, { what: 'commit', q: word }, mixed && (word.length <= 10 || word.length === 40))
    // In a list of commits it is one as well.
    const beside = `${rest.slice(Math.max(0, hit.index - 45), hit.index)}\n${rest.slice(hit.index + word.length, hit.index + word.length + 45)}`
    if (!mixed && !/\b(?=[0-9a-f]*\d)(?=[0-9a-f]*[a-f])[0-9a-f]{7,40}, $|\n, (?=[0-9a-f]*\d)(?=[0-9a-f]*[a-f])[0-9a-f]{7,40}\b/.test(beside)) found.at(-1)!.plain = true
    if (mixed && (word.length === 8 || (word.length > 12 && word.length < 40))) add(hit.index, word.length, { what: 'agent', q: word })
  }
  for (const hit of rest.matchAll(FILE)) {
    const { quoted, bare, line, lines } = hit.groups!
    const path = quoted ?? bare
    const [folders, name] = [path.split(/[\\/]/).length - 1, path.split(/[\\/]/).at(-1)!]
    const ends = /[\p{L}\p{M}\p{N}_]\.[A-Za-z][A-Za-z0-9]{0,8}$/u.test(name) || /^\.[a-z]\w+$/.test(name)
    if (!(ends && (folders || name.length > 3)) && folders < 2) continue
    add(hit.index, hit[0].length, { what: 'file', q: path, line: line || lines ? Number(line ?? lines) : null })
  }
  for (const form of [QUALIFIED, CALLED, COMPOUND]) for (const hit of rest.matchAll(form)) add(hit.index, hit[0].length, { what: 'function', q: hit[0] })
  if (projects.length) {
    const any = `["'\`]?(?:${projects.map(escaped).join('|')})(?![\\w-])["'\`]?(?: \\([^)\\n]*\\))?`
    const told = [new RegExp(`\\b[Pp]rojects?(?: named| called)? ${any}(?:(?:,| and|, and) ${any})*`, 'g'), new RegExp(`(?<![\\w-])["'\`]?(?:${projects.map(escaped).join('|')})["'\`]? project\\b`, 'g')]
    const one = new RegExp(`(?<![\\w-])(?:${projects.map(escaped).join('|')})(?![\\w-])`, 'g')
    for (const form of told) for (const hit of rest.matchAll(form)) for (const name of hit[0].matchAll(one)) add(hit.index + name.index, name[0].length, { what: 'project', q: name[0] })
    // A name that is no word of a language needs no other word beside it.
    for (const name of rest.matchAll(one)) if (/[\d_-]/.test(name[0])) add(name.index, name[0].length, { what: 'project', q: name[0] })
  }
  return found
}

export const keyOf = (ask: Ask) => (ask.what === 'named' ? `named ${JSON.stringify(ask.named)}` : `${ask.what} ${ask.q}${ask.what === 'file' && ask.line ? `:${ask.line}` : ''}`)

/** What a text names, each thing once, in the order of the text. An answer that is not there yet, or that knows nothing, names nothing. */
export function settle(all: Token[], answer: (token: Token) => Answer | null): Spoken[] {
  const told = all.flatMap((token) => {
    const is = answer(token)
    return is && (is.things.length || (is.lost && token.sure)) ? [{ token, is }] : []
  })
  // What is found goes before what is not, and the longer before the shorter that lies in it.
  const long = ({ token }: (typeof told)[number]) => token.to - token.from
  told.sort((a, b) => Number(!!a.is.lost) - Number(!!b.is.lost) || long(b) - long(a) || a.token.from - b.token.from)
  const taken: Token[] = []
  const spoken = new Map<string, Spoken>()
  for (const { token, is } of told) {
    // The same word may name several things; one that is missing as one of them is found as another.
    const over = taken.find((other) => other.from < token.to && token.from < other.to)
    if (over && (is.lost || over.from !== token.from || over.to !== token.to)) continue
    taken.push(token)
    const key = is.lost ? `lost ${token.text}` : `${token.what === 'commit' ? 'commit ' : ''}${is.key ?? is.things.join(' ')}`
    const one = spoken.get(key)
    if (!one || token.from < one.token.from) spoken.set(key, { key, token, answer: is })
  }
  return [...spoken.values()].sort((a, b) => a.token.from - b.token.from)
}

const partsOf = (name: string) => name.split(/_+|(?<=[a-z0-9])(?=[A-Z])/).filter(Boolean).length
/**
 * Whether a name in a text is surely that of the function that has it. A name that is told with its type, a type and one
 * of three words or more are. Shorter ones many things have, so they count only where the text speaks of the same
 * file: by its name, or by another function in it. A single word needs the file beside it, on the same line.
 */
export function certain<P extends { path: string; is_type: boolean }>(name: string, places: P[], files: Map<string, Set<string>>, line: string) {
  if (/::|\./.test(name) || partsOf(name) > 2) return places
  if (partsOf(name) === 1) return places.filter(({ path }) => line.includes(path.split('/').at(-1)!))
  return places.filter(({ path, is_type }) => (is_type && partsOf(name) > 1) || [...(files.get(path) ?? [])].some((other) => other !== name))
}

/** Whether a text is nothing but what was copied in praetorium, one reference or a group. */
export function isReference(text: string) {
  const ends = new Map(spans(text).map(({ from, to }) => [from, to]))
  let at = 0
  return ends.size > 0 && text.split('\n').every((line, n) => {
    const [from, till] = [at + line.search(/\S|$/), at + line.length]
    at = till + 1
    const end = ends.get(from)
    return !line.trim() || (end && /^(?: "[^"]*")?(?:, (?:agent,|call of) .*)?\s*$/.test(text.slice(end, till))) || (n === 0 && /^(?:[a-z]+:[^\s,]+, )?\d+ .*:\s*$/.test(line))
  })
}
