# Fai Helpers

An agent framework centered around **Docmem**, a hierarchical document memory system. LLM agents keep their working memory in an explicit, inspectable tree, work through a task queue held in a docmem, and operate with explicit context management. The framework is aimed at long-form fiction: multiple passes over the same material with different editing lenses, run by small, cheap models through [OpenRouter](https://openrouter.ai/).

It runs as a local, single-user service: one Rust binary that keeps every docmem in one SQLite database file and serves a web UI on the loopback address.

## Getting Started

You need a Rust toolchain ([rustup](https://rustup.rs/)); SQLite is compiled in, so nothing else is required. [`just`](https://github.com/casey/just) is optional but handy.

```bash
cargo build --release
cp .env.example .env
cp .env.secrets.template .env.secrets
```

Settings go in `.env` and the key goes in `.env.secrets`. Neither file is committed.

| File | Variable | Meaning |
|---|---|---|
| `.env` | `FAIHELPERS_DB` | Path of the SQLite database file. Created on first start. Required. |
| `.env` | `FAIHELPERS_PORT` | Port to listen on, on 127.0.0.1 only. Required. |
| `.env.secrets` | `OPENROUTER_API_KEY` | Your [OpenRouter](https://openrouter.ai/) key. The service starts without it, but starting a chat or the task harness fails until it is set. |

Variables set in the environment are used as well; nothing has a default. Then start the service from the repository root (it serves `web/` relative to the working directory):

```bash
cargo run --release        # or: just serve   (foreground, Ctrl-C to stop)
```

It prints `listening on http://127.0.0.1:<port>`. Open that address (or `http://localhost:<port>`) in a browser.

With `just`, `just up` builds the service and starts it in the background (output in `.server.log`), and `just down` stops it.

### Chat Setup

1. Put your OpenRouter key in `.env.secrets` and restart the service
2. Go to the **Chat** tab, pick a model (Deepseek v4 Pro is selected by default), and click **Start Chat**
3. The agent initializes its chat docmem and begins responding to messages

The key stays on the server; the page never sees it.

### Tabs

- **Chat**: converse with an LLM agent that reads and writes docmems via tool calls
- **Tasks**: create a task docmem, add tasks, start and stop the harness with a token budget, watch the tree fold
- **View**: read-only exploration with token-budget expansion, structure and serialization
- **Docmem**: directly create, inspect, and edit docmem trees
- **Persist**: save and load docmems as TOML files, dump everything, import text files as readonly nodes, remove a docmem, reseed a seed docmem

## Key Concepts

**Docmem** is a hierarchical tree of nodes stored in SQLite. Each node carries text plus context metadata (`context_type`, `context_name`, `context_value`). Every docmem is serialized into the agent's context each turn, so there is no read command; agents write with commands like `docmem_create_node` and `docmem_update_content`, narrow their view with `docmem_focus`, and locate content with `docmem_search` (literal, wildcard, or regex).

**Agents** run an agentic loop: the LLM emits ``` ```pytool ``` blocks containing function calls, which are parsed and executed as commands. The loop continues until the response contains no commands, the agent calls `suspend()` or `finish()`, or the turn limit is reached.

**Tasks** live as nodes in a task docmem. The harness picks the next task in depth-first order, runs a worker agent on it with only the task tree and its read-set in context, and folds finished tasks under summary nodes. Workers decompose work by adding child tasks and suspending. Runs belong to the server, so closing the page does not stop them.

**Persistence** is automatic: every write goes to the database file, so docmems survive a reload or a restart. TOML files are for moving docmems in and out, not for keeping them. After a restart no run starts by itself; a task left running is requeued at the next Start.

## Tests

```bash
cargo test            # or: just cc-test
just cc-ui-check      # the five tabs in headless Chromium (needs Node.js; installs Playwright's browser)
```

Each automated rule in `docs/CRITERIA.md` owns a test directory `tests/R-n/`, and a coverage test (`tests/criteria_coverage/`) fails when the two disagree.

## Documentation

- `docs/ONTOLOGY.md`: the authoritative design: purpose, entities, invariants, rules, interface, numbers
- `docs/CRITERIA.md`: the rules as input and expected-output rows, each owning its tests
- `docs/DECISIONS.md`: decisions with alternatives and reasons, dated records, and what was deliberately left out
- `docs/WHITEPAPER_NARRATIVE_COHERENCE_ENGINE.md`: the fiction-generation design the framework is built toward
- `CLAUDE.md`: orientation for coding agents working in this repo

## The earlier browser implementation

`browser/` holds the first implementation: a static browser app with an in-memory DuckDB WASM store. It is frozen and no longer maintained; `browser/README.md` and `browser/docs/` describe it. `just browser-up` serves it at `http://localhost:8138` (needs Node.js for `npx serve`) and `just browser-down` stops it.
