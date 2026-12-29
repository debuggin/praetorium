// What a state looks like: how hot it is, and its shape. Lists, chips, charts and graphs all ask here.

import { capital } from './words.ts'

export type Shape = 'live' | 'ring' | 'dashed' | 'half' | 'dot' | 'bar' | 'cross'
// Task icons replace the mark wherever there is room. The small-scale graph still uses the shape for shading.
type Look = { shape: Shape; colour: string; word: string; icon?: string }

const finished: Look = { shape: 'dot', colour: 'ash', word: 'Finished', icon: 'done' }

/** The one place where a state has its word; the keys are those of the tools and of the addresses. */
const looks: Record<string, Look> = {
  // tasks
  claimed: { shape: 'live', colour: 'ember', word: 'Assigned', icon: 'agents' },
  open: { shape: 'ring', colour: 'ink-2', word: 'Ready', icon: 'play' },
  waiting: { shape: 'dashed', colour: 'steel', word: 'Blocked', icon: 'hourglass' },
  fresh: { ...finished, colour: 'warm', word: 'Finished today' },
  completed: finished,
  finished,
  closed: { shape: 'bar', colour: 'ash', word: 'Closed', icon: 'closed' },
  /** Nothing waits for it and it waits for nothing. */
  alone: { shape: 'ring', colour: 'ash', word: 'Not linked' },
  // agents
  running: { shape: 'live', colour: 'ember', word: 'Active' },
  idle: { shape: 'half', colour: 'warm', word: 'Idle' },
  ended: { shape: 'dot', colour: 'ash', word: 'Ended' },
  unknown: { shape: 'dashed', colour: 'ash', word: 'Unknown' },
  // calls
  answered: { shape: 'dot', colour: 'ash', word: 'Answered' },
  failed: { shape: 'cross', colour: 'red', word: 'Failed' },
  refused: { shape: 'dot', colour: 'dull', word: 'Refused' },
  notrun: { shape: 'dot', colour: 'dull', word: 'Not run' },
  /** Older tools did not say whether they refused or failed. */
  untold: { shape: 'dot', colour: 'dull', word: 'Not told' },
  unanswered: { shape: 'dashed', colour: 'steel', word: 'No answer' },
  // things in graphs that have no state
  thing: { shape: 'ring', colour: 'ink-3', word: '' },
  chosen: { shape: 'live', colour: 'ember', word: 'Chosen' },
}
/** A state that praetorium does not know is shown by its own name. */
export const look = (state: string): Look => looks[state] ?? { shape: 'ring', colour: 'ink-3', word: capital(state) }
export const word = (state: string) => look(state).word
/** What pensum's history tells of a state, in these words. It writes `state open ->claimed (why)`, and does not say whether
    what was open could start. */
export const inWords = (text: string) =>
  text.replace(/^state (\S+) ->(\S+)/, (_, was, is) => (is !== 'open' ? word(is) : was === 'claimed' ? 'No longer assigned' : 'Opened again'))

const HOUR = 3_600_000
/** How hot a call is that was made so long ago. */
export const cooled = (ms: number) => (ms < HOUR ? 'ember' : ms < 4 * HOUR ? 'warm' : 'ash')
