# Installing kompanion-runner on a PC

The runner reports the PC's CPU, RAM, disk and GPU stats to Kompanion. It only
makes outbound HTTPS requests; nothing listens on the PC. Linux and Windows, x86-64. A Mac can't run jobs yet.

## 1. Pair the PC (in the app)

Devices → "Pair a computer" → name (e.g. `soucouyant`) → Pair. The app
shows the machine id, the token (only once) and the config below.

## 2. Install the binary

Static binary, no dependencies. The server's image builds it, and the server hands it out at
`https://<your server>/download/kompanion-runner` (Windows: `kompanion-runner.exe`, both with a
`.sha256`), or build it with `cd runner && cargo build --release`.

```bash
curl -fsSLo kompanion-runner https://<your server>/download/kompanion-runner
install -Dm755 kompanion-runner ~/.local/bin/kompanion-runner
```

## 3. Config and token

```bash
mkdir -p ~/.config/kompanion-runner && chmod 700 ~/.config/kompanion-runner
# paste the token from the app into this file:
install -m600 /dev/null ~/.config/kompanion-runner/token && nano ~/.config/kompanion-runner/token
```

`~/.config/kompanion-runner/config.toml`:

```toml
server = "https://kompanion.kreative-kompas.com"
machine_id = "<id shown in the app>"
token_file = "~/.config/kompanion-runner/token"
```

## 4. Run it as a systemd user service

`~/.config/systemd/user/kompanion-runner.service`:

```ini
[Unit]
Description=Kreative Kompanion runner (machine stats)
After=network-online.target

[Service]
ExecStart=%h/.local/bin/kompanion-runner
Restart=always
RestartSec=10

[Install]
WantedBy=default.target
```

```bash
systemctl --user daemon-reload
systemctl --user enable --now kompanion-runner
loginctl enable-linger "$USER"   # keep it running when logged out
journalctl --user -u kompanion-runner -f
```

The PC shows up on the Devices page within a minute. It reports every 60 s
when nobody looks, at the slider's rate while the tab is open, and every
second on "Live". Exit code 3 means the token was refused: pair again.

## 5. Studio apps on a gaming PC (optional, GPU-01)

On a PC that also runs the studio apps (ComfyUI, music, sound effects), the
runner can start and stop them so the GPU is free for games. Name the apps and
their containers in `config.toml`:

```toml
[gpu_apps]
comfyui = "comfyui-rocm"
heartmula = "heartmula-rocm"
sfx = "moss-sfx-rocm"
```

Then grant "GPU apps" under Devices → Access → System rights. The runner only
runs `docker start`, `docker stop` and `docker inspect` on these containers and
asks the local Ollama to unload its models; nothing else. It also reports when
a game runs (a `gamescope` process, or a Steam game started through
`reaper SteamLaunch`), so Kompanion can switch the apps off by itself.

## 6. The server's own computer (HOST-01)

The computer that runs the Kompanion server can get its runner without copying
code from the web page. After `docker compose up -d` and creating the first
account, run this on the host as your normal user:

```sh
sh tools/install-host.sh --url https://kompanion.example
```

It asks whether Kompanion is your personal app on this PC or a service for
several people and computers, then whether Kompanion may also act on this
computer. Personal installs default to yes, services to no. Yes gets a one-time
code with `docker exec kreative-kompanion kompanion-server pair-host` and runs
the runner installer with it; the runner starts with no rights until you grant
them in Access. No (or `--runner no`) installs nothing.

Use `--mode personal|service`, `--runner yes|no` and `--container <name>` to
skip the questions. The runner pairs under the server's `machine_name` in
`kompanion.toml`. Devices shows ONE card for this computer, marked "this
server", with the server's stats and the runner's grants. An existing pairing
with that name merges the same way. Without a runner the built-in server card
stays. Devices > Pair also offers "This server's computer" with the one
command to run there.

Security note: the container never installs or starts anything on the host by
itself (no Docker socket or host home in the container); this script runs on
the host, by you.

## Updating the runner

From runner 0.6.0 on, Devices shows an "Update to" button with the new version number on a paired computer whose runner is older than the one the server ships. Pressing it queues a `self_update` job: the runner downloads `/download/kompanion-runner` and its `.sha256` from the server it is paired with, refuses the file when the digest does not match, writes it next to itself as `kompanion-runner.new`, runs `--version` on it, and only then replaces itself, reports the job and exits with status 4 so the systemd user unit (`Restart=on-failure`) starts the new version.

A runner older than 0.6.0 cannot do this: rerun the one-line installer from Devices > Pair once.

The server's own computer updates the same way: the image builds the runner of its commit into `/dist`, so after `docker compose up -d --build` Machines offers the new version there too.

## Which Git

A task gets its own copy of a project when Git is there. Tested with Git 2.39 (Debian 12) and newer. From 2.26 on nothing it uses is missing; before that, the saved points of a task give an error. Without Git, a task works in the folder itself.

## What it reads

`/proc/stat`, `/proc/meminfo`, `/proc/uptime`, `/proc/loadavg`, the root
filesystem's usage, and per GPU `/sys/class/drm/cardN/device` plus its hwmon
(amdgpu: busy %, VRAM, power, temperature, clocks, fan; Intel i915/xe: clocks,
temperature, power from the energy counter, busy share from idle residency).
No root needed.

## Windows

The runner also runs on Windows 10/11 (RUNNER-WIN). It reads CPU, RAM, disk and uptime through Win32; there is no GPU telemetry, no load average and no game detection yet, and the service, package and desktop tools answer "not supported on Windows". The shell tool runs `cmd /C`.

**One line (the normal way).** Open PowerShell as your normal user, not as administrator, and run the line Kompanion shows in the first start when you pick Windows:

```powershell
& ([scriptblock]::Create((irm https://<your server>/install.ps1))) <code>
```

The code comes from the first start or from Devices > Pair and works once. The line fetches `kompanion-runner.exe` from your own server, compares its sha256, pairs the PC, puts the program in `%LOCALAPPDATA%\kompanion-runner\` and starts it at every logon. It needs no administrator and changes no protection of Windows. Nothing is installed when the download is damaged, the code is refused, or the server has no program for Windows. `tools/test_install_ps1.py` runs this line on a real Windows PC in `windows.yml`, with a stand-in for the runner.

**By hand:**

1. Fetch `https://<your server>/download/kompanion-runner.exe`, or build it on the PC (Rust with the MSVC or GNU toolchain): `cd runner && cargo build --release`. Put it somewhere permanent, for example `%LOCALAPPDATA%\kompanion-runner\`.
2. Pair it: `kompanion-runner.exe pair https://<your server> <code>`. The config, the token and `grants.json` go to `%APPDATA%\kompanion-runner\`; only your user may read that folder (an ACL set with `icacls`).
3. Start it at every logon: `kompanion-runner.exe install-service`. This registers the Scheduled Task `KompanionRunner` (starts at logon, restarts a minute after it fails, no time limit), stops an older one that still runs, and starts it. Check it with `schtasks /Query /TN KompanionRunner`; remove it with `schtasks /Delete /TN KompanionRunner /F`.
4. Self-update on Windows renames the running program to `kompanion-runner.exe.old`, puts the new one in place and exits; the task restarts it and the next start deletes the `.old` file. The server must serve `/download/kompanion-runner.exe` and its `.sha256` for this; until it does, the update answers with an error and nothing changes.

CI cross-checks the Windows build on every pull request (`runner-windows` in build.yml, also `sh tools/check-windows.sh` locally). `windows.yml` runs the tests natively and needs a Forgejo runner labelled `windows`.
