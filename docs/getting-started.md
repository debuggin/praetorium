# Getting started

This page takes you from nothing to your first look at your agents. You need at least one of Claude Code, Codex or
Antigravity on the same machine, and it should have been used at least once, because Praetorium shows what these apps have
written down. The three tools it also knows, [Pensum](https://github.com/debuggin/pensum),
[Tabula](https://github.com/debuggin/tabula) and [Forma](https://github.com/debuggin/forma), are optional, and you can add
them whenever you like.

## Build it

Praetorium is one program with everything in it. To build it you need Git, Rust 1.101 or newer and Node 22.18 or newer,
which brings npm. Node is needed for building only.

Rust also needs a C compiler. On Windows, install Rust with the MSVC toolchain, which is its default, and then Visual
Studio Build Tools with the workload *Desktop development with C++*, including a Windows SDK. On Debian and Ubuntu it is
the package `build-essential`, and on macOS `xcode-select --install` installs it.

The commands are the same in PowerShell, Git Bash and any other shell, except that older versions of PowerShell want each
command on a line of its own instead of `&&`.

```sh
git clone https://github.com/debuggin/praetorium.git && cd praetorium
cd ui && npm ci && npm run build && cd ..
cargo build --release
```

The result is `target/release/praetorium`, or `praetorium.exe` on Windows. You can put it anywhere. Two things can go
wrong on the way:

- Cargo says that the feature `trim-paths` is required. Your Rust is older than 1.101. `rustup update stable && rustup default stable`
  gets you the newest one, also in the Docker image of Rust, which is otherwise fixed to one version.
- `rust-lld` can't open `kernel32.lib` or `libcmt.lib`. The Windows SDK or the C++ libraries are missing from Visual Studio
  Build Tools, or your shell sets `LIB` to a place that doesn't have them.

## Start and stop it

```sh
praetorium              # starts it and says its address
praetorium --open       # starts it and opens the page; if it runs already, it only opens the page
praetorium board NAME   # opens one of your boards in a window of its own
praetorium stop         # ends it, as Ctrl+C does
```

The page is at `http://127.0.0.1:8790`, unless something else already has that port or you
[set another one](settings.md#the-port).

The first start reads all conversations that are there. The page is up straight away and counts along, and what has been
read already can be used. On later starts it reads only what is new.

It is built and tested on Windows and Linux. We haven't tried it on macOS.

## What you should see

The start page lists the agents that are at work, with the command each one is in and how long ago it last gave a sign of
life. If an agent runs and isn't there, its app probably keeps its files in an unusual place, and you can
[name that place](settings.md#where-the-apps-and-tools-are).

If you use one of the three tools, you don't have to tell Praetorium where it is either. It looks into the settings of
your apps, finds the address and the token your agents use, and uses them for reading only.

If you'd like to look around before you have any agents, build an invented harbour with agents, tasks and memories of its
own. The command makes it in the folder `demo` and tells you how to start Praetorium on it:

```sh
cargo run --example harbour -- demo
```

From here, [Using Praetorium](using-it.md) goes through the views.
