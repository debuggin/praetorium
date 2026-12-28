# Using Praetorium

Praetorium has eleven views, in the menu at the left. Most of the time you'll come with a question, so this page is
sorted by the questions and says which view answers them. The last part covers what works the same everywhere.

## What is everybody doing, and is anything stuck?

**Start** answers this without asking you anything. At the top is everyone at work, with the command they are in and for how
long, and whoever has been silent the longest comes first. Praetorium never says that an agent is stuck, because it can't
know. It tells you how long it has been quiet and in what, and a click takes you to its conversation.

Below that you see whether today is faster or slower than usual, what comes next and what it waits for, what was finished,
and which tasks were claimed and then left alone.

**Agents** lists all of them, including the ones that have ended. An agent that was started by another stands below it,
even if the two are from different apps.

![An agent, one of its calls, the task it was about, and back again](images/agent-to-task.gif)

## What did this agent ask, and what was it told?

**History** has every call that any agent made to Pensum, Tabula or Forma, with the question, the answer and who asked. You
can narrow it by tool, project, app, account or model. To see only a certain time, draw over that part of the chart.

## What holds this up?

**Graph** draws the tasks from left to right, starting at the root of the project, and a task stands to the right of what it
waits for. Click one, and everything it waits for and everything that waits for it lights up. Finished work is hidden until
you click "done" above the picture. The button for the longest open chain shows you the longest row of tasks that
have to be done one after another, which is where hurrying helps.

![Finding what holds a task up](images/what-holds-it-up.gif)

The same view has two more graphs: what belongs to what, and how the memories are linked. If you prefer the root at the
right, switch it above the picture.

**Tasks** has the same tasks as a board, from what is in work to what is finished, and as a tree of epics.

## Are we getting anywhere?

**Progress** shows what was finished and what was opened on each day, how much is left, and how long that will take at the
current pace, if there is a pace to go by. Click an epic to see only that one.

## What do we know about this?

**Memories** searches Tabula, by meaning or by exact words. A memory opens with its history, the memories it is linked to
and the tasks that rest on it.

**Code** searches any folder on your machine with Forma, as text or as syntax. Each hit is shown in its function. When only
a few functions are found, you also see who calls them and what they call, in Forma's own words. Searching by syntax needs
a Forma from 28 December 2026 or later.

**Objects** starts from any one thing, be it a project, a task, a memory, an agent or a call, and shows everything that hangs
on it. Click something in the picture to open what hangs on that, and click it again to fold it away.

## Why is my machine so slow, and what have we used up?

**Usage** shows the load of the processor, the memory, the disks and the graphics card, now and over the last hour, and
which agent's programs cause it. Next to that is how much of each account's limits is used and when they reset, and below
it the tokens for each day, by model, project, task and agent.

Tokens that came from the cache are counted separately, because they cost far less than the others. The three kinds
always add up to the number above them.

## Finding your way

**Opening and going back.** Anything that stands for something can be clicked, and opens beside what you were looking at.
From there you can go on to the next thing. The browser's back button, and the one on your mouse, take you back the same
way, and close what lies on top first. If you go to another view and come back, it is as you left it, with its filters. Every
place has an address of its own that you can keep.

**Search.** `Ctrl+K` or `/` opens the search from anywhere. You can type words, or paste text from a chat: Praetorium lists
the tasks, memories, commits, files, functions and agents that the text names, as they stand now. Nothing opens until you
choose it, and what you typed last is still there when you open the search again.

**Copying a reference.** The small glyph on each row copies a line like this one, which you can paste to an agent:

```
pensum:harbour/p-5tb8e "Sell a ticket in one step"
```

Paste the line into the search and you find the thing again. To copy several at once, hold `Ctrl` or `Shift` while you
click them.

**Hiding what you don't need.** What counts something is also a switch. Click "running 5" and the running ones are hidden;
click it again and they are back. The same goes for the states above a board or graph and for the legend of the tokens.

**Lists that stand still.** Everything is up to date without reloading, but a list never moves while your pointer is in it.
New rows wait at the top until you ask for them or move away.

**Keys.** `1` to `9` and `0` change the view, `j` and `k` go through a list, `Enter` opens and `Escape` goes one step out.
`c` copies a reference to what is chosen. In a graph, the arrow keys go from one thing to the next, `+` and `-` zoom, and `0`
shows all of it.

## Showing it to others

Put `?private=1` before the `#` in the address, as in `http://127.0.0.1:8790/?private=1#/usage`, and Praetorium replaces
your name, your accounts, mail addresses, the name of your machine and the addresses of your network with stand-ins before
anything reaches the page. It holds for that tab until you close it. That's how the pictures on these pages were made.

It is a plain replacing of text for screenshots, so look at a picture before you send it to anyone. The names of your
projects and whatever your agents wrote about are still there. You can [add words of your own](settings.md#words-to-hide-in-pictures).
