# Run it with Docker

Praetorium also runs in a container, and apart from [a few differences](#whats-different) it shows you the same there as
anywhere else. It keeps its own data in a volume and only reads the conversations of your agents. It starts from scratch, so
it reads all of them again, and it knows nothing of the settings or boards of a Praetorium you ran without Docker until you
[bring them along](#bring-your-boards-and-settings-along).

## Start it

You need Git, a shell and Docker, on Linux, on Windows with Docker in WSL, or on a Mac with Docker Desktop. On Windows, run
the commands in Git Bash or in WSL.

```sh
git clone https://github.com/debuggin/praetorium.git && cd praetorium
commit=$(git rev-parse HEAD)
sh deploy/build.sh "$commit"
sh deploy/run.sh "praetorium:$(printf '%s' "$commit" | cut -c1-12)"
```

The build runs all the tests before it makes the image, so give it a while. When it's done, open `http://127.0.0.1:8790`. You
can watch the first reading with `docker logs -f praetorium`. After a reboot, Docker starts the container again, unless you
had stopped it. On Windows, Docker runs as soon as something has started WSL.

`run.sh` waits for Docker to report `healthy`, which means Praetorium answers on its local port even while it reads the
records. A failed check does not restart the container.

On Windows, it matters where you start `run.sh`. From Git Bash, it finds your Windows home by itself, and Praetorium shows
the agents that run on Windows. From WSL, it only takes the home folder there, so you see nothing but the conversations of
agents that run in WSL. If yours run on Windows, name your Windows home as WSL sees it, both now and whenever you swap the
container:

```sh
PRAETORIUM_HOME=/mnt/c/Users/YOU sh deploy/run.sh "praetorium:$(printf '%s' "$commit" | cut -c1-12)"
```

To get a newer version, fetch it, build it, and swap the container. Your settings, boards and index are in the volume
`praetorium-data` and stay there.

```sh
git pull
commit=$(git rev-parse HEAD)
sh deploy/build.sh "$commit"
docker stop praetorium && docker rm praetorium
sh deploy/run.sh "praetorium:$(printf '%s' "$commit" | cut -c1-12)"
```

If your boards have [windows of their own on Windows](#a-boards-own-window-on-windows), update the program there as well, then
close each window and open its board again. An open window goes on with the pages it has.

If you add an account to one of the apps or switch WSL from 9p to virtiofs, swap the container too. Docker sets the list of
folders to mount when it creates the container.

To get rid of it, run this. It removes the container, and on a Mac also the launchd entry and its files. Your settings,
boards and index stay until you delete the volume with `docker volume rm praetorium-data`.

```sh
sh deploy/run.sh remove
```

## A board's own window on Windows

On Windows a board can have [a window of its own](boards.md#give-it-a-window-of-its-own), made for a touch screen, while the
server stays in the container. The window belongs to the Windows program, so [build and
install](getting-started.md#build-it) that too, but don't start it. Then open a board:

```sh
~/.praetorium/praetorium board NAME
```

The program sees that Praetorium runs in a container here, opens the board from there, and starts no server of its own. It
remembers this, so after a reboot you can open a board before the container is up, and it waits. The place of the window is
kept on Windows, and everything else in the container.

If your container has another port than 8790, say so the first time. **Copy command** under **Boards** gives you a line that
has the port in it already.

```sh
~/.praetorium/praetorium --port PORT board NAME
```

To go back to a Praetorium without Docker, stop the container with `docker stop praetorium` and start the program with
`~/.praetorium/praetorium`. It has the boards and settings it had before, and opens its own boards again.

## Bring your boards and settings along

If you ran Praetorium without Docker before, its [data folder](settings.md#the-data-folder) has five things worth taking along:
`boards.toml`, `settings.toml`, the folder `plugins`, `network-key`, with which your phone needn't scan the code again, and
`accounts.db`, which knows which agent started which. The rest of the history is read again from the conversations.

Paths in `settings.toml` have to be right for the container, so look at `certificate`, `key` and every `token_file` first.
[Change its settings](#change-its-settings) says where those files go. Then stop both, and run this in the old data folder,
with the image you started and without the names of files you don't have:

```sh
docker stop praetorium
tar -c boards.toml settings.toml plugins network-key accounts.db* |
  docker run --rm -i --volumes-from praetorium --entrypoint sh praetorium:TAG -c 'cd /data/praetorium && rm -f accounts.db* && tar -x'
docker start praetorium
```

## How it sees your agents

A container normally can't see what runs outside of it, but which agents are active is the first thing you want to know. How
Praetorium finds out from in there depends on your system:

- **On Linux**, the container is allowed to see the programs of the machine, and looks for itself.
- **On Windows**, it asks which programs run at the start and then every 15 seconds while somebody has a page open.
  It runs a small script with the PowerShell that Windows has anyway. The script answers and ends. Nothing gets installed
  on Windows for this, and nothing keeps running there.
- **On a Mac**, a container can't start anything outside of itself. So `run.sh` adds an entry for you alone to launchd, the
  part of macOS that starts things on a schedule. Every ten seconds it starts a small script, which ends straight away if
  Praetorium hasn't asked. The entry is called `local.praetorium`, or `local.` and the name you gave the container, and the
  script and its answers are in the folder `praetorium` in `~/Library/Application Support`, again under the container's name.
  Nobody has tried any of this on a Mac yet, so you may be the first.

On Windows and on a Mac, Praetorium also asks the script which Git repository each agent's working folder belongs to.
It sends new folder names together, through standard input on Windows and a file in the same folder as the script on a Mac.
The script looks for `.git` in each folder and its parents. For a worktree it reads the link there to the main repository.
If it finds none, the agent is listed under the folder's own name. The index remembers both kinds of answer, so it asks
only once per folder. No repository is mounted.

On Windows, you should know what this allows. The container starts PowerShell over the connection between WSL and Windows,
and over that connection it could start any program on Windows as you, though without administrator rights. Any program you
start on Windows yourself could do the same. Besides the repositories, Praetorium only asks which programs are running,
how busy the machine is, who has a conversation open, and which agent started a program. To answer that last question, it looks through
the environment variables of your programs for the three in which Claude Code, Codex and Antigravity name the conversation,
and takes nothing else from them. If you don't want a container to have that connection, run Praetorium [without
Docker](getting-started.md).

When Praetorium can't find out which agents are active, it says so and tells you why.

## What's different

- **How much of your limits is used.** Only the apps can tell, and they aren't in the image. On Linux and macOS you see what
  Codex last wrote down, and nothing for the other two. On Windows, sign in to the Linux versions of the apps in WSL, and
  Praetorium asks those.
- **The names of projects on Linux.** The container doesn't see your repositories. An agent that worked in a worktree or
  a subfolder of one is listed under the name of that folder.
- **How soon a killed agent disappears.** On Windows, it can stay on the page for up to 18 seconds or so.
- **How busy the machine was.** On Windows, the graph of the last hour has a gap wherever nobody had a page open. On a Mac,
  you see which agent keeps the machine busy, but not how busy the whole machine is.
- **Docker Desktop on Linux.** It runs containers in a machine of its own, so Praetorium can't see your programs and says
  that it doesn't know which agents are active. We have that from Docker's documentation and haven't tried it.
- **An old Codex on Linux.** If your system uses AppArmor, as Ubuntu does, Praetorium can't tell whether a Codex from before
  the summer of 2026 is running, and shows it as not known.

## Change its settings

The [settings](settings.md) of the container are in its volume, as `/data/praetorium/settings.toml`. Write the file on your
own machine, then put it into the running container and restart it:

```sh
docker exec -i praetorium sh -c 'cat > /data/praetorium/settings.toml' < settings.toml
docker restart praetorium
```

Most people need this for one of two things. The first is a tool that refuses to answer. The container shares the network of
the machine on Linux and in WSL, so it usually finds the three tools by itself. It only gets their tokens from the settings
of Codex, though, and not from `~/.claude.json` or `~/.gemini/config/mcp_config.json`, where Claude Code and Antigravity
keep them. If a tool refuses, put a file with the token into the volume in the same way, and name the tool's `url` and that
`token_file` in the settings, for example `/data/praetorium/pensum-token.txt`. Where a tool has a token that can only read,
as Pensum and Tabula do, take that one.

If a tool runs on Windows itself, as Forma does when your code is there, a container in WSL can't normally reach it, because
WSL has a `127.0.0.1` of its own. On Windows 11 22H2 or newer, the two are the same with `networkingMode=mirrored` under
`[wsl2]` in the file `.wslconfig` in your Windows home, once WSL has been restarted.

The second is [your own domain](other-devices.md#your-own-domain-and-certificate), which works with Docker on Linux and in
WSL, but not on a Mac. For `certificate` and `key`, write the paths they have on your machine, not in the container. Keep
both files in a folder of their own on the Linux side and swap the container afterwards. The script uses `findmnt` to check
the filesystem before it mounts the folder read-only.

## Where things are mounted

The script mounts the folders of the apps in your home at `/records`, read-only. In WSL it also shares the folders of the
Linux versions of the apps, `~/.claude`, `~/.codex` and `~/.gemini`, and those of further accounts, such as `~/.claude2`. The
container can write to these, because the apps have to renew their sign-in there. The apps themselves come from
`~/.local/bin`, read-only. The container runs as your own user.

To start PowerShell on Windows, the script mounts `System32` and `/run/WSL` read-only. When present, it also mounts
`/run/wsl/virtiofs` read-only. The links there tell WSL which Windows paths the virtiofs mounts refer to.
Docker normally blocks the connection to Windows through `/run/WSL`, so the container gets `deploy/seccomp.json`, which is
Docker's own filter with one rule added.

On Linux the [switch for other devices](other-devices.md#let-your-phone-in) works as usual. On Windows it does so once Windows
lets other devices through to WSL, which it doesn't at first. That needs `networkingMode=mirrored` in your `.wslconfig` and a rule
in the firewall. For the rule, run this once in a PowerShell that you've started as administrator:

```powershell
New-NetFirewallHyperVRule -Name Praetorium -DisplayName Praetorium -Direction Inbound -VMCreatorId '{40E0AC32-46A5-438A-A0B2-2B479E8F2E90}' -Protocol TCP -LocalPorts 8790
```

On a Mac, Docker can't
share the network like that, so the script opens the port once for the Mac itself and once for other devices.

You can change what the scripts do with these variables:

| Variable | For | What it sets |
|---|---|---|
| `PRAETORIUM_PORT` | `run.sh` | the port, 8790 if you don't set it |
| `PRAETORIUM_NAME` | `run.sh` | the name of the container |
| `PRAETORIUM_HOME` | `run.sh` | the home folder with the apps' files; in WSL, your Windows home as WSL sees it |
| `PRAETORIUM_PUBLISH` | `run.sh` | on a Mac, the addresses for other devices, separated by spaces; leave it alone on Linux and in WSL |
| `PRAETORIUM_REMOTE` | `build.sh` | another repository to build from, by its address or path |
