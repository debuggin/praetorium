// Tells the parts of a line of code apart without knowing its language: words that most languages share, strings,
// numbers and comments.

const words = new Set(
  `abstract and as assert async auto await base bool boolean break byte case catch char class const constexpr continue crate def default defer delete do double dyn elif else end enum except export extends extern false final finally float fn for foreach friend from func function global go goto if impl implements import in include inline int interface internal is lambda let local long loop map match mod module move mut mutable namespace new nil none not null nullptr operator or out override package partial pass private protected protocol pub public raise ref return sealed select self short signed sizeof static string struct super switch template then this throw throws trait true try type typedef typename typeof union unsafe unsigned until use using val var virtual void volatile when where while with yield`.split(' '),
)
const token = /(\/\/.*|\/\*.*?(?:\*\/|$)|(?:^|\s)#(?!include|define|if|endif|pragma|\[).*|--\s.*)|("(?:[^"\\]|\\.)*"?|'(?:[^'\\]|\\.)*'|`(?:[^`\\]|\\.)*`?)|(\b\d[\w.]*\b)|([A-Za-z_]\w*)/g

export type Bit = { text: string; as: '' | 'word' | 'text' | 'digits' | 'aside' }

export function coloured(line: string): Bit[] {
  const bits: Bit[] = []
  let at = 0
  for (const found of line.matchAll(token)) {
    const as = found[1] ? 'aside' : found[2] ? 'text' : found[3] ? 'digits' : words.has(found[4]) ? 'word' : ''
    if (!as) continue
    if (found.index > at) bits.push({ text: line.slice(at, found.index), as: '' })
    bits.push({ text: found[0], as })
    at = found.index + found[0].length
  }
  if (at < line.length) bits.push({ text: line.slice(at), as: '' })
  return bits
}

/** Where a pattern hits; what the page's own engine cannot read is left unmarked. */
export function marked(line: string, pattern: string, ignoreCase: boolean): [number, number][] {
  try {
    const hits = [...line.matchAll(new RegExp(pattern, ignoreCase ? 'gi' : 'g'))]
    return hits.filter((hit) => hit[0]).map((hit) => [hit.index, hit.index + hit[0].length])
  } catch {
    return []
  }
}

/** A function that forma names, with its lines; without a path it stands in the file of the one that is spoken of. */
export type Site = { path: string; from: number; to: number; name: string; at: string | null; how: string | null }
/** One thing that forma says of a function, in its own words. Where it says nothing, nothing is known. */
export type Told = { says: string; sites: Site[]; more: string[] }
export type Part = {
  name: string | null
  from: number
  to: number
  lines: { number: number; hit: boolean; text: string }[]
  told: Told[]
}
export type Found = { notes: string[]; base: string; files: { path: string; parts: Part[] }[]; rest: string[] }

/** Before this forma has said what it has not read yet, so more may come. */
const SO_FAR = /^without that, /
/** The functions that forma names below what begins so, as in `called by 2`. */
export const sitesOf = (part: Part, begins: string) => part.told.filter(({ says }) => says.replace(SO_FAR, '').startsWith(begins)).flatMap(({ sites }) => sites)
/** Who calls it and what it calls, or who builds a type, as forma counts them. */
export const counted = (part: Part) => part.told.filter(({ says }) => /^(?:without that, )?(?:called|referenced|built|named|calls|references) /.test(says)).map(({ says }) => (SO_FAR.test(says) ? `${says.replace(SO_FAR, '')} so far` : says))
/** Whether forma left out some of its lines: then it tells the command that reads them. */
export const isCut = (part: Part) => part.told.some(({ says, more }) => [says, ...more].some((line) => line.startsWith('searches: ')))

export const plain = (path: string) => path.replaceAll('\\', '/')
/** The last word of a full name such as `tickets::Fare::price`. */
export const last = (name: string) => name.split(/::|\.|:/).at(-1)!.replace(/[^\w~]/g, '')
/** Callers' paths start from the project's folder: of the known ones the nearest above `path`, or else its own. */
export function above(path: string, roots: string[]) {
  const own = plain(path)
  const inside = roots.map(plain).filter((root) => `${own.toLowerCase()}/`.startsWith(`${root.toLowerCase()}/`))
  return inside.sort((a, b) => b.length - a.length)[0] ?? own
}
/** How a function is named as a thing: its file, its name, and its line where that is known. */
export const asThing = (file: string, name: string, line: number | null = null) => `code:${plain(file)}#${last(name)}${line ? `:${line}` : ''}`
