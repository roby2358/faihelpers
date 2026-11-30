# CRITERIA

How we know the system is correct. Each row has an ID that never changes or gets reused. The **Instrument** column is the row's status and is one of: `automated`, `manual — <what a human checks>`, `not yet covered`, `retired`.

Each `automated` R-row owns the directory `tests/R-n/`, whose `main.rs` Cargo runs as one integration test. A coverage test fails when an `automated` row has no such directory, when a directory exists for a row that is missing or not `automated`, or when an Instrument cell is not one of the four forms.

## R — Rules

| ID | Rule or invariant | Given | Expect | Instrument |
|---|---|---|---|---|
| R-1 | Global ids | Two docmems; a node id from the second passed to update content with no docmem named | The node in the second docmem is updated | not yet covered |
| R-2 | Reserved id | Create root and TOML import given the id `last`; many generated ids | Both refuse; no generated id is `last`; no node with that id exists | not yet covered |
| R-3 | Tree shape | Any sequence of create, move, copy, add summary, delete and import | Every non-root has an existing parent; every parent chain ends at a root without repeating | not yet covered |
| R-4 | Hash formula | A node; then a change to each hashed field in turn; then a change to readonly and to updated_at alone | Hash equals Base64 SHA-512 of the pipe-joined fields; it changes with each hashed field and not with readonly or timestamps | not yet covered |
| R-5 | Readonly | A readonly node: update content, update context, then move, copy, add summary over it, delete | The two updates fail naming the node and change nothing; the other four succeed | not yet covered |
| R-6 | Context never null | Node creation by every path with a context field missing | Refused; empty strings are accepted for name and value | not yet covered |
| R-7 | Sibling order | Children inserted in mixed order with before, after and append | children() returns them ascending by order_value | not yet covered |
| R-8 | Summaries preserve | Add summary over a range whose nodes have children | Node count rises by exactly one; every earlier node keeps its id, text and subtree | not yet covered |
| R-9 | Summary stands in | Expand from a root above a summary with children; expand from that summary | First: summary present, its children absent and not counted. Second: its children present | not yet covered |
| R-10 | Atomic operations | Each multi-row rule (delete subtree, copy, add summary, TOML import, reseed) forced to fail partway | The store is identical to its state before the call | not yet covered |
| R-11 | Explicit creation | Read, append to, or walk a root id that was never created | Error; no node is created | not yet covered |
| R-12 | Traversal only | Serialize the same tree twice | Identical output, built only from node texts | not yet covered |
| R-13 | Schema | A fresh database file opened by the store | The nodes table and its (parent_id, order_value) index exist; journal mode is WAL; inserting a row whose parent_id names no node fails | not yet covered |
| R-14 | TOML interchange format | Export of a tree with ids needing quotes, single-line and multi-line content, a readonly node | Sections follow the format: bare or quoted names, parent line, one-line escaped context, content form by rule, readonly line only when 1 | not yet covered |
| R-15 | Node id generation | Many generated ids | Each is NODE_ID_LENGTH characters from NODE_ID_ALPHABET | not yet covered |
| R-16 | Token estimate | Texts of length 0, 1, CHARS_PER_TOKEN and CHARS_PER_TOKEN + 1; a text of emoji | Counts 0, 1, 1, 2; each emoji counts as one character | not yet covered |
| R-17 | Metadata line | A node with empty name and value | `id type:: updated_at`, single spaces between the three parts | not yet covered |
| R-18 | Create root | A new id; then the same id again; then `""` | First creates a root with empty text and order 0; the other two are refused | not yet covered |
| R-19 | Create node | Append to an empty parent and to one with children; before and after an anchor; before a root; a missing anchor | Correct parent and position each time; the last two are errors | not yet covered |
| R-20 | Order interpolation | Before and after an anchor with and without a neighbour on that side; three inserts each after the previous one | Orders match the formula; the run of inserts stays in insertion order | not yet covered |
| R-21 | Find and require | An existing id and a missing id | find returns the node or nothing; require returns the node or the not-found error | not yet covered |
| R-22 | Roots and children | Several docmems created at different times | roots() lists exactly the parentless nodes by created_at | not yet covered |
| R-23 | Optimistic lock | Two reads of a node; update through the first, then through the stale second; update of a node deleted since its read | Second update and the deleted-node update fail with OptimisticLock and change nothing | not yet covered |
| R-24 | Update content | A writable node given new text | Text, token_count, updated_at and hash all change; other fields do not | not yet covered |
| R-25 | Update context | A writable node given new context | The three fields, updated_at and hash change; text does not | not yet covered |
| R-26 | Delete subtree | Delete an interior node with descendants; delete a root; delete a missing id | Node and all descendants gone, siblings untouched; the docmem is gone; error | not yet covered |
| R-27 | Move node | Each mode; moves onto self, under a descendant, beside a root, beside own child, across docmems | Legal moves change parent, order, updated_at and hash and nothing else; each illegal move is refused with no change | not yet covered |
| R-28 | Copy node | Copy a subtree with a readonly node, within a docmem, into another, and under one of its own descendants | New ids throughout, same shape, text, context and readonly, child order kept; the copy is finite and reflects the source as it stood | not yet covered |
| R-29 | Add summary | A range of several siblings; a single node; start after end; different parents; a root | Summary sits where the range was, the range beneath it in order; the last three are errors | not yet covered |
| R-30 | Preorder walk | A three-level tree with a descend test that stops at one node | Parents before children, siblings in order, nothing beneath the stopped node | not yet covered |
| R-31 | Subtree nodes | nodes() from a root and from an interior node | Start first, then descendants in preorder | not yet covered |
| R-32 | Serialize | From a root and from an interior node, with an empty-text node in the tree | Root text never appears; the interior start node's text does; empty nodes are skipped; texts joined by one blank line | not yet covered |
| R-33 | Structure | A three-level tree | One line per node: two spaces per depth, a dash, the metadata line | not yet covered |
| R-34 | Expand to length | A tree with a budget that fits everything, one that cuts mid-level, and zero | No returned node lacks its parent; later siblings are kept before earlier ones; total counts the whole priority list | not yet covered |
| R-35 | Search | Each mode with a hit in text and in a context field; mixed case; more than SEARCH_LIMIT hits; an invalid regex; an empty pattern | Hits ordered by depth then order, with paths and snippets; truncation flagged; the last two are errors | not yet covered |
| R-36 | Root of node | A deep node; a node whose parent row is missing | Its root; an error | not yet covered |
| R-37 | Focus | Set, get, clear; get after the focus node is deleted and a reader has run | Registry returns what was set; the reader clears the stale entry | not yet covered |
| R-38 | TOML export | A tree whose contents have quotes, backslashes, triple quotes, blank lines, leading and trailing spaces | Importing the export yields the same ids, parents, contexts, readonly flags, order and exact text | not yet covered |
| R-39 | TOML import | A file written by the JavaScript exporter with a timestamp in a context value; content whose lines start with `#`, `[` or are blank; files with an orphan, two roots, a duplicate id, a missing context, readonly=2; a root id that already exists; an interior id that exists in another docmem | Context value keeps its colons; content is intact; each faulty file is refused with nothing imported or deleted; the existing docmem is replaced; the colliding node gets a new id, keeps its children, and the other docmem is untouched | not yet covered |
| R-40 | Text import | A file with blank lines and trailing spaces, by lines and by paragraphs; an empty file | One readonly node per non-empty piece, trimmed, in order, under a writable root; the empty file is an error | not yet covered |
| R-41 | Seeding | Open a fresh store; edit the seed; reopen | The seed docmem exists after the first open; the edit is still there after the second | not yet covered |
| R-42 | Reseed | Edit the seed and reseed it; reseed an id that is not a seed | Shipped content is back; the second call is refused | not yet covered |
| R-43 | Transaction scope | Each writing rule observed from a second read connection while it runs | The second connection sees the state before or after, never between | not yet covered |
| R-44 | Renumber on exhaustion | Insert after the same anchor until a computed order would equal a bound; then one more | The parent's children are renumbered ORDER_STEP apart in the same order with ids unchanged, and the new node lands in its place; a forced failure leaves no renumbering behind | not yet covered |

## U — UI

None yet. The rows for the five tabs are written with the interface.

## X — Experience

| ID | Criterion | Serves | Instrument |
|---|---|---|---|
| X-1 | A docmem exported to TOML, imported into an empty store and exported again gives the same text. Fails on any difference. | Durable, G-2 | not yet covered |

## Status

2026-11-30. No row is covered: the Rust service does not exist yet. The browser implementation in `browser/` has test pages for the pytool parser, the command router and the task harness, none of which belong to the rows above.
