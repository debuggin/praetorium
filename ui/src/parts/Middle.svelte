<script lang="ts">
  // A path or an id that gives way in its middle, so that its end stays to be read.
  let { text }: { text: string } = $props()
  const at = $derived(Math.max(0, text.length - 26, text.lastIndexOf('/', text.length - 2)))
</script>

<span class="middle"><span class="cut">{text.slice(0, at)}</span><span>{text.slice(at)}</span></span>
