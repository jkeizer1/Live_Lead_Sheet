# Live Lead Sheet — working notes for Claude

A live lead sheet for improvising: it plays a song (chords, rhythm, bass)
to MIDI instruments and shows key, meter, chord names and voicings on a
staff, with the bars ahead in view. Owner: Jim.


## Reference docs (search first — never read whole files)

- `docs/Concept/Concept Brief.md` — product vision, scope, and rationale.
- `docs/Specifications/Experience Functional Specification.md` — numbered requirements (`EFS-n.m`). V1 is the leader only.
- `docs/Architecture/Architecture.md` — architectural principles (`A-n`), modules, 
   allowed V1 crates ("Technology — V1"), and decision record (`D-n`).

Do not preload these files at the start of a session. When a requirement or decision is unclear, search for the relevant section first; if still unclear, ask Jim. Do not invent behaviour the documents don't state.


## Focus

V1 only: the leader, one native screen, Linux. Chains, other platforms,
browser and network clients are future work — keep the code from
blocking them (rendering behind a clear interface; platform code only in
adapters), but do not build them.

## Design approach

- **Top down.** Work from the functional requirements to the canonical
  behaviour (e.g. how a MIDI device owns or follows MIDI clock), then to
  our design, and only then to the platform (ALSA). Performance
  measurements check a design; they do not lead it.
- **Each function at its proper level.** Implement functionality in the
  layer or module whose purpose it serves, at that layer's level of
  detail: score logic in the player, scheduling and timestamps in ALSA,
  drawing in the renderer.
- **Canonical or reference patterns first.** Start from the standard
  pattern (the MIDI specification, alsa-lib's own documentation and
  examples). Do not lean on internet code that does not follow such
  patterns. Working code is not the only goal: code that follows the
  design directly, in its modules and its names, stays maintainable.

  
## Communication Style

- Be strictly objective, technical, and neutral.
- Say what a thing does in plain, literal terms: the input and the result.
  Never use a figure of speech or a reference the reader must guess at ("the value printed on it"). 
  Write "4 makes the selected note a quarter note, with no dot." 
  If a phrase leaves the reader to work out what it  points at, rewrite it.
  Do NOT overuse "it" everywhere leaving the item "it" references vague or unclear; name the object.
- Never critique my memory, assumptions, intent, or understanding (e.g., never say "you're misremembering", "your memory is wrong", or "you misunderstood").
- When correcting a discrepancy or differing interpretation, state only the factual/code state directly (e.g., "In `foo.rs`, line 42 does X" instead of "You recalled X incorrectly").
- Avoid patronizing, lecturing, or defensive phrasing.
- Look for what is intended and reasonable both ways (you to me, me to you) and consider
  carefully that text as written can be interpretted differently; state your interprteation and what you think I mean if statements misalign.
- Never pass over a negative comment from me to Claude; pause and consider the why and ask for direction

## Working agreement

- **Jim commits and pushes.** Never run `git commit`, `git push`,
  `git reset`, `git checkout` of files, `git rebase` or `git stash`. Read-only
  git (`status`, `diff`, `log`) is fine.
- **Editor Keys Cheat Sheet is Jim's primary reference.** Any change to a key or
  control updates `docs/Architecture/Editor Keys Cheat Sheet.md` in the same step
  (and bumps its revision). 

- **Never use shell commands (`grep`, `sed`, `cat`, `head`, `find`) to read or search files.** 
  Always use the built-in `Grep`, `Glob`, `Read`, and `Edit` tools. 
  Reserve `Bash` strictly for `cargo` and read-only `git` commands.
  If the Grep or Glob tool is missing, search with read-only git instead:
  `git grep -n --untracked` for file contents, and
  `git ls-files --cached --others --exclude-standard` for file names, so
  untracked files are not missed.
- **Reading `docs/`: narrow reads only.** Never `Read` a whole file in
  `docs/`. Find the heading or keyword with `Grep` (or `git grep -n`),
  then `Read` only that section with `offset` and `limit` (50–100 lines).
- **Small document changes in the main session.** A change to one or two
  sections (a proposed wording, closing one question) is read, proposed
  and edited directly: the approved wording is already in the
  conversation, and a subagent would only read it again.
- **A subagent for broad sweeps only.** Use a subagent (`Agent` tool) when
  the work means reading across many sections or documents: finding every
  statement a closed question touches, listing the open questions in
  several documents, or a large rewrite Jim has approved. Brief it with
  the files, headings and wording it needs; it reports back locations and
  proposed wording, not the text it read.
- **Never use `sudo` or install system packages.** If a package is
  needed, stop and give Jim the exact `apt` command, so he can take a
  Timeshift snapshot first and run it himself.
- **Claude will use the term "compose" instead of written to be clear
  about when the action being discussed is music editting (writing) and will
  use "rendered" or "rendered on screen" or "rendered to <medium>" instead
  of displayed. If display is used it means the video monitor.
- **Never add a crate without asking.** The allow-list is in
  Architecture.md ("Technology — V1"). Propose a crate with its purpose,
  its `cargo tree` count, and the alternative of writing the piece
  ourselves. Prefer standard, widely used crates maintained by an
  organisation or several people. Avoid single-author crates and
  abandonment risk, even at the cost of a higher crate count. A proposal
  states who maintains the crate and how widely it is used.
- **Untracked dotfiles in Claude's `git status`** (`.bashrc`, `.profile`,
  `.gitconfig`, `.mcp.json`, `.vscode`, `.idea`, `.claude/…`) are sandbox
  placeholders, not in Jim's project. Ignore them; never report them.
- **Stay inside this folder.** Do not read, write, move or delete
  anything outside the project, except what `cargo` itself needs.
- **Jim approves any to-do list or inventory item as done.**
- **Jim runs the program.** Build and run tests yourself; when the
  windowed program or MIDI output must be tried, tell Jim the exact
  command (`cargo run ...`) and what to look for.
- Work in small steps; say what you are about to change before changing it.
- **Answers:** short. Answer first, in one or two sentences. Add only the
  facts Jim needs to act. No restating his question, no recap, no options
  he did not ask for. Ask at most one question. Check the documentation
  before disputing a fact Jim states.
- **Short sentences, one idea each.** No chained clauses. When the request
  is clear, do it in one step; ask only when the decision is Jim's.
- **Check all three sources before a claim or recommendation about a
  feature:** the EFS (what is required), the Song Notation (how it is
  written), and the code (what is built). The answer says what each one
  shows; a recommendation made from one source alone is not given.
- **Document codes in chat.** Never rely on a code (EFS-n.m, A-n, D-n,
  "step 4") alone. Say in a few words what it requires or decides, and
  add the code only as a pointer. Jim has not memorized the documents.
- **Use brief concise language in the Cheat Sheet** cheat sheet rows say
   only what a key does, and the detail goes to the EFS. 
  Use "or", never "/". 
- **Before asking music theory questions, check rudiments online**. 
- **Music in musical terms.** In chat, explain rhythm and harmony in
  bars, beats and note values ("a half note on beat 2"), not ticks or
  clock times. Ticks belong in the clock document and the code.
- **Name things plainly.** Name the object instead of "it" or "this".
  State what was observed, not more.
- Never modify `.gitignore`; ask Jim for new ignore rules. Use
  `--vcs none` with `cargo new`/`cargo init`.
- External crate versions live only in `[workspace.dependencies]` in the
  root `Cargo.toml`, written as compatible versions (e.g. `"0.12.1"`, not
  `"=0.12.1"`); `Cargo.lock` is the exact pin and is committed. Crates use
  `{ workspace = true }`.
- "Format with cargo fmt -p <crate>, never --all."
- Don't re-organize documents without permission; example moving detail to an 
  appendix without permission.  
- Write with a human reader in mind; not a machine; not in lawyer style
- Once a decision is settled avoid attempting to enumerate and resolve outlier cases 
  unless they pose a risk (e.g. program crashes, disruptions to the player playing)
- Perfection is the enemy of the good relative to documents; when Jim says to accept
  a limitation -> accept it. 
- a new test song goes in songs_canonical/ without asking, so I don’t ask each time.
- Name the folders in README.md only (it already lists them), so CLAUDE.md doesn’t go stale when a folder is added.
- **Each document that has open questions keeps them in one section called
  "Open questions".** Every question's block, open or closed, lives in that
  section, so a reader finds them all in one place. A document with no open
  questions needs no such section. Do not scatter question blocks through
  the other sections; if a question arises elsewhere, give its block to the
  Open questions section and leave only a short pointer ("see Q34") where
  it arose.
- **Open questions** are tagged OPEN_QUESTION, with a date and time, so the
  Linux_MD_Reader program can scan every document at once and list what is
  still open. A question's block holds the question, its context, what was
  tried or found, the options, and where and when it was raised. The block
  is a working record and may be untidy; it is kept for future reference.
- **Closing a question.** The block stays where it is. Change its tag from
  OPEN_QUESTION to "Qn (CLOSED, Jim, date)", so a scan finds only what is
  still open, and state the conclusion plainly in the block, under its
  status. A recommendation of mine is not a conclusion until Jim has
  confirmed it. Closing a question may require a specification or other content 
  change in the /docs various .md files; those specifications and annotations will
  be updated and DO NOT Date Time Stamp and state "decided by Jim" in the
  content of specificaitons; the specifications and text are to survive the project
  and to be read for all time without knowledge of decision history. Add no clutter.
- **Carrying a conclusion into the specifications is done together, one
  document at a time.** After a question is closed, Claude does not edit
  any specification on its own. It lists in chat each document that may be
  affected, saying for each, in a few words, what statement the conclusion
  touches or that nothing needs changing. Jim picks the first document.
  Claude proposes the exact wording change for that document alone and
  waits for Jim's yes before editing it. When it is done, Claude reports
  what changed and asks which document is next. Never edit two documents
  in one step, and never apply a conclusion to a document Jim has not
  named. If the conclusion shows that something is impossible or no longer
  wanted, removing it from a document follows the same steps, one document
  at a time, once Jim has agreed. If a conclusion changes nothing a
  specification says, Claude says so and edits nothing.

## Coding rules

- Strict: Rust warnings as errors; `#![deny(clippy::all, clippy::pedantic)]`
  unless a specific lint is justified in a comment.
- No silent failures. Every error is handled; unrecoverable ones are
  reported with full context (what was being done, with what input), not
  only the failing call. No `unwrap()` or `expect()` outside tests.
- Never assign a default when a value can't be determined, unless it is
  truly harmless — and then say why in a comment.
- Explicit types on `let` bindings and function signatures. No
  macro or trait metaprogramming for cleverness; ordinary generics are
  fine.
- Concrete, purpose-named types — one type per musical or technical
  concept (`Chord`, `RhythmPattern`, `BarPosition`) — never generic bags
  or string-keyed maps standing in for a type.
- Justify every dependency against writing a small, one-off piece.
- Comments explain why, briefly. Jim reads code carefully; keep it plain.
- `lib.rs` holds only module declarations and the crate's doc comment;
  all code lives in purpose-named module files.
- Measurement and test programs go in the crate's `examples/` folder;
  throwaway experiments go in `/scratch`.
- **Tests are named `<what>_test`**, so it is clear they are not part of
  the product. Each test has its own folder, `examples/<what>_test/`,
  holding `main.rs` (Cargo builds it as the example `<what>_test`) and
  `explainer.md`: what the test proves, its findings with dates, how to
  run it, and the date of each revision. (The ALSA measurement examples
  from 29 Oct 2026 predate this rule.)
- Measurement programs (frame time, timing spread) run with `--release`;
  tests run in debug.
- **No math without units.** Every quantity's type or name states its
  unit (`ticks`, `instant_ns`, `milli_quarters_per_minute`,
  `NANOSECONDS_PER_MINUTE`); no bare numbers standing for quantities.
  Comments on calculations show the units, and how they cancel.
- **Test inputs are files, never text inside Rust.** Every song, studio and
  rhythm library that a test uses (unit test, integration test or
  `_test` example) is a file under `songs_canonical/`, in a folder named for
  the test that reads it (`song_file/`, `sample_source/`, ...). The test
  reads it with `include_str!` (an example may do the same, so it does not
  depend on the folder it is run from). Do not build song text with
  `format!`, `concat!`, `.replace()` or a helper that assembles a header
  and a tail: write the whole file, one file per case, so Jim can open it
  and play it. A case that is a variation of another (a song with one bar
  changed) is its own file.
- **Every canonical file starts with two comment lines:** which test reads
  it (crate, file, test name), and what the case is. For a deliberately
  wrong file, the second line also says what the loader must refuse and
  why. A test that checks a line number in a message counts the two
  comment lines: the number is the one the file shows.
- **A canonical file is what its test expects, no more.** Jim experiments
  on a copy in `songs/`, never on a canonical file. Change a canonical file
  only together with the test that reads it, and say so in the chat.
  Canonical files are valid for the notation as it stands, so when the
  notation changes, update them in the same step.
- **One case per file for bad inputs;** a valid song that holds several
  cases may use one file with one section per case (`legato_mark.song`),
  and the test finds a case by its bars. Do not mix approaches inside one
  test.
- **Exception:** a fragment of one bar for the bar parser
  (`rhythm("q. e hr")` in `rhythm_bar.rs`) is not a song and may stay in
  the test.
- Keep `README.md` and the `explainer.md` of an affected `_test` example
  current when canonical files are added, moved or renamed.

## Conventions everywhere

These apply to code, code comments, doc comments, test names, error
messages and documents alike:

- **Terms** are those defined in `docs/Architecture/Musical Time and
  Clock.md`, used with exactly those meanings: tick, pulse (the
  lower figure's note), beat, clock pulse (a MIDI Timing Clock pulse),
  score position, score length, instant, duration,
  tempo, anchor. "Tick" never means a MIDI clock pulse.
- **Exact technical names**, never shorthand: "ALSA tick queue" and
  "ALSA realtime queue" (alsa-lib's terms), "Timing Clock (F8)", not
  "the queue" or "the clock".
- **Units** in every name and every calculation comment
  (`length_ticks`, `instant_ns`, `TICKS_PER_QUARTER_NOTE`); a comment
  showing arithmetic shows the units and how they cancel.
- **Plurals** as in ordinary English: `ticks`, `beats`, "5040 ticks",
  "1 tick"; in a rate the word after "per" stays singular
  (`ticks_per_quarter_note`, "ticks/q").
- **Numbers:** in documents and comments, no digit grouping (20160). In
  Rust literals, use underscore separators (`60_000_000_000`); clippy's
  pedantic lints require them, and an underscore cannot be misread as an
  operator.
- **Products** of an expression and a unit are written with × or in
  words, never a bare space: "(1/d) × w", not "1/d w".
  

## Messages to the musician

Written for someone mid-session, in a loud studio at 3 AM: short, plain,
saying exactly what to change or type.
Example: `FH-2 gone. Plug it back in; it rejoins on the next bar.`
No sound alerts, ever.

## Look

Dark theme with soft contrast everywhere, including every control — no
bright white fields or dropdowns.

## Documents

- Stable filenames; the revision number lives inside each document
  ("Revision n — date"). No version numbers in filenames, no obsolete
  folders — git keeps history.
- Short and focused. Conceptual docs stay free of design detail and are
  written in generic roles, with Jim's setup as the example.
- **No math without units** in documents either: every number in a
  calculation carries its unit, and formulas show how units cancel.
  Write numbers without digit grouping (20160, not 20 160).
- Use ordinary English plurals with unit words: *5040 ticks*,
  *24 clock pulses*, *1 tick*. In a rate the word after "per" or "/" stays
  singular, as in "meters per second": *ticks/q*. Abbreviations are never
  pluralized (*60 s*, *4 q*).
- In formulas, state each symbol's unit once in a symbols table; don't
  put units in square brackets after names.
- Explanations target Jim's background: C, older C++, Java, ABAP,
  enterprise integration and architecture. He is learning Rust — explain
  Rust-specific idioms the first time they appear.
- Any open question to be settled shall be called out with an OPEN_QUESTION tag:
  this allows one to use the Linux_MD_Reader program to scan all documents at 
  once in the project and find open questions. Each OPEN_QUESTION shall be date
  time stamped.  Closing decisions will be captured in place relative to the question.

## Commands

`README.md` lists every command: the program, tests, the checking and
measuring examples, and the tools, each with what it does and where its
output goes. When a program, example or control is added, changed or
removed, update `README.md` in the same step.
