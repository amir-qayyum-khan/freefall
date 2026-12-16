# FreeFall for Ubuntu — implementation plan

## Done in this branch

1. `Client::last_frame`, `send_audio`, and `send_audio_end`, with session tests.
2. Ubuntu crate: view, launch spec, marker math, PCM16/WAV, memory key store. Twelve library tests.
3. GTK window (`--features desktop`): ask, modes, Allow acting, frame, marker, Talk via `pw-record`, Stop, keyring.
4. Desktop entry and `make ubuntu-app` / `make ubuntu-install`.

## Before the window can launch on this machine

These packages are not installed, and `sudo` needs a password in this session:

```bash
sudo apt-get install -y pkgconf libgtk-4-dev libadwaita-1-dev libpipewire-0.3-dev clang libclang-dev
make ubuntu-app
make ubuntu-install
```

Then install the Python brain once:

```bash
python3 -m venv .venv
.venv/bin/pip install -e .
```

## Checks

- `cargo test --manifest-path clients/Cargo.toml -p freefall-client-core --test session_fake last_frame`
- `cargo test --manifest-path clients/Cargo.toml -p freefall-client-core --test session_fake send_audio`
- `cargo test --manifest-path clients/Cargo.toml -p freefall-ubuntu --lib`
- After the packages above: open FreeFall from the app menu, run Demo, then one Gemini dry-run. Confirm the key is not in `git grep` or the process list (`ps e` should not be required; the key is an env var of the child only, so do not print that environment).
