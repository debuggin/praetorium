// Grids on a wrapping line cannot share tracks. Give each the width of the widest
// word, measuring the spans so changing a button's width never changes the measure.
customElements.define('praetorium-filters', class extends HTMLElement {
  private widths = new Map<Element, number>()
  private sizes = new ResizeObserver((changes) => {
    // In layout pixels, before a board is scaled down to fit its outline.
    for (const { target, contentRect } of changes) this.widths.set(target, contentRect.width)
    this.style.setProperty('--widest', Math.max(...this.widths.values()) + 'px')
  })
  private groups = new MutationObserver(() => this.watch())

  private watch() {
    this.sizes.disconnect()
    this.widths.clear()
    for (const word of this.querySelectorAll(':scope > .choices > button > span')) this.sizes.observe(word)
  }
  connectedCallback() {
    this.groups.observe(this, { childList: true, subtree: true })
    this.watch()
  }
  disconnectedCallback() {
    this.groups.disconnect()
    this.sizes.disconnect()
    this.widths.clear()
  }
})
