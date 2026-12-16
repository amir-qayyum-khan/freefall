# FreeFall for Ubuntu — technical requirements

## Pieces

- **Window:** `clients/ubuntu`, GTK4 binary `freefall-ubuntu`, feature `desktop`.
- **Logic without a display:** `clients/ubuntu/src/{view,brain,marker,audio,keys}.rs`. `cargo test -p freefall-ubuntu --lib` does not need GTK.
- **Session:** public `Client` in `clients/core`. The window does not use `runner::parse_args` (that helper exits after one sentence and refuses Drive).
- **Capture and input:** `freefall_linux::real_backends`. Wayland uses the screen portal and PipeWire. Drive uses RemoteDesktop only when that mode is selected.
- **Brain:** existing `python -m freefall.cli serve` on `127.0.0.1:8765`. The app starts it and kills it on Stop or quit.

## Shared client methods

Two methods were added on `Client`. The Windows client does not call them. Behavior of existing methods is unchanged.

- `last_frame()` — JPEG of the last frame that was sent to the brain.
- `send_audio` / `send_audio_end` — PCM16 24 kHz mono, then `input.audio.end`. Odd or empty audio is refused and nothing is written.

## Key handling

- Service `ai.freefall.app`, account `GEMINI_API_KEY`, via the Secret Service API (GNOME keyring).
- The child environment gets `GEMINI_API_KEY` and `FREEFALL_APP_KEYS=GEMINI_API_KEY`.
- `Debug` for the launch spec prints env names only. The key is not written to the repo, `.env`, or the brain log command line.

## Safety

- Dry-run is the default and posts no input.
- Confirmations use `ConfirmPolicy::Deny`. The step list shows `Denied: …`.
- Rate-limit text (`429`, `RESOURCE_EXHAUSTED`, `rate limit`) stops the run and blocks another send until Try again.

## Build

System packages: `pkgconf`, `libgtk-4-dev`, `libadwaita-1-dev`, `libpipewire-0.3-dev`, `clang`, `libclang-dev`. Rust from rustup is already enough. `make ubuntu-app` builds the binary. `make ubuntu-install` copies it onto the app menu.
