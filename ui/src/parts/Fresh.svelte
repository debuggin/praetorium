<script lang="ts">
  // Over the top of a list that stands still: how many are new. It takes no room, so nothing moves for it.
  let { n, take, word = 'new' }: { n: number; take: () => void; word?: string } = $props()
</script>

<div class="over" role="status">{#if n}<button class="pill tight" onclick={take}>{n} {word}</button>{/if}</div>

<style>
  .over {
    position: sticky;
    z-index: 3;
    top: 4px;
    display: flex;
    justify-content: center;
    height: 0;
  }
  button {
    flex: none;
    border-color: var(--ember);
    background: var(--card);
    color: var(--ink);
  }
</style>
