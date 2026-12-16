# FreeFall for Ubuntu — product requirements

## Goal

Open FreeFall from the Ubuntu app menu and ask it to look at the screen. It plans clicks, shows them on the captured frame, and does not click unless you allow acting.

## Who it is for

Someone on Ubuntu 26.04 (GNOME, Wayland) who wants the Mac FreeFall loop: type or talk, pick a mode, watch the steps, and stop.

## Model

- **Demo:** scripted model. No API key and no network.
- **Gemini:** `gemini:gemini-3.1-flash-lite` for planning, `local` for quick checks, `gemini:gemini-3.5-flash-lite` for speech while Talk is held.
- A Google Pro or Gemini website login does not sign this app in. The key is a Gemini API key (`GEMINI_API_KEY`), saved in the GNOME keyring.

## What the window does

- Ask field, Hold Talk, mode switch, Allow acting, step list, Stop, Try again.
- Modes: Dry-run (default), Guide, Background, Drive. Background and Drive stay off until Allow acting is on.
- The captured frame is shown in the window with a marker on the planned click. GNOME Wayland cannot place a click-through sprite on other apps.
- Risky actions (send, delete, pay) are denied and listed. They are not auto-approved.
- A Gemini rate-limit error is shown once. The window does not retry until you press Try again.

## Out of scope

- Replacing the Mac app or the `freefall-linux` terminal client.
- Spoken replies.
- A system-wide overlay on top of other windows.
