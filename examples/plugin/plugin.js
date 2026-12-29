// The calls that agents made about a word: a page with a field for the word, and a card that keeps one word in sight.

/** An element with a class and what stands in it. Text goes in as text, so nothing in an answer can become HTML. */
function make(tag, className, ...inside) {
  const element = Object.assign(document.createElement(tag), { className })
  element.append(...inside)
  return element
}

/** Shows the calls about a word in `list`, and goes on doing so as new ones come. */
function follow(praetorium, word, number, list) {
  return praetorium.live('calls', { word, rows: praetorium.settings.rows }, ({ json }) => {
    number.textContent = json.total
    list.replaceChildren(
      ...json.calls.map((call) =>
        praetorium.link(
          `call:${call.n}`,
          make('span', 'cut', `${call.tool} ${call.name}`),
          make('span', 'small quiet push', new Date(call.at).toLocaleTimeString()),
        ),
      ),
    )
  })
}

export const pages = {
  calls(element, praetorium) {
    const number = make('span', '')
    const list = make('div', 'rows scroll example-list')
    const field = Object.assign(make('input', 'field'), { placeholder: 'A word', ariaLabel: 'A word' })
    const pin = Object.assign(make('button', 'pill', 'Pin to a board'), { hidden: !praetorium.pins })
    // The word stands in the address, so the page can be opened again as it is.
    field.oninput = () => praetorium.set({ word: field.value }, { step: false })
    pin.onclick = () => praetorium.pin('latest', { word: field.value })
    element.append(make('section', 'card bench example-page', make('header', 'bar', field, pin, make('span', 'quiet push', 'found ', number)), list))
    praetorium.keep('list', list)

    let word
    let stop = () => {}
    function change() {
      if (word === (praetorium.words.word ?? '')) return
      word = praetorium.words.word ?? ''
      if (field.value !== word) field.value = word
      stop()
      stop = follow(praetorium, word, number, list)
    }
    change()
    return { change }
  },
}

export const widgets = {
  latest(element, praetorium) {
    const { word = '' } = praetorium.words
    if (word) praetorium.title(`Calls about ${word}`)
    const number = make('p', 'number example-number', '0')
    const list = make('div', 'example-list')
    element.append(number, list)
    follow(praetorium, word, number, list)
  },
}
