# FreeFall for Ubuntu — application flow

## Open

1. The app menu starts `freefall-ubuntu`.
2. The window shows Demo selected and Dry-run. Nothing is captured yet.

## Save a Gemini key

1. Choose Gemini.
2. Paste the API key and press Save key.
3. The key goes to the GNOME keyring under `ai.freefall.app` / `GEMINI_API_KEY`.
4. The text field is cleared.

## Run a typed request

1. Type a request and press Run.
2. The app starts `freefall serve` with Demo (`fake:demo`) or Gemini (`gemini:gemini-3.1-flash-lite`, decider `local`).
3. It connects to `ws://127.0.0.1:8765/v1/session`.
4. Wayland asks you to share a screen. That dialog is the portal. Canceling it stops capture.
5. Frames appear in the window. Command lines appear in the step list. A click line moves the red dot.
6. If the brain asks to confirm a risky action, the window denies it and adds `Denied: …`.
7. Stop, quit, or the end of the task kills the brain.

## Talk

1. Press and hold Talk. `pw-record` writes a 24 kHz mono WAV.
2. Release. The WAV is checked, then sent as PCM16 followed by `input.audio.end`.
3. The brain transcribes with Gemini only in Gemini mode, and only for that hold.

## Rate limit

1. The first rate-limit error is shown.
2. Run and Talk do not send again until Try again.
