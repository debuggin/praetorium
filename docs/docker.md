# Run it with Docker

Praetorium also runs in a container, and shows you there what it shows you anywhere else. It keeps its own data in a volume
and only reads the conversations of your agents. It starts from scratch, so it reads all of them again, and it knows nothing
of the settings or boards of a Praetorium you ran without Docker.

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

To get rid of it, run this. It removes the container, and on a Mac also what was set up outside of it. Your settings, boards
and index stay until you delete the volume with `docker volume rm praetorium-data`.

```sh
sh deploy/run.sh remove
```

## How it sees your agents

A container normally can't see what runs outside of it, but who's at work is the first thing you want to know. So while
somebody looks at the page, it asks the computer every now and then which programs are running and which of them have a
conversation open. A small script answers and ends again. Nothing gets installed for this, and nothing keeps running outside
the container.

Who runs that script depends on your system:

- **Linux** doesn't need it. The container is allowed to see the programs of the machine, and looks for itself.
- **On Windows**, the container starts it with the PowerShell that Windows has anyway, through the connection between WSL and
  Windows.
- **On a Mac**, nothing in a container can reach the programs outside. So `run.sh` adds an entry for you alone to launchd,
  the part of macOS that starts things on a schedule. Every ten seconds it starts the script, which ends straight away if
  nobody has asked. `sh deploy/run.sh remove` takes the entry out again. We wrote this part without a Mac, so you may be the
  first to try it.

On Windows, you should know what this allows. Through that connection, the container could start any program on Windows as
you, though not as an administrator. That's no more than Praetorium can do when you run it on Windows without Docker, and it
only ever uses it to ask. If it's still too much for you, delete `deploy/seccomp.json` before you start the container, and
Docker won't let it through. On a Mac, `launchctl bootout gui/$(id -u)/local.praetorium` stops the script until the next
`run.sh`. Either way, Praetorium then can't tell which agents are running or what keeps the machine busy, and says so.

## What's different

- **How much of your limits is used.** Only the apps can tell, and they aren't in the image. On Linux and macOS you see what
  Codex last wrote down, and nothing for the other two. On Windows, sign in to the Linux versions of the apps in WSL, and
  Praetorium asks those.
- **How busy a Mac is.** You see which agent keeps it busy, but not how busy the whole machine is.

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
`~/.local/bin`, and the PowerShell from the folder `System32` of Windows, both read-only. The container runs as your own
user.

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
