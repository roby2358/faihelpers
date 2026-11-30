# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

Fai Helpers is a browser-based agent framework centered around **Docmem**, a hierarchical document memory system. LLM agents maintain structured memory, work through a task queue held in a docmem, and operate with explicit context management.

## Specifications

The design is the ontology doc set at the root, and it is the authoritative source for system behavior:

- `docs/ONTOLOGY.md` — the implementation reference: purpose, entities, invariants, rules, interface, numbers
- `docs/CRITERIA.md` — every rule as input and expected output rows, each owning a test directory
- `docs/DECISIONS.md` — decisions, records and deliberately-left-out items

When changing behavior, update ONTOLOGY and CRITERIA to the new current state. ONTOLOGY and CRITERIA describe the system as it is, without history or justification. Decisions, rationale and history go only in `docs/DECISIONS.md`: add an entry or a dated History line in the same change. Use the `ontology-spec` skill for the format.

`browser/` is frozen. It is the browser implementation, kept as a record and not maintained. Its specs, architecture log and reviews live in `browser/docs/` and describe it only. Do not edit anything under `browser/` unless a task says to, and do not update `browser/docs/`.

`docs/WHITEPAPER_NARRATIVE_COHERENCE_ENGINE.md` is the fiction-generation design the framework is built toward.

## Legacy: browser implementation (frozen)

Everything below describes the frozen browser version in `browser/`, not the current design.

### Running and Testing

The browser app is frozen. Pure browser ES modules, no build step or bundler. The app lives in `browser/` (`index.html`, `css/`, `js/`); the backlog and TOML fixtures stay at the repository root. Serve `browser/` over HTTP with `npx serve browser -l 8137` (or `just up`) and open `http://localhost:8137` (`file://` won't work — ES modules require HTTP). CDN dependencies: DuckDB WASM (dynamic import), gpt-tokenizer. Tests: open `js/bash/test_command_parser.html`, `js/pytool/test_pytool_parser.html`, `js/test_task_harness.html`, and `js/test_command_router.html` under the served root (files in `browser/js/`). No automated test suite.

**Regenerate parsers** after editing `.pegjs` grammars:
```
npx peggy --format es -o browser/js/bash/command_parser.js browser/js/bash/command.pegjs
npx peggy --format es -o browser/js/pytool/pytool_parser.js browser/js/pytool/pytool.pegjs
```

### Architecture

#### Docmem (Core)

Hierarchical tree stored in DuckDB WASM (in-memory, single shared connection). Each docmem is identified by its root node ID (`parentId = null`).

**Key files:** `browser/js/docmem_tools/docmem.js` (Docmem class), `docmem_sqlite.js` (DB interface), `docmem_types.js` (Node class, hash, optimistic locking)

**Node fields:** `id`, `parentId`, `text`, `order`, `tokenCount`, `contextType`, `contextName`, `contextValue`, `readonly`, `hash`. Nodes are differentiated by context metadata, not explicit types. Ordering uses 20%-weighted decimal interpolation. Readonly nodes (imported files) cannot be modified — agents create sibling "note" nodes instead.

#### Agent System & Chat Flow

Each agent is identified by its chat docmem root ID. The agent loop is specified in `browser/docs/SPEC_DELEGATE.md`; task orchestration in `browser/docs/TASK_DELEGATION_SPEC.md`.

**Execution flow:** User input → `chat.js:sendMessage()` → `AgentLoop.run()` → `DocmemChat.buildMessageList()` (constructs messages from docmem tree) → `OpenRouterAPI.chat()` (OpenRouter.ai, OpenAI-compatible protocol) → extract `` ```pytool `` blocks → `parsePytool()` → `command_router.js` dispatches to `DocmemCommands` or `SystemCommands`. Loop iterates until no more tool calls, or `suspend()`/`finish()` is called.

**Task harness:** `browser/js/task_harness.js` (`TaskHarness`) is bound to one task docmem, selects the next task node in preorder, runs an AgentLoop on it with a scoped read-set (`DocmemChat` `readSet`/`lensId` options), and writes the `{key=value}` state block at the start of the task text. `suspend()` and `finish(summary)` end a run; `finish` folds the task under a summary node. Driven by the Tasks tab (`browser/js/tasks_panel.js`).

#### Command Parsers

Two PEG-based parsers (bash-style and Python-style tool calls):
- `browser/js/bash/command.pegjs` → `command_parser.js` (generated — do not edit)
- `browser/js/pytool/pytool.pegjs` → `pytool_parser.js` (generated — do not edit)
- **Regenerate with Peggy** when modifying `.pegjs` grammars

**Command handlers:** `browser/js/docmem_tools/docmem_commands.js`, `browser/js/system_tools/system_commands.js`

#### Persistence

- **TOML** (`browser/js/persist/toml.js`) — Full docmem state export/import (nodes default `readonly = 0`)
- **Line/Paragraph import** (`browser/js/persist/line.js`, `paragraph.js`) — Text file import as readonly sibling nodes
- **Autosave** (`browser/js/persist/autosave.js`) — After each task-harness run, every docmem is snapshotted to IndexedDB; Restore autosave on the Persist tab loads the last session's snapshot

Database is in-memory only — data lost on reload unless saved to TOML or restored from the autosave.

#### UI

Five tabs: Chat (OpenRouter API + command parsing), Tasks (task harness, `browser/js/tasks_panel.js`), View (read-only exploration), Docmem (tree CRUD), Persist (save/load/import). Tab plumbing lives in `browser/js/index.js`.

### DuckDB WASM Patterns

Critical differences from SQLite:

- **No CASCADE deletes** — Manual recursive deletion via `deleteDescendantsBottomUp`
- **No `getRowsModified()`** — Use `RETURNING id` clause instead
- **Arrow results** — Convert with `result.toArray().map(row => row.toJSON())`
- **Parameters** — Spread args: `stmt.query(...params)`, not an array
- **All async** — Every Docmem method returns a Promise
- **Column name mapping** — SQL: `parent_id`, `order_value`, `token_count`, `context_type`, `context_name`, `context_value`; JS: camelCase (`parentId`, `order`, `tokenCount`, etc.)

### Common Pitfalls

1. **Never edit generated parsers** — `command_parser.js` and `pytool_parser.js` are generated from `.pegjs` via Peggy
2. **Readonly nodes** — Updates fail on readonly nodes; create note nodes as siblings instead
3. **Optimistic locking** — `OptimisticLockError` if node was concurrently modified
4. **Hash formula** — Must include: `parent_id|context_type|context_name|context_value|text|order` (NOT readonly)
5. **Order precision** — Repeated insertions eventually exhaust floating-point precision
6. **No persistence** — In-memory only; save to TOML before closing browser. Only task-harness runs autosave (IndexedDB, restored from the Persist tab)
