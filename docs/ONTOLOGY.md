# ONTOLOGY

The implementation reference for Fai Helpers: what exists, what each thing carries, and the rules. It describes the current design only. This document covers the docmem core and its storage; the agent loop, chat, task harness and the service interface are not yet written here.

Tags: **[D]** decided by the user. **[P]** proposed by Claude, pending review. **[T]** tunable number. **[D, unbuilt]** decided but not yet in code. Each entity and rule names what it **Serves**. Goals are `G-n`, open questions `Q-n`; criteria in CRITERIA.md are `R-n`.

## 0 Purpose [D]

Fai Helpers is an agent framework whose working memory is an explicit, inspectable tree, the docmem. Agents keep their memory and their work queue in docmems, and what a model sees on each turn is built from those trees by rules a person can read.

Qualities:

- **Inspectable**: everything an agent knows or plans is a node someone can look at.
- **Steerable**: the user changes what happens next by editing the tree, not by interrupting a conversation.
- **Plain**: formats and commands are simple enough for small models to use without error.
- **Bounded**: spend is counted and has a limit.
- **Durable**: work survives a restart.

Goals, in priority order:

- **G-1 Unattended task loop.** A queue of tasks runs without the user present; the user steers by adding tasks and notes while it runs.
- **G-2 Visible, editable context.** The user can see and edit every piece of context a model is given.
- **G-3 Reliable tool use by small models.** Commands, results and prompts are shaped so that small models reached through OpenRouter call tools correctly.
- **G-4 Visible, bounded spend.** Token use is recorded per task and capped per session.

When goals conflict, the lower number wins.

Non-goals for now: more than one user; semantic (vector) search; wiki and work-product projections of docmems; running tasks in parallel.

## 1 Entities

### Node

*Serves: Inspectable, G-2.* The unit of memory. One row in the store.

| Field | Type | Notes |
|---|---|---|
| id | text | Primary key. Global across all docmems. Never `last`. |
| parent_id | text or null | Null for a root. Otherwise the id of an existing node. |
| text | text | Content. May be empty. |
| order_value | float | Position among siblings; ascending. |
| token_count | integer | Token estimate of `text`. |
| created_at | text | ISO 8601 UTC with milliseconds. Set once. |
| updated_at | text | ISO 8601 UTC with milliseconds. Set on every write to the node. |
| context_type | text | Role of the node. Never null. |
| context_name | text | Never null; may be empty. |
| context_value | text | Never null; may be empty. |
| readonly | integer | 0 or 1; no other value is stored. |
| hash | text | Base64 SHA-512 of the hashed fields; the version for optimistic locking. |

Nodes have no type field. They are told apart by context. Context conventions in use:

| context_type | context_name | context_value | Meaning |
|---|---|---|---|
| root | purpose | document | Root of an ordinary docmem |
| chat_session | date | creation timestamp | Root of a chat docmem |
| message | role | user, assistant or tool | One chat turn |
| summary | any | any | Stands in for the subtree beneath it |
| task_list | label | creation timestamp | Root of a task docmem |
| task | lens id or empty | (unused) | One task |
| prompt | purpose | text | Seeded prompt text |
| line | source | upload | One imported line |
| paragraph | source | upload | One imported paragraph |

### Docmem

*Serves: Inspectable.* A root node and every node reachable from it through parent links. A docmem has no row of its own: it is named by its root's id, which the creator chooses. Interior ids are generated, except that an import keeps the ids written in the file where they are free, and a seed docmem has fixed ids.

### Store

*Serves: Durable.* **[D, unbuilt]** One SQLite database file holding every node of every docmem in one table, written through a single connection.

### Focus registry

*Serves: G-2.* In-memory map from a root id to at most one node id in that docmem. It narrows what context construction shows for that docmem. It is not stored, not exported, and is empty after a restart.

### Seed docmem

*Serves: G-3.* A docmem whose content ships with the program. There is one: `root-prompt`, a root with one `prompt:purpose:text` child holding the base system prompt.

### Search hit

*Serves: G-2.* The result of a search: the matching node, the id path from its root down to it, and a snippet of the text around the first match, or no snippet when only a context field matched.

## 2 Relations and invariants

- **Global ids.** A node id names one node in the whole store. No operation needs a docmem to resolve an id.
- **Reserved id.** No node has the id `last`, by any creation path.
- **Tree shape.** Every non-root node's parent exists. Following parent links from any node reaches a root without repeating a node.
- **Hash formula.** `hash` is the Base64 SHA-512 of `parent_id|context_type|context_name|context_value|text|order_value`, with null as the empty string. `readonly` and the timestamps are not hashed. The hash is recomputed whenever a hashed field changes.
- **Readonly.** A node with `readonly = 1` refuses content and context updates. It can still be moved, copied, summarized and deleted.
- **Context never null.** All three context fields are present on every node.
- **Sibling order.** Children are read in ascending `order_value`.
- **Summaries preserve.** Adding a summary deletes nothing: the summarized nodes become the summary's children with their subtrees intact.
- **Summary stands in.** Expansion never descends into a summary node other than its start node.
- **Atomic operations.** **[D, unbuilt]** Every store operation either completes or leaves the store as it was.
- **Explicit creation.** **[D, unbuilt]** A docmem exists only after an explicit create. Reading a root that does not exist is an error and creates nothing.
- **Traversal only.** Serializing a docmem is a tree walk; it generates no text.

## 3 Storage and interchange

### Schema [D, unbuilt]

*Serves: Durable.*

```
nodes(id TEXT PRIMARY KEY, parent_id TEXT, text TEXT NOT NULL,
      order_value REAL NOT NULL, token_count INTEGER NOT NULL,
      created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
      context_type TEXT NOT NULL, context_name TEXT NOT NULL, context_value TEXT NOT NULL,
      readonly INTEGER NOT NULL, hash TEXT NOT NULL)
index on (parent_id, order_value)
```

The database runs in WAL mode. `parent_id` is a foreign key to `nodes(id)` with enforcement on and no cascade, so the database refuses an orphan whatever code wrote it.

### TOML interchange format

*Serves: Inspectable, G-2.* The format for moving a docmem in or out of the store as text. It is the project's own dialect, not general TOML. One section per node, in preorder:

```
[node-id]
parent-node-id=parent-id        (empty for the root)
context="type:name:value"
content="single line"           or  content="""<newline>text<newline>"""
readonly=1                      (omitted when 0)
```

- A section name or parent id made only of letters, digits, `_` and `-` is bare; any other is double-quoted with `"` escaped as `\"`.
- Content containing a newline, a double quote or a backslash is written triple-quoted: the opening `"""` ends its line, the text follows with any `"""` inside escaped as `\"""`, and a line holding only `"""` closes it. Other content is double-quoted on one line.
- **[D, unbuilt]** The context string is always double-quoted on one line, with `\` written as `\\` and `"` as `\"`.
- A reader accepts `\"` and `\\` in any double-quoted value, and the one-line form `content="""text"""`.
- **[D, unbuilt]** Inside a triple-quoted block every line is content until the closing line: a line starting with `#` or `[`, or a blank line, is not a comment, a section or a separator there.
- Order, timestamps, token count and hash are not written. Sibling order is the order of sections.
- Sections are separated by a blank line. Outside content, lines starting with `#` are comments.

## 4 Rules

### Node id generation
*Serves: Plain.* [D]
```
id = NODE_ID_LENGTH characters drawn at random from NODE_ID_ALPHABET
root ids are chosen by the creator; refuse "" and "last"
```

### Token estimate
*Serves: G-4.* [D]
```
token_count = ceil(length(text) / CHARS_PER_TOKEN); 0 for empty text
```
**[D, unbuilt]** Length is the number of Unicode characters.

### Metadata line
*Serves: Plain.* [D] The one way a node is identified in text, wherever it appears.
```
context string = context_type:context_name:context_value
metadata line  = id + " " + context string + " " + updated_at
```

### Create root
*Serves: G-2.* [D, unbuilt]
```
refuse if id is "", "last", or names an existing node
insert node(id, parent=null, text="", order=0, context as given)
```

### Create node
*Serves: G-2.* [D]
```
anchor must exist; before/after need an anchor that has a parent
append-child: parent = anchor; order = max(sibling orders) + ORDER_STEP, or ORDER_STEP with no siblings
before/after: parent = anchor.parent; order = interpolate(anchor, neighbour on that side)
insert a writable node with a generated id
```

### Order interpolation
*Serves: Plain.* [D] A new node takes a position a fixed fraction into the gap from its lower side, so a run of inserts each placed after the one before keeps most of the gap free.
```
before anchor: lower = previous sibling, upper = anchor
after anchor:  lower = anchor, upper = next sibling
both bounds exist: order = lower.order + (upper.order - lower.order) * ORDER_WEIGHT
no previous sibling (before): order = anchor.order - ORDER_STEP
no next sibling (after):      order = anchor.order + ORDER_STEP
```

### Renumber on exhaustion
*Serves: Durable.* [D, unbuilt] Repeated inserts into one gap shrink it until floating-point precision runs out.
```
if a computed order equals either of its bounds:
    set that parent's children to ORDER_STEP, 2 * ORDER_STEP, ... in their current order
    compute the order again
all in the transaction of the insert, move or copy that needed it; ids do not change
```
Renumbered nodes get a new hash and updated_at, since order is hashed.

### Find and require
*Serves: G-2.* [D]
```
find(id) -> node or nothing
require(id) -> node, or error "Node <id> not found"
```

### Roots and children
*Serves: G-2.* [D]
```
roots() -> nodes with null parent, by created_at
children(id) -> nodes with that parent, by order_value
```

### Optimistic lock
*Serves: Durable.* [D] Every update of an existing node is a compare-and-swap on its hash.
```
expected = node.hash as read
apply the change; set updated_at = now; recompute hash
UPDATE ... WHERE id = node.id AND hash = expected
no row changed: error OptimisticLock naming the node and whether it was deleted or changed
```

### Update content
*Serves: G-2.* [D]
```
require node; refuse if readonly ("Cannot update readonly node <id>")
text = new text; token_count = estimate(new text)
write under optimistic lock
```

### Update context
*Serves: G-2.* [D]
```
require node; refuse if readonly
set the three context fields
write under optimistic lock
```

### Delete subtree
*Serves: G-2.* [D]
```
require node
delete the node and every descendant, descendants first
```
Deleting a root deletes its docmem.

### Move node
*Serves: Steerable.* [D]
```
require node and target; both must be in the same docmem
append-child: refuse if target is the node or one of its descendants
before/after: refuse if target is the node, is a root, is a child of the node,
              or has a parent inside the node's subtree
parent and order as in create node, relative to target
write under optimistic lock
```

### Copy node
*Serves: G-2.* [D]
```
require node and target; the two may be in different docmems
position the copy's top node as in create node, relative to target
read the whole source subtree first, then insert the copy                           [D, unbuilt]
copy the subtree: new ids, same text, context, token_count and readonly, timestamps = now
copied children are ordered ORDER_STEP apart in their source order, the first at ORDER_STEP
return the new top node
```
Reading first makes a copy placed inside its own source finite: it copies the subtree as it stood.

### Add summary
*Serves: Inspectable, G-1.* [D]
```
start and end must share a parent and not be roots; start must not come after end
range = siblings from start through end (may be one node; nodes may have children)
summary = new node under the same parent, order = (start.order + end.order) / 2
set the parent of every node in range to the summary, each under optimistic lock
return the summary
```

### Preorder walk
*Serves: G-1.* [D]
```
walk(start, descend): yield each node with its sorted children and depth, parents first;
visit a node's children only when descend(node) is true
```

### Subtree nodes
*Serves: G-2.* [D]
```
nodes(start) -> start and every descendant in preorder
```

### Serialize
*Serves: G-2.* [D]
```
take nodes(start); drop any root; drop nodes whose text is empty or whitespace
join the texts with a blank line between
```
A non-root start node's own text is included.

### Structure
*Serves: G-3.* [D]
```
for each node in nodes(start): two spaces per depth + "- " + metadata line
join with newlines
```

### Expand to length
*Serves: G-2, G-4.* [D] The nodes of a subtree that fit a token budget, most recent first, never a child without its parent.
```
priority = levels from start, breadth-first; each whole level is listed in reverse of its
           left-to-right order (not parent by parent); do not go below a summary node unless it is the start
           example: ROOT -> A(C, D), B(E) gives ROOT, B, A, E, D, C
take nodes from priority while the running token total stays within the budget; stop at the first that does not fit
result = preorder walk from start over the taken nodes only, with the same summary rule
return (result, total = length of priority)
```
A result shorter than the total means the budget cut it.

### Search
*Serves: G-3.* [D]
```
mode is literal, wildcard or regex; pattern is non-empty; start must exist
literal: the pattern as a plain substring
wildcard: * is the shortest run of any characters (possibly none), ? is any one character
          including a newline, the rest literal
regex: the pattern as written; an invalid pattern is an error
all modes: case-insensitive, match anywhere
a node matches when text or any context field matches
order hits by depth below start, then order_value; keep SEARCH_LIMIT; flag truncation when more exist
each hit: node, id path from its root, and a snippet; no snippet when only a context field matched
snippet: window = the first match plus SNIPPET_RADIUS characters each side, clipped to the text
         body = window with whitespace runs collapsed to one space, then trimmed
         if body is longer than 4 * SNIPPET_RADIUS: body = its first 2 * SNIPPET_RADIUS characters
                                                    + " […] " + its last 2 * SNIPPET_RADIUS
         prefix "…" when the window starts after the text's start; suffix "…" when it ends before the text's end
```
**[D, unbuilt]** One regular-expression engine serves the filter and the snippet in every mode.

### Root of node
*Serves: G-2.* [D]
```
follow parent links from the node to a root; error if a node is missing or one repeats
```

### Focus
*Serves: G-2, G-4.* [D]
```
set(root, node), get(root), clear(root) on the focus registry
a reader that finds the focus node missing clears the entry and uses the root
```

### TOML export
*Serves: G-2.* [D]
```
one section per node of the docmem in preorder, in the interchange format
```
**[D, unbuilt]** Content is written so that importing it returns the same string, including leading and trailing whitespace.

### TOML import
*Serves: G-2, Steerable.* [D]
```
parse sections; every section needs an id; exactly one section has no parent
context splits on its first two colons: type, name, and the rest as value          [D, unbuilt]
a section with no context line, or a context with fewer than two colons: error      [D, unbuilt]
two sections with the same id: error                                                [D, unbuilt]
readonly must be 0 or 1 when written, and is 0 when absent; any other value: error  [D, unbuilt]
a node whose parent never appears: error
if the root id exists, delete that docmem first
an interior id that already exists elsewhere in the store gets a newly generated id,
and the file's children of that node follow it                                      [D, unbuilt]
insert the root, then every node under its parent; siblings are ordered ORDER_STEP apart
by their position in the file, wherever their parent's section appears              [D, unbuilt]
timestamps = now; hashes computed
any error: nothing is imported and nothing is deleted                               [D, unbuilt]
```
**[D, unbuilt]** The whole import, including the delete, is one transaction. A dump holding several docmems is imported one docmem at a time, each in its own transaction.

### Text import
*Serves: G-2.* [D, unbuilt]
```
lines: split on newlines, trim each, drop empty ones -> nodes line:source:upload
paragraphs: remove carriage returns, split on blank lines, trim each, drop empty ones -> nodes paragraph:source:upload
none left: error
create a root root:purpose:document with id "<file name without extension>.<timestamp>"
append one readonly node per piece, in order
```

### Seeding
*Serves: G-3, Steerable.* [D, unbuilt]
```
on opening the store: for each seed docmem whose root is absent, create it with its shipped content
a seed docmem that exists is left as it is
```

### Reseed
*Serves: Steerable.* [D, unbuilt]
```
reseed(id): refuse unless id names a seed docmem
replace that docmem's tree with its shipped content, in one transaction
```

### Transaction scope
*Serves: Durable.* [D, unbuilt]
```
each rule above that writes runs in exactly one transaction and commits or rolls back as a whole
no transaction stays open across a model call or a wait
```

## 6 Numbers [T]

| Name | Value | Unit |
|---|---|---|
| NODE_ID_LENGTH | 8 | characters |
| NODE_ID_ALPHABET | 23456789abcdefghijkmnpqrstuvwxyz | 32 characters: digits and lowercase letters without 0, 1, l, o |
| CHARS_PER_TOKEN | 4 | characters per estimated token |
| ORDER_STEP | 1.0 | order units |
| ORDER_WEIGHT | 0.2 | fraction of the gap, from its lower side |
| SEARCH_LIMIT | 50 | hits |
| SNIPPET_RADIUS | 60 | characters each side of the match |

## Open questions

None.
