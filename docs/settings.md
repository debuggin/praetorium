# Settings

Praetorium usually needs no settings, because it finds the apps and tools by itself. What it can't find, you write into a
file called `settings.toml` in its data folder. The file doesn't exist until you make it or switch something on the page
that has to be remembered. After changing it by hand, start Praetorium again.

## The data folder

| System | Data folder |
|---|---|
| Windows | `%LOCALAPPDATA%\praetorium` |
| Linux | `~/.local/share/praetorium`, or below `$XDG_DATA_HOME` |
| macOS | `~/Library/Application Support/praetorium` |

The variable `PRAETORIUM_DATA` names another folder. Besides `settings.toml`, it holds your boards in `boards.toml`, the key
for other devices, the load of the last hour, and an index of what your agents did. You can delete the index at any time, and
Praetorium builds it anew from what the apps still have.

## The port

```toml
port = 8790
```

Praetorium uses 8790 if you don't set one, and another free one if 8790 is taken. If you do set a port, it uses that one or
says that it can't. The variable `PRAETORIUM_PORT` does the same for a single start.

## Where the apps and tools are

Praetorium looks into the usual folders in your home, with any number of accounts next to each other, and follows
`CLAUDE_CONFIG_DIR` and `CODEX_HOME`. Name any other home folders of the apps here:

```toml
claude = ["/work/claude-home"]
codex = ["/work/codex-home"]
antigravity = ["/work/antigravity-home"]
```

It learns the addresses of the three tools from the settings of your apps. If you'd rather give it an address and a token
yourself, add a table for the tool. A token that can only read is enough. The file named in `token_file` holds the token and
nothing else.

```toml
[pensum]
url = "http://127.0.0.1:8770/mcp"
token_file = "/home/you/.pensum/read-token.txt"
```

`[tabula]` and `[forma]` work the same way.

With `find = false`, Praetorium looks for nothing by itself. It then uses only what you name here, and doesn't ask the apps
about your limits.

## Other devices

`network` is what you choose with the button on the page, `"loopback"` or `"all"`, and Praetorium writes it for you. The four
settings for your own name, `domain`, `lan_domain`, `certificate` and `key`, are explained under
[Your own domain and certificate](other-devices.md#your-own-domain-and-certificate).

## Words to hide in pictures

With [`?private=1`](using-it.md#showing-it-to-others) in the address, Praetorium replaces the names it finds on your machine.
Add your own here, each with what should stand in its place. Capital letters make no difference, and only whole words
are replaced.

```toml
[private]
"pier.harbour.example" = "machine"
"The Old Pier Company" = "A customer"
```

Tables such as `[pensum]` and `[private]` come last in the file, after all the single lines.
