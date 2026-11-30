# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

Fai Helpers is an agent framework centered around **Docmem**, a hierarchical document memory system. LLM agents maintain structured memory, work through a task queue held in a docmem, and operate with explicit context management. It runs as a local single-user service: a Rust crate at the repository root (axum + tokio for HTTP and WebSocket, rusqlite with bundled SQLite as the only store, reqwest for OpenRouter) that serves a static vanilla-JS web UI from `web/`.

## Running and Testing

```bash
cp .env.example .env                       # settings: FAIHELPERS_DB (database file), FAIHELPERS_PORT
cp .env.secrets.template .env.secrets      # secret: OPENROUTER_API_KEY
cargo run --release      # or: just serve (foreground); just up / just down (background, output in .server.log)
cargo test               # or: just cc-test
just cc-ui-check         # headless-Chromium check of the five tabs
```

Run the binary from the repository root: it loads `.env` and `.env.secrets` and serves `web/` relative to the working directory. Configuration has no defaults: a missing `FAIHELPERS_DB` or `FAIHELPERS_PORT` stops the process with an error naming it; a missing key only makes chat and harness starts fail. The server listens on 127.0.0.1 only and answers only requests whose Host (and, for `/ws`, Origin) is its own page.

`just cc-ui-check` builds `examples/ui_fixture.rs` (the service with a scripted model and an in-memory database), serves it on port 8139, and runs `tests/ui/check.mjs` with Playwright in headless Chromium. It needs Node.js; exit code 2 means no browser could be launched.

## Specifications

The design is the ontology doc set in `docs/`, and it is the authoritative source for system behavior:

- `docs/ONTOLOGY.md`: the implementation reference: purpose, entities, invariants, rules, interface, numbers
- `docs/CRITERIA.md`: every rule as input and expected output rows, each owning a test directory
- `docs/DECISIONS.md`: decisions, records and deliberately-left-out items

When changing behavior, update ONTOLOGY and CRITERIA to the new current state. ONTOLOGY and CRITERIA describe the system as it is, without history or justification. Decisions, rationale and history go only in `docs/DECISIONS.md`: add an entry or a dated History line in the same change. Use the `ontology-spec` skill for the format. Code comments and tests cite stable ids (`R-n`, `G-n`), never section numbers, and never a `D-n`.

`docs/WHITEPAPER_NARRATIVE_COHERENCE_ENGINE.md` is the fiction-generation design the framework is built toward.

## Layout

### src/ (the crate, library plus binary)

| Module | Holds |
|---|---|
| `main.rs` | The binary: configuration, open the store, launch the server, run until Ctrl-C |
| `node.rs` | Node, Context, id generation, hash, token estimate, metadata line, order interpolation |
| `store.rs` | The node store: one SQLite connection, one `nodes` table, every write rule; reports committed writes to an observer |
| `traverse.rs` | Read-only tree rules: preorder walk, subtree nodes, serialize, structure, expand to length, root of node |
| `search.rs` | Literal, wildcard and regex search through one regex engine |
| `focus.rs` | The in-memory focus registry, beside the store |
| `error.rs` | `StoreError` and the store's refusal texts |
| `persist/` | TOML interchange (`toml.rs` the format, `mod.rs` the store side) and text import (`text.rs`) |
| `seed.rs`, `seeds/` | Seed docmems (`root-prompt`) and reseed |
| `pytool.rs` | The pytool grammar (the `peg` crate) and fenced-block extraction |
| `commands.rs` | Every agent command in one table, the task and chat routers, the `last` reference |
| `execute.rs` | Validate, then execute the calls of one response |
| `prompts.rs` | The tool prompts sent as one system message |
| `chat.rs` | The one chat test, chat sessions, message recording, the message list |
| `model.rs`, `openrouter.rs` | The model-client trait, blame and retries; the OpenRouter client |
| `agent_loop.rs` | One agent run: turn cycle, nudges, token limit, cancellation |
| `task_state.rs` | State blocks, outcomes and the termination table (pure) |
| `harness.rs` | Task selection, read-set, task message, one harness session |
| `supervisor.rs` | Owns at most one started harness, the log ring, hand edits to tasks |
| `clock.rs` | The time source; tests pin it |
| `server/` | `config.rs` (.env, .env.secrets and environment), `protocol.rs` (wire shapes), `dispatch.rs` (the interface command table), `chat_run.rs` (the user-facing chat), `mod.rs` (HTTP, `/ws`, events, clients) |

### web/ (static, no build step, ES modules)

`index.html`, `css/index.css`, and `js/`: `index.js` (tabs), `client.js` (the one WebSocket: `call(cmd, args)`, `on(event)`, reconnect), `dom.js` and `message_bar.js` (shared helpers), and one module per tab: `chat.js`, `tasks_panel.js`, `view_panel.js`, `docmem_panel.js`, `persist_panel.js`. The client is thin: every action is one interface command from the ONTOLOGY command table, and it computes no orders, hashes, token counts, eligibility or state blocks.

### tests/

- `tests/R-n/main.rs`: the tests of CRITERIA row R-n, one rule per directory. Cargo picks each up as its own integration test.
- `tests/criteria_coverage/`: the coverage test. It fails when an `automated` row has no `tests/R-n/`, when a `tests/R-n/` belongs to a row that is missing or not `automated`, or when an Instrument cell is not one of the four forms.
- `tests/common/`: shared setup: a pinned clock, fresh in-memory stores, trees built from a description, scripted model clients, and (`server.rs`) a launched server with a WebSocket client.
- `tests/harness_run.rs`, `tests/server_ws.rs`: integration walkthroughs that touch many rules.
- `tests/ui/check.mjs`: the browser check run by `just cc-ui-check`.

No test may touch the network: model calls go through a scripted `ModelSource` or transport.

## SQLite Patterns

- **One file, one connection, one writer.** `Store` owns the only `rusqlite::Connection`. The server shares it as `Arc<Mutex<Memory>>` (store plus focus registry). Hold the lock only between awaits, never across a model call or a sleep.
- **Synchronous store, async server.** rusqlite blocks, so interface commands run on `tokio::task::spawn_blocking`.
- **Transactions.** Every multi-node write (delete subtree, move, copy, add summary, renumber, import, reseed) runs in one `conn.transaction()` and commits or rolls back whole. The database is in WAL mode.
- **Foreign keys are enforced, with no cascade.** `parent_id REFERENCES nodes(id)` with `PRAGMA foreign_keys = ON`: delete descendants first (`delete_subtree`), insert parents before children.
- **Compare-and-swap updates.** An update is `UPDATE ... WHERE id = ? AND hash = ? RETURNING id`; no row back is an optimistic-lock error.
- **Column names.** SQL and Rust both use `parent_id`, `order_value`, `token_count`, `created_at`, `updated_at`, `context_type`, `context_name`, `context_value`. Nodes go over the wire with the same snake_case keys (with `order` for `order_value`); only the agent command `docmem_get_all_roots` prints camelCase JSON.
- **Change reporting.** The store reports each committed write to its observer, which becomes a `docmem_changed` or `roots_changed` event. Observers are called while the store is held, so they only send into a channel.

## Common Pitfalls

1. **Readonly nodes**: content and context updates fail on readonly nodes (imported text); create note nodes as siblings instead.
2. **Optimistic locking**: `OptimisticLock` if the node changed since it was read; re-read and retry.
3. **Hash formula**: `parent_id|context_type|context_name|context_value|text|order_value`, not readonly or the timestamps. Moving or renumbering a node changes its hash.
4. **Order precision**: when an insert gap runs out, the parent's children are renumbered in the same transaction, which gives every sibling a new hash.
5. **No second writer**: do not open the database file with another writing connection while the service runs.
6. **Run from the repository root**: `web/`, `.env` and `.env.secrets` are found relative to the working directory.
7. **The coverage test**: making a CRITERIA row `automated` needs a `tests/R-n/main.rs`, and a new `tests/R-n/` needs an `automated` row.

## The browser implementation (frozen)

`browser/` is the first implementation: a static browser app with an in-memory DuckDB WASM store. It is kept as a reference and not maintained. Its specs, architecture log and reviews live in `browser/docs/` and describe it only. Do not edit anything under `browser/` unless a task says to. `just browser-up` serves it at http://localhost:8138 and `just browser-down` stops it.
