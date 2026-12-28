# Run it with Docker

Praetorium also runs in a container. It then keeps its own data in a volume, and reads the files of your agents' apps through
read-only mounts. It starts with an empty index, so it reads your conversations once more, and it doesn't take over the
settings or boards of a Praetorium you ran before.

## Start it

You need Git, a shell and Docker, either on Linux, on Windows with Docker in WSL, or on a Mac with Docker Desktop. On Windows,
run the commands in Git Bash or in WSL.

```sh
git clone https://github.com/debuggin/praetorium.git && cd praetorium
commit=$(git rev-parse HEAD)
sh deploy/build.sh "$commit"
sh deploy/run.sh "praetorium:$(printf '%s' "$commit" | cut -c1-12)"
```

The build runs all tests before it makes the image, so it takes a while. Open `http://127.0.0.1:8790` when it's done, or follow
the first reading with `docker logs -f praetorium`. Docker starts the container again after a restart, unless you stopped it.

To change to a newer version, build it, remove the old container, and start the new image. The volume `praetorium-data` keeps
your settings, boards and index.

```sh
docker stop praetorium && docker rm praetorium
sh deploy/run.sh praetorium:NEW_TAG
```

If you add an account to one of the apps, recreate the container in the same way, since the folders are mounted when it starts.

## What it can and can't see

The conversations, tasks, memories and calls are all there, just as without a container. Two things are not:

- **How much of your limits is used.** Only the apps can tell, and the image doesn't contain them. On Linux and macOS you see
  what Codex last wrote down, and nothing for the other two. On Windows, sign in to the Linux versions of the apps in WSL,
  and Praetorium asks those.
- **How loaded the machine is.** On Linux you see your machine and which agent loads it. On Windows and macOS you see the
  small Linux machine that Docker runs in, not the whole computer.

## Where things are mounted

The script mounts the folders of the apps in your home at `/records`, read-only. In WSL it also shares the
folders of the Linux apps (`~/.claude`, `~/.codex` and `~/.gemini`), and these are writable, because the apps have to renew
their sign-in there. The apps themselves are mounted read-only from `~/.local/bin`. The container runs as your own user.

On Linux and in WSL the container shares the network of the host, so it finds the tools where they are and the
[switch for other devices](other-devices.md#let-your-phone-in) works as usual. On a Mac the script publishes the port, on
the machine itself and for other devices separately.

These variables change what the scripts do:

| Variable | For | What it sets |
|---|---|---|
| `PRAETORIUM_PORT` | `run.sh` | the port, 8790 if it isn't set |
| `PRAETORIUM_NAME` | `run.sh` | the name of the container |
| `PRAETORIUM_HOME` | `run.sh` | the home folder with the apps' files; in WSL, your Windows home as WSL sees it |
| `PRAETORIUM_PUBLISH` | `run.sh` | the addresses on which other devices may reach it, separated by spaces |
| `PRAETORIUM_REMOTE` | `build.sh` | another repository to build from, by its address or path |

For [your own domain](other-devices.md#your-own-domain-and-certificate), edit `/data/praetorium/settings.toml` in the volume
and recreate the container. Keep the certificate and its key in a folder of their own on the Linux side.
