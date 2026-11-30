# Browser implementation (frozen)

This directory is the frozen browser implementation of Fai Helpers: static HTML, CSS and ES modules with DuckDB WASM as the in-memory store. It is kept as a working record. It is not maintained.

## Serving

ES modules need HTTP, so `file://` won't work. From the repository root:

```bash
npx serve browser -l 8137
```

or `just up` (and `just down` to stop). Then open `http://localhost:8137`.

## Specs

The specs in `browser/docs/` describe this implementation as it was when it was frozen: `SPEC_*.md`, `TASK_DELEGATION_SPEC.md`, the architecture log, the framework review and the conversion map. They are no longer maintained. The authoritative design is `docs/ONTOLOGY.md`, `docs/CRITERIA.md` and `docs/DECISIONS.md` at the repository root.
