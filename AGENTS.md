# AGENTS.md

Project: **scribe** — a focused TUI editor for long-form prose stored as ODT in Nextcloud.

Read this before changing behavior. This file records the design decisions that are easy to break.

## First commands

```bash
cd ~/projects/scribe
cargo test
cargo fmt
cargo build --release
scribe help
```

Install locally:

```bash
cargo install --path . --force --locked
```

## Project map

```text
src/main.rs       CLI, login wizard, terminal setup
src/app.rs        TUI state, event loop, rendering, autosave, conflict handling
src/editor.rs     document cursor, editing, wrapping, pagination, undo, smart quotes
src/ai.rs         AI writing check: config, OpenAI-compatible client, prompt
src/brief.rs      whole-book chapter brief prompts, parsing, local cache, rendering
build.rs          embeds the git tag / version into the binary
src/model.rs      Book / Chapter / Para / styled characters, counts
src/odt/mod.rs    ODT read/write, style resolution, unsupported-content refusal
src/nextcloud.rs  WebDAV client and Nextcloud Login Flow v2
src/spell.rs      Hunspell-backed spelling check
src/lock.rs       sidecar file locks, kick protocol, lock watcher
src/backups.rs    backup ring under ~/.cache/scribe/backups
src/config.rs     credentials/config paths
assets/template.odt  embedded new-document template
```

Hidden debug commands:

```bash
scribe inspect book.odt
scribe roundtrip in.odt out.odt
```

## Hard invariants

### ODT format

- **ODT only.** Do not add DOCX support or conversion.
- Existing ODT files are edited **in place**: preserve `styles.xml`, `settings.xml`, `meta.xml`, `META-INF/manifest.xml`, page layout, fonts, and original automatic styles.
- Preserve the original ODF version. `content.xml` must not be written as `office:version="1.3"` into a 1.2 package. `OdtDocument::odf_version` controls this.
- Unsupported body blocks are refused: tables, images/frames, lists, sections, footnotes, comments, tracked changes, hyperlinks, fields, drawings.
- Unsupported top-level elements are refused too. Only `office:font-face-decls`, `office:automatic-styles`, and `office:body` are allowed.
- The ODT zip must keep `mimetype` as the first, uncompressed entry.
- New documents use `assets/template.odt`: Letter, 1-inch margins, Title 28pt Arial, H2 16pt, Normal 12pt Book Antiqua, justified, 1.27cm first-line indent.
- First chapter uses `MydocsFirstChapter` with `fo:break-before="auto"`. Chapters 2+ use `MydocsChapter` with `fo:break-before="page"`.
- Automatic styles written by us are named `MydocsTitle`, `MydocsFirstChapter`, `MydocsChapter`, `MydocsSubheading`, `MydocsBody`, `MydocsBodyLeft/Center/Right`, `MydocsSubheadingLeft/Center/Right/Justify`, `MydocsBold`, `MydocsItalic`, `MydocsUnderline`, `MydocsStrike`. On read, `strip_mydocs_styles` removes old copies before re-adding them.
- Character decorations are composed by nesting single-property spans, not by generating one style name per bold/italic/underline/strike combination.
- `detect_refs` must resolve `Mydocs*` styles back to their base parent styles. Never allow a `Mydocs*` style to become its own parent; `valid_ref` guards against this.
- Paragraph style detection is heuristic: `text:h` level, outline level, style names, then font-size fallback (>=20pt H1, >=14pt H2). Outline levels 1-6 and `Heading 1/2/3` names are recognized; levels 3+ become in-chapter H3 subheadings. The sample ODT has no outline levels, so font-size fallback matters.
- `<text:line-break/>` is preserved as a `'\n'` character inside a paragraph; it is not a paragraph split.
- Save atomically. Local files use temp+persist. Cache/backup writes are atomic too.

### Editor / TUI

- Mark/selection only. `Ctrl+Space` sets the mark at the cursor; moving extends the live selection; `Ctrl+Space` again finalizes it and opens the Selection popup (Cut/Copy/Paste/Bold/Italic/Underline/Strikethrough/Delete/None). `Esc` in the popup keeps the selection and closes it. After finalizing, a cursor move clears the selection and moves normally. `Delete`/`Backspace` removes the selection, typing replaces it, and inline style actions apply to it. Selection is limited to the current chapter (switching chapters clears it).
- Clipboard is **app-internal only**; never use the system clipboard. `Ctrl+X`/`Ctrl+C`/`Ctrl+V` (also Edit menu and the Selection popup) cut, copy, and paste an in-memory `ClipText`. Copy keeps the selection. Cut deletes it in one undo step. Paste replaces an active selection and preserves character styles and paragraph breaks. Terminal bracketed paste still inserts plain text via `insert_text`.
- Text width: `min(settings.max_width, terminal_width - 4)`. `max_width` defaults to 120 and is adjustable in `Tools → Configuration` (40–240 columns); it lives in `settings.toml` and is applied live and on `Esc`-cancel restored. Page height: `terminal_height - 2` (one row menu bar + one row status).
- Viewport scrolling uses 75% steps with a 25% overlap (`scrolled_view_start`). Logical page counts still use full page-height blocks; `page_start` is the viewport top, not `page * page_height`.
- The top menu bar is always visible. `F9` focuses it and opens the first menu; `←`/`→` switch menus, `↑`/`↓` move between enabled items, `Enter` runs, and `Esc`/`F9` closes. Menu actions must call the same `action_*` methods as the shortcuts; never duplicate command logic in the menu path.
- Notes sidecar: `F7` (or `Tools → Notes`) toggles a second in-memory document session. The path is `<document>.notes.odt` (append the suffix; do not replace the original extension). A missing notes file is created automatically as a blank document; do not mirror the book's chapters or seed section headings. Park both `Editor` instances in `DocMemory` so cursor/undo state survives switching; flush the outgoing document before swapping. Notes must not update `last_file` in `credentials.toml` and do not acquire their own lock.
- Find: `F3` (or `Edit → Find…`) opens a one-line status-bar prompt. Typing edits the query; `Enter` searches from the cursor, `F3` finds the next match, and `Esc` closes the prompt while leaving the cursor at the last match. Search is always case-insensitive, runs over the whole active document, wraps at the end, never crosses paragraph boundaries, and treats soft line breaks as spaces. The query is capped to the available status-bar width and never scrolls. There is no replace. Reset search state whenever the active document changes.
- Page background is the theme's `page_bg` with dim `│` rules on both sides. Do not reduce the document text width for the rules; they sit outside the text area.
- Cursor is a **drawn block** using the theme's `cursor_bg`/`cursor_fg`. The native terminal cursor is hidden in `run_tui`. Do **not** call `frame.set_cursor_position` for the editor/prompt cursor again: that causes double inversion on block-cursor terminals and makes the cursor look like only a character color change.
- A marked range paints the theme's `selection_bg` behind its characters and shows words and characters (`SEL 5w · 23c`) in the status bar. The selection popup shows the same counts. The cursor block still draws over the endpoint.
- Cursor must always stay in the viewport after moves, edits, page flips, chapter jumps, and resize.
- `Ctrl+L` requests a full terminal clear + redraw. External processes writing to the TTY can corrupt ratatui’s diff and persist garbage; `Ctrl+L` is the recovery path.
- The main loop polls every 250 ms but **only draws when something changed**. Input events, `drain_net`/`drain_lock`/`drain_ai`, and `tick` return whether they changed UI state. Do not reintroduce an unconditional `terminal.draw` in the idle loop; it wakes the CPU continuously and drains laptop batteries.
- Browser launches during login must detach stdio to `/dev/null` and not wait. Firefox/Glean logs inheriting the TTY will corrupt the TUI.
- Help is `Alt+H`; `F1` is kept only as a fallback. Do **not** bind `Ctrl+H` — terminals send it as Backspace. Word deletion is `Ctrl+W`, not `Ctrl+Backspace`. `F9` is reserved for the menu bar. `F8` is reserved for the AI writing check. `F2` is reserved for the whole-book chapter brief. `Alt+A` opens About (also `Help → About scribe`).
- The About overlay shows the version, `CARGO_PKG_AUTHORS` (name + email), `CARGO_PKG_REPOSITORY`, and `CARGO_PKG_LICENSE`. The version comes from `SCRIBE_VERSION`, set by `build.rs` from `git describe --tags --always --dirty` (or the `SCRIBE_VERSION` env var), with `CARGO_PKG_VERSION` as the fallback when git metadata is unavailable. Do not hardcode it. Keep personal infrastructure details (Nextcloud domain, SSH hosts, IPs) out of it.
- Nextcloud is optional. `scribe open FILE.odt` and `scribe FILE.odt` must never require credentials. With no saved credentials, the no-argument first-run menu offers Nextcloud login, a local `.odt`, and quit; do not force Nextcloud login.
- Italic is `Alt+I`; most terminals send `Ctrl+I` as Tab. Bold is `Ctrl+B` or `Alt+B`.
- Smart quotes apply only to **typed** characters via `insert_typed_char`. `insert_text` (paste) must not convert quotes.
- Auto-capitalization also applies only to **typed** characters. A lowercase letter is uppercased at a paragraph start or after `.`, `!`, or `?` plus whitespace, looking through opening quotes/brackets; pasted text is never rewritten. A closing `”` suppresses it, because the next word usually continues the sentence (`“orada mısın?” diye sordu`). Turkish dotted `i` uppercases to `İ`, not ASCII `I`.
- Consecutive typing is grouped into word-sized undo steps: do not restore a snapshot per keystroke. `insert_char` starts a new step after a cursor move, a selection replacement, or at the start of a new word; newline and paste stay separate steps.
  - Opening `"` → `“`, opening `'` → `‘` at start/after whitespace/after `( [ { — – / \ |`.
  - Everything else closes: `”` / `’`, including after comma, period, `!`, `?`, `)`, and inside words (`Anette’nin`).
  - Chapter/book title prompts use smart quotes; file-name prompts do not.
- Bold/italic toggles the word under the cursor, or sets pending style for the next text. `B*` / `I*` in the status bar means pending.
- Status bar totals include the book title, chapter titles, and body. Page counts are **terminal pages**, not printed ODT pages.
- `[TDR: ch%/book%]` is the dialogue share of body words (inside `“…”` or an ASCII `"…"` pair) for the current chapter and the whole book. The book title, chapter titles, and H3 subheadings are excluded from both numerator and denominator; the quote state carries across paragraphs within a chapter, and single quotes are not dialogue. It is a text statistic, not a page/print measure.
- The status bar shows the local **date and time** (`YYYY-MM-DD HH:MM`) right-aligned when it fits beside the left content; if only one fits, show the **time alone** (`HH:MM`). Below 30 columns it stays clock-free. Reserve the right columns so the clock never overlaps the left side, and redraw only when the minute changes (do not add a per-second clock tick).
- Colors come from `src/theme.rs` palettes (Monokai, Nord, One Dark, Paper, Gruvbox Dark, Dracula, Tokyo Night, Catppuccin, Solarized Dark, Solarized Light). Rendering code must use `self.palette` roles rather than hardcoded colors. New color roles must be added to every theme. Theme tests require distinct surface colors and readable light/dark contrast; light themes are not limited to Paper.

### AI writing check

- `F8` (and `Tools → Check writing (AI)…`) checks the **current chapter only**. Do not check the whole book or silently change scope.
- **The AI never edits automatically.** Suggestions are inert until the user presses Enter/A on one. That path must call `Editor::replace_span`, which verifies the exact `original` text, replaces only that span, preserves surrounding text and bold/italic, and pushes a normal undo snapshot.
- The system prompt in `src/ai.rs` is intentionally conservative. Do not weaken it. It must not rewrite or "improve" prose, change style/tone/voice/rhythm/word choice, suggest synonyms, flag deliberate fragments, dialogue, dialect, slang, names, or artistic capitalization, or translate. Awkward-but-valid sentences are not reported.
- Turkish and English are supported. `language = "auto"` lets the model detect the text; `tr`/`en` pin it.
- Suggestions are anchored by an exact, **unique** substring match inside the stated paragraph. Never guess offsets. Ambiguous or missing matches are dropped; after an apply, remaining suggestions are re-anchored with `ai::reanchor`.
- If the chapter text hash changes while a request is in flight, or the chapter is switched, discard the result. Never apply suggestions to text they were not computed from.
- The request runs on a worker thread and reports through an `mpsc` `AiEvent` channel, like `NetEvent`. Do not block the event loop or add an async runtime.
- Long chapters are split at paragraph boundaries (currently ~12k chars) and merged. Paragraph indices are global, so do not renumber per chunk.
- Config is `~/.config/scribe/ai.toml`, mode `0600`, separate from Nextcloud credentials. `SCRIBE_AI_API_KEY` / `SCRIBE_AI_BASE_URL` / `SCRIBE_AI_MODEL` override it at runtime. Never commit or log the key or chapter text.
- The panel is a bottom drawer above the status bar. The editor viewport must shrink by the panel height so pagination and cursor stay correct. Do not overlap the status bar.
- The panel is modal while open. `Esc`/`F8` closes it, `R` re-checks, `D`/`X`/`Delete` dismisses, `Enter`/`A` applies. `↑`/`↓` moves between suggestions; `←`/`→` horizontally scrolls a long selected row (the detail message wraps). `Ctrl+Z`/`Ctrl+Y` undo/redo and close the panel.
- Dismissing removes a suggestion from the current result set only; a fresh check may show it again.
- AI failures (missing config, HTTP error, malformed JSON) are non-fatal and must never affect saving, locking, or the book model.

### Ask AI

- `F4` (and `Tools → Ask AI…`) asks a free-form question about the active **selection** when one exists, otherwise about the **current chapter**. `Tab` in the prompt toggles selection/chapter when a selection exists.
- The answer is a **temporary read-only conversation buffer in the editor area**, toggled with `F6`. It is not an `Editor`, not an ODT document, and is never saved or auto-inserted. Do not turn it into an editable document session.
- Keep `ask`, `ask_job`, and `ask_view` separate from the `ai_panel` check state. `F6` must work while a request is pending. A new question from the document replaces the old conversation; opening another file, switching to notes, or clearing the document session must call `clear_ai_answer`.
- Follow-ups: pressing `F4` while viewing a **ready** answer opens a follow-up prompt instead of starting over. Follow-ups append to the same conversation and are sent with the same stored source snapshot plus all previous question/answer turns. `F4` while an answer is pending does not open a prompt; a failed turn must be retried with `R` before following up.
- The request runs on the existing AI worker pattern (`AiEvent::AskDone`) and is ignored when its job id no longer matches `ask_job`.
- `R` retries the last turn using the stored `AskAnswer.source` snapshot and the earlier completed turns, not from the current cursor, so a retry asks the same question about the same passage and conversation.
- The ask prompt in `src/ai.rs` is plain text and must not be turned into the JSON copy-editor prompt. It answers questions and must not rewrite prose unless explicitly asked. Follow-up chat messages must keep the original source prompt as the first user message, then prior assistant/user turns, then the follow-up question.
- Answer selection: the answer view has its own cursor (drawn block, themed `cursor_bg`/`cursor_fg`) and logical-line selection, not an `Editor`. `Ctrl+Space` starts/finalizes a mark, cursor movement extends it, `Ctrl+C` copies the selected text into the app-internal `ClipText` (never the system clipboard), and `Esc` clears the selection before a second `Esc`/`F6` closes the view. Wrapped display rows must map back to logical lines so soft wraps do not become paragraph breaks or lose spaces on copy. Like the editor, moving after a finalized mark clears the selection.
- While `ask_view` is active, editing keys, search, and the menu are disabled; cursor movement/selection, copy, scrolling, `R`, `Esc`/`F6`, and the global redraw/help/config keys run. `F6` and `F4` are handled before the answer-view handler.

### Chapter brief (AI)

- `F2` (and `Tools → Chapter brief (AI)…`) sends **each chapter separately** to the configured AI endpoint. Do not send the whole book in one request or check only the current chapter.
- Each chapter analysis returns only character names, probable time period/setting, and places. The final brief must include every chapter, including empty chapters and per-chapter failures; AI errors are non-fatal and never affect saving, locking, or the book model.
- Long chapters are truncated (not split) so one chapter produces one request. Empty chapters skip the request.
- Local-only cache under `~/.cache/scribe/briefs/<book-name>-<hash>/brief.json` (mode `0600`, directory `0700`), keyed by the document's local/remote (or notes) identity and a hash of the chapter heading+body. Never cache remotely.
- Reusing the cache must skip the AI request for unchanged chapters. Cache writes are atomic and may prune stale chapter hashes; corrupt or older-version cache files are treated as empty.
- Clearing the cache is all-or-nothing for the active book: `C` in the brief view or `Tools → Clear brief cache (all chapters)` removes every chapter's cached data at once, never a single chapter. Cancelled/closed brief jobs must not overwrite a cleared cache.
- The brief view is a temporary read-only buffer in the editor area, not an `Editor` and not part of the document. It is never saved or inserted. While `brief_view` is active, editing keys, search, and the menu are disabled; scroll keys, `R` (retry, reusing cache), `C` (clear cache), `Esc`/`F2`, and global redraw/help/config/quit keys work.
- Progress shows per-chapter pending/running/cached/done/error state before the final brief replaces it. `F2` cancels/closes an active brief job; switching files or notes clears the temporary view and cancels the worker. Late `AiEvent` results are ignored unless `job_id` matches.
- The worker uses the existing `AiEvent` mpsc channel/thread pattern, never blocks the event loop, and stores `brief_job`/`brief_cancel` separately from `ai_job`, `spell_job`, and `ask_job`.

### Spelling check (Hunspell)

- `F5` (and `Tools → Check spelling…`) checks the **current chapter only** with the external `hunspell` binary. Do not check the whole book or switch the scope silently.
- This is spelling, not grammar. It does not handle `de/da`, `ki`, `mi`, agreement, or punctuation; do not present it as a grammar checker.
- There is no Rust Hunspell dependency and no bundled dictionary. The binary and dictionary are external. `settings.toml` `language` selects the dictionary (`tr_TR` by default). `~/.config/scribe/hunspell.toml` may set `binary`, an optional `dictionary` path override, `capitalized`, `skip_apostrophe_names`, and `ignore_file`. `SCRIBE_HUNSPELL_BINARY` / `SCRIBE_HUNSPELL_DICTIONARY` override both; dictionary precedence is env → `hunspell.toml` dictionary → `settings.toml` language. Never download or execute an unpinned dictionary from the TUI.
- `settings.toml` `language` is editable as `Spell language` in `Ctrl+,` and is saved with the other UI settings. Empty values fall back to `tr_TR`. The language may be a dictionary stem or a full path; the path may start with `~/`.
- Run the check on a worker thread and report through the existing `AiEvent::SpellDone` channel. Never block the event loop or add an async runtime.
- The panel reuses `AiPanel` with `PanelKind::Spell`. Keep AI state and spell state separate: `ai_job` and `spell_job` are distinct, and starting one cancels the other. Do not let a late result overwrite the other panel.
- Suggestions are inert until the user presses Enter/A. That path calls `Editor::replace_span` with the exact stored `original` and the selected alternative, pushes a normal undo snapshot, and keeps the surrounding bold/italic intact. Never edit automatically.
- Findings store **character** offsets for `replace_span`, not byte offsets. After applying one finding, shift the remaining findings in that paragraph by the replacement length difference and drop nothing else. Do not re-run the check on every accept.
- Results carry the chapter index and paragraph text hash. Discard them when the chapter, document, or notes sidecar changes during the request. Clear the panel on file/notes switches.
- The panel is modal while open: `Esc`/`F8` closes it, `R` re-checks, `D`/`X`/`Delete` dismisses, `U` appends to the user dictionary, `1`–`9` selects an alternative, `Enter`/`A` applies. Arrows move/scroll; `Ctrl+Z`/`Ctrl+Y` close the panel and undo/redo.
- Fold Turkish circumflex vowels **for lookup only** (`â→a`, `î→i`, `û→u`) and keep the document spelling. The available `tr_TR` dictionaries omit circumflexes; without folding, correct `kâse` and `tezgâh` are false positives. This means a missing circumflex is not reported.
- Default filtering: skip mid-sentence capitalized words (probable names) with `capitalized = "sentence"`; skip apostrophized tokens whose stem is capitalized (`Ankara'da`, `TÜBİTAK'ın`); skip words shorter than two characters, number-adjacent suffixes (`1923'te`), and user-dictionary words. Sentence-start names are still checked; `U` adds them.
- The user dictionary is `~/.config/scribe/hunspell-words.txt`, one word per line, mode `0600`. `U` appends; never use the system clipboard.
- Failures (missing binary, missing dictionary, parse error) are non-fatal and must never affect saving, locking, or the book model. Show them in the panel and keep the document usable.
- `F5` is reserved for this check. `F8` remains the AI check; do not merge the two state machines.

### Nextcloud / networking

- Use **ureq 2.12**, not ureq 3. ureq 3 rejects WebDAV `PROPFIND` with `MethodVersionMismatch`; this was the reason for the downgrade.
- WebDAV path: `/remote.php/dav/files/<user>/...`.
- Login uses Nextcloud Login Flow v2:
  - `POST <server>/index.php/login/v2`
  - open the returned `login` URL
  - poll `poll.endpoint` with `token`
- Save uses ETag `If-Match`, create uses `If-None-Match: *`. A 412 opens the conflict modal.
- Autosave: local cache after 2s idle, remote PUT after 8s idle. Flush on chapter switch, `Ctrl+S`, quit, and before switching files.
- `net_busy` prevents concurrent remote saves. `flush_current` does a synchronous PUT before opening the file picker; do not remove this without a replacement data-safety strategy.
- `pending_open` ignores stale GET responses. `force_remote_reload` makes conflict “Reload” bypass dirty cache.
- Remote cache is keyed by `server|login|remote_path` using a stable FNV hash. Backup identity uses that same remote key, or `local|absolute_path` for local files. Do not switch to `DefaultHasher` for cache paths.
- `File → Download a copy` is menu-only (no keybinding) and enabled only when a cloud file is open. It serializes the current buffer (unsaved edits included) into `./existing/` relative to the launch directory, creating the directory. If the name exists, use `<stem>_<unix-seconds>.<ext>` (then `_2`, `_3` for same-second collisions).
- Cache metadata has a `dirty` flag. On open:
  - dirty cache + same ETag → restore cache and schedule upload
  - dirty cache + different ETag → conflict modal
  - clean cache → use remote
- Credentials: `~/.config/scribe/credentials.toml`, mode `0600`. Never commit it. The default file is intentionally absent.
- Legacy migration: the first `load()` copies `~/.config/mydocs-tui/credentials.toml` when the new file is missing; `ensure_dirs()` renames `~/.cache/mydocs-tui` to `~/.cache/scribe` when the new cache is absent. Keep this one-time bridge unless the user explicitly wants it removed.

### Nextcloud file locking

- Remote files are protected by a visible sidecar: `/Books/Novel.odt` → `/Books/Novel.odt.lock`.
- Do not prefix the lock with a dot. Some reverse-proxy configurations reject hidden paths with 403 before Nextcloud sees them; a visible `.lock` sidecar is allowed. The picker still hides it because only `.odt` files are listed.
- Acquire with a conditional `PUT If-None-Match: *`. Never steal an existing lock on a normal open.
- Lock JSON contains `owner`, `host`, `pid`, `user`, `file`, `acquired_at`, and `state` (`active` / `kick_requested`). A kick request also has `kicked_by`.
- Only one `scribe` process may own a lock. Local `scribe open file.odt` opens are intentionally not locked.
- The owner watches the lock every `lock::OWNER_POLL` (3s). If it sees `kick_requested` for itself, it must save local cache, attempt a final remote save unless conflicted, delete the lock, and exit.
- The new opener waits `lock::KICK_WAIT` (10s) for release. On timeout it shows the force prompt; force-take replaces the lock. After force-take, the old owner must not remote-save; it writes cache-only and exits.
- On a clean quit or switching files, release the lock with `DELETE If-Match`. A crash intentionally leaves the sidecar for the next opener to kick.
- The old instance exits with the phrase `Enforced exit by the new editor` printed by `main` after `ratatui::restore()`. Keep that message visible and do not swallow it.
- Lock failures must never silently bypass locking. A transient watch error is ignored; a definite owner change, kick request, or missing lock triggers exit.
- A sidecar only coordinates `scribe`. Nextcloud web, ONLYOFFICE, and desktop sync ignore it; ETag conflicts remain the fallback.
- When opening a new file, acquire its lock before fetching the ODT. Do not release the old lock until the new file has installed successfully; `previous_lock` exists for that.

### Backups

- Path: `~/.cache/scribe/backups/<safe-book-name>-<hash>/<epoch-ms>-<counter>.odt`.
- Keep the last **100 distinct saved versions per file**.
- Back up after successful local writes and after successful remote PUTs.
- Deduplicate against the newest backup’s bytes.
- Files are `0600`; directories `0700`.
- There is intentionally **no restore code**. The user copies a backup manually.
- Backup failures should surface as a toast where possible; never let them fail the save.

## Validation checklist

Run after changes:

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets
cargo build --release
```

ODT changes must also be round-tripped:

```bash
scribe roundtrip /path/to/sample.odt /tmp/roundtrip.odt
soffice --headless --convert-to pdf --outdir /tmp /tmp/roundtrip.odt
pdfinfo /tmp/roundtrip.pdf
pdftotext -layout /tmp/roundtrip.pdf - | head
```

Check that chapter headings after the first start on new pages and that the first chapter still shares page 1 with the title.

UI changes: smoke-test in tmux:

```bash
tmux new-session -d -s smoke -x 120 -y 40 \
  'TERM=xterm-256color scribe open /tmp/test.odt'
tmux send-keys -t smoke F9
tmux capture-pane -p -t smoke
tmux send-keys -t smoke Right Down Enter
tmux send-keys -t smoke Escape
tmux capture-pane -p -t smoke
# mark 2 chars and delete them; then undo
tmux send-keys -t smoke C-Space Right Right C-Space
tmux capture-pane -p -t smoke
tmux send-keys -t smoke BSpace C-z
tmux send-keys -t smoke C-q
```

Check that the menu bar occupies the first row, the dropdown overlaps the editor without moving the page borders, disabled items are dim, `F9`/`Esc` close the menu, and the cursor returns after closing. For marking, check the `SELECTION_BG` highlight and `SEL <words>w · <chars>c` status, that `Backspace` removes the range, `Esc` clears it, and undo restores it. Use a temporary `XDG_CACHE_HOME` when testing backups/cache.

## Current limitations / do not add unless asked

- No DOCX support.
- No manual page break inside a chapter.
- No search/replace or multi-cursor. Selection exists only as a mark range. Clipboard integration is app-internal only; there is no system clipboard support.
- No automatic restore command for backups.
- Support is strict: ODT structure/unsupported elements are refused rather than guessed.
- Formatting is normalized to H1/H2/H3/body plus bold/italic/underline/strikethrough, paragraph alignment, and soft line breaks. Other inline formatting is dropped; unsupported blocks are refused.

## Safe change workflow

1. Read the relevant module and preserve the invariants above.
2. Make the smallest change.
3. `cargo fmt`, `cargo test`, `cargo clippy --all-targets`.
4. For ODT changes, do the roundtrip + LibreOffice check.
5. For TUI changes, do a tmux smoke test and check `Ctrl+L`, cursor visibility, page borders, and status totals.
6. If the user asks to publish, install locally with `cargo install --path . --force --locked`.
