// Grids on a wrapping line cannot share tracks. Give each the width of the widest
// word, measuring the spans so changing a button's width never changes the measure.
customElements.define('praetorium-filters', class extends HTMLElement {
  private sizes = new ResizeObserver(() => {
    const words = this.querySelectorAll(':scope > .choices > button > span')
    const widest = Math.max(0, ...Array.from(words, (word) => word.getBoundingClientRect().width))
    this.style.setProperty('--widest', widest + 'px')
  })
  private groups = new MutationObserver(() => this.watch())

  private watch() {
    this.sizes.disconnect()
    for (const word of this.querySelectorAll(':scope > .choices > button > span')) this.sizes.observe(word)
  }
  connectedCallback() {
    this.groups.observe(this, { childList: true, subtree: true })
    this.watch()
  }
  disconnectedCallback() {
    this.groups.disconnect()
    this.sizes.disconnect()
  }
})
