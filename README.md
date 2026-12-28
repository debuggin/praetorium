# Praetorium

Praetorium is a workbench for watching AI agents work. It shows, in one window of your browser, which agents run and what
each is doing at this moment, what they have to do, what they know, and every question they asked their tools.

It began with a gap. Three small tools gave agents a list of tasks ([pensum](https://github.com/debuggin/pensum)), a
memory ([tabula](https://github.com/debuggin/tabula)) and a code search
([forma](https://github.com/debuggin/forma)). At last the agents used them, all day, and nobody could see what they did
with them. Praetorium reads what is already on your disk and makes it visible.

It runs on your own machine and only for you. It listens on 127.0.0.1 and ::1 unless you
[let your other devices in](#on-a-phone-or-tablet), refuses the pages of other sites, sends nothing anywhere, and changes
nothing. (Only your limits are not on your disk: for those it asks the apps themselves, and they ask
their makers; see [Settings](#settings).) Of the three tools it calls only what reads, and the files of your agents' apps are
opened so that not a trace is left beside them.

A praetorium was the headquarters of the commander in a Roman camp.

## What you see

- **Start:** who is at work, in which command and for how long, the longest silence first; whether today is faster or
  slower than usual; what comes next and what it waits for; which claimed tasks nobody has touched.
- **Agents** of Claude Code, Codex and Antigravity, each below the one that started it, whichever app that was.
- **History:** every call to the three tools, with its question, its answer and who asked.
- **Tasks** as a board and as a tree, and as a **graph** of what waits for what, with the longest open chain.
- **Progress:** what was finished and opened, day by day, and what is left.
- **Objects:** start from anything and open what hangs on it. Its legend lists all things of a type, or all that have one
  kind of link, the most first, to start from.
- **Usage:** how loaded the machine is, now and over the last hour, and which agent's programs load it; how much of each
  account's limits is used and when they reset; the tokens by day, model, project, task and agent, with what came
  from the cache told apart.
- **Memories** and **code**, by meaning, by words or by syntax.

Everything that stands for something can be opened, one step at a time; the browser's back and forward, also on the
mouse, go the same way. The small glyph on every row copies a line such as
`pensum:harbour/p-5tb8e "Sell a ticket in one step"` that you can paste to an agent, and the search box finds the thing
again from such a line, or from an id in the middle of a sentence. Paste a text from a chat there, and it lists all that
the text names.

What counts a set also switches it: a click on "running 5", on a state over the board or a graph, or on a line in the
legend of a chart hides it, a second click brings it back. A text that had to be cut shows itself whole in a tooltip.
Everything can be done from the keyboard; in a graph the arrow keys go from one thing to the next.

Every page shows the present by itself: a call stands there a moment after it was made, and a list you have your pointer
in keeps its order until you leave it.

None of it is required: without one of the tools, or without one of the apps, only its own view is empty, and says why.
To search code by syntax, praetorium needs a forma from 28 December 2026 or later.

## Taking pictures

Put `?private=1` before the `#` in the address, for example `http://127.0.0.1:8790/?private=1#/usage`. The choice stays
with that tab as you move between views. Other tabs can show the original names at the same time.

Praetorium substitutes invented names before it sends the data, including text in commands, paths, search results and
copied references. It looks for mail addresses, the home folder's last name, the system login, the name and mail address
Git reports, the computer name, app accounts and their folders, and local network addresses. It matches names as whole
words, ignoring case, so a login of `ed` leaves `editor` alone. All accounts share the same stand-ins. Use an ordinary
tab to filter by account or pair a device. The network menu in pictures shows example links and a matching QR code.

To hide other names, add a `[private]` table to `settings.toml` with one replacement per line, for example
`"pier.harbour.example" = "machine"` and `"localhost.harbour.example" = "localhost"`. It starts empty.

Check the picture before sharing it. Private mode leaves project names, unrelated people's names, secrets it doesn't
know about and anything you type into a box or the address bar in view. It can miss fragments and unusual spellings.
It changes neither the records on disk nor who can open the ordinary pages.

## Build and start it

You need Rust 1.101 or newer, Node 22.18 or newer with npm for the pages, and the C compiler that Rust uses on your system.
If Cargo says the `trim-paths` feature is required, update to Rust 1.101 or newer.
Node is needed for building only.

On Windows, use the MSVC toolchain of Rust and install **Desktop development with C++** in Visual Studio Build Tools,
including the MSVC C++ tools and a Windows SDK. Praetorium uses Rust's own linker, so PowerShell and Git Bash both work.
If `rust-lld` cannot open `kernel32.lib` or `libcmt.lib`, check that the SDK and MSVC libraries are installed
and that your shell's `LIB` points to them if set.

```sh
git clone https://github.com/debuggin/praetorium.git && cd praetorium
cd ui && npm ci && npm run build && cd ..
cargo build --release
```

The one program, `target/release/praetorium`, has everything in it and can be put anywhere.
Keep the debugger files beside it local. In particular, Cargo's `*.trim-paths.json` maps the short file names
in crash reports back to full paths on the computer that built it.

```sh
praetorium           # starts it and says its address
praetorium --open    # opens it in the browser as well; if it runs already, only opens it
praetorium stop      # ends it, as Ctrl+C does
```

The first start reads all conversations once, which takes seconds to minutes; after that only what is new.

It is built and tested on Windows and Linux. Nobody has tried it on macOS yet.

## Run with Docker

Use Git, a shell and Docker Engine on Linux or in WSL, or Docker Desktop on a Mac. On Windows run these commands in
Git Bash with Docker pointed at the engine in WSL. Stop any other copy on the same port first or set
`PRAETORIUM_PORT` to a free port for this container.

```sh
commit=$(git rev-parse HEAD)
sh deploy/build.sh "$commit"
sh deploy/run.sh "praetorium:$(printf '%s' "$commit" | cut -c1-12)"
```

The build fetches the full commit id from GitHub, runs the Rust and page tests on Linux, then builds the release.
The wide pages are compared with those of the first parent. A tag that exists is refused. To build from another
repository, set `PRAETORIUM_REMOTE` to its URL or absolute path. No working files or Git login go into the image.

Open `http://127.0.0.1:8790`. Docker restarts `praetorium` unless you stop it. The volume `praetorium-data` keeps
`/data/praetorium`, including the index, the last hour of load, `settings.toml` and the pairing key. To upgrade,
stop and remove the container, then run the new image with the same volume.

The first start can take a few minutes. Open the page or run `docker logs -f praetorium` to follow the count.

```sh
docker stop praetorium
docker start praetorium
# To replace it after building another commit
docker stop praetorium
docker rm praetorium
sh deploy/run.sh praetorium:NEW_TAG
```

The script mounts the app folders under your home read-only at `/records` (`.claude*`, `.config/claude`,
`.codex*` and `.gemini/antigravity*`). Leave discovery on to use the tools configured there. Databases are
copied to the volume before opening.

The image contains no agent programs. On Linux and macOS, Docker shows the last limits in Codex records, if any,
and marks Claude Code and Antigravity limits as unknown.

On Windows, Git Bash hands the launch to WSL. From WSL itself, set `PRAETORIUM_HOME` to the Windows home as WSL sees it.
If only root can reach Docker, run `sudo PRAETORIUM_HOME="$PRAETORIUM_HOME" sh deploy/run.sh IMAGE` from your WSL account.
The container uses your user and group numbers. From a root shell, set `HOME` to your Linux home first.

For limits, sign in to the Linux apps in WSL first. Praetorium shares their folders (`~/.claude`, `~/.codex`,
numbered accounts and `~/.gemini`) writable as your WSL user so the apps can renew their sign-ins. It reads their
conversations too. The programs in `~/.local/bin` and the default `.claude.json` on each side are mounted read-only.
Recreate the container after adding accounts or updating programs. No image rebuild is needed.

Praetorium matches Claude Code accounts by the address in `.claude.json`, beside the default folder or inside
each other account's folder. In the WSL container it reads only that address from this file. For Codex and
Antigravity, matching folder names on Windows and WSL count as one account unless the app reports different
names. Numbered `.gemini` folders supply records only. Unmatched accounts stay separate.

On Linux and in WSL the container shares the host network. This lets the tools stay on loopback and the
[network switch](#on-a-phone-or-tablet) work immediately. In WSL the Windows tools must be reachable from WSL,
as with mirrored networking. On native Linux `--pid=host` lets Praetorium see the running programs. In WSL and on a Mac
the load is that of Linux alone. Praetorium relies on the agents' records for activity and checks growing files on
Windows shares while a page is open.

On a Mac the script publishes the same port separately on loopback and on the Mac's other IPv4 addresses. It uses
`host.docker.internal` for tools on the host. To choose these addresses yourself, set `PRAETORIUM_PUBLISH` to their
space-separated list before starting. Only loopback leads to the controls. The other addresses lead to a listener
that opens only on **All** and requires pairing. Recreate the container if the host addresses change.

## Settings

Usually none are needed. Praetorium finds the home folders of the three apps, any number of accounts, also where
`CLAUDE_CONFIG_DIR` and `CODEX_HOME` point, and learns from their settings where the tools listen. What it cannot find you
write into `settings.toml` in its data folder:

```toml
port = 8790
claude = ["/work/claude-home"]          # more home folders; also codex and antigravity
find = false                            # look only at what is named here

[pensum]                                # also tabula and forma
url = "http://127.0.0.1:8770/mcp"
token_file = "/home/you/.pensum/read-token.txt"
```

For an HTTPS tool address, Praetorium trusts the system's certificate authorities on Windows and macOS.
On Linux it uses the Mozilla authorities bundled with the program.

A token that may only read is enough. The data folder holds an index that can be deleted at any time, how loaded the machine
was in the last hour, and what the apps last said of your accounts. It is
`%LOCALAPPDATA%\praetorium` on Windows, `~/.local/share/praetorium` on Linux and `~/Library/Application Support/praetorium` on
macOS, or whatever `PRAETORIUM_DATA` names.

How much of its limits an account has used, only its app can tell. While the page on usage is open, praetorium asks the apps,
one after the other and none more often than every five minutes: `claude -p /usage` for each account, `codex app-server`, and
`agy usage --json`. None of these starts a conversation, asks a model or keeps a session, but each app fetches the answer from
its maker, as whoever is signed in there. Praetorium sees nothing of that sign-in. Claude Code answers from version 2.1.273 on,
Antigravity from 1.5.22. With `find = false` none of them is started.

In WSL praetorium asks Windows how loaded the PC is, by one PowerShell that runs beside it. Linux tells the load of a graphics
card only for those of AMD, and in macOS neither that nor the load of the disks is told yet.

What cannot be known is shown as unknown. Antigravity's format is not published, so an update of it may hide something
until praetorium learns to read it again.

## On a phone or tablet

The network button at the lower left has two settings. With **Loopback**, the default, only this machine opens praetorium.
With **All** it listens on every IPv4 and IPv6 address, including public IPv6 addresses. Docker still decides which it publishes.
Other devices need the key. Scan the QR code once to sign in. **Forget all devices** makes a new key and shuts out
all that have the old one. Only the machine itself can switch, and the setting is kept in `settings.toml` as `network`.

Without the key nobody sees anything. By default the connection is unencrypted, so choose All only in a network that you
trust. On Windows the firewall asks the first time whether others may reach praetorium: allow it for the kind of network that
you are in. If it was refused once, Windows does not ask again, and the rule has to be changed in its firewall settings.

### Your own domain and certificate

Put these settings at the top of `settings.toml` and restart Praetorium. Use a PEM chain, leaf first, and its unencrypted key.

```toml
domain = "localhost.example.net"
lan_domain = "praetorium.example.net"
certificate = "/srv/praetorium-tls/fullchain.pem"
key = "/srv/praetorium-tls/key.pem"
```

`domain` is this machine's own name for local links and should point to loopback.
`lan_domain` is its name on the network for the HTTPS QR code, with ordinary A or AAAA records pointing to this machine, without a proxy.
The certificate must cover both names. If one name serves both, give it twice. Without `lan_domain`, the QR code uses the
LAN IPv4 address over HTTP. Scan again once when changing from an address to a name.
Local HTTP at `domain` leads to HTTPS when the certificate works. HTTP on the loopback addresses and localhost stays available.
For Docker, edit `/data/praetorium/settings.toml` on the volume and
recreate the container with `deploy/run.sh`. It mounts the files' dedicated Linux folders read-only. Renewals need no restart.

## Look at it without data of your own

```sh
cargo run --example harbour -- demo
```

makes an invented harbour with its agents, tasks and memories in the folder `demo`, and tells you how to start praetorium
on it. The tests use the same harbour:

```sh
cargo test
cd ui && npm run check && npm test
```

Selecting and copying text, the pages on phones and tablets, and the graphs are tested in Google Chrome, which has to be
installed. The wide pages are compared, picture by picture, with those before the branch one is on:

```sh
cargo build --bin praetorium --example harbour
cd ui && npm run test:browser
```
