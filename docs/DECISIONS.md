# DECISIONS

What was decided, why, and what changed when. This is the only document that looks backwards. Nothing in ONTOLOGY or CRITERIA depends on it. Statuses: *Decided* (by the user), *Proposed* (by Claude, pending review).

## Decisions

### Purpose and scope

### D-1 The purpose and the order of the four goals — *Decided*
- **Alternatives:** other orderings, in particular putting visible context ahead of the unattended loop.
- **Why:** the user's stated aim is a loop that keeps working while they steer by adding tasks; the other goals are what make such a loop safe and usable.
- **Evidence:** none measured.
- **History:**
  - 2026-09-14 — the user named the continuous loop as the end goal.
  - 2026-11-30 — purpose, goals G-1 to G-4, their order and the non-goals confirmed as written.

### D-2 A local service for one user — *Decided*
- **Alternatives:** self-hosted with a shared-secret login; hosted with accounts.
- **Why:** there is one user. No login, no per-user data, one database file.
- **Evidence:** none measured.
- **History:**
  - 2026-11-30 — decided; unbuilt. Until now the system has been a browser-only app.

### Storage

### D-3 SQLite is the store — *Decided*
- **Alternatives:** DuckDB, which the browser version uses through WASM; a key-value store.
- **Why:** the access patterns are ordered children by parent, multi-row operations that must be atomic, a compare-and-swap update, and search. SQLite does each directly. DuckDB is columnar and built for analytics, and its lack of cascade deletes and row counts already forced workarounds. A key-value store would need ordering, transactions and search rebuilt on top.
- **Evidence:** reasoning from the operations in `browser/js/docmem_tools`; nothing measured.
- **History:**
  - 2026-11-30 — decided; unbuilt.

### D-4 Rust, with axum and rusqlite — *Decided*
- **Alternatives:** sqlx in place of rusqlite; actix-web in place of axum.
- **Why:** the user chose Rust. rusqlite with bundled SQLite behind one writer is the least machinery for a single-user file; sqlx's compile-time checks and migrations are more ceremony than this needs.
- **Evidence:** none measured.
- **History:**
  - 2026-11-30 — decided; unbuilt.

### D-5 Every store operation is one transaction, in WAL mode — *Decided*
- **Alternatives:** the fuller design once specified (isolation levels, snapshot reads, retry policy); no transactions, as the browser version runs.
- **Why:** serves Durable. With one writer and one run at a time, isolation levels and deadlock handling have nothing to do, so only all-or-nothing operations and crash safety are kept.
- **Evidence:** none measured. The browser version's add summary can stop halfway and leave nodes moved under a summary that was never completed.
- **History:**
  - before 2026-07 — a full atomicity specification was written for SQLite; none of it was built, because the store became DuckDB WASM with auto-commit.
  - 2026-11-30 — reduced form decided; unbuilt.

### D-6 Optimistic locking is kept — *Decided*
- **Alternatives:** keep the hash but stop comparing it; drop the hash.
- **Why:** it is cheap, it is what the browser version does, and it still catches an operation that acts on a stale read of a node.
- **Evidence:** none measured.
- **History:**
  - before 2026-07 — built in the browser version as a SHA-512 compare-and-swap.
  - 2026-11-30 — kept for the service; unbuilt there.

### D-7 The hash covers parent, context, text and order, and not readonly — *Decided*
- **Alternatives:** include readonly; include timestamps.
- **Why:** the reason for excluding readonly was not recorded. Timestamps are excluded because every write changes them.
- **Evidence:** none.
- **History:**
  - before 2026-07 — built.

### D-8 Docmems are created only explicitly — *Decided*
- **Alternatives:** open-or-create, where naming a root id brings it into being.
- **Why:** a model that "creates" or opens a docmem that already exists, or one that was never meant to exist, ends up writing into the wrong tree.
- **Evidence:** in a 2026-09-12 run a worker called `docmem_create` with the id of its own task docmem, was told it succeeded, and wrote eleven paragraphs into the task tree.
- **History:**
  - 2026-09-12 — `docmem_create` refuses an id that already names a docmem.
  - 2026-11-30 — extended: reading a missing root is an error everywhere, and an empty root id is refused; unbuilt. The browser version still creates a root whenever one is opened by id.

### Node model

### D-9 Node ids are global — *Decided*
- **Alternatives:** ids scoped to a docmem, with commands bound to one.
- **Why:** every lookup already went by id alone against one table, so a binding suggested a boundary that did not exist. The read-set, not the id, decides what a worker can see.
- **Evidence:** none measured.
- **History:**
  - 2026-09-14 — commands lost their docmem binding; six unused command methods removed.

### D-10 Nodes are told apart by context, with no type field — *Decided*
- **Alternatives:** a type column with a fixed set of kinds.
- **Why:** new kinds of node (tasks, lenses, summaries) were added without schema changes.
- **Evidence:** none measured.
- **History:**
  - before 2026-07 — built.
  - 2026-09-12 — context name and value may be empty, so a task with no lens needs no placeholder.

### D-11 New siblings sit ORDER_WEIGHT of the way into the gap from its lower side — *Decided*
- **Alternatives:** the midpoint.
- **Why:** inserts usually run forward, each after the one before. Staying near the lower bound leaves most of the gap for the next insert.
- **Evidence:** Modeled by: the arithmetic claim in the earlier spec that this allows about three times as many sequential inserts as the midpoint before floating-point precision runs out (unverified).
- **History:**
  - before 2026-07 — built.

### D-12 Tokens are estimated as characters divided by CHARS_PER_TOKEN — *Decided*
- **Alternatives:** a real tokenizer.
- **Why:** it needs no model-specific tokenizer and is close enough for prose.
- **Evidence:** none measured. A July 2026 review noted the estimate can be off by a factor of two for code or CJK text.
- **History:**
  - before 2026-07 — built, counting UTF-16 units because that is JavaScript's string length.
  - 2026-11-30 — the service counts Unicode characters; unbuilt.

### D-13 A node is always shown as its metadata line followed by its text — *Decided*
- **Alternatives:** a labelled field list per node (id, parent, order, token count) with separators.
- **Why:** serves Plain and G-3. One identity format in structure output, search hits and context messages keeps a model's picture consistent; indentation carries the hierarchy.
- **Evidence:** none measured.
- **History:**
  - 2026-09-07 — context messages changed from field lists to metadata line plus text.

### D-14 Readonly protects a node's content and context, nothing else — *Decided*
- **Alternatives:** also refuse delete; refuse delete and move.
- **Why:** imported source text should not be rewritten, but it still needs to be organized, folded and removed.
- **Evidence:** none.
- **History:**
  - before 2026-07 — built.
  - 2026-11-30 — confirmed as the intended protection.

### D-15 The context length limit applies to agent commands only — *Decided*
- **Alternatives:** enforce 24 characters and a non-empty type in the store for every writer.
- **Why:** the limit exists to keep models from putting content into metadata. The framework itself writes longer values, such as timestamps and file-derived root ids.
- **Evidence:** none.
- **History:**
  - before 2026-07 — built in the command layer.
  - 2026-11-30 — confirmed as the intended scope.

### Compression

### D-16 A summary stands in for its subtree — *Decided*
- **Alternatives:** expansion descends into summaries; summaries only over leaf nodes.
- **Why:** serves G-1. The harness folds a finished task by summarizing it in place, and a task may have child tasks. Once a summary can hide a subtree, expansion has to honour it or the tree never compresses.
- **Evidence:** none measured.
- **History:**
  - 2026-09-12 — add summary accepts nodes with children and a range of one; expansion stops at a summary.

### D-17 Summaries are explicit and keep what they summarize — *Decided*
- **Alternatives:** summaries that replace their sources; automatic summarization.
- **Why:** serves Inspectable. Compression is something a person can see and undo.
- **Evidence:** none.
- **History:**
  - before 2026-07 — built.

### Search

### D-18 Three search modes that behave alike — *Decided*
- **Alternatives:** literal search only; ranked full-text search; semantic search.
- **Why:** literal search is small and needed by everything else. All modes are case-insensitive and unanchored so a small model learns one behaviour.
- **Evidence:** none measured.
- **History:**
  - 2026-09-07 — built over DuckDB `LIKE` and `regexp_matches`, with snippets cut by a JavaScript regular expression.
  - 2026-11-30 — one regular-expression engine for filter and snippet decided; unbuilt.

### Interchange

### D-19 TOML is an interchange format; the database is the store — *Decided*
- **Alternatives:** import only; no TOML; reproducing the JavaScript reader's failures exactly.
- **Why:** existing dumps, the house-style docmem and task templates are TOML files, and an exported docmem is easy to review. The service reads all of them but does not copy two faults of the JavaScript reader.
- **Evidence:** under Node, the JavaScript `parseContext` returns nulls for `task_list:tasks:2026-09-13T23:35:40.026Z`, so task and chat docmems cannot be imported there; and multi-line content comes back trimmed.
- **History:**
  - before 2026-07 — TOML export and import built as the only way to keep a docmem.
  - 2026-11-30 — role reduced to interchange; context splits on the first two colons; whitespace preserved; unbuilt.

### D-20 Imported text files are readonly — *Decided*
- **Alternatives:** writable, which is what the browser code does.
- **Why:** the design is that agents write beside source text, not over it.
- **Evidence:** none.
- **History:**
  - before 2026-07 — specified; the browser importers have always written `readonly = 0`.
  - 2026-11-30 — confirmed as specified; unbuilt.

### D-21 Serialize skips only a root — *Decided*
- **Alternatives:** always skip the start node.
- **Why:** serializing a subtree should give that node's text and what is under it; a root is a container with no text of its own.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — the code's behaviour confirmed over the earlier spec's wording.

### D-22 Seed docmems are created when absent, with an explicit reseed — *Decided*
- **Alternatives:** reseed on every start, as the browser version does.
- **Why:** with a durable store, reseeding on start would overwrite the user's edits to the root prompt. A reseed command gives a way back to the shipped text.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — decided; unbuilt.

### D-23 `parent_id` is an enforced foreign key — *Decided*
- **Alternatives:** no constraint, as in the browser version, with the tree-shape invariant held by the rules alone.
- **Why:** the database then refuses an orphan whatever code wrote it.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — proposed and accepted the same day; unbuilt.

### D-24 Siblings are renumbered when an order gap runs out — *Decided*
- **Alternatives:** leave equal orders to sort unpredictably, as the browser version does; refuse the insert.
- **Why:** serves Durable. Renumbering is invisible to agents and keeps ids, where a refusal would hand a small model a problem it cannot reason about.
- **Evidence:** none measured; how many inserts exhaust a gap has not been counted.
- **History:**
  - 2026-11-30 — decided; unbuilt.

### D-25 An imported node whose id is already taken gets a new id — *Decided*
- **Alternatives:** fail the import and name the id; give every imported interior node a new id.
- **Why:** interior ids carry no meaning, and a copy of a saved docmem should load beside its original. Ids that are free stay as written so a save and load keeps them stable.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — decided; unbuilt. The browser version fails partway on such a file, after deleting the docmem it was replacing.

### D-26 A copy reads its source before writing — *Decided*
- **Alternatives:** refuse a copy whose target is inside the copied subtree.
- **Why:** copying a node under itself is a reasonable request and has an obvious meaning once the source is read first.
- **Evidence:** by reading `copyNodeRecursive`: the browser version reads children after inserting the copy, so such a copy does not terminate. Not run.
- **History:**
  - 2026-11-30 — proposed after the independent check and accepted the same day; unbuilt.

### D-27 TOML import refuses a duplicate id, a readonly value other than 0 or 1, and orders siblings by file position — *Decided*
- **Alternatives:** the JavaScript reader's behaviour: the last duplicate silently wins, any non-zero readonly value is stored, and a section placed before its parent sorts after its later siblings.
- **Why:** each of the three is an accident of the reader's implementation, and none appears in a file the exporter writes.
- **Evidence:** found by an independent read of `persist/toml.js` against this document on 2026-11-30.
- **History:**
  - 2026-11-30 — proposed after the independent check and accepted the same day; unbuilt.

### D-28 The context string is exported on one line with backslash escapes — *Decided*
- **Alternatives:** the JavaScript exporter's rule, which writes a context containing a quote or backslash as a triple-quoted block that its own importer cannot read.
- **Why:** a context is short and single-line by nature.
- **Evidence:** confirmed under Node on 2026-11-30 that such a context does not survive a JavaScript round trip.
- **History:**
  - 2026-11-30 — proposed after the independent check and accepted the same day; unbuilt.

## Records

### 2026-11-30 — Specs converted to the ontology doc set, docmem half
ONTOLOGY, CRITERIA and DECISIONS replace SPEC_DOCMEM, SPEC_DOCMEM_ATOMICITY and SPEC_DOCMEM_SERIALIZATION for the docmem core. The conversion followed the code where the specs disagreed with it. The disagreements:

- The serialization spec described a record format with `---` terminators that nothing implements; the code writes TOML sections.
- The atomicity spec was never built; the browser store auto-commits.
- Context fields were specified as 0 to 24 characters everywhere; only the command layer checks, and it refuses an empty type.
- Add summary was specified to roll back on failure; it can stop halfway.
- Serialize was specified to skip the start node; it skips only a root.
- Text imports were specified readonly; they are written writable.
- Order interpolation was specified as weighted toward the adjacent sibling; in the code the new node sits a fifth of the way into the gap from its lower side, for both before and after.
- Move was specified as confined to one docmem; the check is in the agent command, and the store itself allows any move.
- Root ids were specified as user-chosen; an empty id is accepted.
- Regex search was specified as one engine; the filter and the snippet use two.

An independent check of the finished document against the code then found further faults in the JavaScript TOML reader (lines of content read as comments or section headers, a context with a quote or backslash that cannot be read back, a duplicate id silently accepted) and a copy that does not terminate when its target is inside its source. The service's rules avoid each.

The full map, including the rulings, is `docs/CONVERSION_MAP.md`.

### 2026-11-30 — Browser app moved under browser/
`index.html`, `css/`, `js/` and `favicon.svg` moved to `browser/` so the root is free for the service. The served URLs did not change.

### 2026-09-07 — Specs describe the system as built; history goes in a log
Specs, code and comments were to carry no deltas or rationale, with both kept in an append-only architecture log. This document takes over that role from the log.

## Deliberately left out

- **Vector search and everything built on it** (embeddings for every node, trace-up, summary attraction, semantic prioritization in expansion): once tasks carry explicit read-sets, a worker rarely needs to find context by similarity. Non-goal for now.
- **Wiki and work-product projections**: an 816-line design that was never started. Non-goal for now.
- **The bash-style command parser**: replaced by pytool and unused.
- **The `---` record serialization format**: never implemented; TOML does the job.
- **Isolation levels, snapshot reads, deadlock handling, automatic retry of lost locks**: nothing to do with one writer and one run at a time.
- **Note nodes beside readonly nodes**: a convention described in prose that no code created or checked.
- **Automatic summarization, version history of node text, sticky nodes, @-tag links, priority flags for expansion**: listed as future work in the earlier spec; none has a use that the task harness needs today.
