# FreeFall for Ubuntu — UI

One window, about 420×720, opened from the app menu (`Terminal=false`).

## First screen

1. Short disclosure: Demo stays on this computer. Gemini sends the request and frames to Google. A Google Pro login is not a key. Risky actions are denied.
2. Radio: Demo, or Gemini.
3. Password field and **Save key** (Gemini only). The field is cleared after a save. Success says the key is in the GNOME keyring.
4. Ask field.
5. Mode menu: Dry-run, Guide, Background, Drive.
6. **Allow acting** switch, off by default.
7. **Run**, **Hold Talk**, **Stop**, **Try again**.
8. Captured frame, with a red dot on the planned click.
9. Status line and a scrolling step list.

## Behavior

- Background or Drive without Allow acting shows: “Turn on Allow acting before Background or Drive.”
- Hold Talk starts `pw-record`. Release stops it and sends that audio. If `pw-record` is missing, the notice says you can still type.
- Stop kills the brain process.
- The red dot is drawn on the frame inside this window, letterboxed to the frame’s aspect ratio. It is not drawn on top of other apps.
