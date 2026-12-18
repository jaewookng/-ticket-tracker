# Ticket Tracker

A desktop app for a home care scheduler: one ticket per client issue, a call and
text log on each ticket, rules that set the next step and follow-up time, voice
memos by push-to-talk, and optional call recording. Built with Tauri 2 (Rust)
and Svelte 5. Everything stays on the computer.

## What's where

- `src-tauri/src/` — the back end
  - `db.rs` tickets, log, call lists and steps in one SQLite file (`tickets.db`)
  - `rules.rs` what happens after a call, text or voicemail is logged
  - `memo.rs` reads a spoken or typed memo into fields; `ollama.rs` lets a
    local Ollama model fill them instead (localhost only)
  - `whisper.rs` runs whisper.cpp; `audio.rs` microphone capture; `voice.rs`
    push-to-talk, call recording, the Recording badge window
  - `wellsky.rs` optional read-only link to a WellSky export (you supply the query)
  - `demo.rs` made-up sample data (`TT_DEMO=1` seeds an empty database)
  - `plan.rs` each ticket type's plan and which log entries finish a stage
- `src/` — the screens (board, plans, ticket drawer, memo confirm card,
  settings, end-of-day handoff, recording badge)
  - `lib/plan.ts` works out which stage is current and which are still to come

## Plans

Plans draws each open case as a flow, in the style of n8n. Horizontal space shows the logic of the case, not time.

- Each row starts with a trigger box (what opened the case), then the main steps left to right, then an end box.
- Done steps are green with a check. The step you're on is outlined, with Done and Skip. Later steps are faded with a lock until you reach them. Steps you jump past stay slightly faded and the arrow reads "Skipped ahead".
- Calls you add to a case hang below the step they serve, with how each went on its line: Yes, No, Voicemail or Not called. The step shows a count, for example "4 said yes, 2 not settled".
- When a freed caregiver is offered to other cases, or pulling a caregiver opens a cascade case, an orange line runs from the step in one case to the box it feeds in the other. Rows that feed each other sit together and start to the right of the step that feeds them.
- Zoom with - and +, or press Fit to see every case at once. Wide boards scroll sideways.

## Cascades and linked cases

Two moves connect cases, and both draw an orange arrow between rows in Plans:

- **Cover with a caregiver from another client** (in the ticket): logs the
  move, ticks the call box for that caregiver, and opens a linked ticket for
  the shift left behind with its own short plan: find coverage, alert the
  family, update WellSky. It shows a Cascade chip.
- **Offer a freed-up caregiver to other cases** (in the plan): when a client
  cancels or pauses, pick the caregiver and tick the cases to ask about. Each
  of those cases gets an "Ask … to take a shift" step, and one arrow splits
  from here to all of them.

Linked rows sit together and are ordered to cut crossings, and each linked
row starts to the right of the step that feeds it. Links live in `plan_link` (migration 4) and
`ticket.caused_by` (migration 2).

## Develop

```sh
npm install
npm run tauri dev          # the app with its real back end
npm run dev                # browser preview with sample data, no back end
```

Checks:

```sh
npm run check && npm test                       # Svelte/TypeScript and unit tests
cd src-tauri && cargo test && cargo clippy --all-targets -- -D warnings
```

## Build the Windows installer

On Windows 11 (x64) with Rust, Node 20+ and the Visual Studio C++ build tools:

```sh
npm install
npm run tauri build        # → src-tauri/target/release/bundle/nsis/*.exe
```

From Linux, the installer was built with the MinGW toolchain:

```sh
sudo apt install mingw-w64 nsis
rustup target add x86_64-pc-windows-gnu
npx tauri build --target x86_64-pc-windows-gnu
# → src-tauri/target/x86_64-pc-windows-gnu/release/bundle/nsis/*.exe
```

The installer installs for the current user only and isn't code-signed, so
Windows SmartScreen will warn the first time.

## Updates

Settings → Updates has a **Check for updates** button. The app reads
`latest.json` from the address in `src-tauri/tauri.conf.json`
(`plugins.updater.endpoints`) and installs a newer installer only if its
signature matches the public key in that file. It checks only when you press
the button.

To release a new version:

1. Raise the version in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`
   and `package.json`.
2. Build with the signing key (kept outside this repo, never commit it):
   `TAURI_SIGNING_PRIVATE_KEY="$(cat path/to/ticket-tracker.key)" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" npx tauri build --target x86_64-pc-windows-gnu`
3. Make `latest.json` with `tools/make_latest_json.py` and upload it with the
   installer to the update address.

Losing the key means installed copies can't take updates any more; they'd need
one manual install of a build signed with a new key.

## Optional pieces

- **whisper.cpp** for voice memos: download `whisper-cli.exe` and a model such as
  `ggml-base.en.bin`, then set both paths in Settings → Voice memos.
- **Ollama** for better memo reading: install Ollama, `ollama pull qwen3:4b`,
  then turn it on in Settings → Local AI. It uses the same model and context
  size (32k) as the WellSky ingestion tool, so the two share one loaded copy.
- **Call recording** stays off until "My agency has approved recording" is
  ticked. Audio is deleted right after transcription; transcripts are deleted
  after 30 days (configurable).

## Screenshot tooling

`tools/shot.py` takes screenshots of the browser preview with WebKitGTK:
open `http://127.0.0.1:4173/?frozen&scene=detail:4` etc. (`frozen` pins the
clock to the sample's time; scenes: `detail:<id>`, `confirm`, `settings:<tab>`,
`eod`, `type`, `new`).
