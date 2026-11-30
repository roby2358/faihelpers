# ONTOLOGY

The implementation reference for Fai Helpers: what exists, what each thing carries, and the rules. It describes the current design only. It covers the docmem core and its storage, the agent loop, chat, the task harness, and the service interface.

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

*Serves: Durable.* **[D]** One SQLite database file holding every node of every docmem in one table, written through a single connection.

### Focus registry

*Serves: G-2.* In-memory map from a root id to at most one node id in that docmem. It narrows what context construction shows for that docmem. It is not stored, not exported, and is empty after a restart.

### Seed docmem

*Serves: G-3.* A docmem whose content ships with the program. There is one: `root-prompt`, a root with one `prompt:purpose:text` child holding the base system prompt.

### Search hit

*Serves: G-2.* The result of a search: the matching node, the id path from its root down to it, and a snippet of the text around the first match, or no snippet when only a context field matched.

### Call

*Serves: G-3.* One parsed tool call from a model response: a function name and a list of string arguments, in order.

### Command result

*Serves: G-3.* What a command hands back to the loop.

| Field | Type | Notes |
|---|---|---|
| success | bool | |
| result | text | On success, the whole text the model sees. On failure, a bare message the loop labels. |
| last_id | node id or none | Set by commands that move the `last` reference. |
| terminate | suspend, finish or none | Set only by the two run-ending commands in a task run. |
| summary | text or none | The finish summary. |
| created_root | root id or none | Set by `docmem_create` on success: the id it created, after trimming. |

### Command router

*Serves: G-3.* Dispatches a call to its command and holds the `last` reference for one response. There are two: the task router, where `suspend` and `finish` end the run, and the chat router, where both fail with "no-op outside a task run".

### Chat docmem

*Serves: Inspectable, G-2.* The conversation of one agent. A docmem is a chat exactly when its root has `context_type = chat_session`. Its children are message nodes and summary nodes in time order. A chat's root id starts with `chat_` by convention only; nothing tests the prefix. The root's text is a short label for the run.

### Message node

*Serves: Inspectable.* A child of a chat root with context `message:role:<user|assistant|tool>`. Its text is the message. Command results and nudges are user-role messages.

### Model reply

*Serves: G-4.* What one model call returns: `content` (text) and `usage` (`prompt_tokens`, `completion_tokens`).

### Api error

*Serves: G-1.* A failed model call. `blame` is `service` (network, provider or account; nothing about the request caused it) or `request` (this request was refused or could not complete). `retryable` marks the service failures worth repeating unchanged.

### Agent run

*Serves: G-1.* One execution of the agent loop over one chat docmem. Options, all required:

| Option | Type | Notes |
|---|---|---|
| summary_line | text | Written to the chat root's text. |
| max_depth | integer | Turn limit. |
| token_limit | integer or none | Tokens the run may spend. |
| cancel | token | Checked before each model call and each command. |
| nudge | (message function, limit) or none | Reply to a tool-less response. |
| read_set | list of node ids or none | None: every non-chat docmem is shown. |
| lens | root id or none | A docmem shown as a system prompt. |
| on_created | hook or none | Told of each docmem a worker creates that joins the read-set; the harness records it on the task root. |

Result: `reason` (finish, suspend, no_commands, depth_limit, budget), `summary`, `final_response`, `work_done` (a command other than suspend or finish succeeded), `usage` (summed over the run). A cancelled run and a failed model call end the run with an error instead; the usage so far is still readable.

### Task docmem

*Serves: G-1, Steerable.* A docmem whose root has context `task_list:<label>:<creation timestamp>`. Its tree is the work queue. The root is not a task; its text holds a state block carrying only `read` and `updated`.

### Task node

*Serves: G-1.* A node with `context_type = task`. `context_name` is the lens root id or empty. Its text is a state block, a newline, then the instruction. Its children are subtasks. Task nodes are writable.

### State block

*Serves: Inspectable, Plain.* `{key=value, key=value}` at the very start of a task node's text. Keys are lowercase identifiers; values contain no comma or brace; a list value is space-separated.

| Key | Written by | Meaning |
|---|---|---|
| status | harness, worker | queued, running, waiting, done, failed |
| attempts | harness | runs started; no rule reads it |
| failures | harness | consecutive runs that ended without progress |
| retry_limit | worker, user | limit on `failures` for this task; RETRY_LIMIT when absent |
| model | worker, user | model id for this task; the session's model when absent |
| chat | harness | root id of this task's chat docmem |
| read | worker, user | read-set: node ids to show the worker |
| tokens_in | harness | prompt tokens spent on this task, all runs |
| tokens_out | harness | completion tokens spent on this task, all runs |
| updated | harness | time of the harness's last write to the block |

Other keys are carried along untouched.

### Task summary node

*Serves: G-1, Inspectable.* A summary node with context `summary:task:<done|failed>` placed over a finished task by folding. It is the record that the task ended and how; the status left on the task beneath it is archival. Nothing beneath it is ever run.

### Lens

*Serves: G-3.* A docmem shown to a worker as a system prompt, named by the task node's `context_name`.

### Read-set

*Serves: G-2, G-4.* The node ids expanded into a worker's context: the task root, plus every id in the `read` key of the task and of each ancestor up to the root.

### Harness

*Serves: G-1.* The scheduler for one task docmem. It is the only thing that picks tasks.

| Field | Type | Notes |
|---|---|---|
| root | root id | The task docmem it is bound to. |
| state | started or stopped | |
| current | node id or none | The task being run. |
| model | text | Session model, given at start. |
| budget | integer or none | Session token budget, given at start. |
| spent | integer | Tokens spent since start. |

### Outcome

*Serves: G-1.* How one task run ended: `finish`, `suspend`, `no_commands`, `depth_limit`, `error`, `aborted`, `service_error`, `budget`.

### Server

*Serves: Durable, G-1.* The one process. It owns the store, at most one harness run, at most one chat run, the focus registry, a ring of recent log lines, and the set of connected clients. **[D]**

### Configuration

*Serves: Plain.* **[D]** Environment variables, loaded from two files in the working directory when they exist. `.env` holds the settings: `FAIHELPERS_DB` (database path, required) and `FAIHELPERS_PORT` (port, required). `.env.secrets` holds the sensitive value: `OPENROUTER_API_KEY`. Both files are read the same way, so a variable is honoured from either, and one already set in the environment is left as it is; the split is where each value is meant to be kept.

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
- **Atomic operations.** Every store operation either completes or leaves the store as it was.
- **Explicit creation.** A docmem exists only after an explicit create. Reading a root that does not exist is an error and creates nothing.
- **Traversal only.** Serializing a docmem is a tree walk; it generates no text.
- **One chat test.** Whether a docmem is a chat is decided in one place, by its root's context type.
- **No automatic summaries.** The agent loop never creates a summary node. Chat history is compressed only when an agent or the user adds a summary.
- **Sequential tasks.** A harness runs one task at a time.
- **One harness run.** At most one harness is started in the process, whatever the number of task docmems.
- **One chat run.** At most one chat run is active. A chat run and a harness run may be active together. **[D]**
- **Write ownership by node.** While a task runs: the harness writes only that task's state block and the task root's `read` key; the worker owns every other write it makes through commands; the user may append new task nodes under the task root. A node's hash does not cover its siblings or children, so these writers do not collide.
- **Harness status wins.** The status the harness writes when a run ends replaces any status the worker wrote.
- **No side tables.** Everything the harness needs is in node text and context.
- **Runs outlive clients.** A harness or chat run belongs to the server, not to a connection. **[D]**
- **Nothing starts itself.** After a restart no run is active until a client starts one. **[D]**
- **Key stays home.** The OpenRouter key is never sent to a client. **[D]**
- **Local only.** The server listens on the loopback address only. **[D]**
- **Own page only.** The server answers a request only when its Host is `127.0.0.1:<port>` or `localhost:<port>` for the configured port, and upgrades `/ws` only when Origin is absent or is `http://127.0.0.1:<port>` or `http://localhost:<port>`. Any other Host or Origin gets 403, so a web page on another site cannot drive the service. A configuration's Debug text shows the key only as `<set>` or `<unset>`. **[P]**
- **Thin client.** The web UI holds no docmem, loop or harness logic; every action is one interface command. **[D]**

## 3 Storage and interchange

### Schema [D]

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
- The context string is always double-quoted on one line, with `\` written as `\\` and `"` as `\"`.
- A reader accepts `\"` and `\\` in any double-quoted value, and the one-line form `content="""text"""`.
- Inside a triple-quoted block every line is content until the closing line: a line starting with `#` or `[`, or a blank line, is not a comment, a section or a separator there.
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
Length is the number of Unicode characters.

### Metadata line
*Serves: Plain.* [D] The one way a node is identified in text, wherever it appears.
```
context string = context_type:context_name:context_value
metadata line  = id + " " + context string + " " + updated_at
```

### Create root
*Serves: G-2.* [D]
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
*Serves: Durable.* [D] Repeated inserts into one gap shrink it until floating-point precision runs out.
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
read the whole source subtree first, then insert the copy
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
One regular-expression engine serves the filter and the snippet in every mode.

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
Content is written so that importing it returns the same string, including leading and trailing whitespace.

### TOML import
*Serves: G-2, Steerable.* [D]
```
parse sections; every section needs an id; exactly one section has no parent
context splits on its first two colons: type, name, and the rest as value
a section with no context line, or a context with fewer than two colons: error
two sections with the same id: error
readonly must be 0 or 1 when written, and is 0 when absent; any other value: error
a node whose parent never appears: error
a section not reachable from the root through parent links: error                  [P]
if the root id exists, delete that docmem first
the root id held by a node that is not a root: error                                [P]
an interior id that already exists elsewhere in the store, or is `last`, gets a newly
generated id, and the file's children of that node follow it
insert the root, then every node under its parent; siblings are ordered ORDER_STEP apart
by their position in the file, wherever their parent's section appears
timestamps = now; hashes computed
any error: nothing is imported and nothing is deleted
```
The whole import, including the delete, is one transaction. A dump holding several docmems, each led by a `# docmem <id>` comment, is imported one docmem at a time, each in its own transaction. **[P]** Every docmem of a dump is checked before any is written, so a faulty section refuses the whole dump.

### Text import
*Serves: G-2.* [D]
```
lines: split on newlines, trim each, drop empty ones -> nodes line:source:upload
paragraphs: remove carriage returns, split on blank lines, trim each, drop empty ones -> nodes paragraph:source:upload
none left: error
create a root root:purpose:document with id "<file name without extension>.<now with : and . as ->"
append one readonly node per piece, in order
```

### Seeding
*Serves: G-3, Steerable.* [D]
```
a store operation, run by process start after the store is opened (opening alone seeds nothing):
for each seed docmem whose root is absent, create it with its shipped content
a seed docmem that exists is left as it is
```

### Reseed
*Serves: Steerable.* [D]
```
reseed(id): refuse unless id names a seed docmem
replace that docmem's tree with its shipped content, in one transaction
```

### Transaction scope
*Serves: Durable.* [D]
```
each rule above that writes runs in exactly one transaction and commits or rolls back as a whole
no transaction stays open across a model call or a wait
```

### Pytool grammar
*Serves: G-3, Plain.* [D] The only syntax in which a model calls tools: function calls with string-literal arguments.
```
block    = zero or more calls; whitespace, newlines and comments may separate them but are not required
call     = name "(" [ string { "," string } [ "," ] ] ")"
name     = letter or "_", then letters, digits, "_" or "-"; kept exactly as written
comment  = "#" to end of line, outside strings
whitespace and newlines are free around every token
anything else (bare words, numbers, keyword arguments, nested calls, a name with no parentheses): parse error
```

### Pytool string literals
*Serves: G-3.* [D]
```
forms: "..."  '...'  """..."""  '''...'''  and each with an r prefix (lowercase only)
plain forms process escapes: \n \t \r \0 \a \b \f \v \\ \' \"
an unrecognized escape keeps its backslash; no \x, \u, \U or \N
r forms take every character literally up to the closing delimiter
triple forms close only on three delimiter characters; all forms may span lines and may be empty
when both could match, the triple form is tried before the single
```

### Block extraction
*Serves: G-3.* [D]
```
a block opens at ```pytool (any letter case) wherever it appears, when only whitespace follows it up to a newline
it runs to the next ``` wherever that appears, even inside a string argument, or to the end of the response when there is none
```pytool with other text on the same line, or at the very end with no newline, opens nothing
fences with any other label are ignored
parse each block on its own; a block that fails contributes one parse error
calls = all calls of all blocks, in order
```

### Validate, then execute
*Serves: G-3.* [D]
```
no calls and no parse errors: the response is tool-less
any parse error: run nothing; reply "error pytool: parse error: <message>" per failed block, joined by blank lines
any call whose name is not a known command: run nothing; reply
    "error pytool: unknown function(s): <names>. Available: <all names>"
    names: each unknown name once, in order of first appearance, joined by ", "; all names: sorted, joined by ", "
otherwise reset the last reference, then for each call in order:
    cancelled: the run ends at once; outputs of calls already run in this response are not recorded
    success: its result text is the output
    failure: output "error <name>: <message>"; stop running further calls
    a command that fails by raising: output "error <name>: execution error: <message>"; treated as a failure
reply = the outputs joined by blank lines, as one user-role message
```
The call is never echoed back. A parse error message says what was expected and what was found, with line and column.

### Suspend and finish
*Serves: G-1.* [D]
```
task router: suspend() -> "suspend: run suspended", terminate = suspend
             finish(summary...) -> arguments joined by spaces, outer newlines trimmed;
                                   empty: fail "requires a summary"; else "finish: task finished", terminate = finish
chat router: both fail "no-op outside a task run"
suspend ignores any arguments
a terminator takes effect after the remaining calls of the response have run
a second terminator in the same response replaces the first, summary included
a later call in the same response that fails cancels it: the failure output gains
    " (suspend cancelled)" or " (finish cancelled)" and the run continues;
    a failing terminator cancels an earlier one the same way
```

### Last reference
*Serves: G-3.* [D]
```
in a node-id argument, the literal "last" means the node most recently placed or content-updated
    by this router in the current response
set by: create node, copy, move, add summary (the node placed) and update content (the node updated)
left alone by: update context, delete, queries, create docmem
cleared at the start of each response
used with nothing to point at: fail "no last node in this response: nothing has been placed or updated yet"
results show the resolved id, never the word
```

### Agent commands
*Serves: G-3.* [D] The commands a model can call. Each success text begins with the command name and a colon.

| Command | Arguments | Success text |
|---|---|---|
| docmem_create | root_id | `created docmem <id>`; fails if the id names an existing docmem, saying how to add to it instead |
| docmem_create_node | mode, node_id, context_type, context_name, context_value, [content] | `created <new> as last child of <id>` / `before <id>` / `after <id>` |
| docmem_update_content | node_id, [content] | `updated <id>` |
| docmem_update_context | node_id, context_type, context_name, context_value | `updated <id>` |
| docmem_delete | node_id | `deleted <id>` |
| docmem_structure | node_id | newline, then the structure lines |
| docmem_search | node_id, pattern, [mode] | newline, then per hit `- <metadata line>`, `  path: a > b > c`, `  match: <snippet or (context field)>`; `(no matches)`; a truncation line when cut |
| docmem_focus | root_node_id, node_id | focused or cleared, naming the root; fails when the node is not in that docmem |
| docmem_add_summary | context_type, context_name, context_value, content, start_node_id, end_node_id | `created summary <new> over <start> through <end>` |
| docmem_move_node | mode, node_id, target_id | `moved <id> to last child of <target>` / `before` / `after` |
| docmem_copy_node | mode, node_id, target_id | `created <copy> as last child of <target>, a copy of <id>` / `before` / `after` |
| docmem_get_all_roots | | newline, then the roots as indented JSON |
| hello_world | | `Hello, World!` |
| suspend, finish | | see Suspend and finish |

```
checks run in this order: last reference, argument count, mode, context fields (for move: same docmem), then the store
too few arguments: fail "<command> requires <usage>", the usage being the argument names of the table,
    each in angle brackets, optional ones also in square brackets
mode other than append-child, before or after: fail "Mode must be append-child, before, or after"
a missing or empty optional content is the empty string; a missing or empty search mode is literal
arguments beyond those listed are ignored
a mutating command names the node it created or moved first, then the anchor
focus on the root itself clears the focus
```

Texts a model sees, exactly:

```
docmem_create on an existing id:
  docmem <id> already exists, nothing was created. To add to that docmem, call docmem_create_node("append-child", "<id>", ...). To start a new docmem, call docmem_create with an id not in the $ System.docmem_roots() list.
docmem_focus set:
  docmem_focus: focused, docmem <root> will serialize only the subtree of <node> into context. Call docmem_focus("<root>", "<root>") to restore the full tree.
docmem_focus cleared:
  docmem_focus: cleared, docmem <root> will serialize its full tree into context
docmem_focus failures:
  node not found: <id>
  node <id> does not belong to docmem <root> (its root is <actual root>)
docmem_search truncation line:
  [truncated: first <n> matches shown; narrow the pattern or search a smaller subtree]
docmem_add_summary with an empty start or end id:
  docmem_add_summary requires both start-node-id and end-node-id
docmem_move_node across docmems:
  docmem_move_node requires node-id and target-id to have the same root node. You can only move nodes within a docmem. Node root: <a>, Target root: <b>
store refusals, passed through unchanged (<p> is "before" or "after"):
  Node <id> not found
  Cannot update readonly node <id>
  Optimistic lock failed for node <id>: Another agent deleted the node. The node was modified by another operation. Please read the current state and retry your update.
  Optimistic lock failed for node <id>: Another agent changed the node. Review the operation and try again.. The node was modified by another operation. Please read the current state and retry your update.
  Cannot move a node to be a child of itself | Cannot move a node to be <p> itself
  Cannot move a node to be a child of one of its descendants
  Cannot move a node to be <p> root node
  Cannot move a node to be a sibling of its own child | Cannot move a node to be a sibling of a descendant
  Cannot <p> sibling of root node                                  (create node and copy beside a root)
  Start node and end node must have the same parent. Start node parent: <id or null>, End node parent: <id or null>
  Cannot summarize root nodes
  Start node must come before or equal to end node in sibling order. Start index: <i>, End index: <j>
  pattern must be a non-empty string
  last is a reserved node reference and cannot be a node id
docmem_get_all_roots: every root by created_at as JSON indented two spaces, each an object with keys in this order:
  id, parentId, text, order, tokenCount, createdAt, updatedAt, contextType, contextName, contextValue, readonly
```

### Context field form
*Serves: G-3.* [D] Applied by agent commands only; other writers are not limited.
```
each context field is trimmed
not a string, longer than CONTEXT_FIELD_MAX, or an empty context_type: fail
    "<command> requires <field> to be a string of length 0 to 24", with ", got length <n>" appended when too long
    field is context_type, context_name, context_value or root-id
context_name and context_value may be empty
docmem_create's root id: 1 to CONTEXT_FIELD_MAX characters after trimming
```

### Tool prompts
*Serves: G-3.* [D] Three fixed texts (pytool syntax, system commands, docmem commands) held as code constants and sent together as one system message. Commands are documented as Python function signatures with docstrings.

### Chat session creation
*Serves: G-2.* [D]
```
create a root with the given id and context chat_session:date:<now>
```

### Message list
*Serves: G-2, G-3, G-4.* [D] What the model is sent on each call, most stable first.
```
1. root prompt: the serialized root-prompt docmem (omitted when missing or empty)
2. lens: the serialized lens docmem, when the run has one (omitted when missing or empty)
3. the tool prompts
4. roster: "$ System.docmem_roots()", a blank line, then every root id that is not a chat, sorted by code unit, one per line
5. docmem context messages, least recently updated first, ties by id:
       no read-set: one per docmem that is neither a chat nor the root prompt, expanded from its
                    focus node when set, else its root
       read-set:    one per id in the read-set, expanded from that node, focus ignored
       each expanded to EXPAND_MAX_TOKENS; "last updated" is the newest updated_at among the nodes shown
6. the chat's children in order:
       message node, role user or assistant: {role, content: text}
       message node, role tool: {role: "tool", content: text}
       summary node: {role: "assistant", tool_calls: [{id: "call_<node id>", type: "function",
                        function: {name: "summary", arguments: "{}"}}]}
                     then {role: "tool", tool_call_id: "call_<node id>", name: "summary",
                           content: the JSON text of {"text": <summary text>}}
       any other child, or a message node with another role: skipped
parts 1 to 5 are system-role messages; parts 1 to 3 each carry cache_control: {type: "ephemeral"} on the message
a read-set id that names no node, and an expansion that returns no nodes, are skipped
```

### Context message
*Serves: G-2, G-3.* [D]
```
optional first line when focused:
  [focus: showing only the subtree of <node> within docmem <root>; call docmem_focus("<root>", "<root>") to restore the full tree]
optional next line when the budget cut the expansion:
  [partial: <shown> of <total> nodes shown (token budget); call docmem_structure("<start>") to see the omitted subtrees]
a blank line after any marker
then one block per node in preorder: the metadata line indented two spaces per depth below the start, a newline, the text
blocks separated by a blank line
```

### Model request
*Serves: G-3, G-4.* [D]
```
POST https://openrouter.ai/api/v1/chat/completions with bearer authorization and the header X-Title: FAI Helpers
body: model, messages, temperature = TEMPERATURE, max_tokens = MAX_TOKENS, reasoning: {enabled: REASONING}
not streamed; each HTTP request, body included, must finish within REQUEST_TIMEOUT
a completed reply with empty content and finish reason "stop" that names its provider:
    ask once more with provider: {ignore: [<that provider>]}; only the second reply's usage counts
usage = the reply's prompt and completion token counts; zero when it reports none
```

Error texts, each prefixed `API Error: `. They become log lines, retry notices and the text of a failed task's summary.

```
HTTP error:            the body's error.message, else its message, else "HTTP <status>: <status text>"
error inside a choice: Provider error in response: <message>
network failure:       Network failure: <message>
timeout:               Request timed out after <REQUEST_TIMEOUT>s
no choices:            Invalid response structure - no choices array
not JSON:              Response is not JSON: <parser message>                                      [P]
empty, reason length:  Response truncated (finish_reason=length) - the model ran out of tokens before producing content, likely spent on reasoning; increase maxTokens
empty, has reasoning:  Model returned reasoning but no message content (<detail>)
empty otherwise:       Empty message content (<detail>)
detail = finish_reason=<r>, native_finish_reason=<n>, message keys=[<keys>]
retry notice:          <error text>; retrying in <n>s
```

### Retry and blame
*Serves: G-1.* [D]
```
network failure, HTTP 408, 429, 5xx, provider error in the body: blame service, retryable
HTTP 401, 402:                                                  blame service, not retryable
any other 4xx, the request timeout:                             blame request, not retryable
no choices, empty content, a reply that is not JSON:            no blame; a plain error, not retried,
                                                                charged to the task like a request failure
a retryable failure is repeated after each of RETRY_DELAYS in turn; a notice goes out before each wait
still failing after the last: the error stands
cancelling during a wait ends the call at once
```

### Turn cycle
*Serves: G-1.* [D]
```
write summary_line to the chat root; record the initial message as a user message
repeat up to max_depth times:
    cancelled: end with the cancelled error
    usage so far >= token_limit: end with reason budget
    build the message list; call the model; add its usage; record the reply as an assistant message
    tool-less reply: see Nudge
    otherwise validate and execute; record the outputs as one user message
    a terminator stood: end with its reason and summary
end with reason depth_limit
```

### Nudge
*Serves: G-3.* [D]
```
count consecutive tool-less replies
no nudge configured, or the count reached the nudge limit: end with reason no_commands
otherwise record nudge.message(reply) as a user message and continue
any reply with calls resets the count
task runs use limit NUDGE_LIMIT and one of two messages; chat runs have no nudge
native markup = the reply contains, case-sensitively, "<tool_call>", "<function_calls>", "<invoke ", or
    "<" + one or more U+FF5C + "DSML" + one or more U+FF5C
```

The two nudge messages, exactly:

```
$ System.turn()

Your last response ran no commands. Act with a pytool block, or call suspend() or finish(summary).
```
```
$ System.turn()

Your last response wrote native tool-call markup, which this system does not read. Only fenced ```pytool blocks run. Rewrite the same calls inside a pytool fence.
```

### State block parse and rewrite
*Serves: Plain, Inspectable.* [D]
```
parse: the block is the first {...} in the text after optional whitespace
       split on commas, each pair on its first "="; trim keys and values; skip empty pairs
       no block: the state is {status=queued}; a pair with no "=": malformed, treated as empty, with a log warning
rewrite: replace the block in place, all keys kept in their order; no block: put one on a new first line
         the instruction is never touched
```

### Task selection
*Serves: G-1, Steerable.* [D]
```
walk the task docmem in preorder, never descending into a summary node
the first task node that is eligible is next:
    status queued, or no status
    status waiting, and none of its children is a task node
no eligible task: the harness stops and says so
```
Selection restarts from the root every time, so the tree as it now stands decides what runs.

### Run a task
*Serves: G-1.* [D]
```
set each of attempts, failures, tokens_in, tokens_out that is absent to 0
status = running; attempts += 1
chat = the block's chat key when it names a chat docmem; else a new chat docmem "chat_" + NODE_ID_LENGTH generated characters, recorded in the key
write the block
model = the block's model key, else the session model
run the agent loop: summary_line = "task <task id>", cancel = the harness's token, read_set per Read-set,
                    lens = the task's context_name or none, token_limit = budget - spent or none,
                    nudge per Nudge, max_depth = MAX_DEPTH, initial message per Task message
add the run's usage to spent and to the task's token keys
apply the Termination table; run the task-end step; select again unless the outcome stops the harness
```

### Read-set
*Serves: G-2, G-4.* [D]
```
ids = [task root] + the read key of the task + the read key of each ancestor up to and including the root
duplicates removed, first occurrence kept
when a worker's docmem_create succeeds and the created id is not already in the running read-set:
    add it to the running read-set at once, and append it to the task root's read key
the id used is the one the command created, after trimming
```
A node named in a read-set is expanded even when it lies under a summary.

### Task message
*Serves: G-3.* [D] The first user message of a task run, a fixed text held as a code constant:
```
$ System.task("<task id>", chat="<chat id>")

You are running task <task id> in the task docmem shown in your context. The task's text begins with a {key=value} state block, then your instruction. Do the instruction yourself, then call finish(summary). Every response must run commands or call suspend() or finish(). Only if the instruction is genuinely too large for one run, create child task nodes (context_type "task", text starting with {status=queued}) under your node and call suspend(); they run next, then you run again once they are folded. A child must do a part of your instruction, never restate it. Tasks queued after yours run in order once you finish; do not recreate them. To run later, move your node after a later sibling and call suspend().
```

### Termination table
*Serves: G-1, G-4.* [D] Applied to the task's block as re-read after the run, since the worker may have moved or edited the node.

| Outcome | failures | Status after | Fold | Harness |
|---|---|---|---|---|
| finish | 0 | done | done, with the summary | continues |
| suspend, work done | 0 | waiting if it has child tasks, else queued | | continues |
| suspend, no work done | +1 | as above | | continues |
| no_commands | +1 | as above | | continues |
| error, depth_limit | +1 | queued | | continues |
| aborted | unchanged | queued | | stops (the user stopped it) |
| service_error | unchanged | queued | | stops, reporting the error |
| budget | unchanged | queued | | stops, reporting the budget |

```
error = a model failure with blame request, or any other failure of the run
service_error = a model failure with blame service that survived its retries
when failures reaches the task's retry limit: status = failed, fold as failed with the reason:
    the error text, "depth limit reached", or "no progress"
a task that vanished during its run is logged and skipped
```

### Ledger restore
*Serves: G-1.* [D] A worker may rewrite its task text and drop the state block.
```
when a run ends, any of attempts, failures, chat, tokens_in, tokens_out missing from the re-read block
is put back with the value the harness held when the run started, and a line is logged
then the Termination table applies as usual
```

Log lines, exactly:

```
running <id> (attempt <n>, chat <chat>)
<outcome> <id>; <status> (failures <f>, tokens <in> in <out> out)          plus ": <message>" for error
API unavailable (<message>); stopped, tasks left queued
token budget reached; stopped
no eligible task; stopped                                                   not logged when the user stopped it
task <id> vanished during its run
reset stale running task <id> to queued
warning: malformed state block on <id>; treating as empty
stop requested
<error text>; retrying in <n>s
restored <keys> on <id> from the start of its run                          [P] keys comma-separated, in ledger order
harness error: <message>                                                    [P] a store failure or an unreadable counter; the harness stops
```

### Fold
*Serves: G-1, Inspectable.* [D]
```
add a summary over the task node alone, context summary:task:<done|failed>, text = the summary or reason
```

### Stale-running reset
*Serves: G-1, Durable.* [D]
```
at start, before selecting: every task whose status is running becomes queued, with a log line
```

### Start and stop
*Serves: G-1, Steerable.* [D]
```
start(root, model, budget): refuse if a harness is started, if the key is unset, if model is empty, or if root is not a task docmem
    model and budget are fixed for the session; to change either, stop and start again
    spent = 0; state = started; reset stale running tasks; select and run until an outcome stops it
    or nothing is eligible; then state = stopped
stop: cancel the run; the model call in flight is abandoned; the task ends as aborted; state = stopped
      once the session has ended, so no start is accepted while it unwinds              [P]
```

### Token ledger and session budget
*Serves: G-4.* [D]
```
every model call's usage is added to the run, the task's tokens_in / tokens_out, and the session's spent
budget is a positive whole number of tokens (prompt plus completion) or none
before selecting: spent >= budget ends the session
inside a run: the turn cycle ends as budget before the next model call; the commands of the reply
    that crossed the line still run, and a finish or suspend among them ends the run the ordinary way
```

### Hand edits to tasks
*Serves: Steerable.* [D]
```
add task(root, text, lens): append a task node "{status=queued}\n<text>" as the last child of the task root; allowed in every state
edit text, requeue, move up or down, delete: refused while that task docmem's harness is started
requeue: status = queued
create task docmem(id): create a root with context task_list:<id>:<now>
```

### Chat run
*Serves: G-2.* [D]
```
start chat(model): create the chat docmem, replacing any chat with the same id
                  refuse without the key, with an empty model, or while a chat run is active          [P]
send(text): trim the text; refuse an empty one; refuse while a chat run is active ("a chat run is active")
            refuse before a chat is started ("start a chat first")                                       [P]
            run the agent loop with the chat router, no read-set, no lens, no nudge, no token limit, max_depth = MAX_DEPTH
            summary_line = the text when it has at most CHAT_LABEL_LENGTH characters, else its first
                           CHAT_LABEL_LENGTH - 3 characters followed by "..."
continue: send("Please continue.")
stop: cancel the active chat run and its model call in flight; no run active: an error reply
a run that ends with an error (a model error, MAX_DEPTH turns reached) sends chat_error, then chat_status with working false   [P]
```
There is one user-facing chat. Starting a chat replaces it. Its root id is `chat_session`. **[P]**

### Requests and events
*Serves: Plain, Steerable.* [D]
```
a client message is JSON {id, cmd, args}
every message gets exactly one reply: {id, ok: true, result} or {id, ok: false, error}
unknown cmd, bad args, malformed JSON: an error reply (id null when it could not be read); the socket stays open
args is an object holding exactly the command's tabled args; one missing, of the wrong type
    or not tabled is bad args; a nullable arg is still required                                          [P]
events are JSON {event, ...} with no id, sent to every connected client
a new connection is sent nothing until it asks
```

### Process lifecycle
*Serves: Durable, G-1.* [D]
```
start: load .env, then .env.secrets, each when present; FAIHELPERS_DB or FAIHELPERS_PORT missing: exit naming it
       open the store; seed; listen on 127.0.0.1:<port>; serve web/ at / and the socket at /ws
       every request: Host not 127.0.0.1:<port> or localhost:<port> -> 403
       /ws upgrade: Origin present and not http://127.0.0.1:<port> or http://localhost:<port> -> 403
no run is started. A missing OPENROUTER_API_KEY only makes harness and chat starts fail with a clear error
shutdown: cancel any run (its task ends as aborted when there is time; otherwise the stale-running reset repairs it)
```

## 5 Agents

Two kinds of agent run under the same rules and the same commands.

- **Chat agent.** Started by the user. Sees the root prompt, the tool prompts, the roster, and every docmem that is not a chat or the root prompt. For it `suspend` and `finish` are failing commands, so one of them also stops the remaining calls of its response.
- **Worker.** Started by the harness on one task. Sees the root prompt, its lens, the tool prompts, the roster, the task docmem (summaries shown, their children hidden), and its read-set. It cannot widen its own view except by creating a docmem. It may write to any node by id, including ones it cannot see, create child tasks or sibling tasks, move its own task, and write keys into its state block.

Neither agent sees chat docmems in its context, including its own conversation as nodes; the conversation reaches it as messages.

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
| EXPAND_MAX_TOKENS | 20000 | estimated tokens per context message |
| CONTEXT_FIELD_MAX | 24 | characters, for agent commands |
| MAX_DEPTH | 100 | turns per run |
| NUDGE_LIMIT | 3 | consecutive tool-less replies |
| RETRY_LIMIT | 3 | consecutive unproductive runs of a task |
| MAX_TOKENS | 32000 | completion tokens per model call, hidden reasoning included |
| TEMPERATURE | 0.7 | |
| REASONING | on | sent as the provider's reasoning switch |
| REQUEST_TIMEOUT | 300 | seconds |
| RETRY_DELAYS | 5, 20, 60, 180 | seconds |
| CHAT_LABEL_LENGTH | 80 | characters |
| LOG_RING | 500 | harness log lines kept in memory |

## 7 Commands and events [D]

The interface between the server and any client. Everything goes over one WebSocket at `/ws`; HTTP serves only the static files of the web UI.

A node is sent as `{id, parent_id, text, order, token_count, created_at, updated_at, context_type, context_name, context_value, readonly}`, with `readonly` as 0 or 1 **[P]**. The hash is not sent.

### Commands

Every command re-checks its own legality; an illegal one returns `ok: false` and changes nothing.

| Command | Args | Result | Notes |
|---|---|---|---|
| roots.list | | nodes | every root, by created_at |
| tree.get | root | nodes in preorder | whole docmem |
| node.get | id | node or null | |
| docmem.expand | id, max_tokens | {nodes, total} | Expand to length |
| docmem.serialize | id | text | |
| docmem.structure | id | text | |
| docmem.search | id, pattern, mode | {hits, truncated} | |
| docmem.create | id | node | root with context root:purpose:document |
| docmem.delete | id | | deletes the docmem; refused for a task docmem whose harness is started |
| node.create | mode, anchor, context_type, context_name, context_value, text | node | |
| node.update_content | id, text | node | |
| node.update_context | id, context_type, context_name, context_value | node | |
| node.delete | id | | |
| node.move | mode, id, target | node | |
| node.copy | mode, id, target | node | |
| node.add_summary | context_type, context_name, context_value, text, start, end | node | |
| toml.export | root | text | |
| toml.export_all | | text | every docmem, each led by a comment naming its root |
| toml.import | text | root ids | one or several docmems |
| text.import | name, text, mode | root id | mode is lines or paragraphs |
| seed.list | | ids | the seed docmems |
| seed.reseed | id | | |
| chat.start | model | chat id | |
| chat.send | text | | replies when the run is accepted, not when it ends |
| chat.continue | | | |
| chat.stop | | | cancels the active chat run |
| chat.transcript | | messages | role and text, in order |
| chat.status | | {working, model, last_request} | last_request is {context_length, max_tokens, reasoning} of the latest request, or null **[P]** |
| tasks.create | id | node | a task docmem |
| tasks.start | root, model, budget | | budget is a positive integer or null |
| tasks.stop | | | |
| tasks.add | root, text, lens | node | |
| tasks.edit | id, text | node | |
| tasks.requeue | id | node | |
| tasks.move | id, direction | node | direction is up or down, among siblings |
| tasks.delete | id | | |
| tasks.tree | root | nodes in preorder | like tree.get, for a task docmem; each task node also carries state (an object of its state block's keys and values, in block order, empty when the block is missing or unreadable) and instruction (the text after the block); other nodes carry neither |
| tasks.status | | {state, root, current, model, budget, spent} | |
| tasks.log | | lines | the recent log lines |

Node edits made through `node.*` on a task node are refused under the same rule as `tasks.edit`.

### Events

| Event | Fields | Sent when |
|---|---|---|
| docmem_changed | root, node or null | any write to a docmem, by a client, a chat run or the harness; node is the node written, null when it was deleted or a whole docmem was written (import, reseed); creating a root sends roots_changed and docmem_changed **[P]** |
| roots_changed | | a docmem is created or deleted |
| harness | state, root, current, budget, spent | the harness starts, stops, or moves to another task, and after each run's token count is added |
| log | at, line | the harness logs a line |
| chat_turn | chat, role, text | a message is recorded in the user-facing chat |
| chat_status | working, context_length, max_tokens, reasoning | a chat run starts or ends, and before each model call; the last three are those of the latest model request, null before any; context_length is the summed length of the message contents in UTF-16 code units **[P]** |
| retry_wait | source, message, delay_ms | a model call is about to wait before retrying; source is chat or harness |
| chat_error | chat, message | a chat run ends with an error (a model error, or the turn limit), sent before the chat_status that follows it; a run stopped by chat.stop sends none **[P]** |

Every client receives every event. There is one user, so nothing is filtered.

### Client contract

The client may call the commands and read the events, nothing else. It does not compute orders, hashes, token counts, eligibility or state blocks; it shows what it is sent. A task row shows the state object and the instruction that tasks.tree sends, never the node text split by the page.

## 8 How it is used, and abused

Normal use: the user creates a task docmem, adds tasks, picks a model and a budget, and starts the harness. Workers do the tasks, decompose large ones into child tasks, and fold each finished task under a summary. The user watches the tree and the log, adds tasks while it runs, and uses the chat agent to inspect or queue work. A worker defers a task by moving its node later and suspending; it decomposes by creating child tasks and suspending, after which the children run and the parent runs again with their summaries in view.

| Abuse or accident | Prevention | Criteria |
|---|---|---|
| A second start while a harness is running | Start refuses; the running harness is untouched | Start and stop |
| A hand edit to the running task | Edits other than add task are refused while started | Hand edits to tasks |
| A worker reruns forever without acting | A bare suspend or tool-less run counts as a failure; the retry limit folds the task as failed | Termination table |
| An outage fails every queued task | Service failures are retried, then stop the harness without charging the task | Retry and blame, Termination table |
| A run spends without limit | The session budget ends the run and stops the harness; max_depth bounds any one run | Token ledger and session budget |
| A worker "creates" a docmem that exists and writes into the wrong tree | docmem_create refuses an existing id | Agent commands |
| A model puts content into context fields | The length limit on agent commands | Context field form |
| A stale id from an earlier turn misplaces a node | The last reference is cleared at each response | Last reference |
| A worker overwrites its own state block | The harness restores its keys when the run ends | Ledger restore |
| A worker moves its task under a summary and hides it for good | Not prevented; the user can move it back | |
| The chat or lens of a task is deleted | Allowed. The task starts a fresh chat; a missing lens is left out | Run a task, Message list |
| The server stops mid-run | The task is left running; the next start resets it to queued | Stale-running reset |
| A client sends a command for a missing node | An error reply; nothing changes | Requests and events |
| Another machine tries to connect | The server listens on loopback only | Process lifecycle |
| A web page on another site connects to the socket | The Origin check on the /ws upgrade and the Host check on every request refuse it with 403 | Process lifecycle |

## Open questions

None.
