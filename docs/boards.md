# Boards, second screens and widgets

A board is a page of cards that you put together yourself, for a screen you look at but don't work on. It has no menu, it
keeps itself up to date, and the cards stay where you put them.

## Make a board

Open **Boards** in the menu. There is one already, with five cards: what waits for you, the agents, what comes next, today,
and the load. Click **Boards** at the upper right and then **New board** to make your own.

Click **Arrange** to change it. You can drag a card by its handle to move it and by its corner to resize it, or do both with the
arrow keys. The other cards make room. **Add card** has the cards that aren't on the board yet, and **Done** saves it. If you leave without saving after moving something, Praetorium asks first.

**Auto** arranges the cards for you so that they fill the board. The first press gives each card the size its content
needs, and another press gives them all the same size.

![A board is arranged, and Auto fills it](images/arrange.gif)

Many other things can become a card. Wherever you see the pin, on a task, a list with its filters, a graph or a chart, you
can pin it to a board.

## Lay it out for another screen

You can arrange a board for a screen that you aren't sitting at. While you arrange, the button that says **This window**
lists screens and widgets with their sizes, standing across or upright, and takes a size of your own too. The board
then appears in an outline of that screen. If the system there enlarges everything, choose the same scale here.

## Give it a window of its own

`praetorium board NAME` opens the board in a window without the browser's bars, using Chrome, Edge or Chromium, and puts it
where that window was last time. If you switch on **Open in main window** under **Boards**, whatever you click on that board opens in your
ordinary Praetorium window instead of on the small screen.

## Put it into another program

Some programs show a web page as a widget, for example iCUE on Corsair's Xeneon Edge. **Boards**, then **Widget addresses**,
has an address for the board that is open, and one for each of the five cards by itself:

| Address | What it shows |
|---|---|
| `#/widget/…` | the board, without the bar above it |
| `#/card/waiting` | what waits for you |
| `#/card/agents` | the agents |
| `#/card/next` | what comes next |
| `#/card/today` | today |
| `#/card/utilisation` | the load of the machine |

These addresses stay the same, also when you rename the board. A card fills the widget it is put into, whatever its size.
