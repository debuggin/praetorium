# How Praetorium knows

A program that reads everything your agents write had better be clear about what it does with it. This page says where
Praetorium gets what it shows, what it never does, and what it can't know.

## What it reads

**The files of the apps.** Claude Code, Codex and Antigravity write every conversation to your disk, with each command, its
result and the tokens it took. Praetorium reads these files and keeps an index of them in its own data folder. It also looks
in the settings of the apps, and in the `.mcp.json` of the projects your agents work on, for the addresses of the three tools
and the tokens that go with them. It uses a token to ask the tool it belongs to and for nothing else.

**The folders your agents work in.** Praetorium looks there and in the folders above for `.git`, so that work in a worktree or a
subfolder is listed under its project. If a text you paste into the search names a file, it looks whether that file is there.

**The three tools.** It asks Pensum, Tabula and Forma through the same interface your agents use, but only ever sends calls
that read. In Pensum these are `read` and `find`, in Tabula `recall`, `read` and `list`, and in Forma `grep` and `searches`.

**The sources of your plugins.** If you've installed a [plugin](plugins.md), Praetorium asks the server that the plugin gets its
data from. It only sends the queries written in the plugin's `plugin.toml`, and only while somebody has the plugin open.

**The system.** Which programs are running, and who started them, tells Praetorium which agent is active and which one is
keeping the machine busy. When it can't tell who started a program, it looks at the environment variables of that program, as
far as the system lets it. That can be any program you have running, and environment variables often hold keys, so it matters
what happens to them: Praetorium takes the ids of the conversation from Claude Code, Codex and Antigravity,
`CLAUDE_CONFIG_DIR` and `CODEX_HOME`, and drops everything else on the spot. In WSL, and in a container on Windows or
a Mac, it can't see all that by itself, so a small script tells it, and ends again each time. A container on Linux looks for
itself. [Run it with Docker](docker.md#how-it-sees-your-agents) says how that works, and what it allows.

Antigravity can close a conversation's file and call the model idle while a command or a subagent is still working.
Praetorium checks whether Antigravity says the whole turn is over. While it is open, Praetorium follows the program
that held the file, the commands that name the conversation and the subagents working for it.

**The apps themselves.** Two things only the apps can tell, so Praetorium runs their command lines to ask. When it meets an
account for the first time, it asks the app for its version and who is signed in, with `claude auth status --json`,
`codex app-server` or, from Antigravity 1.6.4 on, `agy login --status`, and remembers the answer. And while **Usage** is open,
it asks each app at most once every five minutes how much of your limits is used, with `claude -p /usage`, `codex app-server`
and `agy usage --json`. None of this starts a conversation or uses a model. For the limits, the app asks its maker with your
own sign-in, and Praetorium only sees the answer. That needs Claude Code 2.1.273 or newer, or Antigravity 1.5.22 or newer. If
you don't want Praetorium to run the apps at all, set [`find = false`](settings.md#where-the-apps-and-tools-are).

## What it never does

It never writes to the files of the apps or to the three tools. It doesn't send us or anybody else anything about you, it
doesn't count how you use it, and it doesn't check for updates. Only three things can leave your machine because of it. One is
what your own apps ask their makers, as described above. Another is what Praetorium asks the three tools, and that only if you
run one of them on another machine. The third is what your [plugins](plugins.md) ask, if you've installed one whose server is
elsewhere.

It listens on your own machine only, until you [let other devices in](other-devices.md#let-your-phone-in), and other websites
can't read it through your browser.

## What it can't know

When Praetorium doesn't know something, it says so and doesn't guess. These are the gaps you're most likely to run into:

- **Whether an agent is stuck.** You see how long it has been quiet and in which command.
- **What happened before the records begin.** If an app has deleted old conversations, they're missing here too.
- **Antigravity after an update.** Nobody has published how it stores its conversations, so after an update something may be
  missing until we've taught Praetorium to read it again.
- **How busy some hardware is.** On Linux, only graphics cards from AMD say so. On macOS, we don't show the graphics card or
  the disks yet.
- **Which subagent of Claude Code keeps the machine busy.** Subagents run inside the agent that started them, so whatever they
  do counts for that one.
