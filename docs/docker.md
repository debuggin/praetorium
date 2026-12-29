# Run it with Docker

Praetorium also runs in a container, and apart from [a few differences](#whats-different) it shows you the same there as
anywhere else. It keeps its own data in a volume and only reads the conversations of your agents. It starts from scratch, so
it reads all of them again, and it knows nothing of the settings or boards of a Praetorium you ran without Docker.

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
had stopped it.

To get a newer version, fetch it, build it, and swap the container. Your settings, boards and index are in the volume
`praetorium-data` and stay there.

```sh
git pull
commit=$(git rev-parse HEAD)
sh deploy/build.sh "$commit"
docker stop praetorium && docker rm praetorium
sh deploy/run.sh "praetorium:$(printf '%s' "$commit" | cut -c1-12)"
```

If you add an account to one of the apps, swap the container too, because its folders are only mounted when it starts.

To get rid of it, run this. It removes the container, and on a Mac also the launchd entry and its files. Your settings,
boards and index stay until you delete the volume with `docker volume rm praetorium-data`.

```sh
sh deploy/run.sh remove
```

## How it sees your agents

A container normally can't see what runs outside of it, but which agents are active is the first thing you want to know. How
Praetorium finds out from in there depends on your system:

- **On Linux**, the container is allowed to see the programs of the machine, and looks for itself.
- **On Windows**, it asks. Once at the start, and then every 15 seconds while somebody has a page open, it runs a small
  script with the PowerShell that Windows has anyway. The script answers and ends. Nothing gets installed on Windows for
  this, and nothing keeps running there.
- **On a Mac**, a container can't start anything outside of itself. So `run.sh` adds an entry for you alone to launchd, the
  part of macOS that starts things on a schedule. Every ten seconds it starts a small script, which ends straight away if
  Praetorium hasn't asked. The entry is called `local.praetorium`, or `local.` and the name you gave the container, and the
  script and its answers are in the folder `praetorium` in `~/Library/Application Support`, again under the container's name.
  Nobody has tried any of this on a Mac yet, so you may be the first.

On Windows, you should know what this allows. The container starts PowerShell over the connection between WSL and Windows,
and over that connection it could start any program on Windows as you, though without administrator rights. Any program you
start on Windows yourself could do the same. Praetorium only uses it to ask which programs are running, how busy the machine
is, who has a conversation open, and which agent started a program. To answer that last question, the script looks through
the environment variables of your programs for the three in which Claude Code, Codex and Antigravity name the conversation,
and takes nothing else from them. If you don't want a container to have that connection, run Praetorium [without
Docker](getting-started.md).

When Praetorium can't find out which agents are active, it says so and tells you why.

## What's different

- **How much of your limits is used.** Only the apps can tell, and they aren't in the image. On Linux and macOS you see what
  Codex last wrote down, and nothing for the other two. On Windows, sign in to the Linux versions of the apps in WSL, and
  Praetorium asks those.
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
the machine on Linux and in WSL, so it usually finds the three tools by itself, but it doesn't see every file in which an app
keeps a token. If a tool refuses, put a file with the token into the volume in the same way, and name the tool's `url` and
that `token_file` in the settings, for example `/data/praetorium/pensum-token.txt`.

The second is [your own domain](other-devices.md#your-own-domain-and-certificate), which works with Docker on Linux and in
WSL, but not on a Mac. For `certificate` and `key`, write the paths they have on your machine, not in the container. Keep
both files in a folder of their own, in WSL on the Linux side, and swap the container afterwards, because that folder has to
be mounted.

## Where things are mounted

The script mounts the folders of the apps in your home at `/records`, read-only. In WSL it also shares the folders of the
Linux versions of the apps, `~/.claude`, `~/.codex` and `~/.gemini`, and those of further accounts, such as `~/.claude2`. The
container can write to these, because the apps have to renew their sign-in there. The apps themselves come from
`~/.local/bin`, read-only. The container runs as your own user.

For the script on Windows, it also mounts the folder `System32`, which has the PowerShell in it, and `/run/WSL`, which has
WSL's connection to Windows, both read-only. Docker normally blocks that kind of connection, so the container gets
`deploy/seccomp.json`, which is Docker's own filter with one rule added.

On Linux and in WSL the [switch for other devices](other-devices.md#let-your-phone-in) works as usual. On a Mac, Docker can't
share the network like that, so the script opens the port once for the Mac itself and once for other devices.

You can change what the scripts do with these variables:

| Variable | For | What it sets |
|---|---|---|
| `PRAETORIUM_PORT` | `run.sh` | the port, 8790 if you don't set it |
| `PRAETORIUM_NAME` | `run.sh` | the name of the container |
| `PRAETORIUM_HOME` | `run.sh` | the home folder with the apps' files; in WSL, your Windows home as WSL sees it |
| `PRAETORIUM_PUBLISH` | `run.sh` | on a Mac, the addresses for other devices, separated by spaces; leave it alone on Linux and in WSL |
| `PRAETORIUM_REMOTE` | `build.sh` | another repository to build from, by its address or path |
