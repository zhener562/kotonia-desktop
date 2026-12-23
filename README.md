# kotonia-desktop

**Iris** — a Tauri 2 desktop app where a character (silver-haired android
in a navy suit) sits in a floating window, listens to your microphone,
runs `bash` on your machine for you, and reads the result back in her
voice while her face lip-syncs.

Built on top of [kotonia-cli](https://github.com/zhener562/kotonia-cli)
(the ReAct agent loop runs **in-process** so the model can drive your
PC directly via bash). LLM inference is **not bundled**: chat
completions, TTS, ASR, and Ditto lip-sync video all stream from
`https://kotonia.ai` using the `device_token` written by
`kotonia-cli login` (`~/.kotonia/daemon.json`). The desktop binary
stays small; the GPU work stays hosted.

## Repo layout (clone alongside)

`kotonia-desktop` consumes `kotonia-cli` as a path dependency. Both
repos must be siblings on disk:

```
~/somewhere/
├── kotonia-cli/         git@github.com:zhener562/kotonia-cli
└── kotonia-desktop/     git@github.com:zhener562/kotonia-desktop  (this repo)
```

The path dep is `kotonia-cli = { path = "../../kotonia-cli" }` in
`src-tauri/Cargo.toml` — it resolves to the sibling clone above.

```sh
git clone git@github.com:zhener562/kotonia-cli
git clone git@github.com:zhener562/kotonia-desktop
cd kotonia-desktop
npm ci
cd src-tauri
cargo tauri dev   # TypeScript frontend is compiled automatically
```

## Status (T0.5 MVP)

- single-window HTML/TypeScript shell
- prompt input + event log + approval modal
- per-session worktree-less `in_place` workspace under
  `~/.kotonia/desktop/workspace/`
- approval mode: `allowlist` (gates destructive shell commands)
- session history persisted to `~/.kotonia/sessions/<id>.jsonl`
  (auto-resumed on session id reuse)
- **履歴** opens saved conversations, restores the workspace, engine, profile
  and voice, and exports the complete conversation as Markdown. The last saved
  conversation is restored on startup. Existing CLI/Desktop JSONL logs remain
  readable. New Desktop display records live in `~/.kotonia/desktop/sessions/`.
- multi-turn within one session id; `新規` button starts a fresh session
- **Editable profile** from the header: display name, tagline, additional
  system prompt, personality/speaking style, and a local PNG/JPEG/WebP face.
  Settings persist locally; prompt changes start a fresh agent session. A
  custom face is registered with Ditto on first Avatar response, so it is used
  for both the still portrait and lip-sync stream.
- **Text / Voice / Avatar output modes** in one selector. Voice is audio-only;
  Avatar adds the movable lip-sync portrait. The choice persists across runs.
- **声** selects VoxCPM2, Irodori or VoiceVox, with saved reference voices,
  samples, voice design, three candidate voices, seeds, language and speed.
  Audio-only and Avatar use the same runtime settings. Replies can be replayed
  with their original voice or the currently selected voice.
- **One response for screen and speech**: spoken blocks are visible in the
  transcript; code and artifacts are screen-only. There is no separate hidden
  summary or 1000-character cutoff. **音声停止** stops queued audio, pending
  video frames and the in-flight client request.
- **Irodori pronunciation**: English names use a built-in reading dictionary
  plus editable `English=カナ` overrides. Unknown words are spelled out instead
  of being guessed. **読みを確認** shows the actual speech text and replacements;
  the original written text is preserved.
- **Ctrl+click (macOS は Cmd+click) で path を OS の既定アプリで開く**:
  observation / final-answer / bash 行のテキストを path-shaped token で
  scan して clickable span にする。`/`, `~/`, `./`, `../` で始まるトークン
  を拾う。`https://...` 等の URL は弾く (lookbehind)。plain click は
  選択コピー用に no-op。
- **`.html` / `.htm` パスの隣に `▶ play` ボタン**: クリックで右ペインに
  iframe を出してその場で開ける。Tauri 2 の asset protocol 経由 (
  `tauri.conf.json:app.security.assetProtocol` に scope 設定済み:
  `~/.kotonia/desktop/workspace/**` + `/tmp/**`)。
  iframe は `sandbox="allow-scripts allow-same-origin allow-pointer-lock"`
  なので JS は動く + `localStorage` で hi-score 保存もできる + マウス
  ロック (FPS 風) も使える。閉じると `about:blank` に飛ばすので BGM や
  アニメーションの CPU が残らない。再生中の HTML は ↻ で再読み込み、
  ↗ で OS の既定アプリへ、× で閉じる。トップバーの `▶ プレビュー` トグル
  で同じ HTML を再表示できる (初めて HTML を見たあとに出現)。

Not yet shipped: model selector, the hosted `/chat/personas` catalog,
kotonia.ai webview, and session GC.

## Browser tasks

With the Eve / Kotonia ReAct engine selected, ask something like
「ブラウザでこのサイトを開いて、条件に合う候補を調べて」. The agent opens a
separate visible Chrome/Chromium/Edge window and can read pages, click, type,
scroll, switch tabs and inspect screenshots. Install one of those browsers;
if detection fails, set `KOTONIA_BROWSER_PATH` to its executable before launch.
No additional automation runtime or cloud browser account is needed.

Browser activity appears above the conversation log. 「操作を引き継ぐ」 stops
the current task and leaves the window open for you. Enter logins, CAPTCHA and
verification codes directly there, then say 「続けて」 in the same conversation.
The agent reads fresh state before continuing. The approval dialog also offers
「中止して自分で操作」 for browser actions, and cancellation releases pending
approval waits so a following turn can run.

The initial implementation asks before navigation, clicks, typing and key
presses. Closing the browser or starting a new session discards its temporary
profile/logins; the ordinary browser profile is untouched. Switching workspace,
engine, home mode or profile prompt also closes the old session's browser.
Page contents and ordinary input values enter the configured LLM's context.
Background heartbeat and the Claude Code engine do not get these browser tools.

The browser integration test lives in the sibling `kotonia-cli` repository:
`cargo test --lib chromium_round_trip -- --ignored --nocapture`. It uses real
headless Chrome against localhost. Desktop frontend checks: `npm test`.

Release order: publish `kotonia-cli v0.1.26` first, then build/release Desktop.
The desktop workflow pins that CLI tag, and its lockfile records the same version.

History/voice behavior, storage compatibility and validation commands are
documented in [docs/CONVERSATION_AND_VOICE.md](docs/CONVERSATION_AND_VOICE.md).

## Prerequisites

### Linux dev deps

```sh
sudo apt install \
  libwebkit2gtk-4.1-dev \
  libsoup-3.0-dev \
  librsvg2-dev \
  libxdo-dev \
  libssl-dev \
  libdbus-1-dev \
  libayatana-appindicator3-dev \
  build-essential pkg-config \
  curl wget file
```

`libdbus-1-dev` is pulled in via Tauri 2's `muda` (menu) crate even when
no tray/menu features are explicitly enabled — without it the build fails
at `libdbus-sys`. Runtime libs (`libwebkit2gtk-4.1-0`, `libssl3t64`, etc.)
should already be present from the rest of the project's setup.

### Tauri CLI

```sh
cargo install tauri-cli --version "^2.0"
```

### Login to kotonia.ai

The desktop app reads the device token left behind by:

```sh
kotonia-cli login
```

(opens a verification URL, polls for approval, writes
`~/.kotonia/daemon.json`). Without that file `submit_task` returns an
explicit "not logged in" error.

## Run (dev)

```sh
cd crates/kotonia-desktop
npm ci
cd src-tauri
cargo tauri dev
```

## Automatic updates

Packaged builds check the latest GitHub Release at startup. When a newer
version is available, the app asks before downloading it, verifies the Tauri
updater signature, installs it, and restarts. Release CI stores the private
signing key in the `TAURI_SIGNING_PRIVATE_KEY` GitHub Actions secret; only the
public verification key is committed to `tauri.conf.json`.

For live frontend compilation in a second terminal:

```sh
npm run watch:frontend
```

The first build pulls down Tauri's full dep tree (~150 crates, 5-10 min on
the first compile). Subsequent runs are fast.

## Build (release, unbundled)

```sh
cd crates/kotonia-desktop
npm ci
npm run build:frontend
cd src-tauri
cargo build --release
```

Binary at `target/release/kotonia-desktop`.

For installer/bundle output:

```sh
cargo tauri build
```

That step needs proper signing config + a real icon set (see
`tauri.conf.json:bundle.icon`); the bundled `icons/icon.png` is a 32×32
placeholder.

## Architecture

```
Tauri WebView (frontend/index.html + main.js)
   │
   │ invoke('submit_task', { prompt, sessionId })
   ▼
#[tauri::command] commands::submit_task
   │
   │ tokio::spawn
   ▼
SessionState (per session_id)
   │
   ├── DispatchAgent::ReAct(Agent)
   │       Provider = kotonia (https://kotonia.ai/api/v1, device_token)
   │
   ├── EventSink → TauriEventSink → app.emit("agent_event", ...)
   │
   └── ApprovalHandler → TauriApprovalHandler
           │
           │ app.emit("approval_request", ...) + block on mpsc
           ▼
     [JS modal] → invoke('respond_approval', { approvalId, approved })
           │
           ▼
     std::sync::mpsc::Sender<bool>.send(...)
           │
           ▼
     run_turn resumes
```

`SessionRegistry` (RwLock<HashMap>) keeps each session's `Agent` alive
across `submit_task` calls so multi-turn conversations thread through the
same in-memory message history and the same `~/.kotonia/sessions/<id>.jsonl`
on disk.

## Known limits / future work

- Model is hardcoded to `kotonia-llm-basic`. T1 = selector.
- The local Profile editor configures one active character. Browsing and
  importing the hosted persona catalog is still future work.
- No session GC; abandoned sessions accumulate in
  `~/.kotonia/sessions/*.jsonl`. Mirror the daemon's 30 min idle GC in T1.
- macOS / Windows code signing not wired. Linux runs fine unsigned.
- **Linux IME (preedit) — known upstream issue, ship-blocking only on
  Linux/Wayland+ibus**: typing Japanese in the textarea shows the
  committed string fine but the preedit (henkan-chu underlined chars)
  is invisible until Enter commits. Reproduced on Ubuntu 24.04 + GNOME
  Wayland + ibus-mozc + WebKitGTK 2.52.3. macOS WKWebView and Windows
  WebView2 are unaffected.
  - Env knobs you can try at launch (none restored preedit on the
    primary tested setup, may help on others):
    - `GDK_BACKEND=x11` — go through XWayland instead of native
      Wayland. Side effect: HiDPI fractional scaling on Wayland is
      lost.
    - `WEBKIT_FORCE_SANDBOX=0` — disable the WebProcess sandbox in
      case it blocks the IBus AF_UNIX socket. Side effect: less
      isolation for the WebView (matters mainly if you load
      untrusted remote HTML — not relevant here).
    - `WEBKIT_DISABLE_DMABUF_RENDERER=1` /
      `WEBKIT_DISABLE_COMPOSITING_MODE=1` — rendering path overrides.
    - `GTK_IM_MODULE=xim` — **do not use with ibus-mozc**, breaks
      input entirely on Ubuntu's default setup.
  - Workarounds if you really need to type long Japanese now: compose
    in an external editor and paste. T1 may add a "compose in
    $EDITOR" button if this becomes a recurring problem.

Desktop v0.1.35 includes the native agent `screenshot()` tool: OS-mediated capture,
phone approval for remote tasks, and image inspection by the configured model.
Denied or failed captures stop retrying for that turn. Linux uses the desktop
portal; macOS needs Screen Recording permission; Windows needs an unlocked desktop.

Desktop v0.1.36 adds `Eve (Qwen4 512K · Think)` and `Eve (Qwen4 512K · Fast)` options
to the engine selector, backed by `kotonia-cli v0.1.26` (`kotonia-qwen4`, 512K native context).
