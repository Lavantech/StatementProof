# Home server

Run StatementProof in Docker on a computer at home, and use it from an [AI assistant](../mcp/README.md) on your other devices.

An assistant needs a key. Docker publishes the port only to the server itself, so nothing is reachable from your network until you add an encrypted address in front of it.

## Install

You need Docker 28 or newer with Compose on Linux or macOS, about 4 GB of free disk space for the build, and Git access to this repository. `docker version` shows the version of the server. An older version on Linux lets other computers in your network reach a port that is [published only to the server itself](https://docs.docker.com/engine/network/port-publishing/). The first build takes about 5 to 10 minutes.

1. Get the source.

   ```sh
   git clone https://github.com/Lavantech/StatementProof.git
   cd StatementProof
   ```

2. Create the folders, outside the source. Only your user account should read them.

   ```sh
   mkdir -p ~/statementproof/statements/personal ~/statementproof/exports/personal ~/statementproof/state/personal ~/statementproof/settings
   chmod -R go= ~/statementproof
   ```

3. Tell Docker where they are and which user owns them. This writes the file `.env` in the source folder, which Git ignores.

   ```sh
   echo "STATEMENTPROOF_FOLDER=$HOME/statementproof" > .env
   echo "STATEMENTPROOF_USER=$(id -u):$(id -g)" >> .env
   ```

4. Write `~/statementproof/settings/statementproof.toml`. The paths are the ones inside the container. Leave out `address` until you have [an encrypted address](#reach-it-from-other-devices). The model under `[ai.cloud]` reads your PDFs, and you can also [use one on the server](#use-a-model-on-the-same-server). Save its API key alone in `~/statementproof/settings/ai-key`.

   ```toml
   [workspaces.personal]
   statements = ["/statements/personal"]
   outbox = "/exports/personal"
   state = "/state/personal"
   ai = "cloud"

   [ai.cloud]
   provider = "anthropic"
   model = "claude-opus-5-6"
   key_file = "/settings/ai-key"

   [server]
   listen = "0.0.0.0:8420"
   assistant_key_file = "/settings/assistant-key"
   ```

5. Build the program and make a key for the assistant. The key is shown once. Do this yourself in a terminal, never through an assistant.

   ```sh
   docker compose build
   docker compose run --rm statementproof assistant-key
   ```

6. Start it. It starts again by itself after a restart of the server.

   ```sh
   docker compose up --detach
   docker compose logs
   ```

On the server itself, the assistant tools are now at `http://localhost:8420/mcp`. From another computer you can already use them through SSH. Run `ssh -L 8420:localhost:8420 your-server` and use the same address.

### Folders

| Folder | In the container | What the program can do there |
| --- | --- | --- |
| `statements` | `/statements` | Read only. Docker refuses every change. |
| `exports` | `/exports` | Write exported files |
| `state` | `/state` | Keep the database of each workspace |
| `settings` | `/settings` | Read the configuration, and save the key when you make a new one |

Every other part of the container is read-only. The program runs as your user, without any special rights and with at most 2 GB of memory.

### Settings under `[server]`

| Setting | Meaning |
| --- | --- |
| `listen` | Address and port inside the container. `127.0.0.1:8420` by default, which Docker cannot reach. |
| `address` | The `https://` address your other devices use |
| `assistant_key_file` | File for a hash of the assistant's key. The key itself is never written. |

To use another port on the server, add `STATEMENTPROOF_PORT=9000` to `.env`.

## Reach it from other devices

The program speaks plain HTTP, so it needs something in front of it that encrypts. Without `address` it answers only to `localhost`. With `address` it also answers to that name. It refuses any other name, including the IP address of the server.

**A private network.** With [Tailscale](https://tailscale.com/docs/features/tailscale-serve) on the server and on your devices, this gives the server an HTTPS address that only your devices can reach.

```sh
tailscale serve --bg --https=443 localhost:8420
```

**Your own reverse proxy.** Forward an HTTPS name to `127.0.0.1:8420` and pass the name on unchanged in the `Host` header. For [Caddy](https://caddyserver.com/) this is enough.

```text
nas.example.com {
    reverse_proxy 127.0.0.1:8420
}
```

Then add the address under `[server]` and restart.

```toml
address = "https://nas.example.com"
```

```sh
docker compose restart
```

Do not make the address reachable from the internet. A key protects it, but nothing at home needs it to be public. Do not publish the port in `compose.yaml` on another address either.

### Connect an assistant

Give the assistant the address with `/mcp` at the end, and the key. Most assistants use this form.

```json
{
  "mcpServers": {
    "statementproof": {
      "type": "http",
      "url": "https://nas.example.com/mcp",
      "headers": { "Authorization": "Bearer the-key-from-step-5" }
    }
  }
}
```

The assistant gets the same tools and [sees the same fields](../mcp/README.md#what-the-assistant-sees) as on your own computer. Its [forms](../questions/README.md) open on the device where you use it. A job continues on the server when the assistant disconnects. An assistant that runs in the cloud cannot reach a home network, and one that insists on signing in with OAuth is not supported.

If the key was seen by someone, make a new one and restart. The old key then stops working.

```sh
docker compose run --rm statementproof assistant-key
docker compose restart
```

### Use a model on the same server

Then nothing leaves your network. A container cannot reach an Ollama that listens on `127.0.0.1` of the server. Run Ollama as another container in the same Docker network, set `ai = "local"`, and set `address = "http://ollama:11434"` under [`[ai.local]`](../ai/README.md#on-your-computer), with the name of that container.

## Back up

The folders `state` and `settings` hold everything StatementProof cannot create again: the history of your statements, your answers, what was exported, and the keys. Stop the program first, so that the copy is complete.

```sh
docker compose stop
(umask 077 && tar -czf ~/statementproof-backup.tar.gz -C ~/statementproof state settings)
docker compose start
```

Only your user account can read the copy, but it is not encrypted. Treat it like your bank statements, and keep your original statements as well.

## Recover

1. Install StatementProof on the new server with steps 1 to 3.
2. Put the copy into your home folder and unpack it over the new folders.

   ```sh
   tar -xzf ~/statementproof-backup.tar.gz -C ~/statementproof
   ```

3. Copy your statements into `statements` again.
4. Build and start it with `docker compose up --detach --build`.

The assistant's key still works. Export once. The statements in the copy count as unchanged and are not exported again. Ask the assistant to export everything if the files in `exports` are lost.

Without a copy, nothing is lost from your statements, but the history starts again. Every transaction then counts as new, your answers are gone, and the next export repeats everything.

## Update

Back up first. An update can change the database, and an older version cannot open it afterwards.

```sh
git pull
docker compose up --detach --build
```

## What it needs

Measured in Docker, limited to two processors and 2 GB of memory. A real AI model needs much longer to answer than the made-up one of this measurement, so its time comes on top.

| | Target | Measured |
| --- | --- | --- |
| Start until the first answer | 5 s | 0.2 s |
| Memory while idle | 100 MB | 15 MB |
| Processor while idle | 1 % | 0.0 % |
| 120 statements with 5 pages and 200 transactions each | 60 s | 3.4 s |
| Most memory during that | 512 MB | 36 MB |
