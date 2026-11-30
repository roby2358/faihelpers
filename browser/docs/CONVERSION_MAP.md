# Conversion Map: specs to the ontology doc set

Working document for the conversion of the SPEC files to `ONTOLOGY.md`, `CRITERIA.md` and `DECISIONS.md`. It maps where existing content goes and lists what the specs get wrong about the code. It changes no spec. Compiled 2026-11-30 from the specs, `docs/ARCHITECTURE_LOG.md`, `docs/FRAMEWORK_REVIEW.md` and the code in `browser/js`.

Targets are named by kind and name (an entity, an invariant, a rule, a number), because stable IDs are assigned when the documents are written.

Contents: 1 spec sections, 2 architecture-log entries, 3 discrepancies (X), 4 never built (U), 5 bugs found (B), 6 questions (Q), 7 content with no home.

## 1. Spec sections

SPEC_DOCMEM: 59 headings; SPEC_DOCMEM_ATOMICITY: 35 headings; SPEC_DOCMEM_SERIALIZATION: 9 headings; SPEC_DOCMEM_WIKI: 80 headings; SPEC_AGENTS: 1 headings; SPEC_DELEGATE: 11 headings; SPEC_CHAT: 6 headings; TASK_DELEGATION_SPEC: 22 headings; SPEC_PYTOOL_PARSER: 40 headings; SPEC_COMMAND_PARSER (bash): 58 headings.

| Spec | Section | Target |
|---|---|---|
| SPEC_DOCMEM | DOCMEM Specification | ONTOLOGY entity Node |
| SPEC_DOCMEM | Purpose | ONTOLOGY Purpose (goals and qualities) [P] |
| SPEC_DOCMEM | Design Principles | ONTOLOGY Purpose qualities; invariants "serialization is traversal only" and "summarized nodes are preserved under the summary" |
| SPEC_DOCMEM | Separation of Concerns | ONTOLOGY Purpose qualities; invariants "serialization is traversal only" and "summarized nodes are preserved under the summary" |
| SPEC_DOCMEM | Tree as Document | ONTOLOGY Purpose qualities; invariants "serialization is traversal only" and "summarized nodes are preserved under the summary" |
| SPEC_DOCMEM | Visible Compression | ONTOLOGY Purpose qualities; invariants "serialization is traversal only" and "summarized nodes are preserved under the summary" |
| SPEC_DOCMEM | Dual Representation (Planned) | Left out (DECISIONS, Deliberately left out): vector search was never built |
| SPEC_DOCMEM | Tree Structure | ONTOLOGY entity Docmem (a root and its tree); the User/Summary/Memory level names are illustration only and are dropped |
| SPEC_DOCMEM | Node Structure | ONTOLOGY invariant: node ids are global |
| SPEC_DOCMEM | Node Identity | ONTOLOGY invariant: node ids are global |
| SPEC_DOCMEM | Node ID Generation | ONTOLOGY rule "node id generation"; Numbers NODE_ID_LENGTH and the id alphabet |
| SPEC_DOCMEM | The `last` Reference | ONTOLOGY rule "last reference" |
| SPEC_DOCMEM | Required Properties | ONTOLOGY entity Node, field table |
| SPEC_DOCMEM | Context Fields | ONTOLOGY invariant "context field form" (see discrepancy X-2) |
| SPEC_DOCMEM | Standard Display Formats | ONTOLOGY rule "metadata line" |
| SPEC_DOCMEM | Node Differentiation | ONTOLOGY entity Node: table of context conventions in use (root, chat_session, message, summary, task_list, task, line, paragraph, prompt); note nodes left out (never built) |
| SPEC_DOCMEM | Node Types | ONTOLOGY entity Node: table of context conventions in use (root, chat_session, message, summary, task_list, task, line, paragraph, prompt); note nodes left out (never built) |
| SPEC_DOCMEM | Node Ordering | ONTOLOGY rule "order interpolation"; Numbers ORDER_WEIGHT, ORDER_STEP |
| SPEC_DOCMEM | Token Counting | ONTOLOGY rule "token estimate"; Numbers CHARS_PER_TOKEN |
| SPEC_DOCMEM | Readonly Metadata | ONTOLOGY invariant "readonly nodes refuse updates"; rule "text import" (see discrepancy X-7) |
| SPEC_DOCMEM | Database | ONTOLOGY storage schema [D, unbuilt]: one SQLite nodes table with the same columns and indexes |
| SPEC_DOCMEM | Storage | ONTOLOGY storage schema [D, unbuilt]: one SQLite nodes table with the same columns and indexes |
| SPEC_DOCMEM | Cascade Behavior | Dropped: a DuckDB workaround; replaced by the transactional rule "delete subtree" |
| SPEC_DOCMEM | Updates | ONTOLOGY rules "update content" and "update context" |
| SPEC_DOCMEM | Optimistic Locking | ONTOLOGY invariant "hash formula"; rule "optimistic lock" (see question Q-4) |
| SPEC_DOCMEM | Persistence (Planned) | Superseded: the SQLite file is the store [D, unbuilt] |
| SPEC_DOCMEM | Vector Database (Not Yet Implemented) | Left out (DECISIONS, Deliberately left out): vector search was never built |
| SPEC_DOCMEM | Embedding Requirements (Planned) | Left out (DECISIONS, Deliberately left out): vector search was never built |
| SPEC_DOCMEM | Query Pattern (Planned) | Left out (DECISIONS, Deliberately left out): vector search was never built |
| SPEC_DOCMEM | Summary Attraction (Planned) | Left out (DECISIONS, Deliberately left out): vector search was never built |
| SPEC_DOCMEM | Operations | ONTOLOGY rules (heading only) |
| SPEC_DOCMEM | Import | ONTOLOGY rules "TOML import" and "text import" |
| SPEC_DOCMEM | Serialization | ONTOLOGY rule "serialize" (see discrepancy X-6) |
| SPEC_DOCMEM | Expand to Length | ONTOLOGY rule "expand to length"; Numbers EXPAND_MAX_TOKENS |
| SPEC_DOCMEM | Focus | ONTOLOGY entity Focus registry (in-memory); rule "focus" |
| SPEC_DOCMEM | Summarization | ONTOLOGY rule "add summary" (see discrepancy X-3); automatic LLM summarization left out |
| SPEC_DOCMEM | Append | ONTOLOGY rule "create node" |
| SPEC_DOCMEM | Insert | ONTOLOGY rule "create node" |
| SPEC_DOCMEM | Delete | ONTOLOGY rule "delete subtree" |
| SPEC_DOCMEM | Update Content | ONTOLOGY rule "update content" |
| SPEC_DOCMEM | Update Context | ONTOLOGY rule "update context" |
| SPEC_DOCMEM | Copy | ONTOLOGY rule "copy node" |
| SPEC_DOCMEM | Move | ONTOLOGY rule "move node" |
| SPEC_DOCMEM | Structure | ONTOLOGY rule "structure" |
| SPEC_DOCMEM | Search | ONTOLOGY rule "search"; Numbers SEARCH_LIMIT, SNIPPET_RADIUS (see discrepancy X-9) |
| SPEC_DOCMEM | Find | ONTOLOGY rule "find" |
| SPEC_DOCMEM | Get Root of Node | ONTOLOGY rule "root of node" |
| SPEC_DOCMEM | Command Results | ONTOLOGY rule "command result strings" |
| SPEC_DOCMEM | Current Limitations | ONTOLOGY Purpose, non-goals |
| SPEC_DOCMEM | Future Requirements | Left out (DECISIONS, Deliberately left out) |
| SPEC_DOCMEM | Linking | Left out (DECISIONS, Deliberately left out) |
| SPEC_DOCMEM | Vector Database | Left out (DECISIONS, Deliberately left out): vector search was never built |
| SPEC_DOCMEM | Query Operations (Planned) | Left out (DECISIONS, Deliberately left out): vector search was never built |
| SPEC_DOCMEM | Summarization | ONTOLOGY rule "add summary" (see discrepancy X-3); automatic LLM summarization left out |
| SPEC_DOCMEM | Persistence | Superseded: the SQLite file is the store [D, unbuilt] |
| SPEC_DOCMEM | Expansion | Left out (DECISIONS, Deliberately left out) |
| SPEC_DOCMEM | Additional Features | Left out (DECISIONS, Deliberately left out) |
| SPEC_DOCMEM | Open Questions | Left out: no code or rule depends on it |
| SPEC_DOCMEM | Sticky Nodes | Left out: no code or rule depends on it |
| SPEC_DOCMEM_ATOMICITY | DOCMEM Atomicity Specification | Never built (see U-1) |
| SPEC_DOCMEM_ATOMICITY | Overview | ONTOLOGY invariant "every store operation is all-or-nothing" and rule "transaction scope" [D, unbuilt] |
| SPEC_DOCMEM_ATOMICITY | ACID Properties | ONTOLOGY rule "optimistic lock" (already built as the hash compare-and-swap) |
| SPEC_DOCMEM_ATOMICITY | Atomicity | ONTOLOGY invariant "every store operation is all-or-nothing" and rule "transaction scope" [D, unbuilt] |
| SPEC_DOCMEM_ATOMICITY | Consistency | ONTOLOGY invariants (no cycles, parent exists) checked inside the operation's transaction [D, unbuilt] |
| SPEC_DOCMEM_ATOMICITY | Isolation | Left out: one writer and one run at a time make these moot |
| SPEC_DOCMEM_ATOMICITY | Durability | ONTOLOGY storage rule "SQLite in WAL mode; committed work survives a crash" [D, unbuilt] |
| SPEC_DOCMEM_ATOMICITY | Design Principles | Left out: one writer and one run at a time make these moot |
| SPEC_DOCMEM_ATOMICITY | Concurrent Agent Safety | Left out: one writer and one run at a time make these moot |
| SPEC_DOCMEM_ATOMICITY | Transaction Boundaries | ONTOLOGY invariant "every store operation is all-or-nothing" and rule "transaction scope" [D, unbuilt] |
| SPEC_DOCMEM_ATOMICITY | Explicit Transactions | ONTOLOGY invariant "every store operation is all-or-nothing" and rule "transaction scope" [D, unbuilt] |
| SPEC_DOCMEM_ATOMICITY | Transaction Scope | ONTOLOGY invariant "every store operation is all-or-nothing" and rule "transaction scope" [D, unbuilt] |
| SPEC_DOCMEM_ATOMICITY | Transaction Lifetime | ONTOLOGY rule "transaction scope": model calls never happen inside a transaction [D, unbuilt] |
| SPEC_DOCMEM_ATOMICITY | Conflict Resolution | ONTOLOGY rule "optimistic lock" (already built as the hash compare-and-swap) |
| SPEC_DOCMEM_ATOMICITY | Write-Write Conflicts | ONTOLOGY rule "optimistic lock" (already built as the hash compare-and-swap) |
| SPEC_DOCMEM_ATOMICITY | Structural Conflicts (Consistency Validation) | ONTOLOGY invariants (no cycles, parent exists) checked inside the operation's transaction [D, unbuilt] |
| SPEC_DOCMEM_ATOMICITY | Read-Write Conflicts | Left out: one writer and one run at a time make these moot |
| SPEC_DOCMEM_ATOMICITY | Journaling and Recovery (Durability Implementation) | ONTOLOGY storage rule "SQLite in WAL mode; committed work survives a crash" [D, unbuilt] |
| SPEC_DOCMEM_ATOMICITY | Write-Ahead Logging | ONTOLOGY storage rule "SQLite in WAL mode; committed work survives a crash" [D, unbuilt] |
| SPEC_DOCMEM_ATOMICITY | Crash Recovery | ONTOLOGY storage rule "SQLite in WAL mode; committed work survives a crash" [D, unbuilt] |
| SPEC_DOCMEM_ATOMICITY | Persistence Guarantees | ONTOLOGY storage rule "SQLite in WAL mode; committed work survives a crash" [D, unbuilt] |
| SPEC_DOCMEM_ATOMICITY | Implementation Notes | Left out: one writer and one run at a time make these moot |
| SPEC_DOCMEM_ATOMICITY | Conflict Detection Granularity | Left out: one writer and one run at a time make these moot |
| SPEC_DOCMEM_ATOMICITY | Deadlock Prevention | Left out: one writer and one run at a time make these moot |
| SPEC_DOCMEM_ATOMICITY | Future Considerations | Left out: one writer and one run at a time make these moot |
| SPEC_DOCMEM_ATOMICITY | Distributed Scenarios | Left out: one writer and one run at a time make these moot |
| SPEC_DOCMEM_ATOMICITY | Optimistic Locking Implementation | ONTOLOGY rule "optimistic lock" (already built as the hash compare-and-swap) |
| SPEC_DOCMEM_ATOMICITY | SQLite | ONTOLOGY storage rule "SQLite in WAL mode; committed work survives a crash" [D, unbuilt] |
| SPEC_DOCMEM_ATOMICITY | Transaction Usage | ONTOLOGY invariant "every store operation is all-or-nothing" and rule "transaction scope" [D, unbuilt] |
| SPEC_DOCMEM_ATOMICITY | WAL Mode | ONTOLOGY storage rule "SQLite in WAL mode; committed work survives a crash" [D, unbuilt] |
| SPEC_DOCMEM_ATOMICITY | Recovery | ONTOLOGY storage rule "SQLite in WAL mode; committed work survives a crash" [D, unbuilt] |
| SPEC_DOCMEM_ATOMICITY | Open Questions | Settled by the code: transactions are hidden behind operations; a lost lock is reported to the caller, never retried automatically |
| SPEC_DOCMEM_ATOMICITY | Transaction API Surface | Settled by the code: transactions are hidden behind operations; a lost lock is reported to the caller, never retried automatically |
| SPEC_DOCMEM_ATOMICITY | Retry Strategies | Settled by the code: transactions are hidden behind operations; a lost lock is reported to the caller, never retried automatically |
| SPEC_DOCMEM_ATOMICITY | Snapshot Isolation Performance | Left out: one writer and one run at a time make these moot |
| SPEC_DOCMEM_SERIALIZATION | Canonical Plain‑Text Docmem Serialization (v6) | Never built: describes a record format the code does not implement (see X-1). The TOML dialect in browser/js/persist/toml.js has no spec; ONTOLOGY rule "TOML interchange" is written from the code |
| SPEC_DOCMEM_SERIALIZATION | 1. Overview | Never built: describes a record format the code does not implement (see X-1). The TOML dialect in browser/js/persist/toml.js has no spec; ONTOLOGY rule "TOML interchange" is written from the code |
| SPEC_DOCMEM_SERIALIZATION | 2. Record Structure | Never built: describes a record format the code does not implement (see X-1). The TOML dialect in browser/js/persist/toml.js has no spec; ONTOLOGY rule "TOML interchange" is written from the code |
| SPEC_DOCMEM_SERIALIZATION | 3. Semantics of content openers | Never built: describes a record format the code does not implement (see X-1). The TOML dialect in browser/js/persist/toml.js has no spec; ONTOLOGY rule "TOML interchange" is written from the code |
| SPEC_DOCMEM_SERIALIZATION | 4. Example — *ThreeStooges(root+1 child)* | Never built: describes a record format the code does not implement (see X-1). The TOML dialect in browser/js/persist/toml.js has no spec; ONTOLOGY rule "TOML interchange" is written from the code |
| SPEC_DOCMEM_SERIALIZATION | 5. Formal Grammar (EBNF-style, informal) | Never built: describes a record format the code does not implement (see X-1). The TOML dialect in browser/js/persist/toml.js has no spec; ONTOLOGY rule "TOML interchange" is written from the code |
| SPEC_DOCMEM_SERIALIZATION | 6. Parsing Notes | Never built: describes a record format the code does not implement (see X-1). The TOML dialect in browser/js/persist/toml.js has no spec; ONTOLOGY rule "TOML interchange" is written from the code |
| SPEC_DOCMEM_SERIALIZATION | 7. Advantages | Never built: describes a record format the code does not implement (see X-1). The TOML dialect in browser/js/persist/toml.js has no spec; ONTOLOGY rule "TOML interchange" is written from the code |
| SPEC_DOCMEM_SERIALIZATION | 8. Limitations | Never built: describes a record format the code does not implement (see X-1). The TOML dialect in browser/js/persist/toml.js has no spec; ONTOLOGY rule "TOML interchange" is written from the code |
| SPEC_DOCMEM_WIKI | DOCMEM_WIKI Specification | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Overview | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Design Principles | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Single Source of Truth | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Projection as Transformation | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Search as Context Assembly | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Chat as Invocation | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Architecture | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Canonical Layer (DOCMEM) | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Extended Node Metadata | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Projection Hints | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Additional Context Fields | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Projection Definitions | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | System Memory Projection | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Wiki Projection | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Work Products Projection | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Search System | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Dual Search Strategy | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Semantic Search | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Fuzzy Text Search | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Combined Search | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Search Operations | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | `search(query, options)` | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | `search_for_context(query, max_tokens, options)` | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Context Compilation | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Compilation Modes | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Raw Mode | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Digest Mode | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Compile Mode | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Compilation Operations | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | `compile_context(nodes, query, options)` | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Context Templates | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Template Structure | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | `apply_template(template_id, variables)` | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Wiki Operations | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Page Management | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | `create_wiki_page(title, content, options)` | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | `update_wiki_page(page_id, content, options)` | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | `add_wiki_section(page_id, title, content, options)` | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Page Rendering | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | `render_wiki_page(page_id, options)` | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Link Management | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Cross-Reference Syntax | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Link Resolution | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Link Index | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Work Products | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Artifact Management | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | `create_work_product(title, content, options)` | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | `update_work_product(product_id, content, options)` | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | `get_work_product_history(product_id)` | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Artifact-Wiki Integration | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | LLM Integration | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | LLM Operations Summary | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | LLM Invocation Interface | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Caching Strategy | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Audit Trail | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | System Prompt Assembly | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | The Invocation Pattern | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Assembly Operation | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | `assemble_system_prompt(task_description, options)` | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Data Model Extensions | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | New Tables | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | `embeddings` Table | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | `links` Table | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | `context_templates` Table | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | `llm_invocations` Table (Audit) | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | FULLTEXT Index | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Implementation Phases | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Phase 1: Search Foundation | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Phase 2: Wiki Projection | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Phase 3: Context Compilation | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Phase 4: Work Products | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Phase 5: System Prompt Assembly | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Phase 6: Advanced Features | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Open Questions | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Embedding Model Selection | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Compilation Consistency | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Wiki-Optimized vs Agent-Optimized Content | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Conflict Resolution in Multi-Agent Scenarios | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_DOCMEM_WIKI | Token Budget Allocation | Never built (see U-2); recommended left out of ONTOLOGY (question Q-2) |
| SPEC_AGENTS | Agents | Dropped: a three-line stub saying it is superseded |
| SPEC_DELEGATE | SPEC_DELEGATE: Agent Loop | ONTOLOGY entity Agent run |
| SPEC_DELEGATE | Purpose | ONTOLOGY entity Agent run |
| SPEC_DELEGATE | AgentLoop | ONTOLOGY entity Agent run |
| SPEC_DELEGATE | Responsibilities | ONTOLOGY entity Agent run |
| SPEC_DELEGATE | Construction | ONTOLOGY entity Agent run options; Numbers MAX_DEPTH, NUDGE_LIMIT, MAX_TOKENS, TEMPERATURE |
| SPEC_DELEGATE | Docmem Structure | ONTOLOGY entity Chat docmem; invariant "the loop never creates summary nodes" |
| SPEC_DELEGATE | Turn Cycle | ONTOLOGY rule "turn cycle" |
| SPEC_DELEGATE | Termination Result | ONTOLOGY entity Run result |
| SPEC_DELEGATE | Command Routing | ONTOLOGY rules "command routing" and "terminator cancelled by a later failure" |
| SPEC_DELEGATE | Suspend and Finish Commands | ONTOLOGY rule "suspend and finish" |
| SPEC_DELEGATE | Non-Functional Requirements | ONTOLOGY client contract: all loop logic is server-side |
| SPEC_CHAT | Chat Spec | ONTOLOGY entity Chat docmem and Message node; CRITERIA U-row for the Chat tab |
| SPEC_CHAT | System Prompt Context from Docmems | ONTOLOGY rule "message list"; Numbers EXPAND_MAX_TOKENS |
| SPEC_CHAT | Command Results | ONTOLOGY rule "command result strings" |
| SPEC_CHAT | Docmem Focus | ONTOLOGY rule "focus" |
| SPEC_CHAT | API Request Timeout | ONTOLOGY rule "model request"; Numbers REQUEST_TIMEOUT |
| SPEC_CHAT | API Errors and Retry | ONTOLOGY rule "retry and blame"; Numbers RETRY_DELAYS |
| TASK_DELEGATION_SPEC | TASK_DELEGATION_SPEC: Task Docmem and Harness | ONTOLOGY Purpose (goal: unattended task loop) |
| TASK_DELEGATION_SPEC | Purpose | ONTOLOGY Purpose (goal: unattended task loop) |
| TASK_DELEGATION_SPEC | Concepts | ONTOLOGY entities Task docmem, Task node, Summary node, Harness, Worker, Run, Chat docmem, Lens, Read-set |
| TASK_DELEGATION_SPEC | Task Docmem Structure | ONTOLOGY entities Task docmem, Task node, Summary node |
| TASK_DELEGATION_SPEC | State block | ONTOLOGY entity State block, key table; rule "state block parse and rewrite" |
| TASK_DELEGATION_SPEC | Who writes when | ONTOLOGY invariant "write ownership by node" |
| TASK_DELEGATION_SPEC | Task Selection | ONTOLOGY rule "task selection" |
| TASK_DELEGATION_SPEC | Running a Task | ONTOLOGY rule "run a task" |
| TASK_DELEGATION_SPEC | Worker context | ONTOLOGY rule "read-set" and "created docmems join the read-set" |
| TASK_DELEGATION_SPEC | Task message | ONTOLOGY rule "task message" (text held as a code constant) |
| TASK_DELEGATION_SPEC | Suspend and Finish Commands | ONTOLOGY rule "suspend and finish" |
| TASK_DELEGATION_SPEC | Deferring | ONTOLOGY "how it is used" |
| TASK_DELEGATION_SPEC | Decomposing | ONTOLOGY "how it is used" |
| TASK_DELEGATION_SPEC | Termination | ONTOLOGY rule "termination table"; Numbers RETRY_LIMIT |
| TASK_DELEGATION_SPEC | Tool-less responses | ONTOLOGY rule "nudge"; Numbers NUDGE_LIMIT |
| TASK_DELEGATION_SPEC | Start and Stop | ONTOLOGY rules "start", "stop", "stale-running reset"; interface commands |
| TASK_DELEGATION_SPEC | Token Budget | ONTOLOGY rule "token ledger and session budget" |
| TASK_DELEGATION_SPEC | Autosave | Dropped for the service (the database is durable); a decision with history in DECISIONS |
| TASK_DELEGATION_SPEC | Relationship to the Chat Agent | ONTOLOGY "how it is used" |
| TASK_DELEGATION_SPEC | Worker Permissions | ONTOLOGY "how it is abused" table |
| TASK_DELEGATION_SPEC | Supersedes | DECISIONS history |
| TASK_DELEGATION_SPEC | Non-Functional Requirements | ONTOLOGY invariants "tasks run strictly sequentially" and "no harness side tables" |
| SPEC_PYTOOL_PARSER | Pytool Parser Specification | ONTOLOGY rule "pytool grammar" |
| SPEC_PYTOOL_PARSER | Purpose | ONTOLOGY rule "pytool grammar" |
| SPEC_PYTOOL_PARSER | Block Extraction | ONTOLOGY rule "block extraction" (see X-11) |
| SPEC_PYTOOL_PARSER | Fenced Code Block Format | ONTOLOGY rule "block extraction" (see X-11) |
| SPEC_PYTOOL_PARSER | Multiple Blocks | ONTOLOGY rule "block extraction" (see X-11) |
| SPEC_PYTOOL_PARSER | Function Call Syntax | ONTOLOGY rule "pytool grammar" |
| SPEC_PYTOOL_PARSER | Basic Structure | ONTOLOGY rule "pytool grammar" |
| SPEC_PYTOOL_PARSER | Function Names | ONTOLOGY rule "pytool grammar" |
| SPEC_PYTOOL_PARSER | Arguments | ONTOLOGY rule "pytool grammar" |
| SPEC_PYTOOL_PARSER | String Literals | ONTOLOGY rule "pytool string literals" |
| SPEC_PYTOOL_PARSER | Escape Sequences | ONTOLOGY rule "pytool string literals" |
| SPEC_PYTOOL_PARSER | Single Quotes (`'...'`) | ONTOLOGY rule "pytool string literals" |
| SPEC_PYTOOL_PARSER | Double Quotes (`"..."`) | ONTOLOGY rule "pytool string literals" |
| SPEC_PYTOOL_PARSER | Triple Double Quotes (`"""..."""`) | ONTOLOGY rule "pytool string literals" |
| SPEC_PYTOOL_PARSER | Triple Single Quotes (`'''...'''`) | ONTOLOGY rule "pytool string literals" |
| SPEC_PYTOOL_PARSER | Raw Strings (`r'...'`, `r"..."`, `r"""..."""`, `r'''...'''`) | ONTOLOGY rule "pytool string literals" |
| SPEC_PYTOOL_PARSER | Empty Strings | ONTOLOGY rule "pytool string literals" |
| SPEC_PYTOOL_PARSER | Whitespace Handling | ONTOLOGY rule "pytool grammar" |
| SPEC_PYTOOL_PARSER | Output Format | ONTOLOGY entity Call (name, args) |
| SPEC_PYTOOL_PARSER | Parsed Result Structure | ONTOLOGY entity Call (name, args) |
| SPEC_PYTOOL_PARSER | API | ONTOLOGY entity Call (name, args) |
| SPEC_PYTOOL_PARSER | Execution Model | ONTOLOGY rule "validate then execute in order" (see X-10) |
| SPEC_PYTOOL_PARSER | Call List Construction | ONTOLOGY rule "validate then execute in order" (see X-10) |
| SPEC_PYTOOL_PARSER | Upfront Validation | ONTOLOGY rule "validate then execute in order" (see X-10) |
| SPEC_PYTOOL_PARSER | Sequential Execution | ONTOLOGY rule "validate then execute in order" (see X-10) |
| SPEC_PYTOOL_PARSER | Command Router Compatibility | ONTOLOGY rule "validate then execute in order" (see X-10) |
| SPEC_PYTOOL_PARSER | System Prompt Integration | ONTOLOGY rule "tool prompts" (texts held as code constants) |
| SPEC_PYTOOL_PARSER | Tool Documentation Format | ONTOLOGY rule "tool prompts" (texts held as code constants) |
| SPEC_PYTOOL_PARSER | Comments | ONTOLOGY rule "pytool grammar" |
| SPEC_PYTOOL_PARSER | PEGGY Grammar Structure | No home: implementation notes for the JavaScript parser |
| SPEC_PYTOOL_PARSER | Error Handling | ONTOLOGY rule "parse errors" |
| SPEC_PYTOOL_PARSER | Parse Errors | ONTOLOGY rule "parse errors" |
| SPEC_PYTOOL_PARSER | Common Error Scenarios | ONTOLOGY rule "parse errors" |
| SPEC_PYTOOL_PARSER | Unicode Support | ONTOLOGY rule "pytool grammar" |
| SPEC_PYTOOL_PARSER | Performance | No home: implementation notes for the JavaScript parser |
| SPEC_PYTOOL_PARSER | Testing Requirements | CRITERIA R-rows for the grammar rules; the cases become tests |
| SPEC_PYTOOL_PARSER | Test Cases | CRITERIA R-rows for the grammar rules; the cases become tests |
| SPEC_PYTOOL_PARSER | Example Test Cases | CRITERIA R-rows for the grammar rules; the cases become tests |
| SPEC_PYTOOL_PARSER | Differences from Python | ONTOLOGY rule "pytool grammar" |
| SPEC_PYTOOL_PARSER | Implementation Notes | No home: implementation notes for the JavaScript parser |
| SPEC_COMMAND_PARSER (bash) | Command Line Parsing Specification | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Basic Syntax | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Positional Arguments | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Quoting and Escaping | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | String Quoting | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Single Quotes (`'...'`) | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Double Quotes (`"..."`) | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Triple Quotes (`"""..."""`) | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Escaping | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Unquoted Context | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Double Quote Context | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Single Quote Context | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Triple Quote Context | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Whitespace Handling | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Error Handling | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Invalid Syntax | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Common Patterns | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Subcommands | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Typing | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Edge Cases | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Special Values | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Empty Strings | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Unicode and Special Characters | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Output Format | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Parsed Result Structure | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | API | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | PEGGY-Specific Considerations | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Grammar Structure | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Error Reporting (PEGGY-Specific) | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Performance | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Testing Requirements | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Test Cases | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Example Test Cases | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Implementation Notes | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Preprocessing | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Differences from Bash | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Current Implementation Status | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Error Reporting | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Implementation Notes | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Backslash-Newline Handling | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Future implementation | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Flags (Boolean Options) | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Options (Value-Bearing Arguments) | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Option Terminator | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Unknown Options | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Missing Values | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Invalid Syntax | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Built-in Help | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Usage String Format | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Version | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Options for Subcommands | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Negation | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Counters | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Environment Variable Fallback | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Special Values | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Parsed Result Structure (Future) | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Example Test Cases (Future) | Left out: the bash-style parser is an unused predecessor (see U-3) |
| SPEC_COMMAND_PARSER (bash) | Preprocessing (Future) | Left out: the bash-style parser is an unused predecessor (see U-3) |

## 2. Architecture-log entries

32 dated entries. Superseded entries become History lines under the decision that replaced them, so DECISIONS states each decision once, as it stands now.

| Date | Entry | Becomes |
|---|---|---|
| 2026-09-07 | Everything is a docmem: tasks, lenses, and workers | Decision "orchestration is built from docmem primitives" (Decided) |
| 2026-09-07 | Task queue instead of a master agent | Decision "no master agent; work is a queue in a docmem" (Decided). History: its status-in-context_value scheme was replaced by the state block on 2026-09-12 |
| 2026-09-07 | Scoped read-sets are the prerequisite for the queue | Decision "workers see a read-set, the chat agent sees everything" (Decided) |
| 2026-09-07 | Search: literal, wildcard, regex now; semantic deferred | Decision "three search modes, one behaviour" (Decided); semantic search goes under Deliberately left out |
| 2026-09-07 | Model list tracks OpenRouter; DeepSeek Flash is the default | History line under decision "model defaults" (replaced the same day by the Pro-tier default) |
| 2026-09-07 | Stop and budget controls before unattended runs | Decision "an unattended queue needs a stop, retries and a budget" (Decided). History: stop built 2026-09-12; retry and budget built 2026-11-30 |
| 2026-09-07 | Documentation split: as-built versus log | Record. Superseded by the ontology doc set, where DECISIONS takes over from the log |
| 2026-09-07 | Message list ends on a `$ System.turn()` user message | History line under decision "message list order" (trailing message dropped 2026-09-07). Its other half becomes decision "completion settings: reasoning flag, 32000-token ceiling, one retry on another provider for an empty stop" (Decided) |
| 2026-09-07 | Pro-tier default for the interactive chat; Flash for narrow passes | Decision "model defaults" (Decided) |
| 2026-09-07 | Tools own their display string; the loop labels only errors | Decision "command result strings" (Decided) |
| 2026-09-07 | Run summaries only for runs with tool rounds; status records the termination reason | History line under decision "no automatic chat summaries" (superseded) |
| 2026-09-07 | Turns hang off the chat root; runs are wrapped only when compressed | History line under decision "no automatic chat summaries" (superseded) |
| 2026-09-07 | No automatic chat summaries; compression is explicit | Decision "no automatic chat summaries" (Decided) |
| 2026-09-07 | Docmem context messages are bare node blocks | Decision "one node format everywhere: metadata line plus text" (Decided) |
| 2026-09-07 | Docmem context precedes the conversation | Decision "message list order" (Decided) |
| 2026-09-12 | Task harness replaces delegate/complete | Decision "task harness with suspend and finish" (Decided) |
| 2026-09-12 | Summaries fold subtrees; expansion stops at a summary | Decision "a summary stands in for its subtree" (Decided); also history under "context field form" (empty fields allowed) |
| 2026-09-12 | Failure after a terminator cancels it; two routers instead of a mode flag | Decision "a later failure cancels suspend or finish" (Decided); Record for the two-router refactor |
| 2026-09-12 | Harness termination as a table; no default options | Decision "no default parameters; every option explicit" (Decided); Record for the termination-table refactor |
| 2026-09-12 | Unterminated pytool blocks run; created docmems join the read-set | Two decisions: "an unterminated pytool block runs to the end of the response" and "a created docmem joins the read-set" (both Decided) |
| 2026-09-12 | docmem_create refuses an existing root; chat reuse check fixed | Decision "docmem_create refuses an existing root" (Decided); Record for the chat-reuse bug fix |
| 2026-09-12 | Created docmems are recorded on the task root | History line under decision "a created docmem joins the read-set" |
| 2026-09-12 | Nudge names native tool-call markup | Decision "nudges, with a markup-specific variant" (Decided) |
| 2026-09-12 | System.task advice leads with doing the work | Decision "task message leads with doing the work" (Decided) |
| 2026-09-14 | Mutating results name the affected node first | History line under decision "command result strings" |
| 2026-09-14 | Tasks may be added during a run | Two decisions: "tasks may be added during a run" and "the harness has two states, started and stopped" (both Decided) |
| 2026-09-14 | Reserved node reference `last` | Decision "last reference, scoped to one response" (Decided) |
| 2026-09-14 | Node ids are global; commands carry no docmem binding | Decision "node ids are global" (Decided) |
| 2026-11-30 | Service failures stop the harness instead of charging the task | Decision "service failures are not the task's fault" (Decided) |
| 2026-11-30 | Token ledger and session budget | History line under decision "an unattended queue needs a stop, retries and a budget"; the token unit is its own decision "budget in tokens, not cost" (Proposed) |
| 2026-11-30 | Autosave to IndexedDB after each task | Decision "autosave snapshots" with a History line that the service drops it because the database is durable |
| 2026-11-30 | Browser app moved under browser/ | Record |

Decisions from the service design that have no log entry and are added new: SQLite as the store (over DuckDB and a key-value store); Rust with axum and rusqlite; local single-user service; everything on one WebSocket; one run at a time with manual resume; port at parity plus transactions; static vanilla-JS web UI; TOML as interchange only; configuration from `.env`.

## 3. Spec-versus-code discrepancies (code wins)

| # | Spec says | browser/js does |
|---|---|---|
| X-1 | SPEC_DOCMEM_SERIALIZATION defines a record format: `id=`, `parent=`, `context=` headers, a body, a `---` terminator, an optional 12-character delimiter. | `persist/toml.js` writes one `[node-id]` section per node with `parent-node-id=`, `context="type:name:value"`, `content=` (triple-quoted when it has a newline, quote or backslash) and `readonly=` only when non-zero. Nothing reads or writes the spec's format. Order, timestamps, token count and hash are not exported; import assigns order by file position and fresh timestamps. |
| X-2 | Context fields are strings of 0 to 24 characters, all three required. | The command layer trims each field, allows empty `context_name` and `context_value`, and refuses an empty `context_type`. The length check exists only in the command layer: the UI, the harness, imports and the store accept any string. `Node` rejects only null. |
| X-3 | Add summary: if any reparent fails, that node's parent is rolled back. | Only the failing node's in-memory object is restored. Nodes already reparented stay under the new summary, and the summary node stays inserted. There are no transactions. |
| X-4 | SPEC_CHAT: a chat summary node has `context_name=role`, `context_value=tool` and is included "as a tool node". | Any node with `context_type=summary` under the chat root is rendered as an assistant `tool_calls` message plus a `tool` message named `summary`; name and value are not checked. |
| X-5 | SPEC_CHAT orders system messages as tool prompts, root prompt, lens. | `buildSystemMessages` emits root prompt, lens, then the combined pytool, system and docmem prompts. |
| X-6 | Serialize excludes the starting node. | `serialize` drops only nodes with no parent. Serializing from a non-root node includes that node's own text. |
| X-7 | Text files imported by upload produce readonly nodes. | `persist/line.js` and `persist/paragraph.js` create every node with `readonly = 0`. Their root id is `<filename>.<timestamp>`, longer than 24 characters. |
| X-8 | Chat docmems are those whose id starts with `chat_` (SPEC_CHAT). | Two tests are in use: the message builder and roster filter on the `chat_` id prefix; the harness's chat-reuse check tests `context_type = chat_session` on a root. |
| X-9 | Regex search uses the database engine's syntax (RE2). | The row filter uses DuckDB `regexp_matches`; the snippet is cut with a JavaScript `RegExp` built from the same pattern. Two engines read one pattern. |
| X-10 | SPEC_PYTOOL_PARSER: the router accepts hyphenated and underscored command names. | Only underscored names are known; a hyphenated name is an unknown function. |
| X-11 | SPEC_PYTOOL_PARSER: each block is parsed independently and the calls are flattened. | True, but when any block fails to parse, no call from any block runs; only the parse errors are reported. No spec states this. |
| X-12 | TASK_DELEGATION_SPEC: the root is not a task. | The harness keeps a state block in the task root's text for the `read` key, and because a missing status reads as queued it also writes `status=queued` and `updated` there. Selection ignores the root. |
| X-13 | SPEC_DOCMEM: root ids may be user-specified. | `docmem_create` validates the id as 0 to 24 characters with empty allowed, so `docmem_create("")` creates a root whose id is the empty string. |
| X-14 | (No spec.) | Constructing `Docmem(id)` creates the root when it is absent. Any code that opens a docmem by id creates it as a side effect. |
| X-15 | (No spec.) | Seeding runs on every page load: it deletes the root-prompt docmem's children and reinserts them. With an in-memory database this is invisible; with a durable one it would overwrite user edits on each start. |
| X-16 | SPEC_DOCMEM hash: pipe-joined fields including order. | Order is hashed as JavaScript's number-to-string form. A second implementation only matches these hashes if it formats floats the same way. Hashes are never exported, so nothing depends on matching. |
| X-17 | FRAMEWORK_REVIEW S1 (context budget 20000 in spec, 10000 in code) and R1 (no stop, no retry). | Both are stale: the constant is 20000, and stop, retry and budget exist. |

## 4. Specified but never built

| # | Content | Recommendation |
|---|---|---|
| U-1 | SPEC_DOCMEM_ATOMICITY in full: explicit transactions, WAL, isolation levels, crash recovery. The browser code auto-commits every statement. | Carry a reduced form as [D, unbuilt]: every store operation is one transaction, SQLite runs in WAL mode. Leave out isolation levels, snapshot reads and deadlock notes: one writer makes them moot. |
| U-2 | SPEC_DOCMEM_WIKI in full (816 lines): projections, wiki pages, work products, embeddings, links, context templates, LLM audit table, six phases. | Leave out of ONTOLOGY. Keep the file in browser/docs as a vision document. See Q-2. |
| U-3 | The bash-style command parser (`browser/js/bash`) and its spec. Not imported at runtime. | Do not port. See Q-3. |
| U-4 | SPEC_DOCMEM: vector database, semantic query, trace-up, summary attraction, automatic LLM summarization, version history, sticky nodes, @-tag linking, priority flags for expansion. | Deliberately left out, listed once in DECISIONS so they are not re-proposed by accident. |
| U-5 | SPEC_DOCMEM: note nodes as siblings of readonly nodes. A convention in prose; no code creates or checks them. | Leave out. |
| U-6 | SPEC_DOCMEM_SERIALIZATION's record format (X-1). | Leave out; specify the TOML dialect that exists. |
| U-7 | SPEC_AGENTS. | Drop. |

## 5. Bugs found while mapping

Not fixed here. Each needs a ruling on whether the frozen browser code is worth fixing (Q-5).

| # | Bug | Verified |
|---|---|---|
| B-1 | TOML import fails for any node whose context value contains a colon. `parseContext` splits on every colon and returns nulls unless there are exactly three parts, and `Node` then throws "contextType, contextName, and contextValue are required". Task docmem roots and chat roots carry an ISO timestamp in `context_value`, so neither can be loaded from TOML. This also breaks Restore autosave (added 2026-11-30) for task docmems and chats, which is most of what it exists to restore. | Yes: `parseContext('task_list:tasks:2026-09-13T23:35:40.026Z')` returns three nulls under Node. |
| B-2 | TOML round trip loses leading and trailing whitespace of multi-line content (`unescapeMultilineString` trims). | Yes, under Node. |
| B-3 | Uploaded text files are not readonly (X-7). | By reading the code. |
| B-4 | `docmem_create("")` creates a root with an empty id (X-13). | By reading the code. |
| B-5 | `cache_control` is set as a top-level property of system messages. In the OpenAI-compatible format it belongs on a content part, so these markers may have no effect. | Not verified against OpenRouter. |
| B-6 | Add summary can leave a half-applied state (X-3). | By reading the code. |

## 6. Questions for the user

| # | Question | Recommendation |
|---|---|---|
| Q-1 | Is the Purpose right? Draft: an agent framework whose working memory is an explicit, inspectable tree; goals in priority order: (1) a task loop that runs unattended while the user steers by adding tasks, (2) context the user can see and edit, (3) reliable tool use by small models through OpenRouter, (4) spend that is visible and bounded. Non-goals for now: multi-user, semantic search, the wiki projections, parallel runs. | Confirm or reorder. |
| Q-2 | The wiki spec: leave out of ONTOLOGY, or carry as decided-but-unbuilt? | Leave out. |
| Q-3 | The bash parser: port or drop? | Drop. |
| Q-4 | Optimistic locking: with one writer and a transaction per operation, the hash compare-and-swap cannot fail from within one operation. Keep the hash column and the check, or drop them? | Keep. It is cheap, it is parity, and it still guards an operation against a stale node read. |
| Q-5 | B-1 to B-4 are in browser/ code. Fix them there before the freeze, or leave browser/ as it is and get them right only in the Rust port? | Fix B-1 in browser/ now (one function; Restore autosave is broken without it); leave the rest. |
| Q-6 | TOML in the service: reproduce the JavaScript dialect bug for bug, or read every existing file while fixing B-1 and B-2 (split the context on the first two colons; preserve whitespace)? | Fix. Existing files still load; the round-trip test compares fields, not bytes. |
| Q-7 | Text import (X-7): readonly as the spec says, or writable as the code does? | Readonly, as specified. |
| Q-8 | Seeding (X-15): seed a docmem only when its root is absent, or reseed on every start? | Only when absent, so edits to the root prompt survive restarts. |
| Q-9 | What makes a docmem a chat (X-8): its root's `context_type = chat_session`, or an id starting with `chat_`? | The context type, tested in one place. Ids keep the `chat_` prefix as a naming habit only. |
| Q-10 | Serialize from a non-root node (X-6): include the start node's text (code) or exclude it (spec)? | Code wins: exclude only a root. |
| Q-11 | Context fields (X-2): enforce the 24-character limit and non-empty type in the store for every writer, or only for agent commands as today? | Only for agent commands, as today. The harness and imports write longer values (file-derived root ids). |
| Q-12 | The task root's state block (X-12): keep writing `status=queued` on the root, or only `read` and `updated`? | Only `read` and `updated`. |
| Q-13 | Opening a docmem (X-14): in the service, should reading a missing root be an error, with creation always explicit? | Yes. |
| Q-14 | Search regex (X-9): one engine, the Rust `regex` crate, for both filter and snippet? | Yes. Its syntax is close to RE2. |

### Rulings (user, 2026-11-30)

| # | Ruling |
|---|---|
| Q-1 | Purpose and goal order confirmed as drafted. It is decided, not proposed. |
| Q-2 | The wiki spec is left out of ONTOLOGY; DECISIONS lists it under deliberately left out. |
| Q-3 | The bash parser is not ported. |
| Q-4 | Optimistic locking is kept: hash column and compare-and-swap on every update. |
| Q-5 | No browser fix now. B-1 to B-4 are filed as backlog tasks below priority 50. |
| Q-6 | The service reads every existing TOML file and fixes the quirks: context splits on the first two colons; whitespace in content is preserved. |
| Q-7 | Imported text files produce readonly nodes. |
| Q-8 | Seeding happens only when a seed docmem's root is absent, and there is an explicit reseed command (with a UI action) that resets a seeded docmem to its shipped content. |
| Q-9 | A chat is a root with `context_type = chat_session`, tested in one place. The `chat_` id prefix is naming only. |
| Q-10 | Serialize includes a non-root start node's text; only a root is skipped. |
| Q-11 | The 24-character limit and non-empty `context_type` apply to agent commands only. |
| Q-12 | The task root's state block carries only `read` and `updated`. |
| Q-13 | Reading a missing root is an error; docmems are created only explicitly. |
| Q-14 | One regex engine, the Rust `regex` crate, for both search filter and snippet. |

Settled without a question, as code-wins: X-4, X-5, X-10, X-11, X-13 (the service refuses an empty id), X-16 (the service formats order its own way; hashes are not portable and need not be).

## 7. Content with no home in the new set

| Content | Goes to |
|---|---|
| FRAMEWORK_REVIEW.md | Frozen in browser/docs. Open findings C1 and C2 disappear with the port (transactions; no direct table access from seeding or import). S2 becomes U-1. |
| DuckDB WASM patterns in CLAUDE.md | Replaced by SQLite notes at cutover. |
| PEGGY grammar structure, regeneration commands | browser/README. |
| Model dropdown contents | Code (the web UI), not a spec. |
| WHITEPAPER_NARRATIVE_COHERENCE_ENGINE.md | Stays in docs/ as a vision document. |
