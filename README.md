# scribe

A focused terminal editor for long-form prose stored as **ODT**. It works with local `.odt` files out of the box; Nextcloud storage is optional.

Author: Sinan Islekdemir <sinan@islekdemir.com> · Repository: <https://github.com/sinanislekdemir/scribe> · License: MIT

## Why?

I have a few old laptops from around 2010. I like their keyboards and their
size, and my MacBook runs Linux. I refurbished it with a bit more RAM and a new
battery. I also have a workstation. The workstation is fine, but the laptop
does not have enough resources to run modern cloud-based word processors like
Microsoft 365 Word or Google Docs. Google Docs is also poor at Turkish support.

So I wanted a very lightweight, cloud-backed editor for my needs. What can be
lighter than a terminal app? It does not even require X11 or Wayland, it runs in
tty mode, and it still syncs the document to my self-hosted cloud. I can work on
the same text at home and on the go.

scribe solves those requirements. If it works for others, good. I do not intend
to turn it into a full word processor.

Built for a narrow document shape:

- one H1 = book title
- H2 = chapters
- H3 = in-chapter subheadings
- normal paragraphs with an automatic first-line indent
- left / center / right / justified paragraphs
- soft line breaks inside a paragraph (poetry, addresses, epigraphs)
- each chapter starts on a new page
- bold / italic / underline / strikethrough with real ODT character styles
- a notes sidecar document (`.notes.odt`) toggled with `F7`
- built-in case-insensitive find (`F3`) with no replace
- local spelling check with Hunspell (`F5`) and a suggestions drawer
- ask AI about a selection or chapter (`F4`), ask follow-up questions in the
  same conversation, and read or copy from the answer in a temporary buffer
  toggled with `F6`
- whole-book chapter brief (`F2`): every chapter is analyzed separately for
  characters, time, and places, with progress and a local per-book cache

The TUI is intentionally small: one chapter at a time, a centered 120-column text area, terminal-sized pages, total word/char/page counts, and autosave. When the cursor crosses the bottom of the page, the view scrolls forward by 75%, keeping the last 25% of the previous page visible for context.

<p align="center">
  <img src="assets/scribe1.png" alt="scribe editing a book chapter" width="100%">
  <br>
  <em>One chapter at a time, with live word/char/page counts and autosave status.</em>
</p>

## Screenshots

**Chapter menu** — `F9` opens the menu bar; the `Chapter` menu creates, renames, and navigates chapters.

![Chapter menu](assets/scribe2.png)

**AI writing check** — `F8` sends the current chapter to an OpenAI-compatible endpoint and lists suggestions for explicit approval.

![AI writing check](assets/scribe3.png)

**About** — `Alt+A` shows the version, author, repository, and license.

![About scribe](assets/scribe4.png)

The version is embedded at build time from `git describe --tags --always --dirty` (or the `SCRIBE_VERSION` environment variable in CI). Tagged builds show the exact tag, for example `v0.1.1`; development builds show the nearest tag plus the commit.

## Build

```bash
cd ~/projects/scribe
cargo build --release
```

The binary is `target/release/scribe`. To install the `scribe` command:

```bash
cargo install --path .
```

No system libraries are required beyond the Rust toolchain. ODT reading/writing, WebDAV, and the TUI are all Rust dependencies.

Prebuilt binaries are published on the [Releases](https://github.com/sinanislekdemir/scribe/releases) page:

- **Linux x86_64** — static (musl), no glibc dependency
- **Linux arm64** — static (musl), no glibc dependency
- **macOS universal** — Intel and Apple Silicon in one binary

Releases are built automatically from version tags such as `v0.1.0`.

## Local-only use

No Nextcloud account is required to try the editor:

```bash
scribe open path/to/book.odt
scribe path/to/book.odt
```

If the file does not exist, it is created. With no credentials, running `scribe` with no arguments offers a local-file option as well.

## Nextcloud (optional)

Browser login using Nextcloud Login Flow v2:

```bash
scribe login
scribe login https://cloud.example.com
```

If you omit the URL, scribe prompts for your server address. The server is not hardcoded; use your own Nextcloud instance or skip this section entirely.

It opens the login URL with `xdg-open` (or prints it if no browser is available), waits for approval, receives a generated app password, verifies WebDAV access, and saves it to:

```
~/.config/scribe/credentials.toml   (mode 0600)
```

Manual app-password login:

```bash
scribe login --manual
```

Remove local credentials:

```bash
scribe logout
```

The generated app password can be revoked later in Nextcloud → Settings → Security.

## Run

```bash
scribe
```

On first run with no credentials it offers Nextcloud login, a local `.odt` file, or quit. Once credentials exist, it opens the remote file picker.

Local files also work at any time:

```bash
scribe open path/to/book.odt
scribe path/to/book.odt
```

Only `.odt` files are accepted. `.docx` is not supported at any level.

Print the version (also available as `scribe version` / `-V`):

```bash
scribe --version
```

## Keybindings

| Key | Action |
|---|---|
| `F9` | Open/close the top menu (arrows navigate, Enter runs) |
| `F7` | Switch to/from the notes sidecar (creates it on first use) |
| `F2` | Chapter brief for the whole book (per-chapter AI analysis + local cache) |
| `F5` | Spelling check for the current chapter (opens the suggestions panel) |
| `F8` | AI writing check for the current chapter (opens the suggestions panel) |
| `F4` | Ask AI about the selection or current chapter (follow-up in the answer view) |
| `F6` | Show/hide the temporary AI answer buffer |
| `F3` | Find in the active document; press again for the next match |
| `Ctrl+,` / `Alt+,` | Open the configuration panel (AI settings and theme) |
| `Ctrl+O` | Open an ODT from Nextcloud |
| `Ctrl+S` | Save now |
| `Ctrl+N` | Create a chapter after the current one |
| `Ctrl+T` | Edit current chapter title |
| `Ctrl+E` | Edit book title |
| `Ctrl+G` | Goto chapter (fuzzy-free list, `e` edits title) |
| `Ctrl+Space` | Start/end mark; the range between mark and cursor is selected |
| `Esc` | Clear the active selection (or close a menu/dialog) |
| `Alt+Up` / `Alt+Down` | Previous / next chapter |
| `Ctrl+B` / `Alt+B` | Toggle bold on the current word |
| `Alt+I` | Toggle italic on the current word |
| `Alt+U` | Toggle underline on the current word or selection |
| `Alt+S` | Toggle strikethrough on the current word or selection |
| `Shift+Enter` / `Alt+Enter` | Soft line break inside the paragraph |
| `Ctrl+Z` / `Ctrl+Y` | Undo / redo |
| `Backspace` / `Delete` | Delete character / merge paragraphs; deletes the selection when active |
| `Ctrl+W` / `Ctrl+Delete` | Delete previous / next word |
| `Ctrl+U` / `Ctrl+K` | Delete to paragraph start / end |
| `Ctrl+Shift+K` | Delete whole paragraph |
| `Left` / `Right` | Move by character |
| `Ctrl+Left` / `Ctrl+Right` | Move by word |
| `Up` / `Down` | Move by visual line |
| `Home` / `End` | Start / end of visual line |
| `Ctrl+Home` / `Ctrl+End` | Start / end of chapter |
| `PgUp` / `PgDn` | Previous / next page (and chapter at boundaries) |
| `Ctrl+L` | Full screen redraw (recover a corrupted terminal) |
| `Alt+H` | Help (`F1` also works where the terminal passes it through) |
| `Alt+A` | About scribe (author, repository, license) |
| `Ctrl+Q` | Save and quit |

The top menu bar is always visible. Press `F9` to focus it, use `←`/`→` to switch menus, `↑`/`↓` to choose an item, and `Enter` to run it. `Esc` or `F9` closes the menu. Every command in the menu is also available through the shortcuts above.

`File → Download a copy` is available for Nextcloud files and has no keyboard shortcut. It writes the current document, including unsaved edits, to `existing/` in the directory where `scribe` was started, creating the directory if needed. The cloud file's name is kept; if a file with that name is already there, the copy becomes `<name>_<unix-seconds>.odt`.

Marking works like this: press `Ctrl+Space` at the start, move with any cursor keys (`PgUp`/`PgDn`, `Ctrl+Home`/`Ctrl+End`, etc.), then press `Ctrl+Space` again to finish the mark. The selected range is highlighted and the status bar shows the selection size as words and characters (`SEL 5w · 23c`). Finishing a mark opens a **Selection** popup with the same counts, plus Bold, Italic, Underline, Strikethrough, Delete, and None; use `↑`/`↓` and `Enter`, the shown letter shortcuts, or `Esc`/`None` to keep the selection. `Delete` or `Backspace` removes it; typing replaces it. `Esc` clears the mark. A mark is limited to the current chapter.

`Edit → Selection actions…` opens the same popup for an existing selection. Inline style menu items are enabled while a range is selected. Bold/italic/underline/strikethrough apply to the marked range when there is one, otherwise to the word under the cursor, or to the next typed text when the cursor is between words. A `B*` / `I*` / `U*` / `S*` indicator means the style is pending for the next typed text. `Alt+I` is used for italic because most terminals send `Ctrl+I` as Tab.

Paragraph-level formatting lives in the `Edit` menu: **Subheading (H3)** toggles the current paragraph (or every paragraph touched by the selection), and **Align left / center / right / justify** sets paragraph alignment. **Line break** inserts a soft break without starting a new paragraph.

Typing a double or single quote produces a curly quote automatically. The editor uses the preceding character to choose opening vs closing. This also handles apostrophes: `Anette'nin` becomes `Anette’nin`, while `'dialogue'` becomes `‘dialogue’`. Pasted text and existing straight quotes are left unchanged.

Typing at the start of a sentence capitalizes the first letter automatically: at a paragraph start, or after `.`, `!`, or `?` followed by whitespace. Opening quotes and brackets are taken into account, so `"hello"` at a paragraph start becomes `“Hello”`. Turkish dotted `i` becomes `İ`, not `I`. Only typed text is affected; pasted text is never rewritten.

Undo works in words rather than keystrokes: `Ctrl+Z` removes the last typed word, and typing in a new place starts a fresh undo step. Newlines, paste, and formatting changes remain separate undo steps.

## Autosave

- 2 seconds after typing stops: local cache / local file
- 8 seconds after typing stops: upload to Nextcloud
- Chapter switches, `Ctrl+S`, and `Ctrl+Q` flush immediately
- Remote conflicts use ETag detection and show Overwrite / Reload / Save-copy options
- Offline edits stay in the local cache and retry in the background

Status line:

```
42,318 words · 231,044 chars · 187 pages │ Ch 4/12 p 2/7 │ saved
```

Page counts are **terminal pages** at the current width/height, not printed ODT pages.

## Themes

The interface ships with ten themes, selectable in `Tools → Configuration…`
(also `Ctrl+,` or `Alt+,`) under **Appearance**:

- **Monokai** — dark, high-contrast classic (default)
- **Nord** — cool blue-gray dark
- **One Dark** — Atom-style dark
- **Paper** — a warm, low-glare light theme that avoids pure white and pure black
- **Gruvbox Dark** — warm, earthy dark
- **Dracula** — purple-heavy dark
- **Tokyo Night** — cool blue night
- **Catppuccin** — soft pastel dark
- **Solarized Dark** — blue-green dark with Solarized accents
- **Solarized Light** — the matching low-glare light theme

The choice is saved to `~/.config/scribe/settings.toml` and restored on the next
start. `←`/`→` previews a theme immediately; `s` saves it, `Esc` reverts.

## Search

`F3` (or `Edit → Find…`) opens a search prompt in the status bar.

- Type the phrase; `Enter` finds the first match at or after the cursor.
- `F3` finds the next match. Search is case-insensitive and wraps from the end
  back to the beginning of the active document.
- While search is open, typing edits the search phrase. `←`/`→`, `Home`/`End`,
  `Backspace`, `Delete`, and `Ctrl+W` edit within it.
- The current match is highlighted. A counter (`2/17`) appears on the right.
- `Esc` closes the prompt and leaves the cursor at the last match (or back at
  the starting point if nothing matched).
- There is no replace. The search phrase is capped to the available status-bar
  width and never scrolls.

## Notes

`F7` (or `Tools → Notes`) switches between the book and its notes sidecar.
The sidecar is a normal ODT document next to the original file, named:

```
book.odt  →  book.odt.notes.odt
```

It is created automatically on first use. New notes documents mirror the
book's chapters (same titles, empty paragraphs), so each chapter can hold its
own notes. Both documents keep their cursor, undo history, and unsaved state in
memory while you switch; the inactive one is flushed to disk/Nextcloud.

The status bar shows `NOTES` while the sidecar is open. Notes use the same
formatting, AI check, autosave, and export features as the book.

## Spelling check (Hunspell)

`F5` (or `Tools → Check spelling…`) runs a local
[Hunspell](https://hunspell.github.io/) check on the **current chapter** and
opens a suggestions drawer above the status bar. Nothing is changed
automatically: each suggestion must be applied explicitly, exactly like the AI
check.

The default dictionary is Turkish (`tr_TR`). Change **Spell language** under
`Ctrl+,` to any Hunspell dictionary installed on the machine.

Setup:

```bash
# Fedora: Turkish (the default)
sudo dnf install hunspell hunspell-tr
# English
sudo dnf install hunspell-en

# Debian / Ubuntu
sudo apt install hunspell hunspell-tr
sudo apt install hunspell-en-us
```

macOS does not ship the Turkish dictionary with Homebrew's `hunspell`. Install
Hunspell and put the LibreOffice `tr_TR.aff` and `tr_TR.dic` files in a
directory, then point scribe at the dictionary stem (no extension):

```bash
brew install hunspell
mkdir -p ~/.local/share/scribe/hunspell
# copy tr_TR.aff and tr_TR.dic there
```

`~/.config/scribe/hunspell.toml` is optional; the defaults are:

```toml
binary = "hunspell"
dictionary = ""               # empty uses settings.toml language
capitalized = "sentence"      # all | sentence | none
skip_apostrophe_names = true
# ignore_file = "~/.config/scribe/hunspell-words.txt"
```

The dictionary language comes from `settings.toml` / `Ctrl+,` → **Spell
language**:

```toml
language = "tr_TR"
```

Set it to any Hunspell dictionary installed on the machine (`en_US`, `de_DE`,
…) or to a full path such as `~/.local/share/scribe/hunspell/tr_TR`. A
non-empty `dictionary` in `hunspell.toml` overrides the setting, and
`SCRIBE_HUNSPELL_DICTIONARY` overrides both. `SCRIBE_HUNSPELL_BINARY`
overrides the binary. A leading `~/` is expanded in all paths.

On macOS, if scribe is launched from Finder instead of a terminal, the app may
not inherit Homebrew's `PATH`. Use the absolute binary path in that case:
`/usr/local/bin/hunspell` on Intel Macs or `/opt/homebrew/bin/hunspell` on Apple
Silicon.

In the panel:

| Key | Action |
|---|---|
| `↑` / `↓`, `PgUp` / `PgDn`, `Home` / `End` | Move between suggestions |
| `←` / `→` | Scroll a long suggestion row |
| `1`–`9` | Choose an alternative |
| `Enter` / `A` | Apply the selected suggestion (one undo step) |
| `D` / `X` / `Delete` | Dismiss this finding |
| `U` | Add the word to the user dictionary and dismiss it |
| `R` | Check the chapter again |
| `Esc` | Close the panel |

The user dictionary is `~/.config/scribe/hunspell-words.txt`, one word per
line. `U` appends to it with mode `0600`.

To keep fiction usable, mid-sentence capitalized words are skipped by default
(`capitalized = "sentence"`), so character and place names do not flood the
panel. Apostrophized names such as `Ankara'da` and `TÜBİTAK'ın` are skipped when
the stem is capitalized. A name at the start of a sentence is still checked; add
it with `U`.

With the Turkish dictionary, circumflex vowels are folded for dictionary lookup
(`â → a`, `î → i`, `û → u`), so correct `kâse` and `tezgâh` are not flagged even
though the available `tr_TR` dictionaries use the unaccented forms. This also
means a missing circumflex is not reported. The check is spelling only: it does not
handle `de/da`, `ki`, `mi`, or other grammar.

The check is local and offline; chapter text is never sent anywhere.

## AI writing check

`F8` (or `Tools → Check writing (AI)…`) sends the **current chapter** to an
OpenAI-compatible endpoint and opens a suggestions drawer above the status bar.
Nothing is changed automatically: each suggestion must be applied explicitly.

Setup can be done in the TUI (`Ctrl+,` / `Tools → Configuration…`) or from the
command line:

```bash
scribe ai-config          # base URL, model, API key, language
scribe ai-config --show   # show the config, key masked
scribe ai-config --test   # tiny request to verify the endpoint
```

The configuration panel never displays the raw API key: it shows a masked
value and only bullets while a replacement is typed. Press `Delete` on the key
row to clear it, or type a new value and press `Enter`; an empty replacement
keeps the current key. Press `t` in the panel to verify the endpoint.

The config lives in `~/.config/scribe/ai.toml` (mode 0600), separate from the
Nextcloud credentials:

```toml
base_url = "https://api.deepseek.com/v1"
model = "deepseek-chat"
api_key = "sk-..."
language = "auto"          # auto | tr | en
json_mode = true
timeout_seconds = 60
```

Ollama's OpenAI-compatible endpoint works too:

```toml
base_url = "http://127.0.0.1:11434/v1"
model = "qwen2.5:7b"
api_key = ""
```

`SCRIBE_AI_API_KEY`, `SCRIBE_AI_BASE_URL`, and `SCRIBE_AI_MODEL` override the
file without editing it.

Panel keys:

| Key | Action |
|---|---|
| `↑` / `↓`, `PgUp` / `PgDn`, `Home` / `End` | Move between suggestions |
| `←` / `→` | Scroll a long selected suggestion horizontally |
| `Enter` / `A` | Apply the selected suggestion |
| `D` / `X` / `Delete` | Dismiss the selected suggestion |
| `R` | Run the check again |
| `Esc` / `F8` | Close the panel |
| `Ctrl+Z` / `Ctrl+Y` | Undo/redo and close the panel |

Long suggestion rows scroll horizontally with `←`/`→` (a `…` marks the clipped edge); the selected suggestion's explanation wraps over the detail area.

The check reports typos, wrong diacritics, duplicated words, agreement and
punctuation errors, and genuinely broken sentences. It is deliberately
conservative: style, tone, voice, word choice, deliberate fragments, dialogue,
dialect, and artistic choices are not flagged, and the request asks the model
not to rewrite or translate. Turkish and English are supported (`language =
"auto"` detects the text; set `tr` or `en` to pin it).

Applying a suggestion replaces only the exact quoted span, keeps the surrounding
text and its character styles, and is a normal undo step (`Ctrl+Z`). Suggestions whose
text no longer matches are dropped instead of guessed. If the chapter changes
while a request is running, the result is discarded and you can press `R` to run
again.

## Ask AI about a passage

`F4` (or `Tools → Ask AI…`) opens a question prompt. If there is an active
selection, the question is about the selected text; otherwise it is about the
current chapter. With a selection, press `Tab` in the prompt to switch between
`selection` and `chapter`. The prompt is a single line: `Enter` sends it and
`Esc` cancels.

The answer appears in a temporary read-only conversation buffer in the editor
area. It is not part of the document, is never saved, and cannot be edited.
Press `F6` (or `Tools → AI answer`) to switch between the answer and the
document at any time, including while the answer is still being written. In the
answer view:

| Key | Action |
|---|---|
| `←` / `→`, `↑` / `↓` | Move the cursor through the answer |
| `PgUp` / `PgDn`, `Home` / `End` | Move by page or to line start/end |
| `Ctrl+Home` / `Ctrl+End` | Jump to the start/end of the answer |
| `Ctrl+Space` | Set/end the mark; moving extends the selection |
| `Ctrl+C` | Copy the selected answer text to scribe's internal clipboard |
| `R` | Retry the last question using the same stored passage |
| `F4` | Ask a follow-up in the same conversation |
| `Esc` | Clear the selection, or return to the document |
| `F6` | Show/hide the answer |

Press `F4` while viewing a ready answer to ask a follow-up. The follow-up is
sent with the original passage/chapter snapshot, the first question, and all
earlier questions and answers, so the model keeps the conversation context.
The answer view shows each `Q:`/`A:` turn in order. `Esc` first clears an active
selection and a second `Esc` returns to the document. `Ctrl+C` uses scribe's
internal clipboard (never the system clipboard), so you can switch back with
`F6`, place the cursor in the document, and paste with `Ctrl+V`; copied lines
become paragraph breaks.

Asking a new question from the document replaces the old conversation;
switching files or to the notes sidecar clears the temporary buffer. The
question, conversation history, and selected passage (or chapter) are sent to
the same endpoint as the writing check. The answer is advisory only: scribe
never changes the text from it. The status bar shows `AI answer F6` when an
answer is waiting in the background and `AI ANSWER` while you are viewing it.

Privacy: the current chapter or selected passage, plus your questions and the
conversation history, is sent to the configured endpoint. Local Ollama keeps it
on the machine; DeepSeek/OpenAI receive it over HTTPS.

## Chapter brief (AI)

`F2` (or `Tools → Chapter brief (AI)…`) analyzes the **whole book one chapter
at a time**. Each chapter is sent separately to the configured AI endpoint; the
model returns a small JSON brief with:

- `characters` — character names appearing in that chapter
- `time` — the probable time period or temporal setting
- `places` — places/locations in that chapter

A progress view shows each chapter as pending, analyzing, cached, done, or
failed. When all chapters finish, the same temporary read-only view is replaced
by the full brief containing every chapter. Errors stay per chapter and do not
block the others; an empty chapter is marked without sending it to the AI.

The brief is cached **locally only** in
`~/.cache/scribe/briefs/<book-name>-<hash>/brief.json` (mode `0600`), keyed by
the document identity and each chapter's title+text hash. Re-running `F2`
reuses cached chapters, so only new or edited chapters are sent to the AI.
Cache clearing is all-or-nothing per book: it removes every chapter's cached
data at once, not one chapter at a time. Press `C` in the brief view, or use
`Tools → Clear brief cache (all chapters)`.

| Key | Action |
|---|---|
| `↑` / `↓`, `PgUp` / `PgDn` | Scroll the progress list or brief |
| `Home` / `End` | Jump to the top/end of the brief |
| `R` | Retry missing/failed chapters (successful cached chapters are reused) |
| `C` | Clear the whole brief cache for this book |
| `Esc` / `F2` | Cancel/close the brief view and return to the document |

The brief is advisory and read-only: it is never inserted into the document.
While the brief view is active, editing keys, search, and the menu are
disabled; `Ctrl+L`, help, configuration, and quit still work. Switching files or
switching to the notes sidecar cancels and clears the temporary view (the cache
file remains). The chapter title and body are sent to the same endpoint as the
writing check.

## File locking

Opening a Nextcloud file creates a sidecar lock next to it:

```text
/Books/Novel.odt  →  /Books/Novel.odt.lock
```

The lock is a visible file, not a dotfile, because some reverse-proxy
configurations reject hidden paths with 403 before the request reaches
Nextcloud. It is still hidden from the `scribe` file picker because only `.odt`
files are listed.

The lock is created atomically with a WebDAV conditional write, so only one
`scribe` instance can open the file. If another instance already has it, the
new opener shows:

```text
[K] Kick the other instance and open here
[C] Cancel
```

Kicking asks the old instance to save its latest edits, release the lock, and
exit. The old instance prints:

```text
Enforced exit by the new editor (host / user).
```

The new opener waits up to 10 seconds for the release. If the old instance is
crashed or offline, it then offers:

```text
[F] Force open anyway (it may not have saved)
[C] Cancel
```

Normal quit and switching files release the lock. A crash leaves the sidecar in
place; the next opener can kick or force it. A lock file can be deleted manually
from Nextcloud if necessary; the editor that owns it will save its cache and
exit safely when it notices.

This sidecar only coordinates `scribe` instances. Nextcloud web editing,
ONLYOFFICE, and desktop clients do not honor it; ETag conflict handling remains
the fallback for changes made by those clients.

## ODT behavior

- New documents use a template matching the sample: Letter page, 1-inch margins, Title 28pt Arial, Heading 2 16pt, Normal 12pt Book Antiqua, justified, 1.27cm first-line indent.
- Existing `.odt` files are edited in place: the package, `styles.xml`, page layout, fonts, and original automatic styles are preserved.
- `content.xml` is rewritten from the simple book model.
- Chapter headings after the first get `fo:break-before="page"`; chapter 1 shares page 1 with the title.
- Real bold/italic/underline/strikethrough character styles are written to the ODT. The TUI also colors bold/italic and renders underline/strikethrough with terminal modifiers.
- Documents containing tables, images, frames, lists, sections, footnotes, comments, tracked changes, hyperlinks, fields, or drawings are refused with a clear list. Edit those in OnlyOffice.
- ODT package writes are atomic; `mimetype` remains the first, uncompressed zip entry.

## Backups

Every successful save keeps a copy under:

```text
~/.cache/scribe/backups/<book-name>-<hash>/<timestamp>.odt
```

- One directory per file (keyed by the remote path or local absolute path).
- The last 100 distinct saved versions are kept per file.
- Backups are pruned automatically; no restore command is built in.
- Inspect with `ls -lt` and copy the `.odt` you want back into Nextcloud or open it locally.
- Backup files are mode `0600`; the backup directories are `0700`.

Local-file saves back up on every successful local write. Remote saves back up after each successful upload.

## Configuration and cache

```
~/.config/scribe/credentials.toml
~/.config/scribe/ai.toml
~/.config/scribe/hunspell.toml
~/.config/scribe/hunspell-words.txt
~/.config/scribe/settings.toml
~/.cache/scribe/files/<hash>.odt
~/.cache/scribe/files/<hash>.json
~/.cache/scribe/briefs/<book-name>-<hash>/brief.json
```

`credentials.toml` contains the server URL, login name, generated app password, last folder, and last file.
`ai.toml` (mode 0600) contains the OpenAI-compatible endpoint, model, API key, and language for the writing check; see [AI writing check](#ai-writing-check).
`hunspell.toml` configures the local spelling check; `hunspell-words.txt` is its user dictionary. Both are optional; see [Spelling check](#spelling-check-hunspell).
`settings.toml` (mode 0600) stores the UI theme, text width, and Hunspell spell language; see [Themes](#themes).

On the first run after the rename, `scribe` copies the old
`~/.config/mydocs-tui/credentials.toml` if the new file is missing, and moves
`~/.cache/mydocs-tui` to `~/.cache/scribe` when the new cache does not exist.
The old credentials file is left in place.

## Troubleshooting

If the screen gets corrupted by another process writing to the same terminal (browser logs, background jobs, etc.), press `Ctrl+L` to force a full redraw. Browser launches during login now have their stdin/stdout/stderr detached, so they should not write into the TUI. If a previously launched browser already owns that terminal, close it or start `scribe` in a fresh terminal/tmux session.

## Releasing

Bump the version in `Cargo.toml`, commit it, then push a matching tag:

```bash
git tag -a v0.1.2 -m "scribe v0.1.2"
git push origin v0.1.2
```

The release workflow checks that the tag matches `Cargo.toml`, builds static Linux x86_64/arm64 binaries plus a macOS universal binary, and publishes the tarballs with `SHA256SUMS` on the Releases page. The same tag is embedded in the About page (`git describe` at build time).

## Development

```bash
cargo test
cargo fmt
cargo clippy
cargo run -- open /path/to/book.odt
```

Hidden maintenance commands:

```bash
scribe inspect book.odt
scribe roundtrip in.odt out.odt
```

The roundtrip command is useful for checking that the ODT writer preserves a file correctly; `soffice --headless --convert-to pdf` is a good external sanity check.
