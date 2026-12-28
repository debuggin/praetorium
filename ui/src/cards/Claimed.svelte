<script lang="ts">
  import { clock } from '../lib/clock.svelte.ts'
  import { data, titleOf, type Claim } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { steady } from '../lib/steady.svelte.ts'
  import { lasting } from '../lib/words.ts'
  import { within } from '../lib/work.ts'
  import Nothing from '../parts/Nothing.svelte'
  import TaskRow from '../parts/TaskRow.svelte'
  import Card from './Card.svelte'
  let { project = '' }: { project?: string } = $props()
  /** The longest untouched first: by the last call that named the item. */
  const claims = $derived(
    data.claims
      .map((claim) => ({ claim, item: data.byId.get(claim.id)! }))
      .filter(({ item }) => item?.state === 'claimed' && (!project || item.project === project))
      .sort((a, b) => (a.claim.named ?? 0) - (b.claim.named ?? 0)),
  )
  const list = steady(() => claims, ({ item }) => item.id, () => project)
  const left = $derived(claims.filter(({ claim }) => claim.state === 'ended').length)
  const ago = (at: number) => `${lasting(clock.now - at)} ago`
  function why({ holder, seen, named }: Claim) {
    const agent = holder && data.liveById.get(holder)
    const who = agent ? titleOf(agent) : ((holder && data.names.get(holder)) ?? holder ?? 'An agent that is not known here')
    return `${who} holds it${seen ? `; its last sign was ${ago(seen)}` : ''}. ${named ? `The last call that named the item was ${ago(named)}.` : 'No call has named the item.'}`
  }
</script>

<Card pin="list:claimed" {list} title="Claimed, the longest untouched first" number={claims.length} needs="tasks" all={() => claims.map(({ item }) => write.task(item))} n={claims.length} says="claimed items{within(project)}, the longest untouched first">
  {#snippet about()}in work{left ? `, ${left} by agents that have ended` : ''}{/snippet}
  {#each list.all as { claim, item } (item.id)}
    <TaskRow {item} glyph={false} bare>
      {#snippet more()}<span class="small quiet" data-tip={why(claim)}>{claim.state === 'ended' ? 'agent ended, ' : ''}{claim.named ? lasting(clock.now - claim.named) : 'never named'}</span>{/snippet}
    </TaskRow>
  {:else}<Nothing kind="empty" says="Nothing is claimed." />{/each}
</Card>
