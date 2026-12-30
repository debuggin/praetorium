# Getting started

This page takes you from nothing to your first look at your agents. You need at least one of Claude Code, Codex or
Antigravity on the same machine, and you should have used it at least once, because Praetorium shows what these apps have
written down. The three tools it also knows, [Pensum](https://github.com/debuggin/pensum),
[Tabula](https://github.com/debuggin/tabula) and [Forma](https://github.com/debuggin/forma), are optional, and you can add
them whenever you like.

## Build it

Praetorium is one program with everything in it. To build it you need Git, Rust 1.101 or newer and Node 22.18 or newer, which
brings npm. You only need Node for building.

Rust has to be that new for the sake of your privacy. A Rust program normally contains the paths of the source files it was
built from, and with them the name of your home folder. From 1.101 on, Cargo can leave them out, and Praetorium's build has
it do so. If you [run it with Docker](docker.md), you don't need Rust at all, because the build there brings its own.

Rust also needs a C compiler. On Windows, install Rust with the MSVC toolchain, which is its default, and then Visual Studio
Build Tools with the workload *Desktop development with C++*, including a Windows SDK. On Debian and Ubuntu you need the
package `build-essential`, and on macOS `xcode-select --install` gets you a compiler.

The commands are the same in PowerShell, Git Bash and any other shell, except that the PowerShell that comes with Windows
wants each command on a line of its own instead of `&&`.

```sh
git clone https://github.com/debuggin/praetorium.git && cd praetorium
cd ui && npm ci && npm run build && cd ..
cargo build --release
```

The result is `target/release/praetorium`, or `praetorium.exe` on Windows. Two things can go wrong:

- Cargo says that the feature `trim-paths` is required. Your Rust is older than 1.101, and
  `rustup update stable && rustup default stable` gets you the newest one.
- `rust-lld` can't open `kernel32.lib` or `libcmt.lib`. Either the Windows SDK or the C++ libraries are missing from Visual
  Studio Build Tools, or your shell sets `LIB` to a folder that doesn't have them.

## Install it

```sh
target/release/praetorium install
```

This copies the program into the folder `.praetorium` in your home, and it needs nothing else from the folder you built it
in. You can build there again, move that folder or delete it, and the installed Praetorium doesn't notice.

To get a newer version, run `git pull` in that folder, build again as above, and give the same command again. If Praetorium
is running, it ends, and the new one takes its place on the same port and with the same data. Board windows stay open, but
they go on with the old version until you close them and open them again. The version before it stays beside the new one, and
this takes you back to it:

```sh
~/.praetorium/praetorium-before install
```

If the server runs [with Docker](docker.md#a-boards-own-window-on-windows), you only install the program for the windows of your
boards, and never start it.

And this takes Praetorium out again. It ends Praetorium and its board windows, deletes the program, and leaves your boards,
settings and history where they are. It tells you where that is, and [Settings](settings.md#the-data-folder) does as well.

```sh
~/.praetorium/praetorium uninstall
```

## Start and stop it

Wherever it says `praetorium` here, type `~/.praetorium/praetorium`. In the Command Prompt of Windows that's
`%USERPROFILE%\.praetorium\praetorium`.

```sh
praetorium              # starts it and prints its address
praetorium --open       # starts it and opens the page; if it's already running, it only opens the page
praetorium board NAME   # opens one of your boards in a window of its own
praetorium --port PORT board NAME   # the same, for a Praetorium at another port, such as one in a container
praetorium stop         # stops it, just like Ctrl+C
```

The page is at `http://127.0.0.1:8790`, unless something else already has that port or you [set another
one](settings.md#the-port).

The first time, Praetorium reads all the conversations it can find. You don't have to wait for that. The page opens straight
away, shows how far it has got, and fills up as it reads. After that it only reads what's new.

We build, install and test it on Windows and Linux. We haven't tried any of it on macOS.

## What you should see

The start page lists the active agents, with the command each of them is running and how long it has been idle. If one of
your agents is running but isn't on the list, its app probably keeps its files in an unusual place, and you can [tell
Praetorium where](settings.md#where-the-apps-and-tools-are).

You don't have to tell Praetorium about the three tools either. It looks in the settings of your apps for the address and the
token your agents use, and only ever uses them to read.

If you'd like to look around before you have any agents, visit our harbour. It's made up, it sells ferry tickets, and it has
agents, tasks and memories of its own. This command builds it in the folder `demo`:

```sh
cargo run --example harbour -- demo
```

It then prints the folder that Praetorium should use, as `PRAETORIUM_DATA=` and a path. In a second window, put that in front
of the command that starts Praetorium. In PowerShell, set it on a line of its own first:

```powershell
$env:PRAETORIUM_DATA = 'C:\the\path\it\printed'
~/.praetorium/praetorium --open
```

From here, [Using Praetorium](using-it.md) goes through the views.
