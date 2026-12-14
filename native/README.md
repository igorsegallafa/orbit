# Orbit native (GPUI)

Orbit's desktop app: a native Rust app on [GPUI](https://www.gpui.rs/) (Zed's UI framework) and
[gpui-component](https://github.com/longbridge/gpui-kit), over the backend crate `crates/orbit-core`.

It replaced the Tauri + WebKitGTK + React app, which cost 340–595 MB idle (mostly
`WebKitWebProcess`) and was removed from the repository once this one was the product (its last
version is in the history before the commit "Remove the Tauri app and make the repository root a Cargo workspace"). Stage 1 built the shell and
proved the riskiest part first: a code editor with a language server, which every later stage
depends on. Stage 2 moved the backend into `crates/orbit-core` (see *Sharing the backend*). The
stage notes below are the port's history: they compare with "the Tauri app" or "the React app",
and name its sources (`src/…`, `src-tauri/…`) as they were then.

## Build and run

From the repository root (one Cargo workspace: `crates/orbit-core` and `native`, one `Cargo.lock`
and one `target/`):

```sh
cargo build --release -p orbit-native   # ~830 crates; incremental release builds take 40 s–1.5 min (thin LTO)
./target/release/orbit-native
native/scripts/package-linux.sh         # native/dist/: a tarball with install.sh, and an AppImage when appimagetool is found
cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace   # the checks
```

The app lists workspaces and starts language servers through `orbit-core`, and honours Settings →
Languages (server overrides, disabled languages, the diagnostics filter). `target/` is ~3.3 GB
after a release build plus clippy and tests.

The first start after a build takes several seconds while the GPU driver compiles and caches
pipelines. Warm starts reach the first frame in 200–250 ms.

Keys (JetBrains-style; `Ctrl+Shift+A` lists every command with its keys):
`Ctrl+Shift+T` new terminal (a shell session) · `Ctrl+W` close the file tab (in a terminal the shell gets it; unsaved
changes ask Save / Don't Save / Cancel) · `Ctrl+Shift+W` close any tab without saving ·
`Ctrl+Tab` / `Ctrl+Shift+Tab` next / previous tab · `Alt+←` / `Alt+→` and the mouse side buttons
back / forward (in a terminal `Alt+←/→` go to the shell) · double `Shift` Search Everywhere
(`Tab` switches its tabs) · `Ctrl+Shift+A` Find Action (its Actions tab) · `Ctrl+Shift+F` Find in Files
(`Alt+C`/`Alt+W`/`Alt+X` case, words, regex; `Tab` to the file mask) ·
`Ctrl+Alt+W` switch workspace (type to filter, Enter) · `Ctrl+Alt+A` new agent session · `Ctrl+Alt+R` resume the last session · `Ctrl+Alt+I` next session
needing input ·
`Ctrl+Q` quit · in the editor `Ctrl+S` save, `F12` or `Ctrl+click` go to definition, hover for
docs, `Shift+F12` references, `Ctrl+F12` implementation, `Ctrl+Shift+O` file outline, `Ctrl+T`
project symbols, `Ctrl+G` go to line, `F8`/`Shift+F8` next/previous problem, `Ctrl+Space`
completion (also as you type), `Ctrl+Shift+Space` parameter hints, `Ctrl+.`/`Alt+Enter` quick
fixes, `F2` rename, `Ctrl+Shift+I`/`Shift+Alt+F` format · in a terminal `Ctrl+Shift+C`/`Ctrl+Shift+V` copy/paste, drag to select (double click: word,
triple: line; `Shift` overrides an app's mouse mode), middle click pastes the primary selection.
Build/Run/Debug: `Ctrl+F9` build, `Ctrl+Shift+F9` build all, `Shift+F10` run, `Shift+F9` debug, `Ctrl+F2` stop, `Ctrl+F8`
toggle breakpoint, while paused `F9` resume, `F8` step over, `F7` step into, `Shift+F8` step out.
Tabs: right click for the tab menu, middle click closes, double click keeps a preview tab.
File tree: arrows, `Home`/`End`, `Enter` opens, `F2` rename, `Delete` to the Trash, right click for
the menu; the editor's breadcrumb folders reveal in it.

### Self-test mode

There is no GUI automation (on GNOME Wayland, input simulation and screenshots trigger a
permission prompt). The app drives itself instead: keys and mouse events go through GPUI's own
dispatch (`Window::dispatch_keystroke` / `dispatch_event`), and the result is a state dump.

```sh
./target/release/orbit-native --workspace add-items-skills \
    --expand 3                          # expand 3 tree levels (loaded in the background)
    --terminals 3 --cmd top             # open terminals running a command
    --open aether-engine/src/game/Game.h --wait-lsp 30 --cursor 39:12   # open a file (repeatable; --preview opens as preview tabs), wait for clangd, place the cursor
    --type "text\n" --keys "f12 ctrl-s" # typed text, then key specs ("down*5" repeats)
    --ctrl-click --hover --diff         # Ctrl+click the word at the cursor, ask for hover, open the file's diff
    --term-drag "0,0:5,1"               # drag-select terminal cells (col,row)
    --do "rclick:tab:1;click:menu:Close Other Files;dump:after"   # shell steps, below
    --state /tmp/s.json                 # restore from / save to this state file (none otherwise)
    --exit-after 40 --dump out.txt      # quit after 40 s and write the dump (tabs, editor, LSP, diagnostics, terminal grid, layout, history, overlays…)
    --window-size 1920x977              # the window's size (the Tauri reference screenshots' viewport)
ORBIT_CAPTURE=shot.png ./target/release/orbit-native …   # built with --features capture: saves each frame as PNG
native/scripts/measure.sh 8 [args…]     # PSS (+SwapPss) of the process tree after 8 s; language servers apart
```

In self-test mode, copies are recorded in the dump and never written to the system clipboard.

Sessions and free-form steps run after the fixed ones (`;`-separated):

```sh
./target/release/orbit-native --session shell --session claude   # open sessions (shell, claude, opencode, omp, any command)
    --steps "status:waiting@15; dump; action:sessions::NextSessionNeedingInput; wait:Allow Bash@5; \
             type:y\n; keys:ctrl-c; sleep:800; action:sessions::ResumeLastSession"
```

`wait:<text>[@secs]` waits for text in the active terminal, `status:<status>` for a session in that
status, `action:<name>` dispatches any registered GPUI action by name, `type:`/`keys:` go through
GPUI's keystroke dispatch, `mark:<text>`/`commit:<text>` call the terminal's input handler as an
input method does (a dead key's accent, then the composed letter), `term-drag:<col,row>:<col,row>`
drags over terminal cells (`term-drag:shift+0,1:7,1` holds Shift for the press), `dump` writes the sessions, inbox and recent list into the log. Waits
also record how late the UI thread ran its timers ("ui timer lag"), which is how a blocked UI shows.
App commands (closing a tab…) are not GPUI actions by name: run them with `--do "cmd:<id>"`.
The dump always ends with the sessions, inbox and recent list.

Self-test runs neither save nor restore sessions in the user's config. Point `ORBIT_CONFIG_DIR` at a
scratch folder to test that (and to keep scrollback and agent settings files out of the real one).
Agent sessions are tested without a real agent: `scripts/stub-agent/claude` stands in for Claude
Code (prints its argv, posts the hooks from Orbit's `--settings` file, waits for an answer); put it
first on `PATH`. Use `SHELL=/bin/bash` (zsh may start an interactive setup wizard). Its print mode
(`claude -p`, `scripts/stub-agent/claude-print`) answers Ralph's PRD interview (one round, then
done), writes the PRD files when asked, and runs a Ralph iteration (ticks the next story and
commits, or commits a plan task); `ORBIT_STUB_LOG=<file>` records each call.
With `--input-format stream-json` (chat mode) it answers each user line with a streamed turn
(thinking, text deltas, result). `--do "cmd:chat.newClaude;chat:hello;until:Stub reply@10"` opens a
chat tab, types into its prompt box (probe `chat-prompt`; thinking rows are `thinking:<ix>`, replies
`reply:<ix>`) and waits for the reply in the dump. A prompt containing "markdown" gets a reply with a
heading, list, table, code block and `path:line` links; the dump's `opened` shows the last link or image clicked.
A prompt containing "image" posts a `ShowImage` to the session's hook route (as Orbit's `show_image`
MCP tool does) and replies with a relative markdown image; inline images are `image:<ix>`. Step
`drop:<probe>=<path>[,<path>…]` drops files from outside (`drop:chat-prompt=/tmp/a.png` attaches it;
the thumbnails' remove buttons are `unattach:<ix>`).
A prompt containing "tools" runs three Reads and a Grep (one collapsed row), an Edit with a diff,
a 250-line Bash output and a failing Bash; tool rows are `tool:<ix>` (click expands) and the
output's "Show all" link is `tool-all:<ix>`.
A prompt containing "question" posts an `AskUserQuestion` request (one single-choice question, one
multiSelect) and replies with the answer it gets back.
A prompt containing "permission" posts a `PermissionRequest` for `rm -rf build` (as Orbit's
`permission` MCP tool does), waits for the answer and replies with it. The card's buttons are
`perm:<ix>:<n>`; `key:1` picks the first option and `key:escape` denies.
A prompt containing "slow" streams for a minute until interrupted (Stop is `chat-stop`, Send
`chat-send`, or `key:escape` in the prompt); one containing "crash" exits with an error, and
`chat-restart` starts the backend again resuming the session. Each turn ends with a `footer:` line
in the dump; chat tabs list in the sidebar under the scope they were opened in (`session:<title>`).
History on resume: claude reads its transcript from `$HOME/.claude/projects/<cwd, non-alphanumerics as
dashes>/<id>.jsonl`, so run with a scratch `HOME` holding one for `00000000-0000-4000-8000-0000000c4a75` (e.g. a copy of
`crates/orbit-core/tests/fixtures/chat/claude/history.jsonl`), crash the stub and click `chat-restart`:
the history replaces the shown items, all but the last turn folded (`turn:<ix>` toggles; the dump marks
`you (history, folded)`).
Its `system/init` reports the slash commands compact, review, init, pr-comments and security-review
(after the first prompt, like claude): `type:/re` opens the filtered list (rows `slash:<n>`),
`key:down`/`key:tab`/`key:enter`/`key:escape` drive it; the dump's `commands:` line lists them.
Chat mode for claude sessions: the tab's `Chat`/`Terminal` chip (probe `mode-toggle`) or the palette's
Toggle Chat Mode (`sessions::ToggleChatMode`) stops the agent, waits for it to exit, and reopens the
same conversation in the other mode in place (`--resume <id>` in the terminal); a running turn asks
first. `mode` is saved in `native-sessions.json`, so a restart reopens the session in its mode. With a
scratch `HOME`, `--session claude --do "wait:2500;click:mode-toggle;wait:1500;chat:hello;wait:1500;shot:chat"`
shows the chat resuming the terminal's id (the stub `claude` touches a transcript for `--session-id`).
Note `until:<text>` also matches the step text echoed into the dump, so prefer waits for text that is
not in the `--do` string.
codex, opencode and omp toggle too (resume with `codex resume <id>`, `opencode --session <id>`,
`omp --resume <id>`). Their id is not fixed at launch: the first toggle of a terminal tab looks up the
newest conversation created in the session folder since the tab opened (`pty::agent_session_id`), and
says so in a toast when there is none and a fresh one starts. `scripts/stub-agent/codex` writes a rollout
under `$HOME/.codex/sessions` (not with `ORBIT_STUB_NO_SESSION=1`) and its `app-server` mode answers the
chat backend with a canned history turn naming the thread id: with a scratch `HOME`,
`--session codex --do "wait:2500;click:mode-toggle;wait:2000;chat:hello;wait:2000;shot:chat;click:mode-toggle;wait:2500;dump:back"`
shows the resumed thread in chat, then `resume <id>` in the terminal's argv.
The New Session menu (`sessions-add`, rows `nsm:<label>`) lists a `<agent> (chat)` entry after each
agent, and config `ai.session_mode: chat` makes New Agent Session (`cmd:sessions.newAgent`) open the
configured agent in chat. With a scratch `HOME` and `ORBIT_CONFIG_DIR`, a run that opens
`nsm:Claude Code (chat)` and sends a prompt, then a second run with `--do "wait:3000;click:tab:0;shot:claude"`,
shows the session restored in chat with its history (the stub's transcript must exist, as above).

`--do` runs shell steps last, separated by `;` (`src/steps.rs`). Mouse steps target elements that
render a `probe("name")` (tabs `tab:<ix>`, menu items `menu:<label>`, dialog buttons
`dialog:<label>`, palette rows `palette:<title>` (files by name, Find matches `palette:<path>:<line>`),
Search Everywhere tabs `search-tab:<Label>`, Find's `find-toggle:case|word|regex` and
`find-repo:<repo>|All repos`, tree rows `tree:<name>`, breadcrumb folders `crumb:<ix>`, `tb-sidebar`, `tb-back`, `tb-forward`,
`tb-inbox`, `tb-dock`, `tb-workspace` and its rows `wsw:<workspace>|No workspace|New workspace…`, `new-tab`, `resize-sidebar`, `resize-dock`, `resize-panel`,
`panel-close`, `toast-close:<id>`, `ws:<name>`) and are dispatched with `Window::dispatch_event`:
`click:` `rclick:` `mclick:` `dblclick:` `sclick:` (Shift) `drag:<probe>:<dx>,<dy>`, and `<probe>@x,y` for a point
from the probe's top-left; plus `key:<spec>`,
`type:<text>`, `shift:<n>` (bare Shift taps as modifier events; `shift:2` is a double Shift), `mods:<alt|shift|ctrl…>` (hold those modifiers; `mods:` releases them), `mouse:back|forward`, `cmd:<command id>`, `open:<path>`, `preview:<path>`,
`toast:<text>`, `wait:<ms>`, `hover:cursor` / `ctrl-click:cursor` (the mouse over, or a Ctrl+click on, the word at the editor's cursor) and `dump:<label>` (the full dump, into the log, at that point; it lists the open hover popover).
Build/Run/Debug adds (`src/run/script.rs`) `until:<text>[@secs]` (wait until the dump contains
`text`, e.g. `until:build Ok@300`, `until:debug: Stopped@60`) and `gutter:<line>` (click the active
editor's breakpoint strip at that line); its probes are `run-config`, `run-preset`, `run-build`,
`run-run`, `run-debug`, `run-stop`, `panel-build|run|debug|problems`, `panel-clear`, `problem:<ix>`,
`dbg-resume|pause|over|into|out|stop`, `dbg-eval` (the console input), `frame:<ix>`, `thread:<id>`,
`dbg-tab-output|console` (the Debug tab's main area), `dbg-split-side|frames` (its splitters), the log
views `build-output` and `dbg-console` (drag in them selects, `<probe>@x,y` picks the start),
`var:<name>`; `run-build-menu` (the build chevron), `run-build-split`, the configuration list's `run-pin:<name>`, `run-unpin:<name>`, `run-pin-up:<name>` and `run-pin-down:<name>` (pins live in `native-run.json`), and in Edit Configurations
`rc-item:<name>`, `rc-input:name|program|args|cwd|build|env-key:<n>|env-value:<n>`, `rc-target`,
`rc-add|dup|remove`, `rc-env-add`, `rc-env-remove:<n>`, `rc-shared`, `rc-build-first`,
`rc-cancel|apply|ok`, `rc-status` (the footer's saved or error line); with several builds (a
compound's) the Build tab's list rows are `build-item:<configuration>` and the dump adds
`builds ["<repo>/<name> <status> <secs>", …], Some(<together>) together` before the shown build's `build <status>` line; the Tests tab's (`panel-tests`)
`tests-run-all`, `tests-run-selected`, `tests-rerun-failed`, `tests-stop`, `tests-refresh`, its tree
rows `test:<repo>/<runner>`, `test:<suite>`, `test:<suite>/<test>` (double click folds a group or
opens a test's source) and the output log `tests-output`. `move:<probe>` hovers a probe, `paste:<text>` inserts text in one go as a
paste does, and `\;` puts a `;` inside a `--do` step. The git and workspace pages' probes are listed in *Stage: git and workspace flows*.

## Commands and keymap (the extension point)

`src/commands.rs` holds every command a user can run by name or key. The palette (`Ctrl+Shift+A`,
`src/palette.rs`) lists the ones that can run now, with their first shortcut. A stage registers
its commands from an `init(cx: &mut App)` that `main.rs` calls after `app::init`:

```rust
use crate::commands::{self, Command};

pub fn init(cx: &mut App) {
    // Runs on the root view (`OrbitApp`): open tabs, panels, dialogs.
    commands::register(cx, Command::new("run.build", "Build").keys(["ctrl-f9"])
        .when(|app, cx| app.workspace().is_some())      // hidden from the palette, key passes through, when false
        .run(|app, window, cx| { /* … */ }));
    // A key for one view: bind that view's own action in its key context.
    commands::register(cx, Command::new("editor.goToLine", "Go to Line").keys(["ctrl-g"])
        .context("OrbitEditor").action(GoToLine));
}
```

- `id` is unique: registering an id again replaces the command (its title, handler and
  predicates; keys bound earlier stay bound to it). `app.newTerminal` is the one the sessions stage
  is meant to take over: the tab strip's `+` runs whatever is registered under it.
- `keys` use GPUI's syntax (`ctrl-shift-t`, `alt-left`, `f12`, `shift shift` for a double Shift);
  `commands::display_keys` turns them into `Ctrl+Shift+T`.
- `.run(f)` binds the keys to `RunCommand { id }`, handled by the root view;
  `.action(a)` binds them to the action itself, dispatched to the focused view (from the palette
  too, after it closes and the focus is back).
- `.when(p)`: can it run now? `.key_when(p)`: extra condition for the shortcut only. When either
  fails, the key propagates to the focused view: `Ctrl+W` and `Alt+←/→` reach a shell this way.
- While a dialog, menu or the palette is open, app shortcuts do nothing.
- `commands::run(id, app, window, cx)` runs one from code (menus, buttons, scripts).

Other shell extension points on `OrbitApp`: `toast(kind, title, description, cx)` /
`toast_error`; `open_menu(position, Vec<MenuItem>, …)`; `open_dialog(Dialog { title, message,
buttons, on_cancel }, …)`; `titlebar_items: Vec<AnyView>` (the run widget and the inbox go there);
`state.rs` for what is restored on start.

### Workspace scopes

Every tab belongs to a scope: a workspace (its sessions, files under its folder, its pages) or the
global scope (`dir:`/`@repo` sessions, files outside any workspace). Nav pages belong to none. The
strip shows the active scope's tabs; the active scope is `OrbitApp::selected` (`scope()`), and each
scope remembers its last tab (`scopes`). Activating a tab of another scope switches to it, so the
sidebar, Search Everywhere, the inbox and back/forward cross scopes on their own; the titlebar
select (`tb-workspace`, `Ctrl+Alt+W`) calls `switch_scope`. Batch closes and the tab menu act on
the shown scope. Background sessions keep running. The dump's `--- scope:` line and each tab's
`@scope` show it.

## Stack and why

| Piece | Choice |
|---|---|
| UI framework | `gpui-pre =0.3.11`: a crates.io snapshot of Zed's GPUI (zed@f816e1f), plus `gpui-pre-platform` for the native backend (Wayland/X11, wgpu renderer) |
| Components | `gpui-component =0.9.0` (Apache-2.0): code editor, diff view, theme and widgets |
| Editor | gpui-component's `EditorState`: rope buffer, tree-sitter highlighting (C, C++, Rust, TS/TSX, JS here), undo, search, folding, and LSP hooks (`DefinitionProvider`, `HoverProvider`, completion, code actions, semantic tokens, document colors, `show_document`) |
| Diff | gpui-component's `Diff`: virtualized unified/split patch view with app-supplied syntax colors |
| Terminal | `alacritty_terminal 0.26` (VT parsing, grid, selection) on `orbit_core::pty` (`portable-pty 0.9`), painted on a GPUI canvas (own code, ported from the PoC) |
| LSP | our own small JSON-RPC client (`src/lsp`), with types from `lsp-types =0.97` (the version gpui-component's traits use) |

**Why gpui-component and not crates.io `gpui 0.2.2` (the PoC's).** The editor is the gate, and
gpui-component already has an LSP-ready code editor and a diff view; writing those from scratch on
gpui 0.2.2 would be months. gpui-component 0.9 requires the `gpui-pre` snapshot rather than gpui
0.2.2, and both are on crates.io, so no Zed checkout or git dependency is needed. It built on this
machine (CachyOS, GNOME Wayland, Intel + NVIDIA, Vulkan) on the first try and needs no `libc` pin.
One thing was not obvious: `gpui-pre` ships without a platform, so `gpui-pre-platform` (with the
`wayland` and `x11` features) is a separate dependency.

**The cost: memory.** `gpui-pre` renders through wgpu, where gpui 0.2.2 used blade. Upstream, the
wgpu instance asks for the Vulkan *and* GL backends and enumerates every adapter. That maps both
vendors' Vulkan drivers, NVIDIA's EGL stack and Mesa's (`libgallium` + `libLLVM`), and opens
`/dev/nvidia0` even though the window renders on the Intel GPU. Since the packaging stage the app
asks for Vulkan only (GL when there is no Vulkan GPU), through a vendored, two-hunk patch of
`gpui-pre-wgpu`: see *GPU backend*. Anonymous (heap) memory is only ~37 MB; the rest is shared
driver libraries and the ~60 MB binary.

Licences: gpui-pre, gpui-component, alacritty_terminal: Apache-2.0; portable-pty: MIT. No code was
taken from Zed's GPL crates (`editor`, `terminal`, `terminal_view`).

## Measurements

i7-12650H, Intel iGPU + RTX 4060, GNOME Wayland, 1400×900 window. PSS + SwapPss summed over the
process tree (`scripts/memory.sh`'s method), max of 3 runs. The machine was under memory pressure
(13 GB in swap), and evicted file pages only lower a reading. "Restricted" runs with
`VK_DRIVER_FILES=/usr/share/vulkan/icd.d/intel_icd.json
__EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json` (Intel Vulkan and Mesa
EGL only), which a launcher can set.

| Scenario | Default | Restricted | PoC (gpui 0.2.2) | Tauri Orbit |
|---|---:|---:|---:|---:|
| Idle | 160 | 92 | 46 (24 Intel only) | 340–595 |
| Workspace tree, 3 levels (1,434 rows) | 168 | 99 | 49 | |
| Tree, 4 levels (15,710 rows) | 171 | 105 | 52 | |
| + 3 terminals running `top` (app + shells) | 179 | 112 | 76 | |
| Editor on `Game.cpp` with clangd attached (app only) | 156 | 88 | – | |
| clangd itself (same flags as the Tauri app) | 1,270–4,390 (30 s in, still indexing) | | | ~1.1 GB |

MB. clangd's figure depends on how far `--background-index` has got (1.3–4.4 GB in the first 30 s
while indexing aether-engine). It is the same in any editor, so it is kept out of the app columns.

The table above predates the Vulkan-only renderer; *Stage: packaging* has the current numbers.

Other numbers:

| Metric | Value |
|---|---|
| Start to first frame | 190–260 ms warm (180–190 ms in stage 1, before the Vulkan probe and later stages); ~9 s on the very first run after a build (driver pipeline cache) |
| Binary (release, stripped, thin LTO) | 61 MB (53 MB in stage 1); the tarball is 21 MB |
| clangd start → `initialize` done | ~110 ms; the editor attaches 150 ms after opening |
| Tree, background loads | 3 levels 44 ms, 4 levels 81 ms, 5 levels (37,347 rows) 5.6 s without blocking the UI |
| Editor open (`Game.cpp`) | < 1 ms to read; highlighting is incremental tree-sitter |

### Memory

Orbit was OOM-killed with clangd near 4 GB. The app itself stays at 60–150 MB; what Orbit starts is
the cost. PSS + SwapPss of each process, sampled every 10 s, `ORBIT_CONFIG_DIR` on a copy of the
config, i7-12650H (16 threads), aether-engine (1,845 unity translation units):

| Scenario | Before | After |
|---|---:|---:|
| clangd, empty index, first 120 s (peak, 2 runs) | 5,767 / 5,830 MB | 2,568 / 3,474 MB |
| Same repo open in two workspaces (warm index), after 2.5 min in one | 2 × clangd, 2,620 MB | 1 × clangd, 1,400 MB |
| clangd still alive after a normal quit while indexing | yes (one lived ~30 s; 2 of 2 in the two-workspace run) | none |
| clangd, no background index (for scale) | | 1,235 MB |

- **clangd flags** (`orbit_core::lsp::clangd_memory_flags`): `-j=<cores/4, 2–4>` and
  `--pch-storage=disk`, appended unless the command (Settings → Languages override included) sets
  them. Each background-index worker holds a whole translation unit and clangd starts one per core;
  with 4 it indexed 60–100 % as many files in the first 2 minutes (3,524–5,931 index shards vs
  5,884–6,463) at under half the memory. `-j=2` peaked at 1,687 MB. The background index stays on
  (navigation needs it); it lives on disk next to the compilation database and loads in seconds.
- **Servers follow the workspace shown**: `LspRegistry::stop_idle` counts only the tabs of the
  workspace on screen, so a repo shared by two workspaces (or two worktrees) holds one clangd, not
  two, once `IDLE_GRACE` (2 min) has passed. Showing a tab whose server was stopped starts it again
  (`EditorTab::wake_server`); a crashed server still shows "stopped · Restart".
- **Servers die with Orbit**: quitting kills them (asked to exit, clangd first finishes the files it
  is indexing), and on Linux they get `PR_SET_PDEATHSIG` so a crash or `SIGKILL` of Orbit takes
  them too.
- **Debugger**: checked, nothing to fix. Stop, session end, relaunch (an ended session of the same
  configuration is dropped), quit, `SIGTERM` and `SIGKILL` of Orbit all leave no gdb or debuggee
  (a forking test program: parent and child both gone within 2 s; gdb exits on its stdin's EOF and
  the inferior goes with it).
- **Capped already** (unchanged): terminal history 10,000 lines (alacritty's default; 4 terminals
  full of 180-column colour lines cost ~25–35 MB each), PTY replay 256 KB, kitty images 320 MB per
  terminal, build output 5,000 lines, debug console 3,000, language server stderr 400 lines, Ralph
  feed and events, files opened up to 8 MB.
- **Not Orbit's**: each restored agent session runs its CLI at start (Claude Code ~250 MB plus its
  MCP servers); gdb on `game` loads its debug info (`libGraphicsEngineVk.so` is 322 MB).

To reproduce: `native/scripts/measure.sh 30 --workspace <ws> --open <repo>/<file>.cpp --wait-lsp 30`
gives one reading; a server override in a scratch config with `--compile-commands-dir=<a copy of
compile_commands.json>` starts clangd on an empty index.

## Verified in stage 1

Every item was checked by a self-test run and its dump.

- **Go to definition, across files (the gate).** In workspace `add-items-skills`, `aether-engine`
  is a symlink to `~/Desktop/ex-machina/aether-engine`. Opening `src/game/Game.h` starts clangd in
  the *real* folder with
  `--compile-commands-dir=…/build/linux-gcc-relwithdebinfo` (found by the same
  `find_compile_commands` rules as the Tauri app). With the cursor on `Initialize` at 39:12:
  - `F12` opens `aether-engine/Game.cpp` as a new tab at **44:10**, `void Initialize()`. The path
    is the workspace path, because URIs are mapped back from the real root.
  - **Ctrl+click** gives the same result, through GPUI mouse events: a Ctrl-hover asks for the
    definition, then the click follows it.
- **Hover.** clangd's markdown for `Initialize` ("function `Initialize` → `void` · Initialize Game
  Handler · `// In namespace Game`").
- **Diagnostics.** `Game.cpp` gets clangd's two "Included header … is not used directly" warnings,
  shown as editor diagnostics and counted in the path bar.
- **Editing, dirty state, save.** Typing marks the tab dirty (`●` instead of `×`, and a preview tab
  stays open). `Ctrl+S` writes the file (checked with `git diff` in a scratch repo) and clears the
  flag. didOpen, didChange (full text) and didSave keep the server in sync.
- **Diff.** The editor's "Diff" button (`--diff`) opens `git diff HEAD` of the file in
  gpui-component's diff view: split mode, `+1 −0`, toggle to unified, tree-sitter colors.
- **Terminal.** A drag over `hello world` / `second line` selects `"hello world\nsecond"`.
  Finished selections go to the primary selection; `Ctrl+Shift+C` copies.
  With an app in SGR mouse mode (`\e[?1000h\e[?1006h`), a click arrives as `\e[<0;3;4M` /
  `\e[<0;3;4m`. Wheel and motion are reported too.
- **Tree.** Folders load on the background executor. Rows show `…` while loading, and loads for an
  old workspace are dropped.

Not verified visually: no screenshot was possible (see *Self-test mode*). The hover popover, the
diagnostic underlines and the diff's look were exercised only through state. GPUI has a headless
wgpu renderer (`gpui-pre-platform`, `test-support` feature: `current_headless_renderer`) that could
render frames to images for visual checks in a later stage.

## Verified in stage 4 (editor completeness)

Self-tests against aether-engine (read-only: nothing saved) and a scratch CMake repo in a scratch
workspace (`ORBIT_WORKSPACE_ROOT` and `ORBIT_CONFIG_DIR` pointed at a temp dir) for what writes.
`--keys` now also takes `@namespace::Action`, `wait` (which draws a frame: a hidden window gets no
frame callbacks, and gpui-component's overlays sync when drawn) and `type:text`; the dump shows the
status bar, breadcrumb, picker, completion menu, signature help and banner.

- **Completion.** Typing `PhysicsW` on an empty line of `Game::Initialize` lists `PhysicsWorld |
  Physics::PhysicsWorld | …`; Enter inserts `PhysicsWorld`. Items are ranked by match (prefix,
  substring, subsequence), then the server's `sortText`. The document is synced before each
  request: the editor asks for completions before it reports the keystroke as a change.
- **References** of `Initialize` (39:12 of `Game.h`, `Shift+F12`): `Game.h:39` and `Game.cpp:44`
  once clangd has both files; picking a row opens it. Implementation and type definition share the
  path (one result jumps, several list).
- **Outline** of `Game.h` (`Ctrl+Shift+O`): namespace `Game` with its functions and variables,
  indented, filtered by typing (`init` → `Initialize`, `UnInitialize`…).
- **Project symbols** (`Ctrl+T`, `addN`): `addNumbers  function · cpp/util.cpp:2`.
- **Quick fixes** (`Ctrl+.` on an unused include): "remove #include directive", "remove all unused
  includes"; Enter removes the line. Commands that answer with `workspace/applyEdit` (clangd's
  tweaks) are applied too.
- **Signature help**: typing `addNumbers(1, ` shows `addNumbers(int a, [int b]) -> int`.
- **Rename** (`F2` on `addNumbers` → `sumOf`): the open file in its buffer, `util.h` and `util.cpp`
  on disk (other open editors in their buffers); **format** (`Ctrl+Shift+I`) reindents with clangd;
  checked with `git diff` in the scratch repo after `Ctrl+S`.
- **Go to line** (`Ctrl+G`, `6:7`), **next problem** (`F8`, wraps, message in the status bar and in the hover popover).
- **Problems on hover**, as Monaco shows them: squiggles in the text, the message in the hover popover
  before the server's hover (`ProblemHover`). gpui-component's own problem popover, which sat over the
  line above and under the hover popover, is closed as it opens. Ctrl+click follows the definition the
  Ctrl-hover found in the capture phase (`on_ctrl_click`): the component's popovers took the press as
  a click outside and dropped it first, so a hovered symbol or one on a line with a problem (an unused
  `#include`) did not open. Includes need no `documentLink`: clangd answers `definition` there.
- **clangd banner**: the scratch repo without `compile_commands.json` shows it; "Generate with CMake"
  (or `@orbit_editor::GenerateCompileCommands`) runs `cmake -S . -B build -G Ninja
  -DCMAKE_EXPORT_COMPILE_COMMANDS=ON` (a preset when the repo has them), and on success the banner
  goes and clangd restarts for every editor using it.
- **Status bar**: `⨯ 0 ⚠ 2 | Unsaved | Ln 25, Col 3 | LF | Spaces: 4 | C++ | clangd · indexing:
  1/45` (indent detected from the file; the LSP chip shows `$/progress`, "stopped · Restart" when the
  server exits, and restarts on click).
- The stage-1 gate still passes (F12 on `Initialize` opens `Game.cpp` at 44:10) once clangd has
  indexed `Game.cpp`; asked in the first seconds it answers with the declaration itself.

gpui-component limits met on the way:

- No snippet engine: the client asks for plain completions (`snippetSupport: false`);
  `completionItem/resolve` is never called by the component (clangd sends docs inline anyway), and
  additional text edits are dropped (clangd runs with `--header-insertion=never`).
- No signature help UI: ours is a popup anchored above the caret.
- Its code action menu's Enter also inserted a newline into the text, so `Ctrl+.` opens our own
  list instead (the component's provider hook stays installed).
- No semantic tokens yet: the component wants range requests, which clangd doesn't serve.
- Not done: the "hide this diagnostic" quick fix and the diagnostics filter from config, Markdown
  preview, the Languages settings section. (Folder crumbs reveal in the tree since the files stage.)

## Gate verdict

**Pass.** gpui-component's editor plus a ~400-line LSP client gives definition (F12, Ctrl+click,
across files, through the symlink mapping), hover and diagnostics against clangd on aether-engine.
The diff view is usable as a base for review: it parses patches, has split/unified modes,
virtualization, selection, gutter markers, decorations, conflict resolution and a syntax hook.

Still missing for the full review UI (the component has hooks for some of these): inline comment
threads anchored to lines (`DiffDecoration` / gutter markers are the hooks), editing in the diff,
and a file list for multi-file reviews (the state already takes many files).

Caveats found:

- Only clangd is installed here, so rust-analyzer and typescript-language-server are wired the same
  way but untested.
- Positions: we ask servers for UTF-32 (clangd agrees). A server that only speaks UTF-16 would be
  off by one column per astral-plane character on that line.
- Hover in the self-test calls the provider directly. The popover is the component's own and was
  not seen.

## Code map

| File | What |
|---|---|
| `src/main.rs` | app start, window (client-side decorations), each stage's `init`, state restore, LSP shutdown and state save on quit |
| `src/app.rs` | root view state: workspaces, tabs and their logic (preview, batch closes, unsaved dialog, tab menu), back/forward, pane sizes, state snapshot/restore, the app's commands |
| `src/shell.rs` | rendering: titlebar, tab strip, main area and bottom panel, the dock (Files / Git), the usage bar, resizers, inbox and New Session popovers, overlays |
| `src/sidebar.rs` | the left sidebar and the status indicator |
| `src/orbit_icons.rs` | the icons of `Icons.tsx` (generated), drawn with `icons::orbit_icon` |
| `src/commands.rs` | command registry and keymap |
| `src/nav.rs` | back/forward history (`src/lib/navHistory.ts`) |
| `src/state.rs` | saved state (`<config dir>/native-state.json`): the active scope, each scope's tabs and last tab, cursors, pane sizes; migrates the old global tab list |
| `src/scope.rs` | tab scopes: a workspace or the global scope; the strip shows the active scope's tabs |
| `src/overlay.rs`, `src/toast.rs` | context menus and dialogs, toasts |
| `src/palette.rs` | the search overlay: Search Everywhere (Find Action is its Actions tab) and Find in Files, rows in a virtual list |
| `src/search/` | their commands and keys, symbol and text sources, Find's hit ranges (`mod.rs`); fuzzy ranking (`fuzzy.rs`, `src/lib/fuzzy.ts`) |
| `src/icons.rs` | asset source: gpui-kit-assets' Lucide icons plus file-type glyphs (`FileIcons.tsx`) and tab icons (`Icons.tsx`) |
| `src/probe.rs`, `src/steps.rs` | element bounds and `--do` steps for the self-test |
| `src/editor.rs` | editor tab: `EditorState`, save, dirty, actions and keys (`editor_actions()`), pickers, problems, format, rename, signature help, breadcrumb, status bar, clangd banner |
| `src/editor/provider.rs` | the LSP document (sync) and gpui-component providers: definition, hover, completion, code actions; WorkspaceEdit and location parsing |
| `src/editor/picker.rs` | the quick-pick overlay: go to line, outline, project symbols, references, rename, quick fixes |
| `src/lsp/` | `mod.rs` file → language and the server registry · `server.rs` JSON-RPC client and URI mapping over `orbit_core::lsp` (which picks, starts and feeds the process) · `paths.rs` URIs and root rebase |
| `src/diff_view.rs` | diff tab over `git diff HEAD` (untracked files too), F7 navigation, and REVIEW.md notes inline in a workspace repo |
| `src/review/` | the review tabs (`mod.rs`: tab, commands, sidebar entries, dump) · `changes.rs` changed files and notes · `prs.rs` PRs, status, checks, logs, creation · `send.rs` notes to a PR review · `notes.rs` REVIEW.md and note anchoring · `ui.rs` small widgets |
| `src/scrollbar.rs` | the overlay scrollbar of the terminal and the log views: gpui-component's `Scrollbar` over their own `ScrollbarHandle`, styled from theme tokens, with track clicks that page |
| `src/terminal/` | terminal view over `orbit_core::pty`: VT parse, status tracking, scrollback replay and the scrollbar's handle (`mod.rs`), grid layout and paint (`grid.rs`), keys and mouse reports (`input.rs`), kitty graphics (`graphics.rs`, `diacritics.rs`), GNOME shortcut inhibition (`inhibit.rs`) |
| `src/sessions/` | sessions (`mod.rs`: keys, codenames, save/restore, inbox, recent, resume, actions), agent status heuristics and hooks (`status.rs`) |
| `src/notifications.rs` | desktop notifications: suppression, coalescing, delivery, clicks |
| `src/file_tree.rs` | virtualized tree with background folder loads, reveal, refresh after disk changes, name prompt and file operations (`orbit_core::files`) |
| `src/file_ops.rs` | the tree's ties to the app: context menu, the workspace watcher (`orbit_core::watch`; tree refresh, editor reload), following the active file, breadcrumb reveal |
| `src/workspace.rs` | workspace list from `orbit_core::workspace` |
| `src/run/` | Build/Run: the store and commands (`mod.rs`: configurations, build, run terminal, problems as diagnostics), titlebar widget (`widget.rs`), bottom panel (`panel.rs`), compiler message parser (`problems.rs`), saved selection and breakpoints (`saved.rs`), self-test steps (`script.rs`) |
| `src/debug/` | the DAP session (`mod.rs`: launch sequence, stops, frames, variables, console, breakpoints), the DAP client over `orbit_core::dap` (`client.rs`), editor breakpoints and paused line (`gutter.rs`), the Debug tab (`view.rs`) |
| `src/workspace_ui/` | page tabs (`mod.rs`: `PageTab`, its modal, commands, dump) · `dashboard.rs` · `workspace_page.rs` (header tools, delivery flow, repos, PRs) · `plan.rs` (Plan · progress, Plan modal) · `race.rs` · `repo_page.rs` (a repo's base clone) · `forms.rs` (new workspace, add repositories) · `kit.rs` (buttons, badges, checkbox, modal shell) · `icons.rs` (Icons.tsx) |
| `src/git/` | the git flows shown over a page: `commit.rs`, `push.rs`, `rebase.rs`, `merge.rs`, the branch drift banner (`drift.rs`); shared modal pieces in `mod.rs` |
| `src/pages/` | tool tabs (`TabKind::Tool`; `mod.rs`: `PageTab`, `PageView`, `Host`, commands, sidebar entries, dump) · `settings.rs` (sections, AI, Languages, Appearance, Health, Updates) · `repos.rs` (Repositories, Folders, Groups) · `integrations.rs` · `ralph.rs` · `usage.rs` · `updates.rs` (update check) · `crash.rs` (panic hook) · `ui.rs` |
| `src/script.rs` | self-test mode and dumps |
| `src/motion.rs` | App.css's motion: durations and easings (`cubic-bezier`), shimmering skeletons, entry animations (page, card, modal, menu, toast), pulses and spinners, and `Tween` (a value or `:hover` transition) |
| `src/theme.rs` | the seven themes of `src/lib/theme.ts` as colour tokens (`c(theme::PANEL)` resolves against the active theme), the gpui-component theme built from them, and the shell metrics (`src/App.css`) |
| `vendor/gpui-pre-wgpu`, `vendor/PATCHES.md` | the wgpu renderer with the Vulkan-only patch, and how to re-apply it |
| `packaging/linux/`, `scripts/package-linux.sh` | `.desktop` entry, `install.sh`, and the tarball / AppImage build |

## Motion

`src/motion.rs` ports every `@keyframes`, `animation` and the noticeable `transition`s of App.css
with their durations and easings (`motion::bezier` is CSS's `cubic-bezier`). Repeating
animations run only while their element is on screen (a skeleton, a spinner, a waiting session's
pulse); one-shots and tweens stop requesting frames once settled, so an idle window draws nothing.

| App.css | Where | Native |
|---|---|---|
| `skeleton-shimmer` 1.3s ease-in-out | `Skeleton`, `SkeletonTable`, `SkeletonCards` | `motion::skeleton` and friends: the highlight band is cut into gradient segments so rounded ends clip (GPUI gradients have two stops); the 10° tilt is dropped |
| `page-in` 0.18s, `card-in` 0.2s (+ stagger) | `.page`, `.dash-card`, `.cr-row`, `.banner` | `page_in`, `card_in`: fade and rise |
| `fade-in` 0.14s + `modal-in` 0.16s | modal overlay and card | `overlay_in` + `modal_in`, without the 0.97 scale (GPUI can't scale a div subtree) |
| `modal-in` 0.1 / 0.14s | context menu, New Session menu, workspace switcher, search | `drop_in`, `popover_in` |
| `toast-in` 180ms | toasts | `rise_in` with its curve (React has no exit animation) |
| `width 0.22s` | sidebar / dock hide and show | `Tween` on a clipping wrapper; drags stay instant |
| `spin`, `status-pulse` (opacity and scale), `rv-pulse`, `rv-blink`, `panel-pulse` | status indicators, Ralph dots and segments, bottom panel | `status_pulse`, `rv_pulse`, `blink`, spinners at 0.7 / 0.8s |
| `width 0.3s` / `0.25s` | plan progress, PR viewed bar | `motion::fill` |
| `transform`, `border`, `box-shadow` on hover | `.dash-card`, `.nav-chevron`, disclosure chevrons | `hover_tween` / `tween` |

Short background and colour hovers (0.08–0.15s on rows and buttons) stay GPUI's instant `.hover()`;
tooltips (`tooltip-in` 80ms) are gpui-component's and appear at once. React has no
`prefers-reduced-motion` rule; GPUI's `App::reduce_motion` still settles every animation when set.

## Sharing the backend: `orbit-core`

`crates/orbit-core` holds Orbit's backend logic with no UI dependency; the app calls it directly.
Until the Tauri app was removed, `src-tauri` held thin `#[tauri::command]` wrappers over the same
functions.

**Layout.** The repository root is a Cargo workspace with two members, `crates/orbit-core` and
`native`, one `Cargo.lock` (native's, so GPUI's exact pins never moved) and one `target/`. The
release and dev profiles and the `[patch.crates-io]` for `native/vendor/gpui-pre-wgpu` live in the
root `Cargo.toml`, since Cargo only reads them there. (Before the Tauri app was removed, the core
crate was a member of `src-tauri`'s workspace and `native/` was a workspace of its own, so the core
compiled once per target dir.)

**Events.** Long-running work reports through `orbit_core::events`:

```rust
pub trait EventSink: Send + Sync + 'static { fn emit(&self, event: &str, payload: serde_json::Value); }
#[derive(Clone)] pub struct Events(Arc<dyn EventSink>);   // events.emit("fs-changed", change)
```

Any `Fn(&str, Value)` closure is a sink; the app passes closures that send into GPUI channels. Event names and payload shapes are unchanged (`fs-changed`, `build-output`,
`run-output`, `agent-feed`, `agent-event`, `ralph-event`, `ralph-prd-progress`). Process managers
(`lsp`, `dap`) don't emit: `start` takes `on_message(id, raw)` and `on_exit(id, …)` callbacks.

**What moved** (with their tests, 124 Rust tests in total, as before plus one for `events`):
`config`, `proc`, `git`, `github`, `links`, `workspace`, `health`, `integrations`, `usage`, `repo`,
`review`, `search`, `notes`, `files`, `lsp`, `dap`, `watch`, `build`, `run`,
`agent_hooks`, `agent/*` (plan, live feed, runner, stream parsing) and `ralph/*`. Command bodies that
held logic became core functions (`notes::add`, `lsp::cpp_setup`, `ralph::start`, `repo::briefs`,
`files::*`…); the wrappers only call them.

**What stayed in `src-tauri`** until its removal: one-line `#[tauri::command]` wrappers over core,
the Tauri builder and plugins, and two webview-only pieces whose native counterparts live in
`native/`: `term_image.rs` (kitty graphics files, now `src/terminal/graphics.rs`) and the
`--orbit-statusline` entry (now `src/main.rs`). Core code that only the webview used went with it:
the PTY's pause/resume flow control (`pty::set_paused`), `clipboard::text`,
`files::read_file`/`write_file` and the render crash log.

**The native app now uses** `orbit_core::workspace::list` for the sidebar and `orbit_core::lsp::start`
/ `send` / `stop` / `log` for language servers, so server choice (config override, disabled
languages, rust-analyzer's rustup proxy check), clangd's `--compile-commands-dir` lookup, the
real-root working directory of symlinked repos and `proc::cmd`'s environment are the Tauri app's.
Its own `paths::real_path`, `find_compile_commands` and server table are gone. It also calls
`proc::refresh_path` at start (a launcher's bare PATH). Re-checked with the self-tests: F12 and
Ctrl+click on `Initialize` (39:12 of `Game.h`) open `Game.cpp` at 44:10, hover returns clangd's
markdown, the tree loads 3 levels (1,436 rows) in the background, terminals spawn.

## Stage 3: sessions and the terminal

**The PTY is in core** (`crates/orbit-core/src/pty.rs`), on `portable-pty 0.9` for both apps. In
`src-tauri/Cargo.lock` only portable-pty's own subtree moved (0.8.1 → 0.9.0, `nix` 0.25 → 0.28,
`serial` → `serial2`); no other Tauri dependency changed.

```rust
pub fn reserve_id() -> u32;                                   // id first, so the handler can know it
pub fn spawn(id: u32, spec: Spawn, on_output: impl FnMut(Output) + Send + 'static) -> Result<(), String>;
pub enum Output { Data(Vec<u8>), Exit }                       // bursts (8 ms / 256 KB), then Exit once
pub fn write(id, &[u8]) / resize(id, Size) / kill(id);
pub fn session_dir(workspace, repo, cwd) -> Result<PathBuf>;  // cwd > repo folder > scope folder
pub fn scrollback(key) -> Vec<u8>; pub fn forget(key);       // saved tail per tab key
pub fn claude_session_exists(workspace, id) -> bool; pub fn opencode_session_id(workspace, repo, since_ms);
// Spawn { cwd, cmd (None: $SHELL), args, env, size, key, scrollback: bool, program_version }
```

`spawn` keeps everything the Tauri command did: the child environment (outer-terminal variables
dropped, `TERM`, `TERM_PROGRAM=Orbit`, claude session variables removed, AppImage host env), claude's
hooks `--settings` and `--remote-control`, spawning at the real size, 8 ms output bursts, the
256 KB scrollback tail flushed every 2 s, and pause/resume (`set_paused`) for the webview's flow
control (removed with the Tauri app). One change: the queue between the PTY reader and the burst thread is bounded (64 reads), so
a consumer slower than the program holds the program back instead of buffering without limit.

`src-tauri/src/pty.rs` is now a ~100-line adapter: the same commands (`pty_spawn`, `pty_write`,
`pty_resize`, `pty_flow`, `pty_kill`, `pty_scrollback`, `pty_forget`, `claude_session_exists`,
`opencode_session_id`) with the same arguments, the webview `ipc::Channel` (an empty message once
the program ended) and `pty-error` events for a failed start, as before.

**Native sessions.** Every terminal tab is a session, as in the React app: a key
(`tm:<ms>-<rand>`), a codename, a scope (the selected workspace, else `dir:~`) and what it runs.

- New: the sidebar's *Sessions* block (`+ shell`, `+ claude`, `+ opencode`, `+ omp`), `Ctrl+Shift+T`
  (a shell), or the actions. Claude starts with `--session-id <uuid>` so it can be resumed.
- Status: the spinner-verb heuristics of `agentStatus.ts` (thinking/running/editing/busy/idle/
  exited) plus Claude Code's hooks through `orbit_core::agent_hooks` with an `Events` sink into a
  GPUI channel (waiting for permission, working, done). Shown in the tab title and the sidebar dot.
  Agents without hooks get "done" after 10 s of activity ending in silence.
- Inbox: "finished" and "needs your attention" items, unread unless the session's tab is active in
  a focused window; seeing the tab settles them.
- Desktop notifications (`src/notifications.rs`) for the same items and a Ralph run ending, as the
  React app's `notifyOs`: none while the window is focused on that item's tab; Settings →
  Notifications turns them off (saved as `notifications` in the state file). Items within 0.8 s go
  out as one ("2 updates in Orbit"), and a newer one for the same item replaces the old. A click
  raises the window on the item's tab. Linux: `notify-rust` over `org.freedesktop.Notifications`
  (app name Orbit, the app icon, `desktop-entry` `orbit-native`, the `default` action); macOS and
  Windows: GPUI's `show_system_notification` (`UNUserNotificationCenter`, needs an app bundle;
  toasts under the AUMID `com.nsx001220.orbit.native`). Self-tests record them in the dump
  (`--- notifications`) without showing them unless `ORBIT_SELFTEST_NOTIFY=1`; the step
  `notify-click` clicks the newest through the real click handler.
- Closing an agent tab ends it: claude (its `--session-id`) and opencode (looked up with
  `opencode session list`) go to *Recent* for the scope; clicking one (or `ResumeLastSession`)
  reopens it with `--resume <id>` / `--session <id>`. Tabs don't minimize as in React (that needs a
  hidden-tab notion in the shell).
- Restart: open sessions and Recent are saved to `<config>/native-sessions.json` (the React app
  keeps its own in localStorage). On start, claude sessions come back with `--resume` (or
  `--session-id` when Claude has no transcript yet); the others replay their saved output with the
  screen clears turned into scrollback, under a "restored after restart" line, then start fresh.
- Flow control: the output thread parses into the terminal in 16 KB slices under the grid lock, and
  since the core's read queue is bounded, a flooding program runs at the parser's pace. The UI
  thread only learns "something changed" (one pending wake-up) and repaints once per frame.
- Actions for the command registry and keymap (`sessions::…`): `NewAgentSession` (Settings → AI
  agent), `NewClaudeSession`, `NewOpencodeSession`, `NewOmpSession`, `NewCodexSession`, `NewShellSession`,
  `ResumeLastSession`, `NextSessionNeedingInput`, `MarkInboxRead`, `ClearInbox`. They are global
  handlers, so they work from any focus; none is bound to a key yet.
- Rename (`src/sessions/rename.rs`, App.tsx `renameTab`): *Rename Session* in the tab menu, a
  double click on a session tab, or *Rename session* in the sidebar row's menu edits the name in
  place (`.tab-rename`). Enter or leaving the field saves, Esc cancels, an empty name restores the
  codename; a name another session of the scope has is refused with a toast. The name replaces
  `sessionName` (tab, sidebar, inbox, notifications) and the codename is kept as `codename`, both
  saved in `native-sessions.json` and carried into Recent and resume; files without the field
  read as unnamed. Probe: `session-rename` (the field).

Verified by self-test runs with `ORBIT_CONFIG_DIR` in a scratch folder, `SHELL=/bin/bash` and the
stub agent on `PATH` (no real agent was started):

- Hooks: the stub's `UserPromptSubmit` → `Notification(permission_prompt)` turned the session
  *waiting* 0.4 s after start, with an inbox item "… needs your attention · Home · Claude needs
  your permission to use Bash" (unread while another tab was active).
- `NextSessionNeedingInput` from the shell tab activated the waiting claude tab and settled its
  item; typing `y` reached the stub, whose `Stop` hook added a "finished" item.
- Closing the claude tab put its session id in Recent; `ResumeLastSession` reopened it and the
  stub's argv was `--settings …/agent-settings/<key>.json --resume <the same id>`.
- Restart: a second run on the same config dir restored both tabs: the shell replayed
  `echo RESTORE-$((40+2))` / `RESTORE-42` above "── restored after restart ──" and a new prompt;
  claude came back with `--session-id <id>` (no transcript, as expected for the stub).
- Flooding: `yes | head -n 2000000` finished in 0.66 s with the UI thread's timers at most 1 ms
  late (339 frames, 0.5 ms average layout+paint, 8 ms max); `Ctrl+C` after 3 s of an endless `yes`
  gave the prompt back within 50 ms.
- `pnpm run check` passes with the adapter (Tauri app unchanged for the frontend); core has two new
  PTY tests (round trip with exit; pause stops reading until resumed).

### Kitty graphics

Programs draw pictures with the kitty graphics protocol, as in the Tauri app (`src/lib/kittyGraphics.ts`).
`terminal/graphics.rs` cuts `ESC _ G … ESC \` out of the PTY output on the output thread (a streaming
state machine: sequences may be split across reads), before alacritty parses it, and answers on the PTY.
It supports what the React port does: base64 `t=d` in `m=1` chunks, files `t=f` / `t=t` (the same path
rules as `term_image.rs`; `t=t` deletes only `tty-graphics-protocol` temp files), `f=100` PNG,
`f=24`/`f=32` raw with `s`/`v`, `o=z`, actions `T`, `t`, `p`, `q`, and `d` with `d=a|A|i|I`; replies
honour `q`. Not supported, as in React: shared memory `t=s`, source rects `x/y/w/h`, other deletes,
animation.

Pictures show over Unicode placeholder cells (U+10EEEE with row/column diacritics, the image id in
the foreground colour), which is how Claude Code draws them. Direct placements (`a=T`/`a=p` without
`U=1`, e.g. icat) go further than the React port: they are written into the grid at the cursor as
placeholder cells of an alias id, `c`/`r` cells or the picture's size, with the cursor moved past the
picture unless `C=1`. So a picture scrolls with its lines, goes into the scrollback, and disappears
with them (clear, scrollback trimmed). Text written over it later replaces it (kitty keeps the image;
`z` has no effect). Pictures fit their cell box, centred, painted over cell backgrounds.

Decoding happens on the output thread; the store holds BGRA `RenderImage`s by id (larger than
4096 px scaled down), capped at 320 MB per terminal as in React, oldest dropped first. Above 64 MB,
direct placements whose cells left the grid are collected with their anonymous pictures. Freed
pictures leave the GPU atlas on the next paint, all of them when the terminal closes. The dump has a
`kitty graphics:` line.

Verified with a script printing a chunked PNG (`a=T,m=1`), a PNG file (`t=f`, `c=6,r=3`), raw RGB
(`a=t` then `a=p`) and an `a=q` query (reply `ESC _Gi=31;OK ESC \`), and a Claude-style virtual
placement with placeholders: captures show them in place, scrolled half off the top, and gone after
`clear`. `yes | head -n 2000000` took 0.64 s (UI timers at most 9 ms late); 20 M lines took 6.4 s
(12 ms); `cat` of a 23 MB file 1.3 s (5 ms).

### Terminal keys over GNOME shortcuts

Under Toshy (macOS-style keys) the physical Ctrl key arrives in GUI apps as Super, and the
terminal maps Super+letter back to Ctrl+letter. GNOME Shell takes some of those first: Super+V
and Super+M (notification list), Super+A (app grid), Super+S (quick settings), Super+N, Super+H,
Super+D, Super+L (lock), Super+O, Super+P, Super+1…9. So Ctrl+V and Ctrl+A never reached Claude Code.

`src/terminal/inhibit.rs` holds a `zwp_keyboard_shortcuts_inhibitor_v1` while a terminal has
focus, so mutter passes those keys to Orbit. It is created on GPUI's own Wayland connection: the
window's raw handle gives the `wl_display` and `wl_surface`, `wayland-backend`'s
`Backend::from_foreign_display` wraps that display with a separate event queue, and GPUI's loop
reads the socket while Orbit drains its queue. No GPUI patch is needed (a second connection could
not name GPUI's surface).

- Held while a terminal's focus handle has focus; released for other tabs and while Alt is down
  (Alt+Tab is a regular, inhibitable binding), once GNOME has granted it. An Alt+Tab that arrives
  together with Alt (Toshy's Cmd+Tab) is swallowed; the next Tab reaches GNOME. It is not
  released when the window loses focus: the compositor applies it only to the focused surface,
  and GNOME's prompt takes focus, so releasing then would dismiss the prompt.
- What mutter still handles with an inhibitor active: `restore-shortcuts` (Super+Escape, which
  is Ctrl+Escape under Toshy; it lifts the inhibitor until the window is focused again),
  VT switching, and the locate-pointer and ISO-next-group keys. Everything else, the Super key
  alone and Alt+Tab included, goes to the app.
- GNOME Shell asks once ("Allow inhibiting shortcuts") and stores the answer in the permission
  store (`gnome` / `shortcuts-inhibitor`, keyed by `orbit.desktop`, found through
  `StartupWMClass=Orbit`). GNOME Settings → Apps → Orbit changes it. Without a matching desktop
  file GNOME asks every time. A one-time toast explains the prompt (`shortcuts_explained` in the
  state file).
- Settings → Keyboard turns it off (`terminal_shortcuts`); the default is on in GNOME Wayland
  sessions (`XDG_SESSION_TYPE=wayland`, `XDG_CURRENT_DESKTOP` containing GNOME).
- X11: there is no inhibit protocol; mutter's passive key grabs can only be beaten by an active
  keyboard grab, which would also take Alt+Tab and every other key. Not done: on X11 the
  feature is off, and the dump says "not a Wayland session".

Alternatives weighed: Toshy has no drop-in config (one `toshy_config.py` with editable slices),
so an integration would mean editing the user's file; the window title marker `Orbit · terminal`
stays for users who add it themselves. A "fix shortcuts" button that rewrites
`org.gnome.shell.keybindings` / `org.gnome.desktop.wm.keybindings` would change them for every
app and needs an undo; the inhibitor is scoped to terminal focus and GNOME's own consent.

Verified: the dump's `--- shortcuts inhibit:` line. Against a private headless mutter
(`dbus-run-session`, `mutter --headless --no-x11 --wayland-display=… --virtual-monitor`, whose
default prompt allows): `inhibit_shortcuts` sent, the compositor answered `active`; `mods:alt`
released it, `mods:` made a new one (active again); opening Settings released it, going back
made a new one (active); a clean exit. In the real GNOME 51 session the global is advertised and
the request reaches GNOME Shell, which prompted once; with the stored answer `DENIED` later runs
get no prompt and no `active` event.

### Text input and copy

Typed text reaches the terminal the way it reaches an editor: through GPUI's input handler
(`EntityInputHandler`, as Zed's terminal does), so dead keys and input methods compose. Before,
the terminal had no input handler: GPUI then turns `text-input-v3` off and drops any multi-byte
commit an input method still sends, and its own xkb compose fallback reads only `LC_CTYPE` (unset
in a GNOME session that sets `LANG`), so it uses the `C` table (`´` + `c` gives `ć`, not `ç`). Now
the input method composes (IBus on GNOME, as for Ghostty) and its commit is written to the PTY as
UTF-8. `key_to_bytes` keeps the keys that are not text (arrows, Ctrl and Alt combinations). An
uncommitted accent is drawn underlined at the cursor.

Copy: `Ctrl+Shift+C`, and `Ctrl+C` on Linux and Windows while something is selected (Cmd+C under Toshy, whose GUI keymap
Orbit gets); it drops the selection, so the next `Ctrl+C` interrupts. A finished drag also goes to
the primary selection. Programs that redraw over a selection (Claude Code's live region) erase it,
but its text stays copyable until the next key or click. With mouse reporting on, Shift+drag
selects, and keeps selecting if Shift is let go. OSC 52 writes (`\e]52;c;<base64>`, how Claude Code
copies) go to the clipboard (`p`/`s`: the primary selection).

Verified: unit tests in `terminal/input.rs`; self-tests typing `café ação ç` and `mark:´`,
`commit:é`, `mark:~`, `commit:ã` into bash (grid shows `XéãY`), OSC 52 stores recorded in the dump,
a drag under SGR mouse mode reported to the program and a Shift+drag selecting, `Ctrl+Shift+C` after
the program erased the selected line, `Ctrl+C` copying then interrupting. Not verified with real
keys: dead keys through IBus need a person at the keyboard (`wtype`/`ydotool` are not installed).

## Files and search stage

**How it hangs together.** The palette overlay (`src/palette.rs`) is now the search modal, with
two modes: Search Everywhere and Find in Files; `OrbitApp::palette` still gates app shortcuts, and
those now propagate while an overlay is open, so the overlay's own keys (Tab, `Alt+C`, double
Shift to close) get them. `src/file_ops.rs` attaches to the root view with `cx.observe_new`: it
handles the tree's `TreeRequest`s (context menu, toasts), moves the `orbit_core::watch` watcher
when the workspace changes (started off the UI thread: Linux walks every folder), and observes the
app to make the tree follow the active editor. File operations call `orbit_core::files`
(`create_node`, `rename_node`, `delete_node`) with the tree path split into workspace, repo and
repo-relative path; names are typed in a prompt above the tree. "Open in Terminal" starts a shell
session in that folder (`SessionMeta::cwd`, saved with the session).

**Verified** by self-tests: Search Everywhere and Find in Files on `add-items-skills`
(read-only), file operations and watching in a scratch workspace with two git repos
(`ORBIT_WORKSPACE_ROOT`, `ORBIT_CONFIG_DIR`, and `XDG_DATA_HOME` so the Trash is a scratch one):

- Double Shift (`--do "shift:2"`, real modifier events) opens All: 8 files, then `Game.cpp` ranks
  `aether-engine/src/game/Game.cpp` first; Tab → Files (60 rows), Shift+Tab twice → Text; double
  Shift again closes it. `Ctrl+Shift+A` opens Actions (`toggle` → the three Toggle commands).
- Symbols: with clangd on `Game.cpp`, `Initialize` lists 100 hits (`method Initialize
  GPUProfiler.cpp:40`…); Enter opens `GPUProfiler.cpp` at 40:23. Before clangd has indexed, the
  server answers `[]` (the editor's `Ctrl+T` shows nothing either).
- Text: `GameLoop` lists 16 matches (git grep over the four repos takes 10–15 s on this
  workspace, as in the Tauri app); Enter opens `Application.cpp` at 352 with `GameLoop` selected,
  and the tree follows to that file.
- Find in Files: `GameLoop::` → "2 matches in 1 file" under a `GameLoop.cpp` header; `Alt+C`,
  `Alt+W`, the `aether-engine` chip and a `*.h` mask (Tab to it) are applied. In the scratch
  workspace `println` → 2 matches in 2 files; Enter opens `api/src/main.rs` with `println` selected.
- Tree: opening `api/src/main.rs` expands `src` and selects it; the breadcrumb's `src` crumb
  selects the folder and focuses the tree. The context menu of `src` lists New File…, New Folder…,
  Rename…, Copy Path, Copy Relative Path, Reveal in File Manager, Open in Terminal, Delete. New
  File `new.rs` creates, selects and opens it; Rename → `renamed.rs`; Copy Relative Path gives
  `src/main.rs`; Delete moves `renamed.rs` to the (scratch) Trash with a toast; Open in Terminal
  starts a shell in `api/src`. `F2` opens the rename prompt, Escape cancels it; `Delete` trashes.
- Watching: a script changed files while the app ran. Editing `main.rs` on disk reloaded its
  unmodified editor ("changed on disk" in the buffer); a dirty editor of the same kind was left
  alone. New `added.rs` and `newdir/` appeared in the open `src` folder; `build/` and `.cache/`
  writes were dropped; removing `src/deep` removed its rows; a commit (git event) refreshed every
  open folder.
- Unit tests: the fuzzy ranking (the Tauri app's cases), Find's hit ranges and line display,
  match positions in characters, the tree's refresh merge (expanded subtrees and the selection
  kept) and path location, the noise filter.

## Stage: review and pull requests

Two review tabs per workspace, opened from the sidebar's *REVIEW* entries or the palette (*Review
Changes*, *Pull Requests and Checks*), plus review notes in every diff tab of a workspace repo.

- **Changes** (`src/review/changes.rs`): `orbit_core::git::changes` for each repo (the dock Git
  tab's list), re-read every 3 s in the background; a click opens the file's diff tab. On the right,
  the workspace's REVIEW.md notes: resolve, delete, jump (to the diff while the file has changes,
  else to the file), show/clear resolved, *Fix N notes with agent* (the prompt of `notesPrompt`, sent
  to an agent session of the workspace or a new one) and *Send to PR…*.
- **Diff tab notes** (`src/diff_view.rs`), on gpui-component's `Diff` hooks: the `+` in the gutter
  marker lane (`src/diff_select.rs`, see *Line selection* below) opens a composer, `annotations` +
  `render_annotation` put each note's card under its line, `decorations` tint multi-line notes.
  Cards have Resolve/Reopen, Reply, Edit and Delete; the composer is an `InputState` (Enter saves,
  Escape cancels). Notes are written with `orbit_core::notes`, so both apps read and write the same
  REVIEW.md, and an agent ticking a box shows up within 2 s. Notes go on the new side only, as in the
  Tauri app. The patch carries the whole file (`--unified=1000000`) and the view folds unchanged
  lines, so a note can sit on any line.
- **Pull requests** (`src/review/prs.rs`): `orbit_core::prs::{list, status, checks}` side by side in
  the background; failed Actions checks get *Logs* (`check_logs`, shown in the page) and *Re-run*;
  repos with no open PR get a create form (include, title, description, *Draft with AI* through
  `agent::pr_draft`) and *Create pull requests* (`prs::create_all`, which saves the refs).
- **Send to PR** (`src/review/send.rs`): the Tauri modal's checks (file in the PR, code pushed, inside
  a hunk of the PR's diff) and one `COMMENT` review per PR, after a dialog listing what can't go and
  why; *Post and remove notes* drops the posted ones from REVIEW.md.
- **PR review threads** (`src/review/pr_review.rs`, `ReviewThreads.tsx`): GitHub's `reviewThreads`
  (`orbit_core::review::review_data`, parsed by `parse_review_data`) show under their lines, or in a
  list above the diff when outdated and unmapped, on removed lines in the unified view (*Show them
  inline in split view*), or past the end of their side. Cards: author initial, time, Markdown
  body, Outdated / Resolved / Pending pills, replies; resolved threads start collapsed. Reply,
  Resolve / Unresolve, edit and delete your own comments (Delete asks Delete / Keep). The `+` lane
  or a drag opens a comment on a line or range: *Start a review* keeps it as a pending draft
  (editable, saved in `<config>/pr-review.json`), *Post to GitHub now* posts it alone; *Review*
  submits Comment / Approve / Request changes with the drafts. Ctrl+Enter is the primary action,
  Escape cancels. *Address with agent* (when a workspace has the PR's branch) runs
  `agent::address_review` on the open threads plus the reviewers' change requests
  (`review::change_request_notes`); each thread then shows the agent's reply to post, post and
  resolve, edit or dismiss, and a banner says the changes wait uncommitted in the worktree. Self-test
  step `pr-review:<owner>/<repo>#<n>` opens a PR, `shot:<name>` keeps the current `ORBIT_CAPTURE`
  frame; probes `pr-file:<i>`, `pr-diff`, `pr-thread|pr-reply|pr-resolve:<thread id>`,
  `pr-edit|pr-del|pr-del-yes|pr-del-no:<comment id>`, `pr-draft-edit|pr-draft-del:<id>`,
  `pr-composer(-add|-now|-reply|-save|-cancel)`, `pr-review-btn`, `pr-submit-go`, `pr-address`,
  `pr-offdiff-split`. Verified with a stub `gh` serving PR #26's recorded files and contents plus
  `crates/orbit-core/tests/fixtures/review_threads.json`, which recorded every write: reply,
  edit (PATCH), delete, resolve, a range draft submitted in a review. The agent run itself was not
  run end to end.

**Core move.** `ws_create_pr(s)`, `ws_prs(_flat)`, `ws_owner_repo`, `ws_pr_status`, `ws_checks`,
`pr_group_checks`, `check_rerun` and `check_logs` held their logic inline in
`src-tauri/src/commands.rs`. It is now `crates/orbit-core/src/prs.rs` (`create`, `create_all`,
`list`, `status`, `checks`, `group_checks`, `rerun`, `check_logs`, plus `worktree_of`, `remote_of`,
`owner_repo`), and the commands are one-line wrappers with the same arguments and results. Core
tests: the check aggregate, PR number and benign-error parsing, the log tail, and `create_all` +
`check_logs` end to end against a scratch workspace with a **stub `gh`** on `PATH` (three repos: one
PR created and saved, one "No commits between" skipped, one failure reported only when no PR
exists).

**Parity pass.** The Changes tab ("Review · <workspace>") is laid out as `ChangesReview.tsx`: a
280 px side list (CHANGES per repo with status badges, NOTES with done checkboxes) and one scrolling
column of every changed file's diff (one multi-file `DiffState`, paths `repo/path`), each under its
own header (chevron, badge, path, repo, +n −n, *Viewed*). Viewed files fold and are kept per
workspace in `<config>/review-viewed.json`. Notes show as cards under their lines; the `+` beside a
line (or `review.commentSelection`) opens the composer. A commit opens as its own review tab
(`CommitReviewPane.tsx`: files left, the file's diff right, `review::open_commit`, or
`review.lastCommit`). Diff tabs share `ReviewPane.tsx`'s file bar: path, ‹ n/m › and ⇄ / ↕.

Keys: `F7` / `Shift+F7` next/previous change in a diff tab. Commands: `review.changes`,
`review.pullRequests`, `review.lastCommit`, `review.commentSelection`, `diff.nextChange`,
`diff.previousChange`, `diff.toggleMode`. Self-test probes: `review-changes`, `review-prs` (sidebar),
`review-file:<repo>/<path>`, `review-note:<n>[:done]`, `chg-viewed:<repo>/<path>`,
`chg-toggle:<repo>/<path>`, `commit-file:<path>`, `review-fix`, `review-send-pr`,
`review-show-done`, `review-clear-done`, `note:<n>:done|reply|edit|delete` (cards in
a diff tab, in line order), `composer:submit|cancel|input`, `diff-split`, `diff-unified`,
`diff-prev`, `diff-next`, `diff-show-done`,
`prs-refresh`, `pr:<repo>#<n>`, `check:<repo>#<n>:<k>:logs|rerun`, `create:<repo>:include|draft`,
`create-prs`, `log-close`. The dump lists each review tab (files, notes, PRs, status, checks, create
rows, log) and each diff tab's notes with their anchored lines and the composer.

Verified by self-tests against a scratch root (`ORBIT_WORKSPACE_ROOT`, `ORBIT_CONFIG_DIR`): a
workspace with two repos cloned from local bare remotes, origins set to GitHub-looking fetch URLs
(never contacted; nothing pushed) and a stub `gh` first on `PATH`. No real PR was created.

- Changes listed `web: M main.rs +3 -2`, `web: U added.txt`, `api: D notes.txt +0 -3`.
- In `main.rs`'s diff, *Add Review Note* (no selection: the first added line), typing and Enter wrote
  ``- [ ] `web/main.rs:3` `` with its snippet to REVIEW.md; Reply appended `Reply: …`; Resolve ticked
  it; the Changes tab showed it on its next refresh.
- Show resolved → Reopen → Edit (`Ctrl+A`, retype, Save) rewrote the body. A script then put two
  lines on top of `main.rs`: within the 2 s poll the diff reloaded (`+5 −2`) and the note sat at line
  5, `moved`. Delete removed the last note, and REVIEW.md with it (as core does).
- Split → Unified with `diff.toggleMode`; F7 dispatched.
- Pull requests: `web #42` with its live state, checks `pass build` / `fail test` (aggregate `fail`).
  *Logs* on the failed one ran `gh api …/jobs/7` and `gh run view 5 -R o/web --log-failed` and showed
  201 lines starting `failed step: Run tests`. *Create pull requests* ran `gh pr create -R o/api
  --base main --head feat/review-ui --title "Review ui" --body ""`, saved `api #43` in
  `.workspace.yaml` and listed it. *Re-run* called `gh api -X POST
  repos/o/web/actions/runs/5/rerun-failed-jobs` (the stub refuses it, and the page showed the error).
- Send to PR was tested on its logic only (unit tests of the line checks): posting needs GitHub's
  GraphQL and contents APIs, which the stub doesn't answer.

gpui-component limits met: notes on folded lines show once the fold is expanded; the diff view is
read-only, so there is no editing in the diff.

**Line selection** (`src/diff_select.rs`, every diff: Changes, diff tabs, commit review, PR code
review, the commit and inspect modals). The `Diff`'s own `+` (`on_add_annotation`) is an absolute
button over the first characters of each line's code, invisible until hovered but always hit: a
press there was taken by the button, so a drag started at a line's start selected nothing (and a
click opened a one-line note). Its text selection also never became a line range, so the `+` and
`review.commentSelection` saw one line. Rather than vendoring gpui-component (4.5 MB of source) for
a few lines, the fix is layered on its public API:

- the `+` moved to the gutter marker lane (`gutter_markers` + `render_gutter_marker`, one marker per
  new-side line, built once per patch), which is Monaco's glyph margin: presses there never start a
  text selection. Click it for one line, drag it across lines (hunks and folds included) for a range,
  or click it inside a selection for the whole selection, as `useReviewZones.tsx` does. It shows on
  the hovered line and at the end of the selection. Old-side lines take notes in the PR review's split
  view only, as in the Tauri app;
- a text selection's lines come from the line under the pointer (`on_line_hover`) at the press and
  the newline count of the selected text; a selection ending at the start of a line leaves that line
  out (Monaco's rule). Shift+click extends from the last press. `review.commentSelection` and the `+`
  use the range; the note sits under its last line with "Lines N–M";
- Ctrl+C copies the exact selected text (`DiffState::selected_text`), recorded in the dump and kept
  off the system clipboard in self-test runs.

Notes go through `orbit_core::notes::add` with the snippet `lines[start-1..end]`, which is what
`ChangesReview.tsx` sends to the same command, so both apps write `` - [ ] `web/main.rs:5-9` `` with
the same snippet (unit test `range_notes_match_the_tauri_format`). Self-test: probes `diff-body`,
`chg-diff`, `commit-diff`, `pane-diff` over each diff, and `<probe>@x,y` targets a point inside one
(`drag:chg-diff@99,149:60,72`, `sclick:chg-diff@140,221`). Verified on a scratch workspace with two
hunks: text drags (also across hunks) gave spans 5–9 and 9–42, Shift+click 5–9, the `+` inside the
selection and a lane drag wrote `5-9` and `9-42` notes, and Ctrl+C copied the text in the Changes
page, a diff tab, the commit review and the commit modal. The PR code review shares the code but was
not run (it needs GitHub).

## Build / Run / Debug

`src/run/` and `src/debug/`, ported from `RunWidget.tsx`, `BottomPanel.tsx`, `DebugView.tsx`,
`runStore.ts`, `problems.ts` and `src/lib/dap/*`, on `orbit_core::run` and `orbit_core::dap`.

- **Run widget** (titlebar slot): the configurations of every repo of the workspace
  (`.orbit/run.json` + `run.local.json`), the CMake preset, Build `Ctrl+F9`, Run `Shift+F10`, Debug
  `Shift+F9`, Stop `Ctrl+F2` (cancels the build, Ctrl+C to the program, or ends the debug session).
  The choice is remembered per workspace in `<config dir>/native-run.json`, with the breakpoints.
  The list groups Project (`run.json`), Local (`run.local.json`) and CMake targets, filters as you
  type once it has more than 10 entries, and ends with **Edit Configurations…**.
- **Discovered CMake targets** (`orbit_core::cmake_api`), as Rider lists them: every EXECUTABLE
  target of the repo's build folder (the chosen or `${auto}` preset's) is a configuration, without
  any `run.json`. Orbit writes the File API query `<buildDir>/.cmake/api/v1/query/client-orbit/query.json`
  and reads `reply/index-*.json` → `codemodel-v2` → each target's type, name and artifact. Replies
  are cached per build folder until a newer reply index appears; a configured folder with a missing
  or stale reply (older than `CMakeCache.txt`) is configured again once, a CMake repo with nothing
  saved and never configured is configured on load (Rider loads the project on open), and every
  build reloads the list. Targets CMake generates and those under a `_deps` folder (FetchContent)
  are left out. A discovered configuration runs the artifact in the artifact's folder (Rider's
  default cwd), with no env. Saved configurations come first; one with the same name, or a CMake
  one with the same target, replaces the discovered entry, and a saved CMake config with an empty
  `program` or `cwd` gets the target's artifact and folder. Libraries and utilities are buildable
  (Edit Configurations' Target list) but don't run.
- **Edit Configurations** (`src/run/configs.rs`, also `run.editConfigurations` in the palette): a
  Rider-like modal over the window (`git::scrim`, Esc or Cancel close it). Left: all configurations
  grouped like the list, with add, duplicate and remove (saved ones only). Right: Name, Target (a
  menu of the build's targets, executables first), Executable (empty: the target's artifact),
  Program arguments (double quotes group), Working directory (empty: the artifact's folder;
  Browse… opens the folder picker), Environment variables (name/value rows, add/remove; pasting
  `K=V;K2=V2` into a name splits it into rows), **Store as project file** and **Before launch:
  Build** (on by default; off, Run and Debug start the last build). OK / Apply save what changed
  through `run::save_config`: checked → `.orbit/run.json` (shared, committed), unchecked (the
  default, as in Rider) → `.orbit/run.local.json`, and the other file loses the entry. Editing a
  discovered target saves an override. Saving keeps the entry's other fields and key order, the
  file's line endings (aether-engine's files are CRLF), indent and final newline. Values expand
  `${repo}`, `${buildDir}`, `${preset}`, `${exe}`, `$HOME`/`${VAR}` and a leading `~`, for Run (the
  PTY's cwd and env) and Debug (the DAP launch's `cwd`, and `env` as a dict for gdb, a list for
  lldb-dap). Apply is enabled only with unsaved changes; an edited, new or removed configuration is
  marked (`●`, italic) until saved. A save says what went where in the footer ("Saved 'game' to
  .orbit/run.local.json") and in a toast; a failure (an empty or duplicate name, an environment row
  with a value but no name, an invalid or repeated variable name, a write error) shows in the footer,
  selects the configuration it is in and keeps every edit; OK closes only when the save worked.
  A compound has its own Environment variables: Run and Debug give them to every configuration it
  launches (`run::merge_env`), and a configuration's own variable of the same name wins. Builds
  take neither's environment.
- **The program's environment** (`orbit_core::pty::child_env`, one function for sessions, Run and
  Debug): Orbit's own environment, without its AppImage launcher's variables (`proc::host_env`:
  `APPIMAGE`, `APPDIR`, the mount's `LD_LIBRARY_PATH`/`PATH` entries), the terminal Orbit was started
  from (`TERM_PROGRAM`, `KITTY_*`, `GHOSTTY_*`…) and a parent Claude session's markers; then
  `TERM=xterm-256color` and friends; then the configuration's variables, which win. A DAP launch's
  `env` gets this whole environment: gdb's `launch` **replaces** the program's environment with
  `env` (`python/lib/gdb/dap/launch.py` runs `inf.clear_env()` first), so sending only the
  configuration's variables started the program without `XDG_RUNTIME_DIR`, `WAYLAND_DISPLAY`,
  `DISPLAY`, `PATH` or `HOME`, and SDL could not open a window (aether-engine's `game` exited with
  255 at once). lldb-dap adds `env` to its own environment, so the full list gives the same result. **`run.local.json` should be gitignored** in each repo (`.orbit/run.local.json`); Orbit
  doesn't edit repos' `.gitignore`.
- **Build All** (`run.buildAll`, `Ctrl+Shift+F9`): the build button is a split button — the hammer
  builds the configuration's target (`Ctrl+F9`); its chevron half, or a right click on the hammer,
  opens Build <target> / Build All. Build All runs `cmake --build <buildDir>` with no `--target`
  (the `all` target: for aether-engine game, gameserver, shared, modelio and the tests), into the
  same output panel, with Problems and Stop. Rider's Build Solution is `Ctrl+F9` and CLion's Build
  Project `Ctrl+F9`; with `Ctrl+F9` taken by the configuration's build, Build All gets the Shift
  variant.
- **Bottom panel** (`layout.panel_height`, resizable from an 8 px handle on its top edge, saved):
  Build output, Run (the program on `orbit_core::pty` with the configuration's cwd, args and env),
  Problems (grouped by file, errors first, every build's), Debug. On a page (workspace home,
  dashboard) or with no tab open it shows once something builds, runs or debugs. A compound's Build, Run or Debug
  builds its configurations one after another, in order; the Build tab then lists them beside the
  output (status, errors, time) and a click shows one's output (`build-item:<name>`). A build opens it; a failed build with problems
  switches to Problems. Build output and the Debug Console are log views (`src/logview.rs`): ANSI
  SGR colours (16 from the theme, 256, truecolor, bold, dim, italic, underline, inverse; `ansi.rs`
  drops every other escape and control code), lines wrap at the panel's width, the view follows the
  end while output arrives unless scrolled up, drag selects (double click a line), `Ctrl+C` /
  `Ctrl+Shift+C` copy, `Ctrl+A` selects all; compiler lines are links to their problem.
- **Scrollbars** (`src/scrollbar.rs`) on the terminals (sessions, Run, Program Output) and the log
  views, as xterm.js's overlay scrollbar with App.css's `::-webkit-scrollbar` look: a 6 px rounded
  thumb on a 10 px track over the content (the grid keeps its columns), `BORDER_STRONG`, 8 px and
  brighter on hover, brightest while dragged. It is gpui-component's `Scrollbar` (the editor's) in
  hover mode: it fades in on scroll or when the pointer is on the track and out 2 s later, and its
  timers stop once hidden. Dragging the thumb scrolls; a click on the track pages towards it
  (gpui-component's jumps there, so a capture-phase handler takes the click first). The terminal's
  handle maps the display offset to pixels (thumb = rows / (scrollback + rows)) and reports no
  scrollback in the alternate screen, so vim, less or Claude Code's full-screen UI show no bar. A log
  view's handle is its `ListState`: lines it hasn't laid out get a line's height so the thumb fits
  the whole log, dragging up stops following the end and reaching the end follows again (the list's
  padding moved to its parent: inside it, the end a drag can reach was 8 px short of the end that
  counts). Self-test probes: `term-thumb` / `term-track` (the last terminal painted) and
  `<log id>-thumb` / `<log id>-track` (`build-output`, `dbg-console`), present while the bar has
  something to show; the terminal dump has a `scroll:` line (display offset, scrollback, alternate
  screen) and a log view's its top line and pixel offset.
- **Tests** (`src/run/testing.rs` on `orbit_core::testing`), a lean IntelliJ test runner in the
  bottom panel: each repo's runners, found by their files — cargo (`Cargo.toml`), CTest (a
  `CMakeLists.txt` whose build folder, the run widget's preset's or `${auto}`'s or a configured
  `build/`, has a `CTestTestfile.cmake`), vitest and jest (in `package.json`'s dependencies) — in a
  tree of runner → suite (a Rust module, a gtest suite, a JS file) → test, with pass/fail/skip marks
  and counts. Listing: `cargo test --workspace -- --list --format terse`, `ctest
  --show-only=json-v1` (its `DEF_SOURCE_LINE` is the test's source), `vitest list --json=<file>`;
  jest lists nothing, its tests appear once run. Running: `cargo test --workspace --no-fail-fast --
  --show-output [--exact names…]`, `ctest -V -j<cpus> [-R '^(names)$']`, `vitest run` / `jest`
  with a JSON report file (`[files…] -t <titles>` for a selection; only the asked tests take
  results, since a filtered file reports the rest skipped); JS tools through `pnpm exec`, `yarn`
  or `npx` by the lockfile. Output streams into the run's log, parsed as it comes (libtest's
  `test x ... ok` and `---- x stdout ----` blocks, CTest's `N: ` prefixed lines and `Test #N:`
  verdicts); selecting a test shows its output and failure, a runner or suite the whole log.
  Commands: `tests.show` (Show Tests), `tests.runAll` (Run All Tests; lists first when needed),
  `tests.rerunFailed` (Rerun Failed Tests), `tests.stop` (Stop Tests: kills the process group),
  `tests.refresh` (Refresh Tests); the toolbar adds Run Selected. Runners run one after another,
  one run at a time; tests are listed when the tab is first shown or the workspace changes. CTest
  runs what was last built (no build first); only the repo root is searched (no monorepo packages).
  The self-test dump has a `--- tests:` block.
- **Problems**: `problems.rs` is `problems.ts` with its tests. Problems under the repo's real root
  are mapped to the workspace path and set on open editors as diagnostics with source `build`,
  next to clangd's (`EditorTab::set_build_diagnostics`), so they count in the status bar and `F8`.
- **Debugger**: gdb `-i dap` (or lldb-dap, as `dap::adapter` picks). The launch is `session.ts`'s:
  initialize → launch (not awaited) → initialized → setBreakpoints → configurationDone → launch's
  answer. Paths are rebased between the workspace path and the real repo path both ways. With gdb
  the program runs in a terminal of its own, as Rider's Console: a PTY with no process
  (`pty::Spawn::tty_only`) whose device goes to gdb as `set inferior-tty` before
  configurationDone, so the program's colours, cursor movement and input are a real terminal's
  (`Ctrl+C` there interrupts it, and gdb pauses). gdb 18's DAP has no `runInTerminal`; lldb-dap's
  output stays in the Debug Console. The Debug tab is laid out as Rider's Debug tool window: the
  controls, then a left column with Frames over Variables (both splitters drag; the sizes are
  `layout.debug_side_width` and `layout.debug_frames_ratio`, saved), and the main area with
  **Program Output** (the terminal) and **Debug Console** (the debugger's messages, output pieces
  joined into lines, and the evaluate input; Enter evaluates, gdb gets `context: "watch"`: its
  `"repl"` runs CLI commands). `F9`/`F8`/`F7`/`Shift+F8` resume/step while paused; in the editor
  `F8`/`Shift+F8` fall back to next/previous problem otherwise, and `F7` to the review's next change.
- **Breakpoints in the editor.** gpui-component's editor has no glyph margin and no gutter click
  hook. The least invasive route: every editor gets an 8 px `GutterDecoration` strip (set up from
  `observe_new::<EditorTab>`, no editor code), breakpoints are red bars there, the paused line is
  an amber bar plus a filled `RangeDecoration`, and one mouse-down listener on the editor's wrapper
  (`editor.rs`) toggles the caret's line when the click lands in the strip (the editor has moved the
  caret by then). `Ctrl+F8` toggles at the caret.

Verified with self-tests (`ORBIT_CONFIG_DIR` / `ORBIT_WORKSPACE_ROOT` in a scratch folder) on a
tiny CMake project reached through a symlinked workspace repo:

- Build + Run: configure with the `${auto}` preset, build, run; the terminal shows
  `argc=3 greeting=hi-from-orbit sum=10 p=(3,4)` (args and env from run.json), then exits.
- A broken target: `Build Failed, 1 errors, 1 warnings`, the panel on Problems, `problem:0` opens
  `broken.cpp` at 3:12 and the editor has 3 diagnostics (clangd's error, the build's error and
  warning).
- Debug: breakpoints from gutter clicks and `Ctrl+F8` (persisted), `Shift+F9` stops at line 23 with
  `gutter main.cpp: breakpoints [14, 23], paused mark [23], paused line [23]`; frames, `Locals`
  (`numbers = std::vector of length 4`, `greeting = "hi-from-orbit"`), expanding `p` gives `x = 3`,
  `y = 4`; `F7` into `sum`, `Shift+F8` out, `F8` over (stopping at the breakpoint in `sum` when one
  is there); `p.x + numbers.size()` evaluates to `7`; `Ctrl+F2` ends the session; the frames
  report real paths and come back as the workspace paths.
- aether-engine: the widget resolves `game` with `${auto}` → `linux-gcc-relwithdebinfo` and lists
  its 8 presets; Build through the app ran `cmake --build …/build/linux-gcc-relwithdebinfo --target
  game` (`Build Ok`, 0.8 s, up to date); cancelling a running build gave `Build Cancelled`. Debugging
  the game was not completed: another build of the same tree was running at the same time and the
  link failed (`ld terminated with signal 7`), and the debug session correctly did not start.
- Run configurations, discovered targets, Edit Configurations and Build All (self-tests in a
  scratch `ORBIT_WORKSPACE_ROOT`): aether-engine lists `game` (Project, from `run.json`, keeping
  its `client-runtime` cwd) then the discovered `game_test`, `gameserver`, `gameserver_test`,
  `modelio_test`, `shaders`, `shared_test` (68 targets in the build folder, 7 executables; the
  Diligent/SPIRV `_deps` ones are left out). On a scratch copy of its `.orbit` and presets, the
  dialog added `__GL_SHADER_DISK_CACHE_PATH=$HOME/.cache/nvidia-aether-dev` to `game` (saved in
  `run.json`, still CRLF, other fields in place) and a cwd to `gameserver` (a new CRLF
  `run.local.json`); the real repo's files were untouched. A tiny CMake project (2 executables + 1
  library, no `run.json`) was configured on load, its targets listed, Build All built `greet`,
  `hello` and `tool`; the dialog set `hello`'s cwd, args and pasted `K=V;K2=V2` env, Run printed
  `cwd=…/rundir cache=/home/igors/.cache/nvidia-aether-dev mode=from-orbit`, and Debug stopped at a
  breakpoint with locals `cwd`, `cache` and `mode` showing the same values.
- The debugged program's environment and the panel (a scratch CMake program printing its cwd, env
  and ANSI-coloured log lines, and aether-engine's `game` with its saved `client-runtime` cwd and
  `__GL_SHADER_DISK_CACHE_PATH`): before, under gdb the program saw only the configuration's
  variable (`XDG_RUNTIME_DIR` and `PATH` null) and `game` printed `XDG_RUNTIME_DIR is invalid or not
  set`, `Failed to Initialize Window Handle` and exited with 255; after, it gets the full environment
  (`XDG_RUNTIME_DIR=/run/user/1000`, `PATH` set, `APPIMAGE` unset, the configured cache path, the
  configured cwd), `game` ran under the debugger past window and GPU setup until stopped, and its
  output showed in Program Output with colours. Build output keeps a build script's colours, wraps,
  and a drag over three lines copied them. Edit Configurations: Apply disabled until an edit,
  the edited entry marked, `Saved 'colors' to .orbit/run.json` after Apply (and a toast), and a
  value without a name, an empty name or a read-only `.orbit` each kept the dialog open with the
  reason.

## Stage: git and workspace flows

A new tab kind, `TabKind::Page` (`src/workspace_ui/`), holds three pages; forms and git flows open
as a modal of the page tab: `git::scrim` draws it deferred over the whole window (an occluding scrim
that dims the sidebar and titlebar too, as `.modal-overlay` did), under the shell's overlays. It
hides with its tab and comes back with it, as the React tab bodies did; Esc closes it like Cancel.

- **Dashboard** (`DashboardPage.tsx`): a card per workspace (branch, repos coloured by state with
  `↑n`, "Up to date" or "n with changes · n to push · n behind", tracker card id), onboarding when
  there are no repos or workspaces, and the configured repositories with their brief, each opening
  its repo page. Sidebar *Dashboard*, command `workspace.dashboard`.
- **Workspace page** (`WorkspaceDetailPage.tsx`): header tools (Commit, Push, Rebase, Merge,
  Changes and PRs review tabs, + Repos, Refresh, Remove), the delivery flow (Changes → Push → Pull
  requests → Checks with the React page's rules: dropped repos whose PRs were closed, integrated
  repos needing no push, "Create" when pushed without PRs, "Squash and merge" when checks allow, the
  next step highlighted), the branch drift banner, repos with badges (off branch, operation in
  progress, dirty/clean, merged, `↑ahead`, `↓behind` with *Pull* when nothing is ahead, *linked
  clone*), and the PRs with their check aggregate. Local status first, then a fetch with PRs and
  checks; again every 60 s and on Refresh. Sidebar *Overview*, command `workspace.overview`.
- **Repo page** (`RepoPage.tsx`), on the base clone (scope `@repo`): branch, upstream and
  ahead/behind, Fetch, Pull / Pull --rebase, Push or Publish (the push flow), Commit… (the commit
  flow), Stash, New workspace… (preselects the repo); a paused operation's banner (Resolve with
  AI, Continue, Abort); branches (Switch, asking Stash and switch / Bring changes when dirty;
  Delete, confirmed), Create branch; history (Undo on the last commit, Revert, confirmed); stashes
  (Restore, Drop); worktrees with Prune. Command `repo.open` (a menu of repos) or the dashboard.
- **Git flows** (`src/git/`), as the React modals: *Commit* (per repo: files with checkboxes, all in
  by default, a repo checkbox for all/none, `✦` and *Draft all with AI* through
  `agent::commit_message` for the selected files, the message box, ↺ / *Discard all* behind a
  confirm dialog (new files to the Trash), a file name opens its diff tab, commits in parallel, a
  clean repo drops out); *Push* (nothing runs before the click; up to date / rejected / failed;
  *Force push* with lease on a rejected row, *Push anyway* for a dropped repo; "Updated the open pull
  requests: site #7"; *Create pull requests →* opens the PRs review tab, which creates them);
  *Rebase* onto `origin/<base>` (conflicts pause a row with *Resolve with AI*, which continues the
  rebase or aborts on failure, and *Abort*); *Squash and merge* (one PR at a time, stopping at the
  first failure; fetches afterwards). Commands `git.commit`, `git.push`, `git.rebase`, `git.merge`,
  `git.syncBranches`; run from anywhere they open the selected workspace's page and wait for its
  first read.
- **Branch drift** (`BranchDriftBanner.tsx`): repos not on the workspace's branch (a linked repo's
  shared clone switched by another workspace), who holds them, a paused operation that blocks the
  switch; *Switch back*, then for dirty repos *Stash and switch* (re-applied when that branch
  returns); auto-switch repos go back on their own once per page. Ahead/behind against the
  upstream is on each repo row and the dashboard.
- **New workspace** (`WorkspaceCreateModal.tsx`): Manual (name, branch defaulting to
  `feat/<slug>`, base from a menu of the first selected repo's branches, groups as chips, repos with
  a *linked* note for `worktree: false` ones) or Existing branch (`create_from_branch`, problems in an
  Info toast). **Add repositories** (`AddReposModal.tsx`). Both close at once and report in toasts;
  orbit-core sets up worktrees or, for linked repos, checks the branch out in the base clone and
  links it. The app's workspace list and file tree follow (`workspace_ui::reload_workspaces`).
  **Remove workspace** asks, and asks again before discarding uncommitted changes.

**Core move.** Inline logic of the git/workspace commands moved to orbit-core: `git::file_diff`
(`git_file_diff`), `git::commit_file_diff` (`git_commit_diff`), `git::push_current` and
`prs::push` (`ws_push`), `prs::merge` / `prs::merge_remote` (`ws_pr_merge`, `pr_merge_remote`),
`repo::fetch` (`refresh_repo`), `workspace::base_branches` (`list_base_branches`), and
`ws_address_review` now uses `prs::owner_repo`. The commands keep their arguments and results. A core
test (`creates_adds_linked_repos_commits_and_pushes`) creates a workspace from a local bare origin,
adds a linked repo, diffs, commits and pushes, and fetches.

Self-test probes: dashboard `dash-new-head`, `dash-new`, `dash-ws:<name>`,
`dash-ralph-btn|dash-editor|dash-folder:<name>`; workspace page `ws-code-review`, `ws-plan`,
`ws-replan`, `ws-ralph`, `ws-race`, `ws-rebase`, `ws-add-repos`, `ws-refresh`, `ws-remove`,
`ws-done-remove`, `flow-changes|push|prs|checks` (the cards) and `flow-…-btn` (their buttons),
`plan-ralph`, `plan-open`, `plan-task:<ix>`, `ws-repo:<repo>`, `ws-pull:<repo>`, `ws-pr:<repo>#<n>`,
`ws-pr-merge|ws-pr-gh:<repo>#<n>`, `ws-prs-create|commit|push`, `drift-switch`, `drift-stash`,
`drift-cancel`; modals `modal-cancel`, `commit-open:<repo>`, `commit-repo:<repo>`,
`commit-file:<repo>/<path>`, `commit-diff:<repo>/<path>`, `commit-discard:<repo>/<path>`,
`commit-discard-all:<repo>`, `commit-draft:<repo>`, `commit-draft-all`, `commit-msg:<repo>`,
`commit-submit`, `push-submit`, `push-force:<repo>`, `push-anyway:<repo>`, `push-create-prs`,
`rebase-submit`, `rebase-ai:<repo>`, `rebase-abort:<repo>`, `merge-submit`, `prs-include|prs-draft|prs-title:<repo>`,
`prs-submit`, `plan-goal`, `plan-interview|draft|terminal|blank`, `plan-opt:<ix>`, `plan-answer`,
`plan-next`, `plan-ready`, `plan-draft-summary`, `plan-stop`, `race-task`, `race-agent|race-model|race-remove:<ix>`,
`race-add`, `race-start`, `create-source-manual|branch|shortcut|linear`, `create-name`, `create-branch`,
`create-base`, `create-group:<g>`, `create-repo:<repo>`, `create-submit`, `add-repo:<repo>`,
`add-repos-submit`; repo page `repo-new-ws`, `repo-ralph`, `repo-session`, `repo-editor`, `repo-folder`,
`repo-fetch`, `repo-branch` (opens the switcher: `repo-branch-name`, `repo-create-branch`,
`repo-switch:<branch>`), `repo-sync` (fetch, pull, push or publish), `repo-pr`, `repo-op-ai|continue|abort`,
`repo-open-ws`, `repo-summary`, `repo-draft`, `repo-commit`, `repo-stash`, `repo-discard-all`,
`repo-discard:<path>`, `repo-undo`, `repo-revert:<sha>`, `repo-delete:<branch>`, `repo-stash-pop:<ix>`,
`repo-stash-drop:<ix>`, `repo-prune`, `repo-ws:<name>`. The dump lists each
page (`--- page …`: statuses, PRs, checks, the derived flow, drift; the dashboard's cards and repos;
the repo overview) and the open modal's rows.

Verified by self-tests on a scratch root (`ORBIT_WORKSPACE_ROOT`, `ORBIT_CONFIG_DIR`,
`XDG_DATA_HOME` for the Trash, `GIT_ALLOW_PROTOCOL=file` so nothing reaches GitHub) with three repos
cloned from local bare remotes (`api` linked, `worktree: false`), a stub `gh` and a stub `claude`
(drafts `feat: stub drafted message`, "resolves" conflicts by taking the replayed side) first on
`PATH`:

- New workspace `flows` from the form (web + api): `feat/flows`, web a worktree, api's clone switched
  in place (`linked`). Existing branch `topic` (on web's origin only) made workspace `topic` with web
  alone. The base menu offered the first repo's branches; the `backend` group chip selected api + web.
- Commit: with `main.txt` modified and `new.txt`, `notes.txt` new, `git.commit` listed both repos;
  `new.txt` unticked, api's message drafted by the stub, web's typed; *Commit 2 repos* made two
  commits, `new.txt` stayed untracked (checked with `git log --stat`). ↺ on it, confirmed, moved it
  to the scratch Trash and the repo dropped out of the modal.
- Push: both pushed with upstreams `origin/feat/flows` (bare remotes checked). After a conflicting
  commit on `origin/main`, Rebase: api clean, web `Conflicts(["main.txt"])` → *Resolve with AI* →
  `Done`, "Rebased onto origin/main"; Push then gave `Rejected: Branch diverged from origin` and
  *Force push* `Force-pushed`. (With the stub at first not resolving, the row failed and the rebase
  was aborted, leaving the branch as before.)
- Drift: workspace `other` with api switched the shared clone; `flows` showed `api on feat/other …
  OFF-BRANCH`; *Switch* left it (uncommitted `wip.txt`), *Stash and switch* gave "Switched: api
  (changes stashed)".
- Add repositories: `site` added on `feat/flows` (a new status row). With site's origin set to a
  GitHub-looking URL (pushes rewritten to the bare remote), the stub's PR `site #7` showed OPEN with
  checks `pass`; Push said `open prs: {"site": 7}`; *Squash and merge* ran `gh pr view … headRefName`,
  `gh pr merge 7 -R o/site --squash` and the branch delete, then showed `site #7 MERGED`.
- Pull: a teammate's push to `origin/feat/flows` gave web `behind 1`; *↓ 1 Pull* fast-forwarded.
- Repo page of web: Pull (behind 1), Create branch `topic`, Commit… (`@web` scope), Publish (push
  flow, upstream `origin/topic`), Switch to main, Delete `topic` (confirmed).
- Remove workspace `other`: confirmed, removed, and its tab closed.

**Parity pass** (the pages against the Tauri app's screenshots): the pages, cards, buttons and
modals follow App.css (`.dash-*`, `.ws-head`, `.flow-*`, `.plan-progress`, `.repo-*`, `.modal`) with
Orbit's own icons (`workspace_ui/icons.rs`, from `Icons.tsx`) and the controls of `workspace_ui/kit.rs`.
New: the dashboard's card actions and right-click menu; the workspace header tools (Code Review, Plan /
Create plan, Replan, Ralph, Race, Rebase, + / refresh / remove with tooltips); the *Plan · progress* card
(PLAN.md's checklist, writable, re-read every 5 s); the **Plan** modal (`plan.rs`: interview rounds,
summary, draft, plan in a terminal, write it myself, live agent feed, Stop); the **Race** modal (`race.rs`:
variant workspaces through `workspace::create_variant`, one prompted session each through
`sessions::new_prompted_session`); the **Create pull requests** modal (`git/prs.rs`); the PR list with
expandable checks and re-run; the repo page's layout (branch / sync / PR bar, banners, Changes with the
commit box, History, Branches, Workspaces and stashes).

Verified on a scratch root with a stub `claude` (headless runs answer an interview round, then a
plan): New workspace `demo`; *Create plan → Draft it now* wrote PLAN.md and opened it; ticking a task
rewrote it; *Replan → Interview me first* asked, the answer went back, the summary drafted a new plan
(the old one kept in `.orbit/plans`); *Plan in a terminal* opened a `plan` session with the prompt;
*Race* with two Claude agents made `demo--claude` and `demo--claude-2`, each with a session given
`--model …`, `--permission-mode acceptEdits` and the task; the repo page committed a change from its
summary box.

**Repo page and commit parity.** The commit modal is the React one's two panes: the repos on the
left (the focused file highlighted, the first file focused on open), the focused file's diff on the
right (`git/diff_pane.rs`: gpui-component's diff view with the review tab's ‹ n/m › and split /
unified bar), "⌘/Ctrl + Enter to commit" in the footer. Ctrl+Enter commits from any input in the
modal and in the repo page's commit box (`SubmitCommit`, bound in `OrbitCommit > Input` ahead of the
textarea's own newline). The repo page gained the **Compare** tab (`{branch} vs` a searchable ref
picker, defaulting to `origin/<default>` off the default branch; "n commits only on … · n only on …",
*View diff* of `target...HEAD`; commits only on the target with **Cherry-pick** on hover, which
reports a paused pick on conflicts; commits only on HEAD), commit inspection (a History or Compare
row, or *View diff*, opens `git/inspect.rs`: the commit's or range's files and the diff), the New
session menu (Terminal, Claude Code, Open Code, OMP in `@repo`), *Start an agent session* on an empty
Changes list, *Merge* beside an open non-draft PR (the merge flow on `@repo`), *Clone repository* for
an uncloned repo (tools hidden as in React), branches deleted on origin folded behind "Show n
branches deleted on origin", the switcher listing origin-only branches (`origin`, `in <ws>` pills),
*Create … from origin/<base>* and Enter to switch or create, and *Finish branch* asking first and
pulling before the delete. Probes: `repo-tab-history|compare`, `repo-compare-pick`,
`repo-compare-filter`, `repo-compare-opt:<ref>`, `repo-compare-diff`, `repo-pick:<sha>`,
`repo-commit-main:<sha>`, `repo-stale-toggle`, `repo-remote-toggle`, `repo-create-branch-base`,
`repo-agent`, `repo-pr-merge`, `repo-clone`, `inspect-file:<path>`; the commit modal's `commit-diff:`
now focuses the file. Verified on a scratch root (bare remotes, a workspace with two worktrees):
Compare against `origin/feat/teammate` listed its two commits; cherry-picking the first applied it,
the second paused with `main.txt` conflicted and the banner; *View diff* and a History row opened
the inspect modal on `origin/main...HEAD` and the commit; Ctrl+Enter committed the repo page's box
and both repos of the modal (no newline added to a message); Enter in the switcher created `topic`;
*Clone repository* cloned `site`.

Not done: tracker sources (Shortcut/Linear) in New workspace, Ralph on a repository (a toast points
to the workspace), Review feedback /
Investigate on the workspace page, the race comparison section. Commit inspection is a modal, not a
review tab (the review tabs need a workspace).

## Stage: settings, Ralph, integrations, usage, updates, crash log

`src/pages/`: tool tabs (`TabKind::Tool`, a `PageTab` wrapping any `PageView`) opened from the
sidebar (*WORKSPACE*: Ralph, AI usage; *ORBIT*: Integrations, Settings) or the palette.

- **Settings** (`Ctrl+,`, `app.settings`; `settings.languages|health|ai`): its own section list
  with the filter (`Enter` opens the first match). Repositories (folders, add manually / local clone
  / from GitHub, edit, clone, open folder, remove with confirm; the modals are inline cards; per-OS
  build commands are kept but edited in the Tauri app only), Groups (create, edit members, remove),
  AI (agent, model and fast model from a menu of the agent's models, Remote Control, Test agent),
  Languages (state, custom command on Enter/blur, enabled, errors only, hidden codes, running
  servers with log and stop), Appearance (Orbit Dark only; the others listed as Tauri-only),
  Health (`health::run`, git identity included), Updates.
  All of it reads and writes `config.yaml` through `orbit_core::settings` / `lsp`, so the two apps
  share settings.
- **Integrations**: Shortcut, Linear, Figma; masked token, Show/Hide, Connect (validated by the
  provider, then saved), Disconnect.
- **Ralph** (`src/pages/ralph/`, `RalphView.tsx` and its modals): `pages::open_ralph(app, scope,
  …)` opens the one tab per scope (`page:ralph:<scope>`). A workspace runs its plan (PLAN.md, one
  agent per task); a repository (`@repo`, from the repo page) runs its clone's PRD
  (`scripts/ralph/prd.json`, one agent per story). Entry points: `ralph.open` (selected workspace),
  the dashboard card, the workspace page's Ralph tool and plan card, the repo page's Ralph button,
  and a Ralph inbox item. *New PRD* (`prd_form.rs`): a brief, an optional interview in rounds
  (options with the recommended one starred, *I'm ready*), the editable decisions, then the agent
  writes `tasks/prd-<repo>.md` and the JSON (live log, Cancel). *Edit* (`editor.rs`): the rules,
  each story's title, description, criteria, notes and done flag, reorder, delete, add. *Start*
  (`run_form.rs`): fixed iterations or until done, stop after a story, agent and model for this run,
  extra instructions, the workspace's iteration prompt (save / restore default), time budget, stall
  limit, per-iteration timeout, idle timeout and exit grace (the watchdog that kills a hung
  iteration's process group and still counts a story it committed cleanly), wait on usage limits,
  push; the last config per scope is kept in
  `<config dir>/native-ralph.json`. Then Pause after iteration / Stop, the stories with the current
  one, the counters, *N commits not pushed* with Push after a run, the live feed (`feed.rs`: per
  iteration, the time since the agent's last output (yellow from half the idle timeout) with its
  running and background commands, tool chips, `**bold**`/`` `code` ``,
  follows the end, *↓ Latest*) and past runs. A run ending toasts and adds an inbox item even with
  no Ralph tab open. An empty plan offers *Plan this feature* (`workspace.plan`, the Plan modal).
- **AI usage** (`workspace.usage`): totals, the Claude 5h/7d windows, and the sessions per model
  (title, else the Orbit tab's name, else the short id); every 30 s. A session open in Orbit can be
  ended (×), an ended one dropped from Recent; *Close all sessions* ends the workspace's open ones
  (confirmed). *Clean temporary files* deletes, after a confirm with the size, the scrollback and
  agent-settings files under the config dir whose session is no longer open or saved
  (`orbit_core::pty::leftovers`); agents' own transcripts are never touched.
- **Updates**: `orbit_core::updates::check` reads the release's `latest.json` (curl) and compares it
  with the app's version; at start and hourly, a toast once per new version, and Settings →
  Updates. Installing is described in *Release and in-app update*.
- **Crash log**: a panic hook appends the message, place, version and backtrace to
  `<config dir>/native-crash.log` and leaves a marker; the next start toasts "Orbit closed after a
  crash" with the log's path. `ORBIT_TEST_PANIC=<ms>` panics on purpose.
- **Open in editor / folder**: `workspace.openInEditor` (a menu: whole workspace or one repo, VS
  Code or Zed) and `workspace.revealFolder`.

**Core move.** The config edits of `commands.rs` (`add_service`, `update_service(_settings)`,
`remove_service`, `clone_service`, `service_clone_status`, `local_repo_origin`, folders, groups,
`set_ai_settings`, `open_in_editor`) are `orbit_core::settings`; `workspace_ai_usage` is
`usage::for_scope`, `integration_connect` is `integrations::connect`, `log_render_crash` is
`crash::append`. New: `updates`. `RalphState`'s fields are public and `Limits`/`StopReason`
re-exported. Test hooks: integration tokens follow `ORBIT_CONFIG_DIR` when set, usage reads
`CLAUDE_CONFIG_DIR` (as Claude Code does), `ORBIT_DOWNLOADS_DIR` and `ORBIT_UPDATE_URL` redirect
downloads and the release check. The Tauri commands keep their names, arguments and results.

**Verified** by self-tests with `ORBIT_CONFIG_DIR`, `ORBIT_WORKSPACE_ROOT`, `CLAUDE_CONFIG_DIR`,
`ORBIT_DOWNLOADS_DIR` and `ORBIT_UPDATE_URL` in a scratch folder (a workspace with one repo cloned
from a local bare origin) and stubs first on `PATH` for `claude`, `gh` and `curl`. No paid agent,
GitHub or tracker was called.

- Repositories: Add manually (`api`, build `cargo build`, branch in base clone) wrote it to
  config.yaml; Add local clone read the checkout's origin; Save folders set `reposDir`; removing a
  repo in a group was refused with a toast; Groups: create `core`, add `web`, remove.
- AI: model and fast model picked from the menu, Remote Control on, agent → OpenCode (model reset to
  `aihub/aihub/best`); Test agent with the stub shows the failure and its output.
- Languages: cpp disabled / enabled, errors only on, rust custom command `rust-analyzer` (Enter)
  saved in `languageServers`. Health listed every check, git identity included.
- Integrations: a bad Shortcut token shows the provider's "Unauthorized"; `good-token` connected as
  "Stub User" (credentials in the scratch config dir); Disconnect.
- Updates: a `9.9.0` manifest gave the toast at start and "Orbit 9.9.0 is available" in Settings.
- Usage: a Claude log in the scratch `CLAUDE_CONFIG_DIR` → `claude-sonnet-5-5 2.0k in / 4.0k out /
  50.0k cache · 1 sessions`.
- Ralph with a **stub `claude`** (it ticks the next story in prd.json and commits): target `web`,
  3 iterations, Start → `US-001` then `US-002` pass, 2 commits, `■ stopped: complete after 2
  iterations` and a toast; the plan target lists PLAN.md's tasks (1/2 done). *Until done* + Stop
  ended the run with reason `stopped`.
- Crash: `ORBIT_TEST_PANIC=1500` wrote `native-crash.log` (message, place, version, backtrace) and
  the marker; the next start showed the toast and removed the marker.

Self-test probes: `nav-settings`, `nav-integrations`, `nav-ralph`, `nav-usage`,
`settings-filter`, `settings-nav:<section>`, `folders-repos|workspaces|save`, `repo-add`,
`repo-add-local`, `repo-add-github`, `repo:<name>:clone|reveal|edit|remove`, `form-name|url|path|build|
output|shared|worktree|branch-only|auto-switch|clone-now|save|cancel`, `local-path`, `local-add`,
`github-filter`, `github:<owner/repo>`, `group-new`, `group-create`, `group:<g>:edit|remove`,
`group-member:<repo>`, `group-save`, `ai-agent:<label>`, `ai-model`, `ai-fast-model`, `ai-remote:on|off`,
`ai-test`, `lang:<id>:command|enabled|errors-only`, `lsp:<id>:log|stop`, `health-recheck`,
`updates-check`, `integration:<kind>:token|show|connect|disconnect`, Ralph's
`ralph-start|pause|stop|push|edit-plan|new-prd|create-prd|plan-feature|edit|edit-save|edit-discard|add-story|jump`,
`ralph-story:<id>`, `ralph-run:<id>`, `ralph-edit:<id>:title|desc|criteria|notes|done|up|down|delete`,
`ralph-edit-rules`, the run form's `ralph-run-fixed|until|iterations|stop-after|agent|model|extra|
prompt-toggle|prompt|hours|stall|timeout|idle|grace|wait|wait-min|push|cancel|start`, `ralph-prompt-save|restore`,
the PRD form's `prd-brief|write-now|interview|opt:<i>|answer|ready|next|summary|write|gen-cancel|cancel|close`,
`usage-refresh|clean|close-all`, `usage-close:<n>`. Inputs inside the pages fill through `click:<probe>` then `type:`.

## Stage: shell parity (themes, sidebar, frame, dock)

The frame now follows the Tauri app screen for screen (`src/App.tsx`, `src/App.css`, reference
captures of the original at 1920×977 in Nord).

- **Themes** (`src/theme.rs`): all seven of `src/lib/theme.ts`. Colours are tokens:
  `c(theme::PANEL)` resolves against the active theme when drawn, so call sites stay
  `c(theme::X)` and switch live. Tokens: the CSS variables (`BG`, `PANEL`, `PANEL_RAISED`,
  `PANEL_HOVER`, `BORDER`, `BORDER_STRONG`, `TEXT`, `TEXT_DIM`, `TEXT_FAINT`, `ACCENT`,
  `ACCENT_HOVER`, `ON_ACCENT`, `DANGER`, `OK`, `WARN`, `INFO`, `PURPLE`), the tints App.css derives
  (`ACCENT_SOFT`, `DANGER_SOFT`, `NAV_ACTIVE` = info 40% over text, `OK_SOFT`, `INFO_SOFT`,
  `ACCENT_STRONG_SOFT`, `TEXT_SOFT`), `SYN_*` syntax colours and `ANSI[16]`. A literal
  `0xrrggbb` still works in `c()`. `theme::alpha(tok, a)`, `theme::hex(tok)`, `theme::mix`.
  API: `theme::list()` (id, label, dark), `theme::current()`, `theme::pref()` (id or "system"),
  `theme::set(name, cx)` (id, label or "system"; redraws every window and re-themes
  gpui-component, its inputs, menus, scrollbars and editor highlighting). The choice is saved
  in `native-state.json` (`theme`). With none saved, the Tauri app's `orbit.theme` is read
  (read-only) from its WebKitGTK localStorage, else Nord. Palette: *Select Theme…*;
  self-test: `--theme <id>`. Fonts: Noto Sans (system sans) and Noto Sans Mono (system monospace).
- **Sidebar** (`src/sidebar.rs`, the only sidebar): brand; WORKSPACES with Dashboard, Code
  Review and each workspace (accent bar when its page is open, chevron to fold its sessions,
  saved as `ws_collapsed`; right click: Open workspace, New terminal, Open in editor, Open
  folder) with its sessions (status indicator, unread dot, minimized ones italic; editors as
  `repo/file`; right click: Open / Minimize / End session, or Open / Close) and RECENT
  SESSIONS (click resumes, × forgets); SESSIONS "+" (the New Session menu: OPEN IN a scope,
  then Terminal / Claude Code / Open Code / OMP) and folder scopes; REPOS with ↑/↓, dirty and
  "not cloned" badges (briefs re-read every 30 s) opening the repo page; GENERAL; the
  repos/groups footer. Dragged under 110 px it is the 64 px icon rail; the titlebar toggle hides it.
- **Nav pages**: Dashboard, Code Review, a repo page, Settings and Integrations are the React
  app's `navPage`: tabs kept off the strip (`Tab::is_nav`), one at a time; the app starts on
  the Dashboard. The strip only shows sessions/views then files (`is_file` = editors), hides
  when empty and on Settings.
- **Minimized sessions**: an agent tab's × (and middle click, Close Other/All Tabs) takes it
  off the strip; it keeps running and the sidebar lists it; showing it brings the tab back.
- **Focus**: activating a tab selects its workspace (`focus_workspace`), which drives the
  dock, the run widget and the bottom bar; nav pages have none.
- **Titlebar**: Orbit, sidebar toggle, back/forward, `titlebar_items` (run widget), the inbox
  bell (badge, popover with Mark all read / Clear) and the dock toggle.
- **Bottom bar** (`footer.usage-bar`, only with a workspace in focus): model chips with
  tokens, Claude 5h/Week limit bars, "N sessions · ws".
- **Dock**: Files / Find / Git icons. Files: the repo select and the tree of that repo
  (`FileTree::set_focus_root`), listing every entry as `list_files` does. Find opens Find in
  Files. Git: the repo's changes (open a diff; *Review all*) and commits.
- Self-test: `--window-size 1920x977`, `--theme`; probes `side-dashboard`, `review-prs`,
  `ws:<name>`, `chevron:<name>`, `session:<name>`, `recent:<name>`, `recent-forget:<name>`,
  `repo:<name>`, `folder:<label>`, `sessions-add`, `nsm:<row>`, `nav-settings`,
  `nav-integrations`, `tb-inbox`, `inbox-read`, `inbox-clear`, `dock-files|find|git`,
  `dock-repo`, `git-refresh`, `git-review-all`, `git-change:<name>`; `tab:<n>` counts strip
  positions. The dump has a `--- shell:` line (theme, focus, dock, minimized).

## Stage: packaging

### GPU backend

gpui's wgpu renderer (`gpui-pre-wgpu`, Linux and FreeBSD only) asked wgpu for Vulkan *and* GL,
which loads every vendor's Vulkan driver and every EGL stack. It now asks for **Vulkan only**, and
for **GL only when no hardware Vulkan adapter exists** (probed once at start). `WGPU_BACKEND`
(wgpu's own variable, e.g. `WGPU_BACKEND=gl`) forces a backend. gpui has no supported switch for
this, so `native/vendor/gpui-pre-wgpu` is the crates.io package with one function added to
`wgpu_context.rs`, wired in by `[patch.crates-io]`; `vendor/PATCHES.md` says what changed and how
to re-apply it on an upgrade. Windows (DirectX) and macOS (Metal) don't use the crate.

Idle (`--workspace add-items-skills`), PSS + SwapPss, max of 3 runs, MB:

| Renderer | Idle |
|---|---:|
| Before: Vulkan + GL | 159 |
| **Vulkan only (default now)** | **122** |
| Vulkan only, Intel ICD only (`VK_DRIVER_FILES=…/intel_icd.json`) | 62 |
| GL forced (`WGPU_BACKEND=gl`) | 140 |

The rest of the gap to the PoC is NVIDIA's Vulkan driver: the loader opens every ICD, so
`libnvidia-gpucomp`, `-rtcore` and `-glcore` (~46 MB) are mapped although the window renders on
the Intel GPU. A launcher can drop them with `VK_DRIVER_FILES` or `VK_LOADER_DRIVERS_DISABLE`;
doing it automatically means knowing the compositor's GPU before the loader runs, which was left
out (it would break NVIDIA-only and PRIME-offload setups if guessed wrong).

Checked: the GL path renders (forced, and naturally with `VK_DRIVER_FILES=/nonexistent.json`:
Mesa EGL and `libgallium` mapped, no Vulkan driver, first frame after 110 ms); the stage-1 gate
still passes on Vulkan (F12 on `Initialize`, 39:12 of `Game.h`, lands on `Game.cpp` 44:10).

### Tauri vs native (before the Tauri app was removed)

Same machine as *Measurements* (31 GB RAM, with 15 GB in swap during the runs). Both apps on a
scratch copy of the config (`ORBIT_CONFIG_DIR`), workspace `add-items-skills`, measured 15 s after
start. PSS + SwapPss per process tree, max of 3 runs, MB. "App" is the UI process plus, for Tauri,
`WebKitWebProcess` and `WebKitNetworkProcess`; terminal programs and clangd are apart.

| Scenario | Tauri | Native | Native / Tauri |
|---|---:|---:|---:|
| Idle, workspace selected | 457 | 124 | 27% |
| + tree expanded, `Game.h` and `Game.cpp` open | 581 | 138 | 24% |
| + 3 terminals running `top` | 582 (+6 `top`) | 140 (+9 shells) | 24% |
| clangd (same flags in both) | ~1,510 | 1,440–2,660 | |
| Start → first paint | 615–965 ms | 190–260 ms | |

Tauri was a release build on the system WebKitGTK 2.54.2, with the same tabs seeded and its tree
expanded through WebKit's remote inspector (no OS input); its first paint is the page's
`first-contentful-paint`. Its tree showed one repo (1,261 rows) against the native tree's four
(1,452 rows). clangd varies with how far `--background-index` has got.

### Packaging (Linux)

- `packaging/linux/orbit.desktop` (`StartupWMClass=Orbit`, the window's app id and the Tauri
  app's class, so docks match either) and the icons in `packaging/icons` (32–512 px, `.ico`, `.icns`).
- `scripts/package-linux.sh [--no-build]` writes `dist/Orbit-<version>-linux-<arch>.tar.gz`
  (`bin/orbit`, `share/`, `install.sh`) and, when `appimagetool` is found (`$APPIMAGETOOL` or `PATH`),
  `dist/Orbit-<version>-<arch>.AppImage`. The version is `ORBIT_VERSION`, else `native/Cargo.toml`'s;
  the binary is the workspace's `target/release/orbit-native`.
  It also writes `dist/Orbit-<version>-amd64.deb` (with `ar` and `tar`) and, when `rpmbuild` is
  found, `dist/Orbit-<version>-1.<arch>.rpm`: package `orbit`, `/usr/bin/orbit` plus a
  `/usr/bin/Orbit` link (the Tauri package's binary path).
  `install.sh` installs into `~/.local` (or `PREFIX`), points the entry's `Exec` at the binary and
  refreshes the desktop and icon caches; `--uninstall` removes it. Checked: the tarball, the
  `.desktop` (`desktop-file-validate`), install and uninstall into a scratch prefix, the AppImage
  (with the `appimagetool` inside Tauri's cached `linuxdeploy-plugin-appimage`) and the .deb's
  layout; the .rpm is built in CI only.
- The binary links only glibc, libgcc, `libxcb`/`libxkbcommon` (Vulkan, Wayland and fonts are
  loaded at run time), so the AppImage needs no bundled libraries. As with the Tauri release, build
  it on the oldest Ubuntu to support (glibc).

**CI** (`.github/workflows/native.yml`, on PRs, pushes to main and by hand; it blocks a PR):
Linux on `ubuntu-latest` runs `cargo build`, `clippy -D warnings` and `test` for the workspace
(the app and `orbit-core`), clippy for `tools/sign`, and the packaging, and uploads the tarball and
AppImage for a week; Windows and macOS run `cargo check -p orbit-native --all-targets` (macOS with
`gpui_platform/runtime_shaders`, so the runner needs no Metal toolchain). Caches use
`swatinem/rust-cache` with the root `target/`, one key per OS.

**Windows and macOS.** Checked here by cross-compiling (`x86_64-pc-windows-msvc`,
`aarch64-apple-darwin`; C dependencies stubbed, Metal shaders skipped, so type-checking only):
both pass `clippy --all-targets -D warnings`. One fix was needed: the terminal's primary
selection (`write_to_primary` / `read_from_primary`) exists on Linux only, so copy-on-select and
middle-click paste are Linux-only now. Nothing has been *run* on Windows or macOS yet.

### Release and in-app update

**Version.** `build.rs` sets `ORBIT_VERSION` at compile time: the env var when given (the release
sets it from the tag, `v1.2.3` → `1.2.3`), else `Cargo.toml`'s version. `orbit --version` prints it.

**Release** (`.github/workflows/release.yml`, on publishing a GitHub release): one `build` job per
OS, then `publish`. The version must be above the last Tauri release (0.1.17); `Cargo.toml` says 0.2.0.

| OS | Runner | Downloads | The in-app updater uses |
|---|---|---|---|
| Linux x86_64 | ubuntu-22.04 (glibc floor) | `Orbit-<v>-x86_64.AppImage`, `Orbit-<v>-amd64.deb`, `Orbit-<v>-1.x86_64.rpm`, `Orbit-<v>-linux-x86_64.tar.gz` | the AppImage, the .deb/.rpm (through `pkexec dpkg -i` / `rpm -U`), or the tarball's `bin/orbit` |
| Windows x86_64 | windows-latest | `Orbit-<v>-windows-x86_64-setup.exe` (NSIS, per user, no admin), `Orbit-<v>-windows-x86_64.zip` | the zip's `Orbit.exe` |
| macOS aarch64 | macos-latest | `Orbit-<v>-macos-aarch64.dmg`, `Orbit-<v>-macos-aarch64.app.tar.gz` | the `.app.tar.gz` |

Windows: the installer is for a first install and for Tauri installs (below); the zip is what the
app swaps in, so an update needs no installer run and no UAC. macOS is ad-hoc signed (no Developer
ID or notarization secrets): the first launch needs right-click → Open.
Scripts: `scripts/package-{linux,windows,macos}.sh`, `packaging/windows/installer.nsi`.

`publish` signs every download with `tools/sign` (minisign, the key and secrets the Tauri release
used: `TAURI_SIGNING_PRIVATE_KEY` and its password; the trusted comment names the version, which
the Tauri updater and Orbit both check), writes `latest.json` with `scripts/release-manifest.sh` and
uploads it all to the release.

**Tauri → native.** `latest.json` stays at the Tauri updater's endpoint
(`releases/latest/download/latest.json`) in its format, with the legacy release's platform keys,
so an installed Tauri Orbit offers the native release as an update and installs it with its own
updater (`tauri-plugin-updater` 2.12, which tries `<os>-<arch>-<bundle>`, then `<os>-<arch>`):

| Tauri install | Key | Gets | What happens |
|---|---|---|---|
| AppImage | `linux-x86_64-appimage` | the native AppImage | `$APPIMAGE` rewritten in place; relaunch runs it |
| .deb / .rpm | `linux-x86_64-deb` / `-rpm` | package `orbit`, newer | `pkexec dpkg -i` / `rpm -U` upgrades the package; `/usr/bin/Orbit` is kept as a link |
| NSIS | `windows-x86_64-nsis` | the setup exe | run with `/P /UPDATE /R`: silent, same folder (`$LOCALAPPDATA\Orbit` or the one in `HKCU\Software\nsx001220\Orbit`), same `Orbit.exe`, Start menu entry and uninstall key; starts Orbit |
| MSI | `windows-x86_64-msi` | the setup exe | the Tauri updater runs an exe as NSIS; the installer uninstalls the MSI Orbit (`msiexec /x`, UAC) and installs per user |
| .app | `darwin-aarch64-app` | `Orbit.app.tar.gz` | the bundle is replaced (same id `com.nsx001220.orbit`); relaunch reads `CFBundleExecutable` |

After that, Orbit updates itself from the same `latest.json`.

**In-app update** (`orbit_core::updates`, `src/pages/updates.rs`). `Target::detect` finds what to
replace: `$APPIMAGE`, the `orbit` package (an exe under `/usr` owned by dpkg or rpm), the
executable (tarball install, Windows) or the `.app` (macOS); a `target/{debug,release}` build
doesn't update. *Update* in the toast or *Install update* in Settings downloads next to the install
(curl, with progress), checks the signature against `updates::PUBLIC_KEY` (the Tauri app's key) and
that it was signed for that version, unpacks (tar; the system `tar.exe` on Windows), and replaces:
a rename over the file on Linux (the running process keeps its inode), the running exe renamed to
`Orbit.exe.old` first on Windows (removed at the next start), a directory swap on macOS, or the
package manager. Then *Restart to update* starts the new version and quits. `orbit --update` does
the same without a window. Test hooks: `ORBIT_UPDATE_URL`, `ORBIT_UPDATE_PUBKEY`.

**Verified** (Linux, scratch folders, a test key pair, a local HTTP server):
- Unit tests: version order, the manifest, the install detection, signatures (good, tampered,
  other key, other version), the replace (file, Windows rename dance, bundle), unpacking.
- `orbit --update`: a 0.1.0 build updated a stand-in AppImage and a tarball install to a 9.9.9
  build, which then printed `Orbit 9.9.9`; a tampered download and a wrong key were refused with
  the install untouched.
- In the app (self-test steps): Settings → *Install update* → *Restart to update* relaunched into 9.9.9.
- **Tauri → native**: the Tauri app built from the last Tauri commit (5329299) as an AppImage, with
  only its endpoint (`http://127.0.0.1:…`, `dangerousInsecureTransportProtocol`) and public key
  (the test key) changed, was served the native 0.2.0 AppImage (built with `package-linux.sh`,
  signed with `orbit-sign`, `latest.json` from `release-manifest.sh`). It showed "Orbit 0.2.0 is
  available"; its *Update* button (pressed through the WebKit inspector) downloaded, verified and
  rewrote its AppImage file with the native one, and relaunched: the native app drew its first
  frame from that same path.

Not run here: the .rpm build, the Tauri .deb/.rpm/NSIS/MSI/.app paths, and the Windows and macOS
packaging and self-update. Manual checks for those, with a real release (or a draft one):
- Windows: install the last Tauri Orbit (NSIS), start it, accept the update: Orbit restarts as the
  native app; `%LOCALAPPDATA%\Orbit\Orbit.exe` is native, one *Orbit* in Apps & features, the Start
  menu entry starts it. Repeat from the Tauri .msi: a UAC prompt removes it, then the same. Then
  publish a newer version and use *Install update* → *Restart to update*: `Orbit.exe.old` appears and
  is gone after the next start.
- macOS: install the Tauri `Orbit.app` in /Applications, accept the update: the bundle is replaced
  and relaunches as native (`/Applications/Orbit.app/Contents/MacOS/Orbit --version`). Then a newer
  release through *Install update*.
- Linux .deb/.rpm: install the Tauri package, accept the update (pkexec asks for the password),
  `dpkg -s orbit` / `rpm -q orbit` shows the new version, the menu entry starts the native app.

### Fixes in this stage

Self-tests on a scratch workspace (`ORBIT_CONFIG_DIR`, `ORBIT_WORKSPACE_ROOT`, a repo with a local
bare origin) unless noted:

- **Rename follows open editors.** Renaming `main.rs` → `app.rs` from the tree's menu turned the
  dirty tab into `api/app.rs` with the edit and the cursor (2:1) kept; renaming the folder `src` →
  `lib` moved both open editors, and `Ctrl+S` then wrote `lib/util.rs`. The tree emits
  `TreeRequest::Renamed`, and `OrbitApp::file_renamed` reopens each affected editor in its slot.
  Language servers now get `didClose` when an editor goes (closed tab or renamed file).
- **Diagnostics filter.** The editor applies Settings → Languages' *Errors only* and hidden codes
  to the server's diagnostics (build problems are never filtered), as the React editor does. On a
  file with clangd's `unused-includes` warning and an error: `⨯ 1 ⚠ 1` unfiltered, `⨯ 1 ⚠ 0` with
  the code hidden or *Errors only* in config, and toggling *Errors only* in Settings while the
  file is open changed the open editor from `⚠ 1` to `⚠ 0`. Unit test for the rule.
- **Tracker cards in New workspace.** Shortcut and Linear sources (marked "not connected", and
  refused with a hint, without a token), a search field (300 ms debounce, stale answers dropped)
  and the card list; picking a card fills the name (slug of the title) and branch (Linear's
  suggested branch, else `feat/<id>`), and the workspace is created with the card saved in
  `.workspace.yaml`. With a stub `curl` first on `PATH` and a scratch Shortcut token: Linear refused,
  Shortcut listed `sc-101`, `sc-102`; typing `login` made one request and listed `sc-102`;
  picking it and `api` created `fix-login-timeout` on `feat/sc-102` with `card: {kind: shortcut,
  id: sc-102, …}`. Probes: `create-source-shortcut|linear`, `create-card-search`,
  `create-card:<id>`.

## Gap list: what the Tauri app had that is not ported yet

Prioritized. "Must-have" means the owner's daily flow would miss it.

**Must-have**

1. **Run it on Windows and macOS.** It compiles for both, but GPUI's DirectX and Metal renderers,
   ConPTY terminals, paths and the agent hooks have never run. The team builds on Windows.
2. ~~**Release and update.**~~ Done (*Release and in-app update*); Windows and macOS untested.
3. **Agent workflow gaps.** OS notifications for sessions that need input; the Plan modal and
   PLAN.md progress (the owner's sessions start from a plan prompt), initial prompt injection;
   minimized agent tabs and session rename; the live agent feed.
4. **GitHub PR review.** Review threads and submitting a review, the Code Review / feature pages,
   PR checkout and *address review*; commit review. The local REVIEW.md flow is done.
5. **Themes.** Only Orbit Dark; the owner uses Nord. The six other themes are token tables
   (`src/lib/theme.ts`) and gpui-component takes a theme JSON, so this is mostly data.
6. **Find in the current file** (`Ctrl+F`): gpui-component's editor has search; it is unbound and
   untested here.
7. **Markdown preview** (PLAN.md, REVIEW.md, READMEs): gpui-component has a Markdown view.

**Nice-to-have**

- Workspace page: investigate/fix failing checks with AI, Race, review feedback; repo page compare
  and cherry-pick; the commit modal's inline diff; the multi-repo build modal.
- Ralph PRD writing and editing, run overrides, the custom prompt; per-OS build commands in the
  repo form.
- Editor: semantic tokens, document highlights, snippets, the "hide this diagnostic" quick fix,
  jumps inside a file in back/forward history; breakpoint conditions.
- Files: drag-and-drop move, "Add Files…", dropping a path into a terminal; the dock's Git panel;
  refresh on window focus; history entries of a renamed file still point at the old path.
- Folder scopes (`dir:<path>`) and the Folders card; kitty graphics; activity bar and brand icons.
- Choosing the compositor's GPU automatically (−60 MB on hybrid laptops, see *GPU backend*).

## Next stages

Ordered by dependency, with rough sizes (one focused agent-day ≈ 1 unit).

1. ~~**orbit-core extraction**~~: done (stage 2), except `pty` and `commands.rs`'s inline logic.
2. **Shell parity** (2): resizable panes, the activity bar and icons (Lucide is bundled), the
   status bar, toasts and notifications, the custom titlebar, back/forward history, persisted tab
   and session state.
3. ~~**Sessions**~~: mostly done (stage 3, above); left: minimized agent tabs, OS notifications,
   session rename, the "Open in" folder choice of the new-session menu, kitty graphics, the live
   agent feed. Originally: agent terminals (claude/opencode) with codenames, status from hooks and the
   spinner parser, resume, the new-session menu, the inbox. Plus terminal flow control and
   scrollback restore through `orbit-core::pty`.
4. **Editor completeness** (3): completion, signature help, code actions, references, document
   symbols, formatting and semantic tokens (providers exist in gpui-component), go to line, F8 next
   problem, the clangd setup banner, Markdown preview, and the Languages settings section.
5. ~~**File tree completeness**~~: done (files and search stage) except move/drag and "Add Files…";
   originally: create/rename/delete/move/drag, reveal, copy path, fs-watch
   refresh, file icons, and a tree-structured model (the flat list does an O(n) path search per
   folder load).
6. **Review** (4–5): mostly done (stage above: changes review, REVIEW.md notes, send-to-PR, F7,
   PRs, checks and logs); left: commit review, GitHub PR review with threads, address review.
7. ~~**Git and workspace flows**~~: mostly done (see *Stage: git and workspace flows*); left:
   compare and cherry-pick on the repo page, the commit modal's inline diff, the workspace page's
   Plan and Race. (Tracker cards: packaging stage.)
8. ~~**Run/Build/Debug**~~: done (see *Build / Run / Debug*); left: the multi-repo build modal,
   breakpoint conditions, a round breakpoint glyph (needs an editor gutter hook upstream).
9. ~~**Settings, Ralph, integrations, usage, artifacts, updates**~~: mostly done (see *Stage:
   settings, …*); left: writing/editing a Ralph PRD and its prompt, the themes, per-OS build
   commands in the repo form, installing updates.
10. ~~**Packaging**~~: done (see *Stage: packaging*): the Vulkan-only renderer, `.desktop`, icons,
    tarball and AppImage, native CI; the updater is done (*Release and in-app update*). What the Tauri app had and this one
    does not yet is in *Gap list*.

## Feature parity checklist

Status of everything the React app did: **done**, **partial** (with what's missing) or **—**
(not started). Files are the React sources, in the history before the Tauri app's removal.

### App shell & layout
- [ ] partial: main area with tabs, sidebar and focused workspace (`src/App.tsx`). Tab kinds: terminal, editor, diff, review (changes, pull requests).
- [ ] partial: tab kinds: changes (review stage), dashboard, workspace and repo pages (git flows stage) are done; reviews, settings, integrations, commit, pr, feature, ralph are not (`src/App.tsx`)
- [x] done: custom titlebar (client-side decorations; gpui-component's `TitleBar` draws the window controls and moves/maximizes the window): sidebar toggle, back/forward, workspace switcher, slots for the run widget and inbox, files-panel toggle (`WindowControls.tsx`)
- [x] done: back/forward history: tab switches and cross-file jumps, with the cursor of each file; closed files reopen, closed terminals are skipped; `Alt+←/→`, mouse side buttons, titlebar arrows (`src/lib/navHistory.ts`). Jumps inside one file are not recorded yet (the editor emits no event for them).
- [x] done: resizable sidebar (snaps to icons below 110 px), files dock and bottom panel; double click resets; sizes and hidden/open state persist (`PaneResizer.tsx`, `SidebarResizer.tsx`)
- [x] done: persisted state: open workspace, editor and diff tabs (preview flag, cursor), active tab, pane sizes, restored on start. Terminal tabs are not restored (Sessions stage).
- [x] done: command registry and keymap; Find Action (`Ctrl+Shift+A`, `src/lib/commands.ts`) is Search Everywhere's Actions tab
- [x] done: bottom panel with Build, Run, Debug and Problems tabs (see *Build / Run / Debug*)
- [x] done: crash log: a panic hook writes `<config dir>/native-crash.log`; the next start toasts it (`ErrorBoundary.tsx`). No in-app recovery: a panic ends the process.
- [x] done: Dashboard page: workspace cards with status summary, onboarding, the repositories with their brief (`src/pages/DashboardPage.tsx`). No context menu, Ralph or editor/folder buttons.
- [ ] partial: ConfirmDialog and ContextMenu (`src/overlay.rs`, keyboard: ↑/↓/Enter/Esc). Skeletons, Select, CheckBox, PathInput, Tooltip not yet (gpui-component has equivalents)
- [ ] partial: icons. File-type icons in the tree (`FileIcons.tsx`), tab icons (`Icons.tsx`), Lucide for the titlebar and toasts. No activity bar or brand icons yet (`BrandIcons.tsx`).
- [ ] — Arrow-key list navigation helper (`src/lib/arrowNav.ts`); only the file tree has key navigation
- [ ] — Markdown rendering (`SafeMarkdown.tsx`, `MarkdownPreview.tsx`); gpui-component has a Markdown view

### Workspaces & sidebar
- [ ] partial: workspace list from `config.yaml` / `.workspace.yaml`, with sessions, status indicators, recent sessions, repos (`src/App.tsx`, `StatusIndicator.tsx`). No variant (race) grouping beyond the sort, no sidebar width animation.
- [x] done: Create workspace: blank (manual), from an existing branch, or from a Shortcut/Linear card (searched, pre-fills name and branch, saved as the workspace's card), groups, base branch menu, linked repos noted (`WorkspaceCreateModal.tsx`)
- [ ] partial: Workspace detail page: delivery flow, repos with badges and pull, PRs with check aggregates, remove (`WorkspaceDetailPage.tsx`). No plan, race, usage, investigate/fix checks with AI, review feedback.
- [x] done: Add repositories (`AddReposModal.tsx`)
- [x] done: Branch drift banner: switch back, stash and switch, auto-switch (`BranchDriftBanner.tsx`)
- [ ] — Folders card (`FoldersCard.tsx`) and folder scopes `dir:<path>` (`src/lib/folderScope.ts`)
- [ ] — Open in an external editor / reveal folder
- [x] done: Workspace pull (fast-forward from a repo row) and status summary (dashboard, delivery flow)
- [ ] partial: AI usage as a tool tab per workspace (`UsageBar.tsx`); Race (`Race.tsx`) not ported
- [ ] — Plan modal and PLAN.md progress (`PlanModal.tsx`, `PlanProgress.tsx`)
- [x] done: Integrations page: Shortcut, Linear, Figma tokens, connect / disconnect (`IntegrationsPage.tsx`)
- [x] done: open the workspace or a repo in VS Code / Zed, reveal the workspace folder

### Repos / worktrees
- [x] done: Settings → Repositories, folders, repo form (inline), GitHub repo picker, local clones, groups (`ReposSection.tsx`, `FoldersCard.tsx`, `RepoFormModal.tsx`, `GithubRepoModal.tsx`, `GroupsSection.tsx`). Per-OS build commands are kept, not edited.
- [ ] partial: Repo page: branches (switch, create, delete), pull, push/publish, commit, stash, history (undo, revert), stashes, a paused operation, prune (`RepoPage.tsx`). No compare or cherry-pick.
- [ ] partial: repo briefs on the dashboard and the sidebar, re-read every 30 s (`src/lib/useRepoBriefs.ts`); no background fetch timer

### Sessions / agents
- [ ] partial: new session (shell, Claude Code, Open Code, OMP in the current scope) and codenames (`NewSessionMenu.tsx`, `src/lib/names.ts`), rename. No "Open in" folder/repo picker.
- [x] done: agent status from spinner lines and Claude hooks, in tab titles and the sidebar (`src/lib/agentStatus.ts`, backend `agent_hooks.rs`)
- [ ] partial: resume claude/opencode sessions (Recent per scope, restart with `--resume`). No initial prompt injection (`TerminalPane.tsx`), minimized agent tabs as `App.tsx`.
- [ ] — Live agent feed (`AgentFeed.tsx`)
- [ ] partial: Ralph view: plan or repo PRD, stories, start (iterations, push) / pause / stop, run state, live feed, past runs (`RalphView.tsx`, `RalphRunModal.tsx`). PRD writing and editing (`RalphPrdModal.tsx`), run overrides of agent/model, the custom prompt are not ported.

### Terminal
- [x] done: PTY terminal on `orbit_core::pty` with spawn at the real size, write, resize, 10k scrollback, 256/true colour, cursor shapes, OSC title, bracketed paste, alternate-screen wheel, flow control, scrollback restore after restart and forget on close (`TerminalPane.tsx`)
- [x] done: selection (drag, word, line), copy (`Ctrl+Shift+C`, primary on select), paste (`Ctrl+Shift+V`, `Shift+Insert`, middle click)
- [x] done: mouse reporting to TUIs (X10/normal and SGR; click, drag, motion, wheel)
- [x] done: overlay scrollbar over the scrollback (xterm's: fades in on scroll or hover, wider and brighter on hover; drag, track click pages; none in the alternate screen)
- [x] done: kitty graphics: Unicode placeholders (Claude Code) and direct placements; `t=d` chunked, `t=f`/`t=t` files, PNG and raw RGB(A), `o=z`, `a=T`/`t`/`p`/`d`/`q` (`src/lib/kittyGraphics.ts`, `src-tauri/src/term_image.rs`)
- [x] done: theme-driven ANSI colours (every theme)

### File tree / right dock
- [x] done: file tree with lazy background loads, `.gitignore`, symlinked repos, keyboard navigation (arrows, Home/End, Enter, F2, Delete), single click previews, double click or Enter keeps the tab; follows the active file; context menu: new file/folder, open, rename, copy path / relative path, reveal in file manager, open in terminal, delete to the Trash (`FileTreePanel.tsx`). Not ported: drag-and-drop move, "Add Files…" (import), dropping a path into a terminal. A rename moves open editors (unsaved text and cursor kept).
- [x] done: auto-refresh on disk changes: open folders re-read (expanded ones stay expanded), unmodified editors reload; `build*/` and `.cache/` changes ignored (`src/lib/useFsChanges.ts`). No refresh on window focus yet.
- [ ] partial: Files / Find / Git dock toolbar, repo select, Git panel with changes and commits (`GitPanel.tsx`); no commit review from the panel

### Tabs
- [x] done: preview tabs (reuse the preview slot; editing or double click keeps it) (`src/lib/previewTabs.ts`)
- [x] done: sessions and files groups with a divider, dirty dot, `Ctrl+W` closes the active file tab (refused when unsaved; `Ctrl+Shift+W` discards)
- [x] done: definitions in other files open as editor tabs
- [x] done: tab context menu as the React app (Close, Keep Open, Close Other Files, Close Files to the Right, Close Saved Files, Close All Files, Close Other Tabs, Close All Tabs; unsaved files stay open with a toast), middle click closes, unsaved-changes dialog (Save / Don't Save / Cancel)
- [x] done: rename session tabs (double click or the tab menu; also the sidebar row's menu)

### Editor
- [x] done: code editor with tree-sitter highlighting (C, C++, Rust, TS/TSX, JS, JSON), line numbers, undo/redo
- [x] done: `Ctrl+S` save, dirty state
- [x] done: `Ctrl+G` go to line, `F8`/`Shift+F8` problems, status bar (problems, Unsaved, Ln/Col and selection, LF/CRLF, indent, language, LSP chip with progress and restart) (`EditorPane.tsx`)
- [x] done: breadcrumb; the file opens its outline, folders reveal in the tree
- [x] done: clangd setup banner (missing compile DB, CMake with presets, restart clangd)
- [x] done: symbol search in project (`Ctrl+T`) and in file (`Ctrl+Shift+O`) (`SymbolSearch.tsx`)
- [x] done: reload when changed on disk (unmodified editors; the cursor keeps its line)
- [x] done: Markdown editor/preview toggle for `.md` files (`MarkdownPreview.tsx`): the file bar's Editor / Preview buttons (and *Open Markdown Preview* in the palette) swap the editor for gpui-component's GFM view in the theme's colours, with highlighted code blocks; it follows the buffer and the disk (debounced) and keeps its scroll. Web links open in the browser, relative links (`../src/x.rs#L12`, `/root/path`) open in Orbit, `#heading` scrolls; images load from the file's folder, data URLs and the web (curl). `src/editor/markdown.rs`; the dump prints `markdown:` and the rendered text, probes `md-mode:editor|preview`, `md-preview`.

### LSP
- [x] done: client over stdio, one server per (repo, language), started on demand by `orbit_core::lsp` with the Tauri app's server choice and config (`src/lib/lsp/client.ts`, `manager.ts`)
- [x] done: path mapping for symlinked repos (`src/lib/lsp/paths.ts`)
- [x] done: definition (F12, Ctrl+click), hover, diagnostics
- [x] done: references, implementation, type definition, document and workspace symbols, completion, signature help, code actions (with `workspace/applyEdit`), formatting, rename across files, `$/progress`, restart
- [ ] — declaration, document highlights, semantic tokens, snippets, completion resolve
- [ ] partial: servers for Python, Go, C#, Lua are mapped like C++/Rust/TS (orbit-core's table), untested (only clangd here)
- [ ] partial: Languages settings (server per language, custom command, enabled, errors only, hidden codes, running servers with log and stop) (`LanguagesSection.tsx`). The editor applies the diagnostics filter (errors only, hidden codes), live; no "hide this diagnostic" quick fix yet.

### Search
- [x] done: Search Everywhere (double Shift toggles, `Ctrl+Shift+A` on Actions): tabs All/Files/Symbols/Actions/Text with Tab/Shift+Tab, fuzzy-ranked files, `workspace/symbol` over the workspace's running servers, registry actions, text through orbit-core's search (debounced), "more ›" section headers (`SearchEverywhereModal.tsx`, `src/lib/fuzzy.ts`, `src/lib/commands.ts`)
- [ ] partial: Find in Files (`Ctrl+Shift+F`): case/words/regex toggles (and Alt+C/W/X), repo chips, file mask, results grouped by file with the hits highlighted, Enter opens the match selected (`FindInFiles.tsx`). No live preview pane; the Tauri app has no replace either.
- [ ] partial: find within a file. gpui-component's editor has search; it is untested and has no binding here.

### Review / diff / PR
- [x] done: diff tab for one file's working-tree changes (untracked and deleted files too), split/unified, unchanged lines folded, F7/Shift+F7 next/previous change (`ReviewPane.tsx`, `useDiffNav.ts`). No commit diffs yet.
- [x] done: changes review across repos: changed files per repo with +/− and open-note counts, refreshed from disk every 3 s; each file opens as a diff tab (`ChangesReview.tsx`). The React page shows every diff in one scrolling list; here each is a tab. No "viewed" checkboxes.
- [x] done: local review notes in REVIEW.md (same file and format as the Tauri app, through `orbit_core::notes`): `+` beside a line or a selection (or *Add Review Note on Selected Lines*) leaves one, notes show under their lines and follow moved code (`anchorNote`), resolve/reopen, reply, edit, delete, show/clear resolved, the notes list, *Fix N notes with agent* (an open agent session or a new one), *Send to PR…* (`useReviewZones.tsx`, `src/lib/notes.ts`, `SendToPrModal.tsx`). Replies are paragraphs appended to the note (`Reply: …`), since REVIEW.md has no threads. Note bodies are plain text, not Markdown.
- [ ] — Commit review (`CommitReviewPane.tsx`)
- [x] done: GitHub PR review threads (reply, resolve, edit, delete), pending comments and submit, address review with an agent. Code Review page, feature page and PR checkout are tracked elsewhere (`PrReviewPane.tsx`, `ReviewThreads.tsx`, `SubmitReview.tsx`, `CodeReviewPage.tsx`, `FeaturePage.tsx`, `PrCheckoutModal.tsx`, `AddressReview.tsx`)

### Git operations
- [ ] partial: PRs (`PrsModal.tsx`): the workspace's open PRs and saved PRs' live state, create PRs for the repos without one (title from the branch or *Draft with AI*, description), into the workspace base.
- [x] done: commit (files, partial commits, AI drafts, discard), push (force with lease, dropped repos, open PR note), rebase (conflicts, resolve with AI, abort) and squash-and-merge flows (`CommitModal.tsx`, `PushModal.tsx`, `RebaseModal.tsx`, `MergeModal.tsx`). The commit flow opens diffs as tabs instead of a side pane.
- [ ] partial: checks: list per PR with the aggregate, failed-check logs (the tail the AI gets), re-run failed jobs. No investigate/fix with AI; discard and sync branch not ported.

### Run / Build / Debug
- [x] done: run widget with configurations (all repos of the workspace) and CMake presets, remembered per workspace, `Ctrl+F9`/`Shift+F10`/`Shift+F9`/`Ctrl+F2` (`RunWidget.tsx`, `src/lib/runStore.ts`)
- [x] done: bottom panel: build output with `file:line` links, run terminal (cwd, args, env), problems (GCC/Clang/MSVC/ld, also as editor diagnostics with source `build`), debug (`BottomPanel.tsx`, `src/lib/problems.ts`)
- [x] done: discovered CMake executables (File API), Edit Configurations (cwd, env, args, project/local file), Build All split button (`Ctrl+Shift+F9`)
- [ ] — Multi-repo build modal (`BuildModal.tsx`)
- [x] done: DAP debugger: session (gdb `-i dap` / lldb-dap), gutter breakpoints (click, `Ctrl+F8`, persisted), paused line, threads, call stack, lazy variables, console with evaluate, `F9`/`F8`/`F7`/`Shift+F8`, symlink path mapping (`src/lib/dap/*`, `DebugView.tsx`). lldb-dap is wired but untested (not installed here).

### Settings / themes
- [x] done: Settings page with its filtered section list and every section: Repositories, Groups, AI, Languages, Appearance, Health, Updates (`SettingsPage.tsx`, `AiSection.tsx`, `AppearanceSection.tsx`, `HealthSection.tsx`, `UpdatesSection.tsx`). Appearance shows Orbit Dark only.
- [x] done: update check at start, hourly and on demand, with a toast once per version (`src/lib/updater.ts`), and installing it (*Release and in-app update*)
- [ ] partial: themes. All seven of `src/lib/theme.ts` as live tokens (`theme::set`), saved, defaulting to the Tauri app's choice; the Appearance picker belongs to the settings page.

### Notifications
- [x] done: toasts (success/error/info, auto-dismiss, at most four, ×) (`Toast.tsx`)
- [ ] partial: the inbox of agent sessions (finished / needs attention, unread until seen) in the sidebar (`Inbox.tsx`). No OS notifications or Ralph items.

### Backend services
- [x] done: the backend is shared through `crates/orbit-core` (config, workspaces, git, GitHub, LSP/DAP processes, watcher, builds, run configs, agents, Ralph, review, search, notes, files); the native app uses its workspace list and LSP manager
- [ ] partial: native UI writes state through core: workspaces (create, add repos, remove), commits, pushes, rebases, merges, branches, stashes, REVIEW.md notes, PRs; config editing not yet
- [x] done: FS/git watcher events in the native UI (`orbit_core::watch::watch` with a channel sink; the tree and editors)
- [x] done: run configs (`.orbit/run.json`, with `run.local.json` and CMake presets) through `orbit_core::run`
- [x] done: PTY registry, scrollback and flow control in core (`orbit_core::pty`)
