// What a state looks like: how hot it is, and its shape. Lists, chips, charts and graphs all ask here.

export type Shape = 'live' | 'ring' | 'dashed' | 'half' | 'dot' | 'bar' | 'cross'
type Look = { shape: Shape; colour: string; word: string }

const looks: Record<string, Look> = {
  // tasks
  claimed: { shape: 'live', colour: 'ember', word: 'in work' },
  open: { shape: 'ring', colour: 'ink-2', word: 'can start' },
  waiting: { shape: 'dashed', colour: 'steel', word: 'waits' },
  fresh: { shape: 'dot', colour: 'warm', word: 'done today' },
  completed: { shape: 'dot', colour: 'ash', word: 'done' },
  closed: { shape: 'bar', colour: 'ash', word: 'closed' },
  /** Nothing waits for it and it waits for nothing. */
  alone: { shape: 'ring', colour: 'ash', word: 'not linked' },
  // agents
  running: { shape: 'live', colour: 'ember', word: 'running' },
  idle: { shape: 'half', colour: 'warm', word: 'idle' },
  ended: { shape: 'dot', colour: 'ash', word: 'ended' },
  unknown: { shape: 'dashed', colour: 'ash', word: 'unknown' },
  // calls
  answered: { shape: 'dot', colour: 'ash', word: 'answered' },
  failed: { shape: 'cross', colour: 'red', word: 'failed' },
  refused: { shape: 'dot', colour: 'dull', word: 'refused' },
  notrun: { shape: 'dot', colour: 'dull', word: 'not run' },
  /** Older tools did not say whether they refused or failed. */
  untold: { shape: 'dot', colour: 'dull', word: 'not told' },
  unanswered: { shape: 'dashed', colour: 'steel', word: 'no answer' },
  // things in graphs that have no state
  thing: { shape: 'ring', colour: 'ink-3', word: '' },
  chosen: { shape: 'live', colour: 'ember', word: 'chosen' },
}
/** A state that praetorium does not know is shown by its own name. */
export const look = (state: string): Look => looks[state] ?? { shape: 'ring', colour: 'ink-3', word: state }

const HOUR = 3_600_000
/** How hot a call is that was made so long ago. */
export const cooled = (ms: number) => (ms < HOUR ? 'ember' : ms < 4 * HOUR ? 'warm' : 'ash')
