# Docker: containers and images

```bash
deepwash docker
```

![The list of containers, images, networks, volumes and build cache of a Docker engine, with the unused ones selected](pictures/containers.svg)

This works with Docker 23 or newer and with Podman. It talks to the engine itself, and removes objects one by one.

| Object | Selected? | Why |
|---|---|---|
| Container stopped for 7 days or more | Yes | It is probably forgotten. **The files written inside it are lost**, so their size is shown. Its volumes stay |
| Container stopped more recently, or never started | No | You may start it again |
| Image without a name that nothing uses | Yes | This is what a new build or a new pull leaves behind. Docker may also count an image that you pulled by its digest as one. Podman 4 does not say enough about them, so there they stay unselected |
| Image with a name | No | Pulling or building it again may not give the same content |
| Build cache unused for 7 days or more | Yes | The next build makes it again. Podman does not tell its build cache, so it is never listed |
| Newer build cache | No | The next builds need it |
| Volume | No | It may hold data that exists nowhere else, such as a database |
| Unused network | No | It takes no space |
| Running container, and all that it uses | Not available | Only `--all` takes it |

Good to know:

- **Looking can start an engine.** On some systems, systemd holds the socket of Docker or Podman and starts the engine as soon as somebody asks, as with any `docker` command. Deepwash never starts one itself.
- **On macOS and Windows**, the engine keeps its data in one large file, which may not shrink when objects go. Deepwash says so and names the next step.
- **Engines on another computer** are refused, even when `DOCKER_HOST` or your Docker context points to one. To use one, name it with `--context NAME` or `--host ADDRESS`. `tcp://127.0.0.1` counts as another computer. `ssh://` works from Linux and macOS.
- **If your account may not use the engine**, `sudo deepwash docker` works. Its history is then the one of the administrator: `sudo deepwash history`. `sudo deepwash purge` is refused, because your projects do not need it.

To empty one engine completely, running containers and volumes included:

```bash
deepwash docker --all           # shows everything that would go
deepwash docker --all --apply   # asks for the name of the engine
```
