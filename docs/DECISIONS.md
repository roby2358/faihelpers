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
  - 2026-11-30 — built: `src/main.rs` runs one local process (`server::launch`) that owns the store, the runs and the clients.

### Storage

### D-3 SQLite is the store — *Decided*
- **Alternatives:** DuckDB, which the browser version uses through WASM; a key-value store.
- **Why:** the access patterns are ordered children by parent, multi-row operations that must be atomic, a compare-and-swap update, and search. SQLite does each directly. DuckDB is columnar and built for analytics, and its lack of cascade deletes and row counts already forced workarounds. A key-value store would need ordering, transactions and search rebuilt on top.
- **Evidence:** reasoning from the operations in `browser/js/docmem_tools`; nothing measured.
- **History:**
  - 2026-11-30 — decided; unbuilt.
  - 2026-11-30 — built: the node store in `src/store.rs` keeps every node in one SQLite table through one connection.

### D-4 Rust, with axum and rusqlite — *Decided*
- **Alternatives:** sqlx in place of rusqlite; actix-web in place of axum.
- **Why:** the user chose Rust. rusqlite with bundled SQLite behind one writer is the least machinery for a single-user file; sqlx's compile-time checks and migrations are more ceremony than this needs.
- **Evidence:** none measured.
- **History:**
  - 2026-11-30 — decided; unbuilt.
  - 2026-11-30 — built in part: the crate uses rusqlite with bundled SQLite; axum is not yet in use.
  - 2026-11-30 — built: the service binary serves HTTP and the WebSocket with axum, static files with tower-http.

### D-5 Every store operation is one transaction, in WAL mode — *Decided*
- **Alternatives:** the fuller design once specified (isolation levels, snapshot reads, retry policy); no transactions, as the browser version runs.
- **Why:** serves Durable. With one writer and one run at a time, isolation levels and deadlock handling have nothing to do, so only all-or-nothing operations and crash safety are kept.
- **Evidence:** none measured. The browser version's add summary can stop halfway and leave nodes moved under a summary that was never completed.
- **History:**
  - before 2026-07 — a full atomicity specification was written for SQLite; none of it was built, because the store became DuckDB WASM with auto-commit.
  - 2026-11-30 — reduced form decided; unbuilt.
  - 2026-11-30 — built in part: the store opens in WAL mode and create node, with any renumbering it needs, is one transaction; the multi-row rules are not built.
  - 2026-11-30 — built for the tree operations: delete subtree, move, copy and add summary each run in one rusqlite transaction, and a failure forced partway leaves every row as it was. TOML import and reseed are not built.
  - 2026-11-30 — built for TOML import, reseed and text import: each runs in one transaction, and an import or reseed forced to fail partway leaves the replaced docmem in place.
  - 2026-11-30 — built: every multi-node write in `src/store.rs` and `src/persist/` is one transaction, so the rule is fully built. Forced-failure tests show the all-or-nothing outcome; no test reads from a second connection while a write runs, so R-43's between-states property is still not covered.

### D-6 Optimistic locking is kept — *Decided*
- **Alternatives:** keep the hash but stop comparing it; drop the hash.
- **Why:** it is cheap, it is what the browser version does, and it still catches an operation that acts on a stale read of a node.
- **Evidence:** none measured.
- **History:**
  - before 2026-07 — built in the browser version as a SHA-512 compare-and-swap.
  - 2026-11-30 — kept for the service; unbuilt there.
  - 2026-11-30 — built in the service: updates are `UPDATE ... WHERE id = ? AND hash = ? RETURNING id`, and a lost race is an `OptimisticLock` error saying whether the node was deleted or changed.

### D-7 The hash covers parent, context, text and order, and not readonly — *Decided*
- **Alternatives:** include readonly; include timestamps.
- **Why:** the reason for excluding readonly was not recorded. Timestamps are excluded because every write changes them.
- **Evidence:** none.
- **History:**
  - before 2026-07 — built.
  - 2026-11-30 — built in the service with the same formula.

### D-8 Docmems are created only explicitly — *Decided*
- **Alternatives:** open-or-create, where naming a root id brings it into being.
- **Why:** a model that "creates" or opens a docmem that already exists, or one that was never meant to exist, ends up writing into the wrong tree.
- **Evidence:** in a 2026-09-12 run a worker called `docmem_create` with the id of its own task docmem, was told it succeeded, and wrote eleven paragraphs into the task tree.
- **History:**
  - 2026-09-12 — `docmem_create` refuses an id that already names a docmem.
  - 2026-11-30 — extended: reading a missing root is an error everywhere, and an empty root id is refused; unbuilt. The browser version still creates a root whenever one is opened by id.
  - 2026-11-30 — built in the store: there is no open-or-create; create root refuses "", `last` and a taken id, and reading or appending to a missing root is an error.
  - 2026-11-30 — built in the agent command layer: `docmem_create` refuses an empty or blank id, and refuses an existing docmem with the message saying how to add to it.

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
  - 2026-11-30 — built in the service.

### D-12 Tokens are estimated as characters divided by CHARS_PER_TOKEN — *Decided*
- **Alternatives:** a real tokenizer.
- **Why:** it needs no model-specific tokenizer and is close enough for prose.
- **Evidence:** none measured. A July 2026 review noted the estimate can be off by a factor of two for code or CJK text.
- **History:**
  - before 2026-07 — built, counting UTF-16 units because that is JavaScript's string length.
  - 2026-11-30 — the service counts Unicode characters; unbuilt.
  - 2026-11-30 — built in the service, counting Unicode characters.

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
  - 2026-11-30 — built in the service store: update content and update context refuse a readonly node.

### D-15 The context length limit applies to agent commands only — *Decided*
- **Alternatives:** enforce 24 characters and a non-empty type in the store for every writer.
- **Why:** the limit exists to keep models from putting content into metadata. The framework itself writes longer values, such as timestamps and file-derived root ids.
- **Evidence:** none.
- **History:**
  - before 2026-07 — built in the command layer.
  - 2026-11-30 — confirmed as the intended scope.
  - 2026-11-30 — built in the service's command layer (`src/commands.rs`): fields are trimmed and checked against CONTEXT_FIELD_MAX there and nowhere else; the store accepts any value.

### Compression

### D-16 A summary stands in for its subtree — *Decided*
- **Alternatives:** expansion descends into summaries; summaries only over leaf nodes.
- **Why:** serves G-1. The harness folds a finished task by summarizing it in place, and a task may have child tasks. Once a summary can hide a subtree, expansion has to honour it or the tree never compresses.
- **Evidence:** none measured.
- **History:**
  - 2026-09-12 — add summary accepts nodes with children and a range of one; expansion stops at a summary.
  - 2026-11-30 — built in the service: `add_summary` reparents a range of any nodes under the new node, and `expand_to_length` does not descend into a summary other than its start.

### D-17 Summaries are explicit and keep what they summarize — *Decided*
- **Alternatives:** summaries that replace their sources; automatic summarization.
- **Why:** serves Inspectable. Compression is something a person can see and undo.
- **Evidence:** none.
- **History:**
  - before 2026-07 — built.
  - 2026-11-30 — built in the service: add summary moves the range under the summary and deletes nothing.

### Search

### D-18 Three search modes that behave alike — *Decided*
- **Alternatives:** literal search only; ranked full-text search; semantic search.
- **Why:** literal search is small and needed by everything else. All modes are case-insensitive and unanchored so a small model learns one behaviour.
- **Evidence:** none measured.
- **History:**
  - 2026-09-07 — built over DuckDB `LIKE` and `regexp_matches`, with snippets cut by a JavaScript regular expression.
  - 2026-11-30 — one regular-expression engine for filter and snippet decided; unbuilt.
  - 2026-11-30 — built: the Rust `regex` crate, case-insensitive, serves the filter and the snippet in all three modes; the filter runs in Rust over the subtree's rows rather than in SQL.

### Interchange

### D-19 TOML is an interchange format; the database is the store — *Decided*
- **Alternatives:** import only; no TOML; reproducing the JavaScript reader's failures exactly.
- **Why:** existing dumps, the house-style docmem and task templates are TOML files, and an exported docmem is easy to review. The service reads all of them but does not copy two faults of the JavaScript reader.
- **Evidence:** under Node, the JavaScript `parseContext` returns nulls for `task_list:tasks:2026-09-13T23:35:40.026Z`, so task and chat docmems cannot be imported there; and multi-line content comes back trimmed.
- **History:**
  - before 2026-07 — TOML export and import built as the only way to keep a docmem.
  - 2026-11-30 — role reduced to interchange; context splits on the first two colons; whitespace preserved; unbuilt.
  - 2026-11-30 — built in `src/persist`: the importer splits the context on its first two colons and preserves content whitespace; `toml/house-style.toml` imports and re-exports to identical text, and a local browser dump imports every root, task and chat roots included.

### D-20 Imported text files are readonly — *Decided*
- **Alternatives:** writable, which is what the browser code does.
- **Why:** the design is that agents write beside source text, not over it.
- **Evidence:** none.
- **History:**
  - before 2026-07 — specified; the browser importers have always written `readonly = 0`.
  - 2026-11-30 — confirmed as specified; unbuilt.
  - 2026-11-30 — built: `import_text` writes each line or paragraph readonly under a writable root.

### D-21 Serialize skips only a root — *Decided*
- **Alternatives:** always skip the start node.
- **Why:** serializing a subtree should give that node's text and what is under it; a root is a container with no text of its own.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — the code's behaviour confirmed over the earlier spec's wording.
  - 2026-11-30 — built in the service: `serialize` drops only a root, so a non-root start node's text is included.

### D-22 Seed docmems are created when absent, with an explicit reseed — *Decided*
- **Alternatives:** reseed on every start, as the browser version does.
- **Why:** with a durable store, reseeding on start would overwrite the user's edits to the root prompt. A reseed command gives a way back to the shipped text.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — decided; unbuilt.
  - 2026-11-30 — built: the shipped content is a TOML file in `src/seeds`; seeding imports it when the root is absent, and reseed imports it over the existing tree. Seeding is a store operation the server's start will call after opening the store.

### D-23 `parent_id` is an enforced foreign key — *Decided*
- **Alternatives:** no constraint, as in the browser version, with the tree-shape invariant held by the rules alone.
- **Why:** the database then refuses an orphan whatever code wrote it.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — proposed and accepted the same day; unbuilt.
  - 2026-11-30 — built: the schema declares the key and the store turns enforcement on for its connection.

### D-24 Siblings are renumbered when an order gap runs out — *Decided*
- **Alternatives:** leave equal orders to sort unpredictably, as the browser version does; refuse the insert.
- **Why:** serves Durable. Renumbering is invisible to agents and keeps ids, where a refusal would hand a small model a problem it cannot reason about.
- **Evidence:** none measured; how many inserts exhaust a gap has not been counted.
- **History:**
  - 2026-11-30 — decided; unbuilt.
  - 2026-11-30 — built for create node; move and copy are not built.
  - 2026-11-30 — built for move and copy: their placement renumbers in the same transaction, and a move re-reads the node it moves in case the renumbering rewrote it.

### D-25 An imported node whose id is already taken gets a new id — *Decided*
- **Alternatives:** fail the import and name the id; give every imported interior node a new id.
- **Why:** interior ids carry no meaning, and a copy of a saved docmem should load beside its original. Ids that are free stay as written so a save and load keeps them stable.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — decided; unbuilt. The browser version fails partway on such a file, after deleting the docmem it was replacing.
  - 2026-11-30 — built: a taken or reserved interior id gets a generated id that also avoids every id in the file, and its children follow it.

### D-26 A copy reads its source before writing — *Decided*
- **Alternatives:** refuse a copy whose target is inside the copied subtree.
- **Why:** copying a node under itself is a reasonable request and has an obvious meaning once the source is read first.
- **Evidence:** by reading `copyNodeRecursive`: the browser version reads children after inserting the copy, so such a copy does not terminate. Not run.
- **History:**
  - 2026-11-30 — proposed after the independent check and accepted the same day; unbuilt.
  - 2026-11-30 — built: `copy_node` reads the whole source subtree before its first insert, so a copy under its own descendant is finite.

### D-27 TOML import refuses a duplicate id, a readonly value other than 0 or 1, and orders siblings by file position — *Decided*
- **Alternatives:** the JavaScript reader's behaviour: the last duplicate silently wins, any non-zero readonly value is stored, and a section placed before its parent sorts after its later siblings.
- **Why:** each of the three is an accident of the reader's implementation, and none appears in a file the exporter writes.
- **Evidence:** found by an independent read of `persist/toml.js` against this document on 2026-11-30.
- **History:**
  - 2026-11-30 — proposed after the independent check and accepted the same day; unbuilt.
  - 2026-11-30 — built in the Rust importer.

### D-28 The context string is exported on one line with backslash escapes — *Decided*
- **Alternatives:** the JavaScript exporter's rule, which writes a context containing a quote or backslash as a triple-quoted block that its own importer cannot read.
- **Why:** a context is short and single-line by nature.
- **Evidence:** confirmed under Node on 2026-11-30 that such a context does not survive a JavaScript round trip.
- **History:**
  - 2026-11-30 — proposed after the independent check and accepted the same day; unbuilt.
  - 2026-11-30 — built in the Rust exporter.

### D-66 TOML import refuses an unreachable section and a root id held by an interior node, and checks a whole dump before writing — *Proposed*
- **Alternatives:** for a cycle of sections, the JavaScript reader's "circular dependency" error, reached only after inserting what it could; for a root id held by an interior node, deleting that node's docmem or giving the root a new id; for a dump, committing each docmem as it is read.
- **Why:** a section whose parent chain never reaches the root has no place in the tree; deleting another docmem because one of its interior ids matches a file's root id would destroy unrelated work, and a root id is chosen, so renaming it would surprise; checking a dump whole keeps a typo in its last docmem from leaving it half loaded.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — proposed and built with the Rust importer.

### Agents and orchestration

### D-29 Orchestration is built from docmem primitives — *Decided*
- **Alternatives:** separate abstractions for delegation, task management and loop running.
- **Why:** serves Inspectable and Plain. A lens is a docmem, a task is a node, a worker is an agent run seeded from a task, and the scheduler is plain code, not a model. Designing the three as separate generic things stalled repeatedly; they are one thing seen from three sides.
- **Evidence:** none measured.
- **History:**
  - 2026-09-07 — decided.

### D-30 There is no master agent; work is a queue held in a docmem — *Decided*
- **Alternatives:** a master agent that delegates and waits (the earlier `delegate` and `complete` commands).
- **Why:** serves G-1. A master agent is one place where context and cost pile up, and a model is a poor scheduler. A queue in a docmem can be seen and edited while it runs.
- **Evidence:** none measured.
- **History:**
  - 2026-09-07 — decided, with task status held in `context_value`.
  - 2026-09-12 — built as the task harness; `delegate` and `complete` removed; status moved into the state block in the task text.
  - 2026-11-30 — built in the service: `harness::Harness` selects and runs tasks from a task docmem with the state-block ledger.

### D-31 Workers see a read-set; the chat agent sees everything — *Decided*
- **Alternatives:** every docmem in every agent's context; agents choosing their own context with commands.
- **Why:** serves G-4 and G-2. Showing every docmem to every worker on every turn multiplies cost. Letting a model widen its own context invites it to read until the window is full, so visibility is granted by the user and the harness.
- **Evidence:** a 2026-09-12 run in which a worker that could not see the story it had created spent 78 turns rebuilding it from search snippets.
- **History:**
  - 2026-09-07 — decided ahead of the queue.
  - 2026-09-12 — a docmem a worker creates joins its read-set at once.
  - 2026-09-12 — the new root is recorded on the task root, not the running task, so later sibling tasks see it too.
  - 2026-11-30 — built in the service: the read-set runs from the task root through each read key; a created docmem joins the running read-set through the agent loop's `on_created` hook and is appended to the task root's read key.

### D-32 The task harness ends runs only through `suspend` and `finish` — *Decided*
- **Alternatives:** ending a run whenever a response has no tool call.
- **Why:** serves G-1. Two explicit endings make each run's outcome unambiguous and let a task say whether it is done or wants to come back.
- **Evidence:** none measured.
- **History:**
  - 2026-09-12 — built.
  - 2026-11-30 — built in the service: the task router's `suspend` and `finish` set `terminate` on their result; the chat router fails both.

### D-33 A later failure in the same response cancels `suspend` or `finish` — *Decided*
- **Alternatives:** letting the terminator stand.
- **Why:** folding a task as done while the last calls of its response failed hid the error under a summary.
- **Evidence:** none measured.
- **History:**
  - 2026-09-12 — built.
  - 2026-11-30 — built in the service: `execute_response` marks the failing output "(suspend cancelled)" or "(finish cancelled)" and drops the terminator.

### D-34 Nudges answer a tool-less response, with a specific one for native tool-call markup — *Decided*
- **Alternatives:** ending the run at the first tool-less response; one generic nudge.
- **Why:** serves G-3. Naming the mistake gives a stuck small model a way out at no cost.
- **Evidence:** a 2026-09-12 run in which a Flash 4.1 worker wrote every call in DSML markup through three attempts and ten generic nudges.
- **History:**
  - 2026-09-12 — generic nudge built with the harness.
  - 2026-09-12 — markup-specific nudge added.
  - 2026-11-30 — built in the service: `agent_loop::task_nudge` with the two messages and the native-markup test, used through the loop's nudge option.

### D-35 The task message leads with doing the work — *Decided*
- **Alternatives:** leading with how to split a task into children.
- **Why:** serves G-3. A small model read the splitting advice as the instruction.
- **Evidence:** a 2026-09-12 Dolphin Mistral 24B run in which every worker created a child restating its own instruction, suspended, and finished on "created a subtask".
- **History:**
  - 2026-09-12 — reworded at the same length.

### D-36 Tasks may be added while the harness runs — *Decided*
- **Alternatives:** requiring a stop before any hand edit.
- **Why:** serves G-1 and Steerable. Stopping the loop to add a task defeats the loop. The append is safe because the harness writes only the running task's node.
- **Evidence:** none measured.
- **History:**
  - 2026-09-14 — add task allowed in every state and always appended under the root.
  - 2026-11-30 — built in the service: `Supervisor::add_task` is allowed in every state; edit, requeue, move and delete are refused while that docmem's harness is started.

### D-37 The harness has two states, started and stopped — *Decided*
- **Alternatives:** a third idle state that waits for the next task to be added.
- **Why:** while the user is the only one adding tasks, a start click is cheaper than a third state. Worth revisiting if something else ever feeds the queue.
- **Evidence:** none.
- **History:**
  - 2026-09-14 — idle removed; an empty queue stops the harness.
  - 2026-11-30 — built in the service: started and stopped only; an empty queue logs and stops. The state turns stopped when the session task has ended, not when stop is asked, so a second start cannot overlap a session still unwinding; proposed, since the browser version turned stopped at once.

### D-38 An unattended queue needs a stop, retries and a budget — *Decided*
- **Alternatives:** running the queue without them.
- **Why:** serves G-1 and G-4. A queue that cannot be stopped, that fails on a network blip, and that spends without limit cannot be left alone.
- **Evidence:** none measured.
- **History:**
  - 2026-09-07 — decided as a precondition for unattended runs.
  - 2026-09-12 — stop built.
  - 2026-11-30 — retry with backoff and the session token budget built.
  - 2026-11-30 — built in the service: retries on RETRY_DELAYS with a notice callback before each wait, the wait ended at once by the cancel token; the agent loop's token limit ends a run as budget. The harness's session budget is still to be built.
  - 2026-11-30 — built in the service: the session budget is checked before each selection and passed to each run as what is left; stop cancels the session's token.

### D-39 Service failures are not the task's fault — *Decided*
- **Alternatives:** counting every model failure against the running task.
- **Why:** serves G-1. An outage would otherwise fold every queued task as failed within seconds. A 403 is charged to the request because OpenRouter uses it for moderation refusals; a timeout is charged to the request because it usually means a generation too long for the window.
- **Evidence:** by reading the earlier code path: three instant failures folded a task and moved to the next. The user confirmed on 2026-11-30 that a 403 can be a refusal.
- **History:**
  - 2026-11-30 — built in the browser version.
  - 2026-11-30 — built in the service: `model::classify_status` and the model error carry blame and retryability as in the browser; a reply that is not JSON is an error without blame, its text `Response is not JSON: <parser message>` proposed, since the browser passed the parser's own message through.
  - 2026-11-30 — built in the service: a service failure ends the run as service_error, leaves the task queued with its counters, and stops the harness.

### D-40 The budget is counted in tokens, not cost — *Decided*
- **Alternatives:** a budget in credits.
- **Why:** every provider reports tokens; cost is not reported uniformly.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — built in the browser version on Claude's choice.
  - 2026-11-30 — confirmed by the user over a budget in credits or both.

### Chat and context

### D-41 No automatic chat summaries — *Decided*
- **Alternatives:** wrapping each run in a summary node; summarizing when a run made two or more model calls.
- **Why:** serves Inspectable. Compression should happen when the transcript is long enough to need it, at a point the model or the user chooses, not as an accident of the turn shape.
- **Evidence:** none measured.
- **History:**
  - 2026-09-07 — a run container with a summary for runs with tool rounds.
  - 2026-09-07 — turns moved directly under the chat root; runs wrapped only afterwards.
  - 2026-09-07 — all automatic summaries removed.
  - 2026-11-30 — built in the service: the Rust agent loop records only message nodes.

### D-42 Docmem context comes before the conversation — *Decided*
- **Alternatives:** docmems after the conversation, which caches the conversation prefix better.
- **Why:** serves G-3. Material under discussion placed below the question about it read backwards to the model. The cost is that a docmem edit invalidates the cached prefix ahead of the chat history.
- **Evidence:** none measured; the cache cost has not been quantified.
- **History:**
  - 2026-09-07 — docmems placed last, with a trailing `$ System.turn()` user message so the list ended on a user turn (DeepSeek V4 Flash returned an empty reply when it ended on a system message).
  - 2026-09-07 — docmems moved ahead of the conversation; the trailing message dropped.
  - 2026-11-30 — built in the service: `chat::message_list` sends root prompt, lens, tool prompts, roster and docmem context messages ahead of the chat's children.

### D-43 A chat is identified by its root's context type — *Decided*
- **Alternatives:** the `chat_` id prefix.
- **Why:** one test in one place; the browser version used both.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — decided; unbuilt.
  - 2026-11-30 — built in the service: `chat::is_chat` is the one predicate; the roster and the expansion filter both use it, and nothing tests the `chat_` prefix.

### D-44 Completion settings: reasoning on, a 32000-token ceiling, one retry on another provider for an empty stop — *Decided*
- **Alternatives:** reasoning off by default; a lower ceiling.
- **Why:** the ceiling has to cover a full scene draft plus hidden reasoning tokens. The provider retry began as a diagnostic for empty replies and stayed as a safety net.
- **Evidence:** none measured.
- **History:**
  - 2026-09-07 — reasoning flag (off), ceiling and provider retry added.
  - 2026-09 — reasoning turned on when models that require it were added.
  - 2026-11-30 — built in the service: `openrouter.rs` sends reasoning on and MAX_TOKENS, and asks once more with `provider.ignore` after an empty stop that names its provider.

### D-45 Model defaults: a pro-tier model for the interactive chat — *Decided*
- **Alternatives:** the cheapest flash model as default.
- **Why:** serves G-3. On the same requests the flash model dropped required arguments and misread tool results.
- **Evidence:** observed on 2026-09-07; not a controlled comparison.
- **History:**
  - 2026-09-07 — DeepSeek Flash made the default.
  - 2026-09-07 — replaced the same day by DeepSeek V4 Pro.

### Commands

### D-46 Tools are called in Python call syntax with string arguments only — *Decided*
- **Alternatives:** bash-style commands with positional arguments (the first parser); native tool-calling APIs.
- **Why:** serves G-3 and Plain. Python calls are familiar to models, unambiguous, and the grammar yields only strings, so model output cannot execute anything.
- **Evidence:** none measured.
- **History:**
  - before 2026-07 — pytool replaced the bash-style parser.
  - 2026-11-30 — built in the service: `src/pytool.rs` implements the grammar with the `peg` crate, with the same string forms, escapes and error cases as the browser grammar.

### D-47 A tool owns its whole result text; the loop labels only errors — *Decided*
- **Alternatives:** the loop echoing the call and prefixing the result.
- **Why:** serves G-3. A model seeing its call echoed concluded it had called the tool twice.
- **Evidence:** seen in a fork of the project; another project that never echoed did not have the problem.
- **History:**
  - 2026-09-07 — built; command labels changed from hyphens to underscores.
  - 2026-09-14 — mutating results name the affected node first, then the anchor, after a worker read `inserted before <id>` as naming the anchor.
  - 2026-11-30 — built in the service: each command returns its whole success text; `execute_response` labels only failures, as `error <name>: <message>`.
  - 2026-11-30 — store refusals reach the model as the store's message, and those messages are the browser's texts character for character (not found, readonly, optimistic lock, move, summary, search pattern and the reserved id). The Rust-only refusals keep their own texts: a move across docmems, a taken or empty root id, an invalid regular expression.

### D-48 The `last` reference, scoped to one response — *Decided*
- **Alternatives:** sequential or predictable interior ids; a reference that persists across turns.
- **Why:** serves G-3. A model can chain in-order inserts in one response without waiting for ids. Scoping it to a response means a stale handle from an earlier turn cannot misplace a node.
- **Evidence:** a 2026-09-14 run in which two `after X` inserts landed reversed and the worker spent turns repairing it.
- **History:**
  - 2026-09-14 — built.
  - 2026-11-30 — built in the service: the router resolves `last` from a table of node-id argument positions per command, and `begin_response` clears it.

### D-49 An unterminated pytool block runs to the end of the response — *Decided*
- **Alternatives:** dropping the block.
- **Why:** serves G-3 and G-4. A missing closing fence after a long edit silently dropped both the edit and the `finish`.
- **Evidence:** a 2026-09-12 five-task run with two such workers.
- **History:**
  - 2026-09-12 — built.
  - 2026-11-30 — built in the service: block extraction uses the browser's fence pattern, so an unterminated block still runs to the end of the response.

### D-50 No default parameters; every option is explicit — *Decided*
- **Alternatives:** defaults for convenience.
- **Why:** defaults multiply the call shapes a test has to cover and scatter values through the code.
- **Evidence:** none.
- **History:**
  - 2026-09-12 — agent loop, chat and harness take every option explicitly.
  - 2026-11-30 — built in the service: `RunOptions` has no defaults and the OpenRouter client takes its delay schedule, pause, notice callback and cancel token explicitly.

### Service

### D-51 Everything goes over one WebSocket — *Decided*
- **Alternatives:** events on the socket with actions as JSON over HTTP; server-sent events; polling.
- **Why:** the user's choice. One channel carries commands, replies and pushed events.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — decided; unbuilt.
  - 2026-11-30 — built: `/ws` carries every command, reply and event; HTTP serves only `web/`. Commands are one table keyed by name (`src/server/dispatch.rs`).

### D-52 One run at a time, resumed by hand — *Decided*
- **Alternatives:** resuming a run automatically after a restart; several task docmems running at once.
- **Why:** serves Bounded. Nothing spends tokens that the user did not start.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — decided; unbuilt.
  - 2026-11-30 — one harness per process built: `supervisor::Supervisor` holds at most one started harness and refuses a second start. Resuming by hand belongs to the server.
  - 2026-11-30 — resumed by hand built: the server starts no run at launch; a task left running stays so until a start resets it (R-53).

### D-53 The port keeps today's behaviour, plus what the database gives for free — *Decided*
- **Alternatives:** strict parity; taking open redesigns (status in context, a command registry) during the port.
- **Why:** port bugs stay distinguishable from design changes.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — decided.

### D-54 The web UI is static vanilla JavaScript — *Decided*
- **Alternatives:** server-rendered fragments; a framework with a build step.
- **Why:** reuses the look and panel code of the browser version with no build step.
- **Evidence:** `just cc-ui-check` → the Chat, Tasks, View, Docmem and Persist steps pass in headless Chromium against the `ui_fixture` example with no console errors.
- **History:**
  - 2026-11-30 — decided; unbuilt.
  - 2026-11-30 — built in part: the page shell, the WebSocket client module (`web/js/client.js`, reconnecting with backoff and refetching on each connect), and the Chat and Tasks tabs; the View, Docmem and Persist tabs are not built yet. The Thin client rule is built and checked by reading `web/` (R-56); the Chat tab refetches on roots_changed so a second window follows a chat started in the first (U-6, manual). The browser check uses a separate example binary with a scripted model, so the production binary has no test switch.
  - 2026-11-30 — built: the View, Docmem and Persist tabs, ported from `browser/js/index.js` with the same element ids and CSS classes (the browser stylesheet's rules for them copied into `web/css/index.css`). Every operation is one command; trees and views redraw on docmem_changed for the shown root and roots lists on roots_changed. Downloads are made in the page from the text toml.export and toml.export_all return; uploads are read in the page and sent as text. Dropped from the browser page: the API key field (the key is the service's) and Restore autosave (the database persists). Added beyond it: Find by ID, Update Context, Move and Copy forms on the Docmem tab, and Reseed on the Persist tab, enabled only for the ids seed.list returns. The Docmem tab's forms are static markup redrawn around, so a tree redraw keeps what is typed in them. The View tab's statistics line gives node counts, not a token total, because the Thin client rule forbids the page from summing token counts; the Docmem tab's Serialize button lists every node of the loaded docmem as the browser's did (tree.get), while the View tab's Serialize is the Serialize rule (docmem.serialize). The browser check drives every form of the Docmem tab and every Persist control, so U-3 to U-5 are automated.

### D-55 Configuration comes from `.env` — *Decided*
- **Alternatives:** command-line flags.
- **Why:** the user's choice.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — decided; unbuilt.
  - 2026-11-30 — built: `FAIHELPERS_DB` and `FAIHELPERS_PORT` are required with no defaults and no flags; `.env` is read with dotenvy; `.env.example` is committed.
  - 2026-11-30 — the key moved to a second file, `.env.secrets`, at the user's request, so settings and the sensitive value are kept apart; `.env.secrets.template` is committed and `.env.example` no longer lists the key.
  - 2026-11-30 — the secrets sample was renamed `.env.secrets.example` to match `.env.example`.

### D-56 Autosave snapshots — *Decided*
- **Alternatives:** none at the time; full persistence of the live database.
- **Why:** the browser store is in memory, so a tab crash lost a whole run.
- **Evidence:** the restore path fails for task and chat docmems because of the JavaScript TOML reader's colon fault.
- **History:**
  - 2026-11-30 — built in the browser version: a snapshot to IndexedDB after each task.
  - 2026-11-30 — not carried into the service, whose database is durable.

### D-57 The task root's state block carries only `read` and `updated` — *Decided*
- **Alternatives:** the browser behaviour, which also writes `status=queued` there.
- **Why:** the root is not a task.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — decided; unbuilt.
  - 2026-11-30 — built: the harness writes only `read` and `updated` on the task root, and a root with no block gets one holding just those keys.

### D-58 The harness restores its ledger when a worker has removed it — *Decided*
- **Alternatives:** counting it as a failed run; stopping the harness, as the browser version does.
- **Why:** serves G-1. A queue should not stop because one worker tidied its own task text.
- **Evidence:** by reading the browser code: a missing counter raises an error that ends the selection loop. Not observed in a run.
- **History:**
  - 2026-11-30 — decided; unbuilt.
  - 2026-11-30 — built: missing ledger keys are put back from the values written at run start and a line is logged; its text `restored <keys> on <id> from the start of its run` is proposed.

### D-59 One user-facing chat, replaced when a chat is started — *Decided*
- **Alternatives:** keeping every chat; keeping and listing them.
- **Why:** parity for the port. Keeping old chats can be added once the service exists.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — decided; unbuilt.
  - 2026-11-30 — built: the chat docmem `chat_session` is deleted and recreated on chat.start.

### D-60 A chat run may happen alongside a harness run — *Decided*
- **Alternatives:** refusing one while the other is active.
- **Why:** serves Steerable. The chat agent is how the user inspects and queues work during a run, and every write is atomic.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — decided; unbuilt.
  - 2026-11-30 — built: a chat run and a harness run are separate tasks owned by the server; one chat run at a time (R-133).

### D-61 A chat run can be stopped — *Decided*
- **Alternatives:** no stop, as in the browser version.
- **Why:** the cancel mechanism already exists for the harness.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — decided; unbuilt.
  - 2026-11-30 — built: chat.stop cancels the chat run's token, which abandons its model call in flight (R-132).

### D-62 Recent harness log lines are kept in memory — *Decided*
- **Alternatives:** a log docmem; keeping nothing.
- **Why:** a window opened mid-run can show what has happened; a log docmem would grow without limit and add a docmem to every view.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — decided; unbuilt.
  - 2026-11-30 — built: the supervisor keeps the last LOG_RING lines, each with its time.

### D-63 Docmems in use by tasks may be deleted — *Decided*
- **Alternatives:** refusing to delete a chat or lens that a started harness's tasks name.
- **Why:** the harness already copes: a missing chat is replaced and a missing lens is left out.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — decided; unbuilt.
  - 2026-11-30 — built: docmem.delete refuses only the task docmem of the started harness.

### D-64 Socket commands are named in groups, one per UI action — *Decided*
- **Alternatives:** a few coarse commands with an action field.
- **Why:** each command has one meaning and one test.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — decided; unbuilt.
  - 2026-11-30 — built: every command of the ONTOLOGY table, each with its own R-row and test directory (R-87 to R-123, R-132).
  - 2026-11-30 — added tasks.tree (R-136): the Tasks tab shows a task's state block and instruction apart, and the client contract forbids it to parse state blocks, so the server sends state and instruction beside the node text.

### D-65 Small rules accepted after the independent check: parse errors give line and column; model and budget fixed per session; read-set uses the created id; chat send errors are explicit — *Decided*
- **Alternatives:** the browser behaviour in each case: no position in parse errors, the model re-read before every task, the untrimmed id added to the read-set, silent refusal of an empty or overlapping chat send.
- **Why:** each browser behaviour was an accident of implementation that a port would otherwise have to copy.
- **Evidence:** found by an independent read of the code against ONTOLOGY on 2026-11-30.
- **History:**
  - 2026-11-30 — decided; unbuilt.
  - 2026-11-30 — built in part: a pytool parse error now reads `line <l>, column <c>: expected <tokens> but found <char or end of input>`. The other three rules belong to the harness and chat tasks.
  - 2026-11-30 — built in part: model and budget fixed per session (given at start, held by the session); the read-set uses the id `docmem_create` created, after trimming. Chat send errors remain for the chat task.
  - 2026-11-30 — built: chat.send refuses an empty message ("the message is empty") and a send during a chat run ("a chat run is active") with error replies.

### D-67 Interface details filled in while building the server — *Proposed*
- **Alternatives:** for each, leaving it unstated: `chat.start` during a chat run deleting the chat under the run; extra or missing arguments ignored or defaulted; a root creation sending only one of its two events; `readonly` sent as a boolean; the user-facing chat id chosen freshly per start.
- **Why:** each is a case the ONTOLOGY interface left open that the server had to decide. Refusing a chat start during a run protects the run's chat; strict arguments keep every call shape explicit, as no-defaults asks; a store-level report of every write is the one place that sees writes from clients, chat runs, the harness and hand edits alike; `readonly` follows the stored 0 or 1; `chat_session` is the browser's id.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — proposed and built with the server.

### D-68 A failed chat run is reported to clients as a chat_error event — *Proposed*
- **Alternatives:** the server's stderr only, so the page never learns of the failure; recording the error as a chat message, which would put it in the conversation the model reads.
- **Why:** the browser version showed the error in the transcript and the message bar; a client that is told can do the same, and an error is not part of the conversation. The event carries the chat id and the message, is sent before the chat_status that ends the run, and is not sent for a run stopped by chat.stop. Reaching the turn limit counts as an error.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — proposed and built (R-134), settling the open question of how a client learns of a failed chat run.

### D-69 Only the service's own page may use the socket — *Proposed*
- **Alternatives:** no check, relying on the loopback bind; a per-start secret token in the page URL, sent on the WebSocket and checked by the server.
- **Why:** a browser applies no same-origin rule to WebSocket connections, so any page the user has open could connect to the loopback port, read every docmem and start runs that spend tokens. Checking Origin on the upgrade refuses such pages, and checking Host on every request blocks DNS rebinding. A request with no Origin is a non-browser client, which can already reach the port. A token would also stop other local programs but needs the page URL to carry a secret and every client to hold it.
- **Evidence:** none.
- **History:**
  - 2026-11-30 — proposed and built (R-135), with a hand-written Debug for the configuration so the key stays out of debug output.

## Records

### 2026-11-30 — The Rust service is the documented way to run the project
`README.md` and `CLAUDE.md` now describe the service: building with cargo, copying `.env.example` to `.env` and setting `FAIHELPERS_DB`, `FAIHELPERS_PORT` and `OPENROUTER_API_KEY`, the module layout of `src/` and `web/`, the `tests/R-n` layout with the coverage test, SQLite patterns in place of the DuckDB WASM notes, and pitfalls without the no-persistence one. The justfile's `up` and `down` now build, start and stop the service in the background; the frozen browser app moved to `browser-up` and `browser-down` on its own port. Open backlog records were rewritten to name `src/`, `web/` and `tests/R-n` instead of the browser code, and the ones the port already delivered (persistence across reloads, the docmem invariant tests, the command table, the focus registry module, TOML download, docmem management) now say so; the six browser-bug records (TOML colon, whitespace, block and import fixes, copy into itself, empty root id) were marked done because the Rust crate already behaves as they ask (R-28, R-38, R-39, R-40, R-64), and were reopened the same day: the user wants the browser code itself patched at some point, so they stay in the backlog below the working threshold. No rule, criterion or number changed.

### 2026-11-30 — The service binary: server, WebSocket interface and chat run
`src/server/` (configuration, wire shapes, the command table, the chat run, the event forwarder and the client hub) and a thin `src/main.rs` cover R-52 to R-55, R-84 to R-130, R-132, R-133 and R-134; `tests/server_ws.rs` drives one command of each group through a real socket. The store now reports every committed write to an observer (`store::Change`), which replaced the harness's own tree-changed report; the agent loop gained an `on_turn` hook for recorded messages and model requests; the supervisor exposes its model source so chat runs use the same one. Every callback only sends into one channel, and one task broadcasts in order. Commands run on the blocking pool because rusqlite is synchronous.
### 2026-11-30 — Task harness ported to the Rust crate
`src/task_state.rs` (state block parse and rewrite, outcomes, the termination table as one pure function), `src/harness.rs` (selection, read-set, task message, a session run as one async task: stale-running reset, run, ledger restore, termination, fold) and `src/supervisor.rs` (the owner of at most one started harness, the log ring, events through a reporter callback, hand edits) cover R-47 to R-51, R-73 to R-83 and R-131. The harness gets a client per run from a `ModelSource`, with an OpenRouter implementation. The agent loop gained an `on_created` hook and a reply now lists the docmems its calls created. Every applyTermination, state-block and outcome case of the browser's test page is ported to R-73 and R-78; `tests/harness_run.rs` runs a three-task docmem to a folded tree. A `harness error: <message>` line, as in the browser, is logged when a store failure or an unreadable counter stops the harness; the text is proposed.

### 2026-11-30 — Model client, message list and agent loop ported to the Rust crate
`src/model.rs` (the model-client trait, usage, blame and the retry loop), `src/openrouter.rs` (the OpenRouter client over a transport, with the reqwest transport), `src/chat.rs` (the one chat test, chat session creation, message recording, the message list) and `src/agent_loop.rs` (the turn cycle, nudges, token limit, cancellation) cover R-45, R-46 and R-66 to R-72. The crate now uses tokio, tokio-util's cancellation token and reqwest. A run shares the store and focus registry behind one mutex held only between awaits, so the clock is now required to be `Send`. The message list is checked against two committed fixtures under `tests/R-67/`. The running read-set's growth when a worker creates a docmem stays with the harness, which wraps the router.

### 2026-11-30 — TOML interchange, text import and seeding ported to the Rust crate
`src/persist/toml.rs` holds the format (pure text in and out), `src/persist/mod.rs` the store side (export, export all, import of one docmem, import of a dump, text import) and `src/seed.rs` seeding and reseed, covering R-14 and R-38 to R-42 and the import and reseed halves of R-2, R-6 and R-10. The decisions on interchange, readonly imports, seeding, taken ids and the importer's refusals carry their own History lines.

### 2026-11-30 — Pytool parser and agent command layer ported to the Rust crate
`src/pytool.rs`, `src/commands.rs`, `src/execute.rs` and `src/prompts.rs` cover R-57 to R-65. The three tool prompts are the browser's template literals verbatim after escape processing. Store error texts were aligned with the browser's so a command passes them to the model unchanged (see the tool-owns-its-result decision); the move refusals now say which placement was refused.

### 2026-11-30 — Tree operations ported to the Rust store
Delete subtree, move, copy, add summary, preorder walk, subtree nodes, serialize, structure, expand to length, search, root of node and the focus registry now exist in the crate, covering R-3, R-8 to R-10 and R-12, R-26 to R-37. Unlike the browser store, which leaves the same-docmem check on move to the agent command, the Rust store refuses a move across docmems itself, as ONTOLOGY states. The atomicity, summary, search, serialize, renumbering and copy decisions carry their own History lines.

### 2026-11-30 — Old specs retired to browser/docs
The ontology doc set replaced the old specs, so `SPEC_DOCMEM`, `SPEC_DOCMEM_ATOMICITY`, `SPEC_DOCMEM_SERIALIZATION`, `SPEC_DOCMEM_WIKI`, `SPEC_AGENTS`, `SPEC_DELEGATE`, `SPEC_CHAT`, `TASK_DELEGATION_SPEC`, the architecture log, the framework review and the conversion map moved to `browser/docs/` as the frozen record of the browser version. Nothing there is maintained. ONTOLOGY, CRITERIA and this file are the only design documents at the root, beside the whitepaper. This file takes over the architecture log's role: decisions and history go here and nowhere else. `CLAUDE.md` and the root `README.md` were rewritten to match, `browser/README.md` was added, and open backlog records that told the reader to update a spec or the log now say to update ONTOLOGY and CRITERIA and add an entry here. Code comments under `browser/js` that cite the old specs were left as they are.

### 2026-11-30 — Specs converted to the ontology doc set, agent and interface half
ONTOLOGY, CRITERIA and DECISIONS now also replace SPEC_DELEGATE, SPEC_CHAT, TASK_DELEGATION_SPEC and SPEC_PYTOOL_PARSER. The code won where the specs disagreed with it:

- A chat summary was specified with name `role` and value `tool`; any summary node under a chat root is rendered as a tool-call pair.
- System messages were specified as tool prompts, root prompt, lens; the code sends root prompt, lens, tool prompts.
- Chats were specified by id prefix; the harness tested the context type as well.
- The router was specified to accept hyphenated command names; only underscored names are known.
- Blocks were specified as parsed independently; a parse error in any block stops every call in the response from running.
- The task root was specified as not a task; the harness wrote a status on it.

The service interface (section 7 of ONTOLOGY) is new and has no predecessor.

### 2026-09-12 — Two routers in place of a mode flag; termination as a table
`createCommandRouter({ isTaskRun })` became a chat router and a task router built from one dispatch over a lookup of terminator handlers. Harness termination became a lookup table applied by one pure function. Neither changed behaviour.

### 2026-09-12 — Chat reuse check fixed
The harness compared a task's recorded chat against the context type `chat`, which no root carries, so no rerun ever continued its conversation and each attempt left an orphan chat. It now tests for `chat_session`.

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

The full map, including the rulings, is `browser/docs/CONVERSION_MAP.md`.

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
