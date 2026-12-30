# Settings

Praetorium usually needs no settings, because it finds the apps and tools by itself. Whatever it can't find, or you want
different, goes into a file called `settings.toml` in its data folder. The file isn't there until you create it, or until you
switch on something in the page that Praetorium has to remember. If you change it by hand, restart Praetorium.

Three things about the file. Lines that belong to a table, such as `[pensum]` or `[private]`, come after all the others,
because in this format everything below a table's name belongs to that table. Paths are written in full, without `~`. Your
home folder is `/home/you` on Linux, `/Users/you` on macOS and `C:/Users/you` on Windows, with `/` there too. And if a line
is misspelt or in the wrong place, Praetorium doesn't start, and tells you which one it is.

## The data folder

| System | Data folder |
|---|---|
| Windows | `%LOCALAPPDATA%\praetorium` |
| Linux | `~/.local/share/praetorium`, or under `$XDG_DATA_HOME` |
| macOS | `~/Library/Application Support/praetorium` |

If you'd rather have it somewhere else, set the variable `PRAETORIUM_DATA` to that folder. Besides `settings.toml`, it holds
your boards in `boards.toml`, your [plugins](plugins.md) in the folder `plugins`, the key for other devices, how busy the
machine was in the last hour, and an index of what your agents did.

Only one Praetorium runs on such a folder. If you start another one, it tells you where the first one is and ends.

You can throw the index away, and Praetorium will read everything again that the apps still have. Stop Praetorium first, then
delete `index.db`, and `index.db-wal` and `index.db-shm` if they're there. Keep `accounts.db`, though. It remembers things
that aren't written down anywhere else, such as which agent started which.

## The port

```toml
port = 8790
```

If you don't set a port, Praetorium uses 8790, or another free one if 8790 is taken. If you do set one, it uses that one or
tells you that it can't. The variable `PRAETORIUM_PORT` does the same for a single start.

## Where the apps and tools are

Praetorium looks in the usual folders in your home, however many accounts you have there, and follows `CLAUDE_CONFIG_DIR` and
`CODEX_HOME`. If an app keeps its files anywhere else, add that folder here:

```toml
claude = ["/work/claude-home"]
codex = ["/work/codex-home"]
antigravity = ["/work/antigravity-home"]
```

If you don't want Praetorium to look for anything by itself, write this. It then uses only what you name in this file, and
never runs the apps to ask who is signed in or how much of your limits is used:

```toml
find = false
```

It gets the addresses of the three tools from the settings of your apps. If you'd rather give it an address and a token
yourself, add a table for the tool. A token that can only read is enough. The file named in `token_file` holds the token and
nothing else.

```toml
[pensum]
url = "http://127.0.0.1:8770/mcp"
token_file = "/home/you/.pensum/read-token.txt"
```

`[tabula]` and `[forma]` work the same way.

## Other devices

`network` is what you choose with the network button, `"loopback"` or `"all"`, and Praetorium writes it for you. The four
settings for a domain of your own, `domain`, `lan_domain`, `certificate` and `key`, are explained under [Your own domain and
certificate](other-devices.md#your-own-domain-and-certificate).

## Plugins

What you can set for a [plugin](plugins.md) stands in a table of its own, `[plugins.NAME]`, where the name is that of its
folder. [Its settings](plugins.md#settings) shows how.

## Words to hide in pictures

With [`?private=1`](using-it.md#showing-it-to-others) in the address, Praetorium replaces the names it finds on your machine.
Add your own here, each with what should appear instead. It doesn't matter whether you write them in capitals, and only whole
words are replaced.

```toml
[private]
"pier.harbour.example" = "machine"
"The Old Pier Company" = "A customer"
```
