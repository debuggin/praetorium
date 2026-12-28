# How Praetorium knows

A program that reads everything your agents write had better be clear about what it does with it. This page says where
Praetorium gets what it shows, what it never does, and where it doesn't know.

## What it reads

**The files of the apps.** Claude Code, Codex and Antigravity write every conversation to your disk, with each command, its result
and the tokens it took. Praetorium reads these files and keeps an index of them in its own data folder.

**The three tools.** It asks Pensum, Tabula and Forma over the same interface that your agents use, but sends only the calls
that read. In Pensum these are `read` and `find`, in Tabula `recall`, `read` and `list`, and in Forma `grep` and `searches`.

**The system.** Which programs run and who started them tells Praetorium which agent is at work and which one loads the
machine.

**The apps themselves.** How much of your limits is used, only the makers know. While the page on usage is open, Praetorium
asks each app at most once every five minutes, with `claude -p /usage`, `codex app-server` and `agy usage --json`. These
don't start a conversation or use a model. The app then asks its maker, signed in as you are, and Praetorium sees only the
answer. This needs Claude Code 2.1.273 or newer, or Antigravity 1.5.22 or newer.

## What it never does

It never writes to the files of the apps or to the three tools. It sends nothing to anyone, has no statistics about you, and doesn't look
for updates. The requests above, by your own apps, are the only ones that leave your machine because of it.

It listens on your own machine only, until you [let other devices in](other-devices.md#let-your-phone-in), and web pages from
elsewhere can't read it through your browser.

## What it can't know

Where something isn't known, Praetorium says so and doesn't guess. The gaps you are most likely to meet are these:

- **Whether an agent is stuck.** You see how long it has been silent and in which command.
- **What happened before the records begin.** If an app has deleted old conversations, they are missing here too.
- **Antigravity after an update.** Its format isn't published, so a new version can hide something until Praetorium learns to
  read it again.
- **The load of some hardware.** On Linux, graphics cards report their load only if they are from AMD. On macOS, neither the
  graphics card nor the disks are shown yet.
- **Which subagent of Claude Code loads the machine.** They run inside the agent that started them, so their load counts there.
