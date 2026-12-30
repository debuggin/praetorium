# Praetorium

[![Windows x64 tests on main](https://github.com/debuggin/praetorium/actions/workflows/windows.yml/badge.svg?branch=main)](https://github.com/debuggin/praetorium/actions/workflows/windows.yml)
[![Linux x64 tests on main](https://github.com/debuggin/praetorium/actions/workflows/linux-x64.yml/badge.svg?branch=main)](https://github.com/debuggin/praetorium/actions/workflows/linux-x64.yml)
[![Linux arm64 tests on main](https://github.com/debuggin/praetorium/actions/workflows/linux-arm64.yml/badge.svg?branch=main)](https://github.com/debuggin/praetorium/actions/workflows/linux-arm64.yml)
[![macOS Intel tests on main](https://github.com/debuggin/praetorium/actions/workflows/macos.yml/badge.svg?branch=main)](https://github.com/debuggin/praetorium/actions/workflows/macos.yml)
[![Release and its tests](https://github.com/debuggin/praetorium/actions/workflows/release.yml/badge.svg?event=push)](https://github.com/debuggin/praetorium/actions/workflows/release.yml)
[![Latest version](https://img.shields.io/github/v/release/debuggin/praetorium)](https://github.com/debuggin/praetorium/releases/latest)
[![Apache 2.0 licence](https://img.shields.io/github/license/debuggin/praetorium)](LICENSE)

Praetorium shows you what your AI agents are doing. It is one page in your browser on which you see every agent of Claude
Code, Codex and Antigravity that runs on your machine, what each one is busy with and for how long it has been idle, what
starts next and what blocks it, and how much of your subscriptions is left. If your agents use
[Pensum](https://github.com/debuggin/pensum) for their tasks, [Tabula](https://github.com/debuggin/tabula) for their memory
or [Forma](https://github.com/debuggin/forma) to search your code, you also see every question they ask these three and every
answer they get.

It runs on your own machine, reads what the apps and tools write down anyway, and changes none of it. It doesn't send any of
that anywhere. To find out how much of your limits is left, it asks the apps, and they ask their makers. If you only ever run
one agent and watch it work, you don't need Praetorium, because you're already looking at it.

A *praetorium* was the commander's tent in a Roman camp, where the reports came in.

<a href="docs/images/start-dark.webp">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/images/start-light.webp">
    <img src="docs/images/start-dark.webp" alt="Start shows the active agents, how many tasks have been finished and opened today compared with a usual day, and what starts next">
  </picture>
</a>

## Start it

### Install from a release

Choose the file for your machine on the [latest release](https://github.com/debuggin/praetorium/releases/latest).
You can check the download by comparing its SHA-256 hash with the line for that file in `SHA256SUMS`.
Extract the file, open a terminal in the extracted folder and run the command in the last column.

| Your machine | The file ends in | Install |
| --- | --- | --- |
| Windows x64 | `-windows-x64.zip` | `./praetorium.exe install` in PowerShell |
| Linux x64 | `-linux-x64.tar.gz` | `./praetorium install` |
| Linux ARM64 | `-linux-arm64.tar.gz` | `./praetorium install` |
| Mac with an Intel chip | `-macos-x64.tar.gz` | `./praetorium install` |

On a Mac with Apple silicon, [build Praetorium from source](#build-from-source); we don't test it there.

To update, do the same with the new release.

### Build from source

You need Git, Rust 1.101 or newer, Node 22.18 or newer, and the C compiler that Rust uses on your system. On Windows that
compiler comes with the workload *Desktop development with C++* of Visual Studio Build Tools. If Cargo says that `trim-paths`
is required, your Rust is too old: `rustup update stable && rustup default stable`.

```sh
git clone https://github.com/debuggin/praetorium.git && cd praetorium
cd ui && npm ci && npm run build && cd ..
cargo build --release
target/release/praetorium install
```

### Run the installed program

`install` puts the program into the folder `.praetorium` in your home, and it runs from there. You can move or delete
the folder you cloned or extracted. Run `~/.praetorium/praetorium --version` to see which version you have.
To start Praetorium and open the page, run

```sh
~/.praetorium/praetorium --open
```

Praetorium finds the apps and the three tools by itself, so there is usually nothing to set up. The first start reads all
your agents' conversations once, which takes anything from seconds to a few minutes. After that it reads only what is new.

For a container, see [Run it with Docker](docs/docker.md). [Getting started](docs/getting-started.md) goes through all
of this more slowly.

## What it shows

**Agents.** You see which agents are active, in which command, and how long each has been idle, with the longest at the top.
Click an agent and you see its prompt and what it is doing right now. None of this needs the three tools.

<a href="docs/images/agents-dark.webp">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/images/agents-light.webp">
    <img src="docs/images/agents-dark.webp" alt="The agents found by the word praetorium: one that is active, with the command it is running, its model and account and how long it has been idle, and below it those that have ended">
  </picture>
</a>

**Usage.** You see how busy your machine is and which agents keep it busy, how much of each subscription is used, and where
the tokens went. This doesn't need them either.

<a href="docs/images/usage-dark.webp">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/images/usage-light.webp">
    <img src="docs/images/usage-dark.webp" alt="The load of the machine and who causes it, how much of each account is used, and the tokens of each day">
  </picture>
</a>

**Calls.** Every question an agent asks one of the three tools appears the moment it's asked. A point runs along the line of
that tool at the top of the page, and the call lands in the list with who asked and what the answer was.

![Calls come in: a point runs along the line of the tool, and a new row slides into the list](docs/images/calls-live.gif)

**Tasks.** Pensum knows which task blocks which, and Praetorium draws it. Click a task and everything that blocks it and
everything it blocks lights up. One button shows the longest chain of tasks that can only be done one after another,
which is the one worth hurrying.

![One button picks the longest chain of tasks left out of the whole graph](docs/images/longest-chain.gif)

**Memories.** Look for a decision in Tabula by what it means, and read it with what it replaced, what it is linked to, and
which tasks rest on it.

<a href="docs/images/memories-dark.webp">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/images/memories-light.webp">
    <img src="docs/images/memories-dark.webp" alt="A search in Tabula by meaning, and one memory opened with the tasks that rest on it and the memories it is linked to">
  </picture>
</a>

**Code.** A search with Forma shows each hit in its function, with who calls that function and what it calls.

<a href="docs/images/code-dark.webp">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/images/code-light.webp">
    <img src="docs/images/code-dark.webp" alt="A search with Forma, and a function opened with who calls it">
  </picture>
</a>

You don't need all three. Without one of the tools, or without one of the apps, everything else works in full. Only its own
view is empty, and says in one line what is missing and where to add it.

**Boards.** Put the cards you want on a [board](docs/boards.md), for a second screen or for a widget in another program. On
Windows a board has a window of its own for a [touch screen](docs/boards.md#set-up-a-second-touch-screen-in-windows-11).
When you touch it, your mouse pointer stays where it is. Swipe sideways to get from the cards to whole pages that your
plugins bring.

![A finger draws the bar down over a board, and pushes it up again](docs/images/bar-by-finger.gif)

**Whatever else you need.** A [plugin](docs/plugins.md) adds pages and cards that Praetorium doesn't have.
[Telemetry](https://github.com/debuggin/praetorium-telemetry) is one of them: it shows the metrics, traces and logs that your
programs send to a GreptimeDB. You can also [write your own](docs/writing-plugins.md), which takes two files and no build.

There is more in [Using Praetorium](docs/using-it.md), such as how fast the work is going, or what an agent was told in reply
to a question last week. It also works [on your phone](docs/other-devices.md).

## Why Praetorium exists

I run a lot of AI agents, and for the longest time the hard part was getting them to use anything I gave them. They forgot
what I had decided, so we built Tabula. They lost track of their own work, so we built Pensum. They changed functions without
asking who calls them, so we built Forma. Each of those was a fight, and each has a readme of its own with the casualties in
it. Then, rather to my surprise, it worked. The agents looked things up, claimed their tasks and searched before they cut. By
then there were more than a dozen of them at work at once, each deep in a conversation of its own, and I sat in front of a
humming machine without the faintest idea what any of them were doing.

So I did what every manager does who can't see the work, and asked for status updates. I asked what everybody was on, and
whether that was still the most important thing, and then I asked again, because by the time an agent had put down its work,
looked into it and written me a tidy report, the report was about the past. I couldn't tell whether we were having a fast day
or a slow one. Worst of all, I couldn't tell when something had got stuck, because an agent that is stuck doesn't complain.
From where I sat, it looked exactly like one that was thinking hard.

What really annoyed me is that nobody had been hiding anything. My agents run in Claude Code, Codex and Antigravity, and all
three write down everything an agent does, line by line, on my own disk. Pensum knows who has claimed what, and what waits
for it. I had been interrupting my agents all day to ask them for things that were lying in a folder.

Fine, then somebody just had to read that folder out to me. I had my agents build a page that did, and for the first time I
could see all of them at once. I could also see that the page couldn't add. It gave me an enormous number of tokens, with its
parts listed neatly underneath, and the parts came to many times the whole. My review was "that math aint mathing". There was
an explanation, of course, because there always is: the big number left out whatever had come from the cache. I didn't want
an explanation, I wanted a sum.

We fixed the sum, and then my agents started to help. All I wanted was to paste something from a chat into the normal search
box, and what I got was an entire new page for pasted messages. I asked for my name to be hidden in screenshots, and they
went on a rampage of disguising things, as if I were going into witness protection, until the pages were a hell of a mess. I
wanted the thing on the little second screen on my desk, which shows web pages inside a program of its own, and Praetorium
refused to be shown inside any other program. That was for my own safety, which nobody had asked for, and it ruled out
precisely that screen. Then one day I opened the home page and found a different one, with everything I used to see at a
glance now several clicks deep. I was having a window built so that I could see what my agents were up to, and the one thing
I couldn't see was what they were up to with the window.

So we started taking things away. The page for messages went, and the search box takes a paste. The disguise became a plain
search and replace, because it's for screenshots, dude. The ban on being shown inside other programs went as well, since my
little screen had never been the enemy. I also got my home page back. My agents may still have ideas about Praetorium, and
some of them are good, but I hear about them before anything changes underneath me.

What is left is a window, and a window doesn't have opinions. Praetorium won't tell you that an agent is stuck, because it
can't know that. It tells you that this one has been silent for fourteen minutes, in this command, and puts whoever has been
silent longest at the top. Whether that's a hard problem or a hung build is for you to find out, but at least you know which
door to knock on.

And then the work took off. On 27 December, the first day we have records of and not quite a whole one, my agents finished 40
tasks. On the 28th, with all four tools at work, they finished 103. I didn't have to ask anybody for those numbers. Whether
we're having a fast day or a slow one is now a graph I can look at, and nobody has to put down their work to tell me about
the past.

What we do differently since then:

- If you want to know how the work is going, look at what it leaves behind. A report is written for you, and it shows.
- A surprise is a bug, however nice it looks. We went looking for them once and found eleven.
- When Praetorium doesn't know something, it says so. In its first days it told me on its front page that it didn't know yet
  what a usual day looks like, and it was right.

## Documentation

- [Getting started](docs/getting-started.md) takes you from nothing to the first look, on Windows, Linux and macOS.
- [Using Praetorium](docs/using-it.md) goes through the views by the questions they answer.
- [Boards, second screens and widgets](docs/boards.md) shows how to put the cards you want on the screen you have.
- [Plugins](docs/plugins.md) add pages and cards that Praetorium doesn't have, and [Write a plugin](docs/writing-plugins.md)
  shows how to make your own.
- [On your phone, and with a domain of your own](docs/other-devices.md) covers other devices, your domain and its certificate.
- [Run it with Docker](docs/docker.md) covers the container, and how it sees your agents from in there.
- [Settings](docs/settings.md) lists everything that can be set.
- [How Praetorium knows](docs/how-it-knows.md) says what it reads, what it never does, and what it can't know.

## Build and test

On macOS, give the network tests a second loopback address with `sudo ifconfig lo0 alias 127.0.0.2 up`.
It stands in for another device. Remove it afterwards with `sudo ifconfig lo0 -alias 127.0.0.2`.

`cargo test` tests the program, and `npm run check && npm test` in the folder `ui` tests the code of the pages. Another set
of tests clicks through the pages in a real browser. It needs Google Chrome, and you have to build Praetorium and its example
first:

```sh
cargo build --bin praetorium --example harbour
cd ui && npm run test:browser
```

All tests run on an invented harbour that sells ferry tickets. You can walk around in it too, without any agents or tools of
your own: `cargo run --example harbour -- demo` builds it in the folder `demo` and tells you how to start Praetorium on it.
The pictures on these pages aren't of the harbour. They show our own agents at work, [with our names
hidden](docs/using-it.md#showing-it-to-others).

## Origin and licence

[NOTICE](NOTICE) names what is built into Praetorium. The licence is Apache-2.0; the full text is in [LICENSE](LICENSE).
