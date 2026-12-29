# Plugins

A plugin adds something to Praetorium that it doesn't have itself: a page in the menu, cards for your boards, or both. One might
show the numbers of your database, another the state of your builds. Anybody can write one, and [Write a
plugin](writing-plugins.md) shows how. This page is about using them.

## Only install what you trust

A plugin is somebody else's program. It runs inside Praetorium's page and sees everything the page shows: your tasks, your
memories, and what your agents were asked and answered. On the machine Praetorium runs on, it can also change your boards and
who may open Praetorium. Nothing checks a plugin for you. So install one as you'd install any other program, from somebody you
trust or after you've read it. Most are small enough to read.

What a plugin can't do is send its own questions to your database from the page, or from a phone. Praetorium only sends the
queries that are written in the plugin's file `plugin.toml`, where you can read them too.

## Install one

A plugin is a folder. Put it into the folder `plugins` in Praetorium's [data folder](settings.md#the-data-folder), which you
create the first time, and restart Praetorium: `praetorium stop`, then start it again. The plugin's `plugin.toml` then lies
here:

| System | Where |
|---|---|
| Windows | `%LOCALAPPDATA%\praetorium\plugins\example\plugin.toml` |
| Linux | `~/.local/share/praetorium/plugins/example/plugin.toml` |
| macOS | `~/Library/Application Support/praetorium/plugins/example/plugin.toml` |

The name of the folder is the plugin's name in addresses and settings, so keep the one its author gives it. It may have
letters, digits, `-` and `_`. If you'd like to try one straight away, Praetorium's own source has an example in the folder
`examples/plugin`. Copy it to `plugins/example`. A larger one is
[Telemetry](https://github.com/debuggin/praetorium-telemetry), which shows the metrics, traces and logs in a GreptimeDB.

If you run Praetorium [with Docker](docker.md), the folder is in the container's volume. This puts a plugin there from the
folder `example`:

```sh
docker exec praetorium sh -c 'mkdir -p /data/praetorium/plugins'
docker cp example praetorium:/data/praetorium/plugins/
docker restart praetorium
```

The pages of a plugin are at the end of the menu, and on a phone under **More**. Its cards are under **Add card** when you
[arrange a board](boards.md#make-a-board), next to the ones Praetorium has. They also have an address of their own, for a
program that shows web pages as widgets. You'll find it under **Boards**, then **Widget addresses**. Some plugins also have a
page that you can [put beside the cards of a board](boards.md#put-pages-beside-the-cards) and swipe to.

Some cards ask you something first, such as which number to show. Click **Done** before you choose, because the cards don't
answer while you're arranging. What you choose is kept with the board, and from then on **Add card** offers the same card again,
so you can have one for each number. You can only choose on the machine Praetorium runs on, because other devices can't change
boards.

## Settings

A plugin that shows data gets it from somewhere, and its author can only guess where that is on your machine. If the guess is
wrong, or you want something else different, write it into Praetorium's [`settings.toml`](settings.md) and restart. The
plugin's readme should tell you which settings it has, and they're listed under `[settings]` in its `plugin.toml`. For the
example, it looks like this:

```toml
[plugins.example.sources.praetorium]
url = "http://127.0.0.1:8791"
token_file = "/home/you/.example/token.txt"

[plugins.example.settings]
rows = 20
```

`example` is the name of the plugin's folder, and `praetorium` is the name of one of its sources. You can leave out whatever
you don't want to change. `token_file` is for a source that wants to know who is asking. For GreptimeDB, the file has the name
and the password with a colon in between, as in `reader:secret`, and for all others it has the token. If the source lets you,
use a sign-in that can only read.

If a setting does nothing at all, look at the name after `plugins.` first. Praetorium can't tell a misspelt name from that of a
plugin you've removed, so it ignores both.

## When something is wrong

If something is wrong with a plugin, it says so in its own place, on its page or its card, and everything else in Praetorium
goes on as before. If its `plugin.toml` can't be read, the plugin is still in the menu, under the name of its folder, and its
page tells you why.

A plugin that needs a newer Praetorium says that too. When a source can't be reached, whatever a plugin keeps up to
date is asked for again and again, so you usually don't have to do anything once it's back.

The one thing Praetorium can't protect you from is a plugin that never stops computing, because that makes the whole page hang.
If that happens, take the plugin's folder out.

## Remove one

Delete its folder and restart Praetorium. If one of its cards is still on a board, the card says that the plugin is gone, and
you can take it off under **Arrange**. If you've written settings for the plugin, you can leave them or delete them.
