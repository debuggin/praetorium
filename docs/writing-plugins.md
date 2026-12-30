# Write a plugin

A plugin is a folder with two files: `plugin.toml` says what the plugin brings and which questions it asks, and `plugin.js`
draws it. You don't have to build anything, and you don't need a framework. This page first takes apart the example that comes
with Praetorium, and then goes through everything a plugin can use.

## Start from the example

Copy the folder `examples/plugin` from Praetorium's source to `plugins/example` in your [data
folder](settings.md#the-data-folder) and restart Praetorium. There's now a page **Calls about** at the end of the menu. Type a
word, and it lists the calls your agents made that have the word in them, with new ones on top as they come. There's a card of
the same name for your boards.

The example asks Praetorium itself, at its usual port 8790. If yours has another one, set the address in `settings.toml`, as
[Plugins](plugins.md#settings) shows with this very example.

Praetorium reads `plugin.toml` when it starts, so restart it after you've changed that file. For everything else, reloading
the page is enough. The folder in `plugins` can also be a link to the place where you work on it.

### What it brings

This is most of the example's `plugin.toml`:

```toml
interface = 2
name = "Example"

[pages.calls]
name = "Calls about"
icon = "M3.500 4.500h13v8.500h-7l-3.500 3v-3h-2.500zM7 8.700h6"
board = true

[widgets.latest]
name = "Calls about"
size = [620, 380]
page = "calls"

[sources.praetorium]
kind = "http"
url = "http://127.0.0.1:8790"

[queries.calls]
source = "praetorium"
every = 3
path = "/api/calls"
params = { q = "{{word}}", limit = "{{rows}}" }
values = { word = { kind = "text", usual = "" }, rows = "number" }
```

It has one page, one widget, and one query, which gets its answers from one source. The part after the dot, such as `calls` in
`[pages.calls]`, is the name you use in the script, and it's also in addresses and in people's boards. So choose it well and
keep it. All such names are made of letters, digits, `-` and `_`.

### How it's drawn

`plugin.js` exports a function for each page and each widget, under the same name. Praetorium calls it with an empty element
to draw into, and with an object that has everything else, which we call `praetorium`. A complete script for the widget can be
as short as this:

```js
export const widgets = {
  latest(element, praetorium) {
    const number = document.createElement('p')
    number.className = 'number'
    element.append(number)
    praetorium.live('calls', { word: 'ferry', rows: 1 }, ({ json }) => {
      number.textContent = json.total
    })
  },
}
```

`live` asks the query and calls your function with the answer, and again each time the answer changes. You don't need a timer,
and you don't have to clean up: when the card goes, the query ends.

Put text into the page as text, with `textContent` or `append`, as the example does. If you put an answer into `innerHTML`,
whatever somebody wrote into a log line becomes part of the page.

## The settings file

Every `plugin.toml` starts with these:

| Key | What it is |
|---|---|
| `interface` | the lowest version of the plugin interface that has everything your plugin needs. This page describes version `3`. Version `2` added pages beside a board's cards and `praetorium.touch`, version `3` added groups of filter buttons, and the rest was there in `1` |
| `name` | what the plugin is called |
| `style` | a CSS file in the folder, if you have one |

Praetorium refuses a plugin that asks for a higher `interface` than it knows, and tells people that they need a newer
Praetorium. If something in the file is wrong, such as a misspelt key, the whole plugin stays off, cards included. Its page
says what's wrong and where, and so does the terminal in which you started Praetorium.

### Pages, widgets and details

You can have as many of each as you like.

| Table | What it brings | Keys |
|---|---|---|
| `[pages.NAME]` | a page in the menu, at `#/plugin/FOLDER/NAME` | `name`, `icon`, `board` |
| `[widgets.NAME]` | a card under **Add card**, also at `#/card/plugin/FOLDER/NAME` | `name`, `size`, `page` |
| `[details.NAME]` | something that opens at the side, as a task or an agent does | `name` |

`icon` is the `d` of one SVG path on a grid of 20 by 20. It's drawn as a line, not filled. Without one, you get a plug. `size`
is the width and height in pixels, header included, at which the widget looks best. **Auto**, the button that arranges a board
by itself, goes by it. When somebody adds the widget or drags it smaller, it gets whatever room there is, so it has to work at
other sizes too. If you draw on a canvas, use a `ResizeObserver` to notice a new size. `page` puts a link to one of your pages
into the widget's header. The link takes the widget's words along, so use the same [words](#words-in-the-address) for the same
things in both.

### A page beside a board's cards

People can put whole pages beside the cards of a [board](boards.md) and swipe to them. If one of yours is good for that, give it
`board = true`, and it's offered under **Pages** when a board is arranged:

```toml
[pages.tides]
name = "Tides"
board = true
```

That's all you need if the page works as it is. Often it's better drawn another way there, since a board is used by finger, is
seen from further away, and may be wide and low. Then export a second function with the same name in `boards`, and Praetorium
calls that one on a board:

```js
export const pages = { tides(element, praetorium) { /* in the menu */ } }
export const boards = { tides(element, praetorium) { /* beside the cards of a board */ } }
```

It works like any other page, with the space around it that the cards have. A few things are good to know:

- Its [words](#words-in-the-address) are kept with the board in that browser. When people come back, even on another day, they
  see what they chose last. So show something useful from the start, without a tap first.
- While nobody sees the page, its live queries rest and what you `ask` waits. What you've drawn stays. When somebody swipes to
  it, they see that at once, and the queries go on. The same goes for your widgets while another page is in sight.
- A finger that moves sideways turns the page. An element that scrolls sideways keeps the finger for itself. So does one whose
  style has `touch-action: none` or `pan-y`, for example a chart that people drag over.

### Settings of your own

What people may want to change goes under `[settings]`, each with the value it has when nobody changes it:

```toml
[settings]
rows = 50
top = []
```

They write their own values into Praetorium's `settings.toml`, as [Plugins](plugins.md#settings) shows, and your script gets
the result as `praetorium.settings`. A value has to be of the same type as yours, and only names you've listed are accepted.
Otherwise the plugin stays off and says why. Whole and decimal numbers count as one type, so be ready for `6.5` where you
wrote `50`. An empty list takes any list, even one of tables.

### Sources and queries

A page can't ask another server by itself, because the browser won't let it, and a phone often couldn't reach that server
anyway. So Praetorium asks for you. A source is a server, and a query is one question to it:

| Key of a source | What it is |
|---|---|
| `kind` | `"http"` or `"greptimedb"` |
| `url` | its usual address; people can set another one |

| Key of a query | What it is |
|---|---|
| `source` | the name of the source |
| `every` | how many seconds to wait before asking again while somebody looks, also after a failure; 5 if you leave it out |
| `values` | the values the query takes, and what kind each is |

The script can only name a query and give it values. It can't change the question, and neither can anybody with a phone.

A long `every` spares the source, but it also means that people wait that long after the source was away. So keep it short
even for a list that rarely changes, unless the query is expensive.

Each value has a kind. Write `word = "text"`, or `word = { kind = "text", usual = "" }` if the script may leave it out.
`usual` is then the default.

| Kind | What the script gives | What it becomes in SQL | What it becomes over HTTP |
|---|---|---|---|
| `text` | a string | `'it''s'` | the string |
| `texts` | a list of strings | `('a', 'b')`, for use after `IN` | a list in `json`, the same parameter several times in `params` |
| `number` | a number | `12.5` | the number |
| `name` | the name of a table or a column | `"cpu_usage"` | the string |
| `span` | a length of time in whole seconds | `INTERVAL '60 seconds'` | the number of seconds |

### A source of the kind `http`

It answers in JSON. `path` is added to the address of the source and is always the same. `params` are the parameters after the
question mark. If the query has a `json`, Praetorium sends that with a POST, otherwise it's a GET:

```toml
[sources.shop]
kind = "http"
url = "http://127.0.0.1:8080"

[queries.find]
source = "shop"
path = "/api/find"
json = { words = "{{word}}", limit = 20 }
values = { word = "text" }
```

A place for a value is always a whole string, so `"{{word}}"` works and `"about {{word}}"` doesn't. If you need the longer
text, put it together in the script. You can use `params` and `json` in the same query, and write fixed values into both.

Your script gets the answer as `answer.json`. If the server answers with an error such as 404, the query has failed, and the
message has the number and the beginning of what the server said. Your script doesn't get that answer as JSON.

### A source of the kind `greptimedb`

It takes SQL. The address is the one for SQL, with the database at the end:

```toml
[sources.store]
kind = "greptimedb"
url = "http://127.0.0.1:4000/v1/sql?db=public"

[queries.errors]
source = "store"
every = 3
values = { service = { kind = "text", usual = "" }, span = "span" }
sql = """
SELECT timestamp, service_name, body FROM opentelemetry_logs
WHERE timestamp > now() - {{span}} AND severity_number >= 17
  AND ({{service}} = '' OR service_name = {{service}})
ORDER BY timestamp DESC LIMIT 100
"""
```

Praetorium writes each value with its own quotes, so don't put any around it. `'%{{word}}%'` is refused. To search in a text,
use `strpos(body, {{word}}) > 0`. A query has to be a single statement that only reads. In `TQL`, only numbers can be
values.

Always say how far back a query looks and how many rows it wants, because somebody will run your plugin on a store far larger
than yours. An answer over 32 MB is refused, and so is one that takes longer than 30 seconds.

Your script gets `answer.rows`, a list of objects with the names of the columns as keys, and `answer.columns`, a list of
`{ name, type }`. JavaScript can't hold whole numbers beyond 2^53 exactly, and a time in nanoseconds is one of those.
Praetorium gives you such a number as a string. Use `BigInt`, or turn it into milliseconds in the SQL.

## The script

`plugin.js` is an ES module, and it can import other modules from its folder, as in `import { draw } from './draw.js'`. It
exports up to four objects, `pages`, `widgets`, `details` and [`boards`](#a-page-beside-a-boards-cards), whose functions have
the names from `plugin.toml`. All of them work the same way, and they may be `async`.

A page gets an element that fills the view. A widget's element is inside a card that already has the name at the top. It's as
high as the rest of the card, and the card scrolls if there's too much in it. A detail's element is below its title at the
side.

If the function returns a function, Praetorium calls that when the page, card or detail goes away. If you also want to know
when something changes around you, return an object instead:

```js
export const pages = {
  calls(element, praetorium) {
    const draw = () => { /* uses praetorium.words, praetorium.theme and praetorium.phone */ }
    draw()
    return { change: draw, end: () => console.log('gone') }
  },
}
```

`change` is called when the theme, the board's text brightness or `phone` changes. On a page it's also called when the
[words in the address](#words-in-the-address) change. A page's function is only called once while the page is open,
so without `change` a page doesn't notice when somebody goes back.

### Ask for data

| Call | What it does |
|---|---|
| `praetorium.live(query, values, show, wrong, { every })` | calls `show(answer)` now and whenever the answer changes; gives back a function that stops it |
| `praetorium.ask(query, values)` | asks once, and gives a promise of the answer |

Praetorium asks a live query once for everybody who's looking at the same one with the same values, and doesn't ask at all
while nobody is looking. If the source can't be reached, it says so in your plugin's place and goes on asking. If you'd rather
show that yourself, pass a function as `wrong`, and it gets the message. With `every` you can ask less often than
`plugin.toml` says, for example for a query over a whole month.

`ask` doesn't try again. If the source can't be reached, the promise is rejected, and unless you catch that, the message
stands in your plugin's place, even after the source is back. So use `live` in a detail too, unless one answer is all you'll
ever need.

`answer.at` says when the answer last changed, in milliseconds since 1970. Praetorium only knows that for as long as somebody
has been looking, so it's never earlier than the first look.

If one of the values changes, stop the live query and start another one. The example does this when you type.

### Words in the address

A page's filters belong in its address, so that people can go back to them, and can bookmark them. We call these the words of
the page: in `#/plugin/example/calls?word=ferry` there's one, it's called `word`, and it's `ferry`. `praetorium.words` has
them as an object of strings, and `praetorium.set({ service: 'shop' })` changes one and leaves the others. An empty string
removes a word. Each `set` is a step that the back button undoes. For somebody typing into a field that would be a step for
every letter, so use `praetorium.set({ word }, { step: false })` there. You can't use `way`, `whole` and `board`, because
Praetorium needs them.

A widget has words as well, and they're kept with the board. That's how one widget can show different things on different
cards. When `praetorium.words` doesn't have what the widget needs yet, draw something to choose from and call `set` with the
choice. The card then starts again: its function is called once more, with the word in place, and `change` isn't called. While
a board is being arranged, its cards don't answer, so people have to click **Done** before they can choose, and so do you when
you try it. When a card is open at its own address, `set` changes that address.

Only the machine Praetorium runs on can change a board. On every other device `praetorium.sets` is `false` in a widget on a
board, so say there that nothing has been chosen yet.

A board can't have two cards that are exactly the same, so the same widget with the same words can only be there once. `set`
gives you a promise, and when the board already has such a card, or can't be saved, that promise is rejected with a message
for people. If you don't catch it, the message stands in the card.

People can also choose on your page. `praetorium.pin('latest', { word })` asks them which board the widget should go to. Only
offer it when `praetorium.pins` is `true`.

### Open something at the side

`praetorium.link(thing, ...inside)` gives you a row that opens something at the side when it's clicked. What comes after the
thing is what's in the row, text or elements. A thing is written like this:

| Thing | What opens |
|---|---|
| `task:p-5tb8e` | a task in Pensum |
| `memory:t-x2k9d` | a memory in Tabula |
| `agent:` and the id of its conversation | an agent |
| `call:` and its number | a call to one of the three tools |
| `praetorium.own('trace', id)` | your own detail `trace`; the id can be any text |

Your detail finds the id in `praetorium.id`. It has no words, and can't set any. Its title is the id until you call
`praetorium.title(text)`, so do that before you ask for anything, in case the answer doesn't come.

If you want to make the link yourself, `praetorium.href(thing)` gives you the address, and `praetorium.open(thing)` opens it
from the script. `praetorium.page('calls', { word: 'ferry' })` gives you the address of one of your pages, for the `href` of a
link. If that page is the one people are looking at on a board, the link stays there. A link looks like the text around it. Give
it the class `pill` and it looks like a button.

### Everything else

| Name | What it is |
|---|---|
| `praetorium.settings` | your settings, with what people have changed |
| `praetorium.theme` | `'dark'` or `'light'` |
| `praetorium.phone` | whether the window is as small as a phone: up to 640 pixels wide, or a phone on its side |
| `praetorium.touch` | whether it's used by finger: on a phone or a tablet, and on every board |
| `praetorium.private` | whether names are being [hidden for a picture](using-it.md#showing-it-to-others) |
| `praetorium.title(text)` | sets the title of a widget or a detail |
| `praetorium.keep(name, element)` | remembers how far an element was scrolled, for when people come back |
| `praetorium.keep(name, { save, load })` | the same for anything else, such as what was unfolded |

When names are being hidden, the answers you get have the stand-ins in them already. So you don't have to do anything, but
don't expect a name from such an answer to work as a value.

`load` is called at once with what `save` returned when the place was left, or with `undefined` the first time.

## Make it look right

Your plugin is part of the page, so Praetorium's styles apply to it, and it should look as if it had always been there. Use
the colours by their names, and light and dark work by themselves:

| Colour | What it's for |
|---|---|
| `--ember` | what is live, or needs somebody's attention |
| `--warm`, `--ash` | what is cooling down, and what is over |
| `--steel` | what is blocked |
| `--red` | what failed, and nothing else |
| `--ink`, `--ink-2`, `--ink-3` | text, from strong to quiet |
| `--card`, `--raised` | the ground of a card, and something raised on it |
| `--line`, `--line-strong` | a line, and one that has to be seen on something raised or under the pointer |
| `--tone-1` to `--tone-6` | the parts of one chart |

If you show states, call them what Praetorium calls them, so that people meet one word for one thing. A task is **Ready**,
**Assigned**, **Blocked**, **Finished** or **Closed**, and an agent is **Active**, **Idle** or **Ended**. Use `--ember` for
Assigned and Active, `--steel` for Blocked, `--warm` for Idle, and `--ash` for what is finished, closed or ended.

On a dark board **Text brightness** dims all three text colours, `--ink` most and `--ink-3` least.
In a style, `color: var(--ink-2)` follows the slider automatically. For a canvas, read the colour with
`getComputedStyle(element).getPropertyValue('--ink-2')` and read it again in `change`.

These classes are there for you:

| Class | What it makes |
|---|---|
| `card` | the box that everything on a page is in |
| `bench` | together with `card`, a box that fills the page |
| `bar` | things beside each other, such as filters |
| `field`, `pill`, `pill tight` | an input or a select, a button, and a small button |
| `choices` | a group of buttons as wide as the longest label, with each label centred |
| `row who` | a line in a list that can be clicked; `praetorium.link` has it already |
| `rows scroll` | a list that scrolls |
| `number` | the single big number on a card, always 56 pixels high |
| `small`, `quiet`, `code` | smaller, quieter, and in the font for code |
| `cut` | text that's cut off at the end of its line, with a tooltip that has all of it |
| `lines` | text that's cut off after two lines, or after `--n` lines if you set that, with the same tooltip |
| `push` | moves something to the right end of its row |

A `pill` looks chosen when it has the class `on` or `aria-pressed="true"`. A `row who` puts what's in it on one line, and on a
phone it wraps. If you want it laid out differently, use `row` with a class of your own. In a `bench`, a `bar` and the rows of
a list bring their own space at the sides. Give anything else 10 pixels left and right, and it lines up with them.

On a board, the text of a card gets larger with the card. `number` and `small` keep their size.

A text field and a drop-down list are a plain `input` and `select` with the class `field`. Give each a label or an
`aria-label`, and a text field also a placeholder that says what it does, such as "Filter calls by text". In a `select`, the
choice that shows everything has an empty value or the attribute `data-all`, and it looks quieter while it's chosen. If a choice
has a number, put that into a `span` at its end. The arrow, the colours and the spacing come from Praetorium. On a touch screen,
the system shows its own list.

If people choose one thing of several, such as a level or a length of time, put the buttons into an element with the class
`choices`, and they're all as wide as the longest label. When you have several such groups on a line, put them into a
`praetorium-filters` element, and the buttons of all groups get the same width, also when a label changes. Use the same size of
pill for all of them, and wrap each label in a `span`. This needs `interface = 3` in `plugin.toml`.

```html
<praetorium-filters>
  <div class="choices" role="group" aria-label="Level">
    <button class="pill tight" aria-pressed="true"><span>All</span></button>
    <button class="pill tight" aria-pressed="false"><span>Warnings</span></button>
    <button class="pill tight" aria-pressed="false"><span>Errors</span></button>
  </div>
  <div class="choices" role="group" aria-label="View">
    <button class="pill tight" aria-pressed="true"><span>Service</span></button>
    <button class="pill tight" aria-pressed="false"><span>Stream</span></button>
  </div>
</praetorium-filters>
```

When there's too little room, whole groups move to the next line. A group that is wider than the page on its own scrolls
sideways. If you have just one group, put it into an element with the class `choice-strip` instead, and it scrolls the same way.
Buttons that do something else, such as copying or removing a filter, don't belong in a group.

If an element has the attribute `data-tip`, its text appears as a tooltip. [`look.css`](../ui/src/look.css) has all the rest,
but only what's on this page is meant to stay as it is.

Your own style applies to the whole of Praetorium, not just to your plugin. So start every class with your plugin's name, as
in `example-list`, and don't style plain elements such as `button`.

Then look at your plugin in dark and in light, in a narrow window, and on a board. Boards have [a light and dark setting of
their own](boards.md#give-it-a-window-of-its-own), and a card at its own address is always dark. The window of a phone is 390
pixels wide, and a finger needs something 44 pixels high to hit. On a touch screen, Praetorium gives `field` and `pill` that
height by themselves.

## When it doesn't work

If something goes wrong in your script, the page or card it happened in shows the message and usually the line, and the
browser's console has the rest. Praetorium can't always tell which card it was, for example after a timer of your own, and
then all of your plugin's cards show it. If the message is about a query, it comes from Praetorium or from the source itself.
When a syntax error doesn't say where it is, `node --check plugin.js` does.

Before you give your plugin to others, write down what it needs, which settings it has, and what its folder has to be called.
Praetorium uses its `plugin.toml`, and it gives the page these kinds of files: `.js`, `.mjs`, `.css`, `.json`, `.svg`, `.png`,
`.jpg`, `.jpeg`, `.webp` and `.woff2`. Other files can be in the folder too, but no page gets them.
