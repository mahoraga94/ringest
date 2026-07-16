# ringest

_– because `gitingest` asked for your API key and you just wanted a local damn text dump._

---

## yo, what is this thing?

ringest walks into your project folder, hoovers up all the files you care about (or all of them, if you're not picky), slaps a nice header on each one, and dumps everything into a **single clean `.txt`** or straight to your terminal.

it doesn't talk to the internet. it doesn't read git. it doesn't even ask your name. it just reads bytes and writes bytes. good bytes.

---

## why ringest over the other guy?

 - zero network calls, zero logins, zero telemetry
 - runs cold, like a fridge, offline
 - dirt simple: point → filter → output
 - so fast your SSD barely wakes up
 - written in Rust, so you know it's not lying about the "fast" part

---

## ok, how do i shove it into my machine?

```bash
cargo install ringest
```

(or clone the repo and `cargo build --release` if you're into that manual feel)

---

## the sacred usage line

```
ringest [OPTIONS] [paths...]
```

if you run it naked (no paths), it prints help and exits. no guessing, no weird defaults.

---

## the funny flags

| flag | what it does |
|------|--------------|
| `--ext rs,py,js` | only take files that end with these. case doesn't matter. |
| `--min-size 1K` | skip anything smaller (suffixes: K, M, G, or raw bytes) |
| `--max-size 5M` | skip anything bigger (yes, you can combine both) |
| `--exclude "target/**"` | chuck out paths that match this glob. use many times. |
| `-a` / `--include-hidden` | grab those sneaky dotfiles too |
| `-o FILE` | put everything in one file instead of auto-naming |
| `--stdout` | spray the output to the terminal, no file at all |
| `-s` / `--summary` | just count and measure, don't write anything |
| `-q` / `--quiet` | shut up the progress bar and warnings |
| `--no-parallel` | read files one by one, like the old days |

---

## examples that actually work

```bash
# whole current folder -> creates "current.txt"
ringest .

# two specific files -> "main.rs.txt" and "lib.rs.txt"
ringest src/main.rs src/lib.rs

# only .rs and .toml from src, no dotfiles
ringest --ext rs,toml src/

# one big bundle, ignore lock files
ringest -o massive_dump.txt --exclude "*.lock" .

# print to terminal, show what's happening
ringest --stdout --include-hidden my_project

# quick check: how much code do i even have
ringest -s --ext rs,ts,py .
```

---

## size filter tricks

- `--min-size 100` → "at least 100 bytes, please"
- `--max-size 2M` → "no larger than 2 megs, my terminal can't handle it"
- together they make a "goldilocks zone" for files. `ringest --min-size 50 --max-size 500K` means no tiny empty files, no big honking blobs.

---

## what the output looks like

each file gets a header that screams:

```
──────────────────────────────────────────────────────────────
src/weird_utils.rs
┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄ :— 
pub fn do_weird() { ... }
```

the LLM sees this and knows exactly where things start. the human sees it and thinks "hm, clean."

---

## hidden file logic (a.k.a. dotfile drama)

by default, anything starting with a dot (except `.` and `..`) gets the boot. if you're one of those folks with a `.env` that actually matters, use `-a` to bring it in from the cold.

---

## glob patterns

they work on the path relative to where you run the command. `--exclude "**/*.log"` nukes all log files. `--exclude "target/"` nukes the build folder. it's basic glob, same as `.gitignore`, no regex acrobatics needed.

---

## when nothing matches

ringest doesn't explode. it just prints a polite warning (unless you're in quiet mode) and exits clean. no error, no red text screaming.

---

## speed vibes

- parallel reading by default (all your cores)
- single-threaded if you add `--no-parallel` (maybe you're on a potato)
- binary files get ignored silently (we assume UTF‑8 or bust)

if you're processing a million tiny files, go make a coffee — but ringest won't be the slow part.

---

## common mishaps

- "I forgot `-a` and my `.env` didn't show up" — yeah, pass `-a`.
- "my huge `node_modules` got included" — add `--exclude "node_modules/**"` next time.
- "it says no files matched" — check your `--ext` or size filters, maybe you filtered too hard.

---

## go, do the thing

ringest is small, opinionated, and does exactly one job. no config files, no weird yaml, no dashboards. just the files you have, turned into a single text block. run it, pipe it, save it, whatever. now go ingest some files.