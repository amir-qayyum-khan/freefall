# FreeFall for Ubuntu — data

There is no new database and no new table.

## GNOME keyring item

| Field | Value |
| --- | --- |
| Service attribute | `ai.freefall.app` |
| Account attribute | `GEMINI_API_KEY` |
| Label | Freefall Gemini |
| Secret | The API key. Not stored in the repo. |

## Brain process environment

Set only for the child the window starts:

- `GEMINI_API_KEY` — present for Gemini, absent for Demo.
- `FREEFALL_APP_KEYS=GEMINI_API_KEY` — names only, so the brain knows the app supplied the key.

## Local files

- Brain log: `$TMPDIR/freefall-brain.log`. The key is not written into the command line that creates this file.
- Talk recording: `$TMPDIR/freefall-talk.wav`. Deleted after it is read.
- Config and notes stay in the existing FreeFall data directory. This app does not add a schema there.
