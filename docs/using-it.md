# Using Praetorium

Praetorium has eleven views, in the menu on the left. Most of the time you'll come with a question, so this page is sorted by
questions and says which view answers them. The one it leaves out is **Boards**, which has [a page to itself](boards.md). If
you have [plugins](plugins.md), their pages come after those eleven. The last part covers what works the same everywhere.

## What is everybody doing, and is anything stuck?

**Start** is the page for this. At the top are the active agents, ordered by time idle, with the command each of them is
running and how long it has been running. Praetorium never says that an agent is stuck, because it can't know that. What it
does know is one click away: what the agent is doing right now, what it was asked, which tasks are assigned to it and what it
last asked the three tools. At the very bottom is the path of the file with the whole conversation, in case you want to read
all of it.

Below that you see [how today compares with a usual day](#are-we-getting-anywhere), what starts next and what blocks it,
what was finished, and which assigned tasks nobody has touched for a while.

**Agents** lists all of them, including the ones that have ended. While an agent is alive, you'll find it below the one that
started it, even if the two are from different apps. For one that has ended, click it to see who started it.

![An agent, one of its calls, the task it was about, and back again](images/agent-to-task.gif)

## What did this agent ask, and what was it told?

**History** has every call that any agent made to Pensum, Tabula or Forma: what it asked, what it was told, and who asked.
You can narrow it down by tool, project, app, account or model. If you only care about a certain time, drag across that part
of the chart.

A red cross means that something really broke: the tool had a fault, or couldn't be reached. Everything else that didn't work
gets a dull brown point and one of three words. **Refused** means that the tool said no, for example because the task the
agent named doesn't exist. **Not run** means that the app never made the call or cut it off, for example because you didn't
allow it. **Not told** means that the call came to nothing and the record doesn't say why, which is how it is with older
calls from Claude Code.

## What holds this up?

**Graph** draws the tasks from left to right, starting at the root of the project, and each task is to the right of the ones
that block it. Click one, and everything that blocks it and everything it blocks lights up. What is finished or closed is
hidden at first, and so is a task that neither blocks another nor is blocked. Four of the buttons above the picture bring them
back: **Finished today**, **Finished** for what was finished before that, **Closed** and **Not linked**. **Longest chain
left** picks out the longest line of tasks that can only be done one after another. If you're in a hurry, those are the ones
to hurry with.

![Finding what holds a task up](images/what-holds-it-up.gif)

If you'd rather have the root on the right, there's a switch for that above the picture. The same view also has two more
graphs, one of what belongs to what and one of how the memories are linked.

**Tasks** shows the same tasks in five columns, or as a tree of epics. An **Assigned** task has an agent. A **Ready** one can
be started now, and a **Blocked** one can't, because another task has to be finished first. **Finished** ones are done, and
**Closed** ones turned out not to be needed. **Today** at the side narrows them to what was finished or opened today, and a
tap on one of the two numbers in a board's Today card takes you to the same list.

<a href="images/tasks-dark.webp">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="images/tasks-light.webp">
    <img src="images/tasks-dark.webp" alt="All tasks of a project in five columns: Assigned, Ready, Blocked, Finished and Closed">
  </picture>
</a>

## Are we getting anywhere?

**Today beside a usual day** on Start and **Today** on a board show the running totals of tasks finished and opened,
hour by hour. Both solid lines run from midnight to now, on the same scale. The dashed lines give the average totals at
each hour through to midnight, using up to seven whole days before today. They appear once there's a full day to go by.
Click a name in the legend to hide or show just that line.

**Progress** shows what was finished and what was opened each day, how much is left, and how long that will take at the
current pace, if there's a pace to go by. Choose a project at the top and you also get its epics, and a click on one of them
gives you the same numbers for that epic alone.

Tasks brought over from another store keep their original dates. Praetorium uses the first change of state that Pensum
recorded as the start of its history. Tasks created earlier form the starting backlog. Until there's a change of state,
Praetorium goes by creation dates alone.

Every task in a batch counts, even if they all finish in the same minute. A task finished twice counts once, at its last
finish, and only while it's still finished. Epics are left out.

## What do we know about this?

**Memories** searches Tabula, by meaning or by exact words. Open a memory and you see its history, the memories it's linked
to and the tasks that rely on it.

![A question is typed, and the memories that answer it light up](images/memories-by-meaning.gif)

**Code** searches any folder on your machine with Forma, as text or as syntax, and shows each hit inside its function. When
the search comes down to a few functions, you also see how many others call them, and a click tells you which. Searching by
syntax needs a Forma from 28 December 2026 or later.

**Objects** starts from any one thing, be it a project, a task, a memory, an agent or a call, and shows everything connected
to it. Click something in the picture to see what that is connected to, and click it again to fold it back up.

## Why is my machine so slow, and what have we used up?

**Usage** shows how busy the processor, the memory, the disks and the graphics card are, now and over the last hour, and
which agent's programs are to blame. Next to that is how much of each account's limits you've used and when they reset, and
below it the tokens for each day, by model, project, task and agent.

Tokens that came from the cache are counted separately, because they cost far less than the others. Output, uncached input
and cached input always add up to the number above them. We learned that one the hard way.

## Finding your way

**Opening and going back.** Click almost anything, an agent, a task, a memory or a call, and it opens next to what you were
looking at. From there you can click on to the next thing. The back button of your browser, and the one on your mouse, take
you back the same way, and if something is open on top of the page, they close that first. Go to another view and come back,
and it's just as you left it, filters included. Every place has its own address that you can keep.

**Search.** Press `Ctrl+K` (`Cmd+K` on a Mac) to search from anywhere. Outside a field, `/` works too. Type a few words, or
paste a piece of a chat, and Praetorium lists the tasks, memories, commits, files, functions and agents it mentions, as they
are now. Nothing opens until you choose it, and what you typed is still there the next time you open the search.

![A line from a chat is pasted into the search, and the tasks and the memory it names are listed](images/paste-search.gif)

**Copying a reference.** Point at a row, and the copy button at its end gives you a line like this one, which you can paste
to an agent:

```
pensum:harbour/p-5tb8e "Sell a ticket in one step"
```

Paste the line into the search and you'll find the thing again. To select several rows, hold `Ctrl` (`Cmd` on a Mac)
while you click them. Use `Shift` to select a range.

**Hiding what you don't need.** Most numbers with a label are also switches. Click "Active 5" and the active agents
disappear; click it again and they're back. The states above a board or graph work the same way, and so does the legend of
the tokens.

**Lists that stand still.** Everything stays up to date without reloading, but a list never moves while your pointer is on
it. New rows wait at the top until you click for them or move the pointer away.

**Keys.** Point at a view in the menu to see its shortcut. Outside a field, `1` to `9` and `0` open the first ten views
in order. Use the same digits with `Shift` for the next ten, starting with `Shift+1` for Boards, and with `Alt` (`Option`
on a Mac) for the ten after that. Plugin pages follow Boards. Pages past the thirtieth have no shortcut.

`j` and `k` go through a list, `Enter` opens something and `Escape` closes it again. `c` copies a reference to the
selection, the focused row or the open detail. Once you've clicked into a graph, the arrow keys go from one thing
to the next, `+` and `-` zoom, and `0` shows the whole graph.

## Showing it to others

Put `?private=1` before the `#` in the address, as in `http://127.0.0.1:8790/?private=1#/usage`, and Praetorium replaces your
name, your accounts, your mail addresses, the name of your machine and the addresses of your network before anything reaches
the page. It stays that way in that tab until you close it. That's how we made the pictures on these pages.

It's a plain search and replace for screenshots, so look at a picture before you send it to anyone. The names of your
projects are still in it, and so is whatever your agents wrote about. You can [add words of your
own](settings.md#words-to-hide-in-pictures).
