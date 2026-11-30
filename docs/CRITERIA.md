# CRITERIA

How we know the system is correct. Each row has an ID that never changes or gets reused. The **Instrument** column is the row's status and is one of: `automated`, `manual — <what a human checks>`, `not yet covered`, `retired`.

Each `automated` R-row owns the directory `tests/R-n/`, whose `main.rs` Cargo runs as one integration test. A coverage test fails when an `automated` row has no such directory, when a directory exists for a row that is missing or not `automated`, or when an Instrument cell is not one of the four forms.

## R — Rules

| ID | Rule or invariant | Given | Expect | Instrument |
|---|---|---|---|---|
| R-1 | Global ids | Two docmems; a node id from the second passed to update content with no docmem named | The node in the second docmem is updated | automated |
| R-2 | Reserved id | Create root and TOML import given the id `last`; many generated ids | Both refuse; no generated id is `last`; no node with that id exists | automated |
| R-3 | Tree shape | Any sequence of create, move, copy, add summary, delete and import | Every non-root has an existing parent; every parent chain ends at a root without repeating | automated |
| R-4 | Hash formula | A node; then a change to each hashed field in turn; then a change to readonly and to updated_at alone | Hash equals Base64 SHA-512 of the pipe-joined fields; it changes with each hashed field and not with readonly or timestamps | automated |
| R-5 | Readonly | A readonly node: update content, update context, then move, copy, add summary over it, delete | The two updates fail naming the node and change nothing; the other four succeed | automated |
| R-6 | Context never null | Node creation by every path with a context field missing | Refused; empty strings are accepted for name and value | automated |
| R-7 | Sibling order | Children inserted in mixed order with before, after and append | children() returns them ascending by order_value | automated |
| R-8 | Summaries preserve | Add summary over a range whose nodes have children | Node count rises by exactly one; every earlier node keeps its id, text and subtree | automated |
| R-9 | Summary stands in | Expand from a root above a summary with children; expand from that summary | First: summary present, its children absent and not counted. Second: its children present | automated |
| R-10 | Atomic operations | Each multi-row rule (delete subtree, copy, add summary, TOML import, reseed) forced to fail partway | The store is identical to its state before the call | automated |
| R-11 | Explicit creation | Read, append to, or walk a root id that was never created | Error; no node is created | automated |
| R-12 | Traversal only | Serialize the same tree twice | Identical output, built only from node texts | automated |
| R-13 | Schema | A fresh database file opened by the store | The nodes table and its (parent_id, order_value) index exist; journal mode is WAL; inserting a row whose parent_id names no node fails | automated |
| R-14 | TOML interchange format | Export of a tree with ids needing quotes, single-line and multi-line content, a readonly node | Sections follow the format: bare or quoted names, parent line, one-line escaped context, content form by rule, readonly line only when 1 | not yet covered |
| R-15 | Node id generation | Many generated ids | Each is NODE_ID_LENGTH characters from NODE_ID_ALPHABET | automated |
| R-16 | Token estimate | Texts of length 0, 1, CHARS_PER_TOKEN and CHARS_PER_TOKEN + 1; a text of emoji | Counts 0, 1, 1, 2; each emoji counts as one character | automated |
| R-17 | Metadata line | A node with empty name and value | `id type:: updated_at`, single spaces between the three parts | automated |
| R-18 | Create root | A new id; then the same id again; then `""` | First creates a root with empty text and order 0; the other two are refused | automated |
| R-19 | Create node | Append to an empty parent and to one with children; before and after an anchor; before a root; a missing anchor | Correct parent and position each time; the last two are errors | automated |
| R-20 | Order interpolation | Before and after an anchor with and without a neighbour on that side; three inserts each after the previous one | Orders match the formula; the run of inserts stays in insertion order | automated |
| R-21 | Find and require | An existing id and a missing id | find returns the node or nothing; require returns the node or the not-found error | automated |
| R-22 | Roots and children | Several docmems created at different times | roots() lists exactly the parentless nodes by created_at | automated |
| R-23 | Optimistic lock | Two reads of a node; update through the first, then through the stale second; update of a node deleted since its read | Second update and the deleted-node update fail with OptimisticLock and change nothing | automated |
| R-24 | Update content | A writable node given new text | Text, token_count, updated_at and hash all change; other fields do not | automated |
| R-25 | Update context | A writable node given new context | The three fields, updated_at and hash change; text does not | automated |
| R-26 | Delete subtree | Delete an interior node with descendants; delete a root; delete a missing id | Node and all descendants gone, siblings untouched; the docmem is gone; error | automated |
| R-27 | Move node | Each mode; moves onto self, under a descendant, beside a root, beside own child, across docmems | Legal moves change parent, order, updated_at and hash and nothing else; each illegal move is refused with no change | automated |
| R-28 | Copy node | Copy a subtree with a readonly node, within a docmem, into another, and under one of its own descendants | New ids throughout, same shape, text, context and readonly, child order kept; the copy is finite and reflects the source as it stood | automated |
| R-29 | Add summary | A range of several siblings; a single node; start after end; different parents; a root | Summary sits where the range was, the range beneath it in order; the last three are errors | automated |
| R-30 | Preorder walk | A three-level tree with a descend test that stops at one node | Parents before children, siblings in order, nothing beneath the stopped node | automated |
| R-31 | Subtree nodes | nodes() from a root and from an interior node | Start first, then descendants in preorder | automated |
| R-32 | Serialize | From a root and from an interior node, with an empty-text node in the tree | Root text never appears; the interior start node's text does; empty nodes are skipped; texts joined by one blank line | automated |
| R-33 | Structure | A three-level tree | One line per node: two spaces per depth, a dash, the metadata line | automated |
| R-34 | Expand to length | A tree with a budget that fits everything, one that cuts mid-level, and zero | No returned node lacks its parent; later siblings are kept before earlier ones; total counts the whole priority list | automated |
| R-35 | Search | Each mode with a hit in text and in a context field; mixed case; more than SEARCH_LIMIT hits; an invalid regex; an empty pattern | Hits ordered by depth then order, with paths and snippets; truncation flagged; the last two are errors | automated |
| R-36 | Root of node | A deep node; a node whose parent row is missing | Its root; an error | automated |
| R-37 | Focus | Set, get, clear; get after the focus node is deleted and a reader has run | Registry returns what was set; the reader clears the stale entry | automated |
| R-38 | TOML export | A tree whose contents have quotes, backslashes, triple quotes, blank lines, leading and trailing spaces | Importing the export yields the same ids, parents, contexts, readonly flags, order and exact text | not yet covered |
| R-39 | TOML import | A file written by the JavaScript exporter with a timestamp in a context value; content whose lines start with `#`, `[` or are blank; files with an orphan, two roots, a duplicate id, a missing context, readonly=2; a root id that already exists; an interior id that exists in another docmem | Context value keeps its colons; content is intact; each faulty file is refused with nothing imported or deleted; the existing docmem is replaced; the colliding node gets a new id, keeps its children, and the other docmem is untouched | not yet covered |
| R-40 | Text import | A file with blank lines and trailing spaces, by lines and by paragraphs; an empty file | One readonly node per non-empty piece, trimmed, in order, under a writable root; the empty file is an error | not yet covered |
| R-41 | Seeding | Open a fresh store; edit the seed; reopen | The seed docmem exists after the first open; the edit is still there after the second | not yet covered |
| R-42 | Reseed | Edit the seed and reseed it; reseed an id that is not a seed | Shipped content is back; the second call is refused | not yet covered |
| R-43 | Transaction scope | Each writing rule observed from a second read connection while it runs | The second connection sees the state before or after, never between | not yet covered |
| R-44 | Renumber on exhaustion | Insert after the same anchor until a computed order would equal a bound; then one more | The parent's children are renumbered ORDER_STEP apart in the same order with ids unchanged, and the new node lands in its place; a forced failure leaves no renumbering behind | automated |
| R-45 | One chat test | A root with context_type chat_session and an id without the chat_ prefix; a root with the prefix and another context type | The first is left out of the roster and context; the second is shown | not yet covered |
| R-46 | No automatic summaries | A run of many turns with tool rounds | The chat docmem holds only message nodes | not yet covered |
| R-47 | Sequential tasks | A task docmem with several eligible tasks and a model client that records overlap | No two runs overlap | not yet covered |
| R-48 | One harness run | Start on one task docmem, then start on another while the first runs | The second start is refused; the first is unaffected | not yet covered |
| R-49 | Write ownership by node | During a run: the user appends a task under the root while the worker edits other nodes | No optimistic-lock error reaches the worker or the harness; the appended task runs later | not yet covered |
| R-50 | Harness status wins | A worker writes status=done into its own block, then suspends | The block reads the status from the termination table | not yet covered |
| R-51 | No side tables | A task docmem exported, the store emptied, the export imported, the harness started | The run continues from the tree alone, with the same counters | not yet covered |
| R-52 | Runs outlive clients | A client starts a harness run and disconnects | The run finishes and the tree shows it | not yet covered |
| R-53 | Nothing starts itself | A server stopped mid-run and started again | No run is active; the interrupted task is still marked running until a start resets it | not yet covered |
| R-54 | Key stays home | Every command result and event during a chat run and a harness run | None contains the key | not yet covered |
| R-55 | Local only | The listening socket | Bound to 127.0.0.1 | not yet covered |
| R-56 | Thin client | The files under web/ | No file under web/ computes an order, hash, token count, eligibility or state block | manual — read web/ for any docmem, loop or harness logic |
| R-57 | Pytool grammar | Calls with 0, 1 and many arguments; several calls; comments; trailing comma; whitespace and newlines everywhere; hyphenated names; bare word, number, keyword argument, nested call, missing parentheses, missing comma | The valid forms parse to names and argument lists in order; each invalid form is a parse error with line and column | automated |
| R-58 | Pytool string literals | Each of the eight forms; every escape; an unknown escape; raw forms with backslashes; empty strings; multi-line strings; unicode; unterminated strings | Values match Python for the supported set; raw forms are literal; unterminated strings are parse errors | automated |
| R-59 | Block extraction | A closed block; an unterminated block; two blocks with the second unterminated; a fence with another label; an upper-case label; a block that fails to parse | Calls from every pytool block in order; other fences ignored; the failed block yields one parse error | automated |
| R-60 | Validate, then execute | A response with a parse error beside valid blocks; an unknown name among known ones; three calls where the second fails | Nothing runs in the first two cases and the error names the problem; in the third the first runs, the second reports an error, the third does not run; outputs are one message joined by blank lines | automated |
| R-61 | Suspend and finish | Each in the task router and the chat router; finish with no argument and with several; a terminator followed by a succeeding call and by a failing call | Task router terminates after the rest of the response; chat router fails both; an empty summary fails; a second terminator replaces the first; a later failure cancels the terminator and marks the output | automated |
| R-62 | Last reference | Create then create after "last"; update content then "last"; "last" first in a response; "last" after a delete; "last" in the next response | Resolves to the placed or updated node; fails with nothing to point at; unchanged by delete; cleared between responses; results show real ids | automated |
| R-63 | Agent commands | Each command with valid arguments, with too few, and with a bad mode | Success texts exactly as tabled, led by the command name; usage errors name the command; every name in the table is dispatched | automated |
| R-64 | Context field form | Agent commands with a 25-character field, an empty type, empty name and value, padded fields, an empty root id; the same values through the client interface | Agent commands refuse the long field, the empty type and the empty id and trim the padding; the interface accepts the long field | automated |
| R-65 | Tool prompts | The message list | The three prompt texts appear once, together, and between them name every command in the table | automated |
| R-66 | Chat session creation | Create a chat docmem | A root with context chat_session:date:<timestamp> and no children | not yet covered |
| R-67 | Message list | A fixed small store with a lens, a focused docmem, a read-set, a chat with a summary node | The list matches a stored fixture: order of the six parts, roster contents, docmem order by last update, summary as a tool-call pair | not yet covered |
| R-68 | Context message | An unfocused whole docmem; a focused one; one cut by the budget; both | No marker; focus marker; partial marker; both in that order, then a blank line; node blocks indented by depth | not yet covered |
| R-69 | Model request | Scripted replies: normal; empty stop then normal; empty stop twice; no choices; choice with error; empty with length; missing usage | Content and usage returned; one retry on another provider; errors as ruled; zero usage when absent | not yet covered |
| R-70 | Retry and blame | Each status class; a network failure; a timeout; retryable failures that recover on the third try and that never recover; a cancel during a wait | Blame and retryable as tabled; waits follow RETRY_DELAYS with a notice before each; the last error stands; the cancel ends the call at once | not yet covered |
| R-71 | Turn cycle | Scripted runs ending by finish, suspend, depth limit, cancel, and a model failure | Reasons as ruled; every reply and every output recorded as message nodes in order; usage summed, and readable after a failure | not yet covered |
| R-72 | Nudge | Tool-less replies once, twice then a call, and NUDGE_LIMIT times; a reply with native markup; a chat run with a tool-less reply | A nudge after each until the limit, then no_commands; the markup message for markup; the chat run ends at once | not yet covered |
| R-73 | State block parse and rewrite | Text with no block, a full block, unknown keys, a pair without "=", empty pairs, padded keys; rewrite of each; braces later in the instruction | Parsed states as ruled; rewrite changes only the block; unknown keys and order survive | not yet covered |
| R-74 | Task selection | Trees with queued, waiting (with and without child tasks), running, done and failed tasks, summaries, and a task moved during a run | The first eligible task in preorder; nothing beneath a summary; nothing eligible stops the harness | not yet covered |
| R-75 | Run a task | A first run; a rerun with a valid chat key; a rerun whose chat was deleted; a task with a model key and a lens | Counters start at 0; attempts rises by 1; the chat is reused or replaced; the model and lens are the task's | not yet covered |
| R-76 | Read-set | read keys on the task, a parent and the root; a duplicate; a worker that creates a docmem mid-run; a later sibling task | Ids in order without duplicates; the new docmem is in the next model call and on the root key; the sibling sees it | not yet covered |
| R-77 | Task message | The first message of a task run | The invocation line with both ids, a blank line, the fixed paragraph | not yet covered |
| R-78 | Termination table | Each outcome with and without child tasks; failures at the limit by each route; a per-task retry_limit; a vanished task | Counters, status, fold and harness state exactly as tabled | not yet covered |
| R-79 | Fold | A finished task with children | One summary node above it with the tabled context; the task and its subtree beneath, unchanged | not yet covered |
| R-80 | Stale-running reset | A task docmem holding a running task, then start | The task is queued before selection and a log line says so | not yet covered |
| R-81 | Start and stop | Start with no key; on a non-task docmem; twice; stop during a model call | The first three are refused; stop ends the run as aborted and the state is stopped | not yet covered |
| R-82 | Token ledger and session budget | Runs with known usage under a budget that ends mid-run, exactly at a finish, and before the next task | Token keys and spent add up; the run ends as budget before the next call; a crossing finish still finishes; no task starts once spent | not yet covered |
| R-83 | Hand edits to tasks | Add task while stopped and while started; edit, requeue, move, delete while started and stopped | Add always appends under the root; the others are refused only while started | not yet covered |
| R-84 | Chat run | Start, send, send while working, continue; start again | The run records turns; the second send gets an error reply; an empty send is refused; a new start replaces the chat | not yet covered |
| R-85 | Requests and events | A valid command; an unknown command; bad args; malformed JSON; two clients where one edits a node | One reply per message with the same id; errors do not close the socket; the other client receives the event | not yet covered |
| R-86 | Process lifecycle | Start with each required variable missing; with no key; with a .env file | Exit naming the missing variable; starts but refuses runs without a key; values read from .env | not yet covered |
| R-87 | Command roots.list | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-88 | Command tree.get | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-89 | Command node.get | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-90 | Command docmem.expand | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-91 | Command docmem.serialize | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-92 | Command docmem.structure | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-93 | Command docmem.search | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-94 | Command docmem.create | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-95 | Command docmem.delete | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-96 | Command node.create | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-97 | Command node.update_content | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-98 | Command node.update_context | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-99 | Command node.delete | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-100 | Command node.move | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-101 | Command node.copy | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-102 | Command node.add_summary | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-103 | Command toml.export | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-104 | Command toml.export_all | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-105 | Command toml.import | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-106 | Command text.import | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-107 | Command seed.list | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-108 | Command seed.reseed | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-109 | Command chat.start | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-110 | Command chat.send | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-111 | Command chat.continue | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-112 | Command chat.transcript | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-113 | Command chat.status | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-114 | Command tasks.create | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-115 | Command tasks.start | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-116 | Command tasks.stop | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-117 | Command tasks.add | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-118 | Command tasks.edit | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-119 | Command tasks.requeue | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-120 | Command tasks.move | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-121 | Command tasks.delete | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-122 | Command tasks.status | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-123 | Command tasks.log | The command over the socket with valid arguments; with a missing or malformed argument; naming a node that does not exist where it takes one | The tabled result and the matching events; an error reply and no change in the other two cases | not yet covered |
| R-124 | Event docmem_changed | Two connected clients; the action that the table says triggers it, done by one client or by a run | Both clients receive it once per trigger, with the tabled fields | not yet covered |
| R-125 | Event roots_changed | Two connected clients; the action that the table says triggers it, done by one client or by a run | Both clients receive it once per trigger, with the tabled fields | not yet covered |
| R-126 | Event harness | Two connected clients; the action that the table says triggers it, done by one client or by a run | Both clients receive it once per trigger, with the tabled fields | not yet covered |
| R-127 | Event log | Two connected clients; the action that the table says triggers it, done by one client or by a run | Both clients receive it once per trigger, with the tabled fields | not yet covered |
| R-128 | Event chat_turn | Two connected clients; the action that the table says triggers it, done by one client or by a run | Both clients receive it once per trigger, with the tabled fields | not yet covered |
| R-129 | Event chat_status | Two connected clients; the action that the table says triggers it, done by one client or by a run | Both clients receive it once per trigger, with the tabled fields | not yet covered |
| R-130 | Event retry_wait | Two connected clients; the action that the table says triggers it, done by one client or by a run | Both clients receive it once per trigger, with the tabled fields | not yet covered |
| R-131 | Ledger restore | A worker replaces its task text with plain text and then suspends; the same with a failing run | The block is back with the counters held at run start, a line is logged, the outcome applies, and the harness keeps going | not yet covered |
| R-132 | Command chat.stop | chat.stop during a chat run and with none active | The run ends as cancelled and a chat_status event follows; with none active, an error reply | not yet covered |
| R-133 | One chat run | A chat send during a harness run; a second chat send during a chat run | The first runs alongside the harness; the second gets an error reply | not yet covered |

## U — UI

| ID | Criterion | Instrument |
|---|---|---|
| U-1 | Chat tab: pick a model, start a chat, send a message, see user and assistant turns appear console-style, see the status line change while working, see a retry notice during a wait, stop a run in progress. | not yet covered |
| U-2 | Tasks tab: create and select a task docmem, start with a model and budget, watch tasks go running then fold, add a task during the run, see the log and the tokens spent, stop; edit, move, requeue and delete while stopped. | not yet covered |
| U-3 | View tab: pick a docmem, expand it to a token count, see structure and serialized text. | not yet covered |
| U-4 | Docmem tab: browse the tree, find a node by id, create, edit content and context, delete, move, copy and summarize nodes, with the tree updating after each. | not yet covered |
| U-5 | Persist tab: export one docmem and all docmems, load a TOML file, upload a text file by lines and by paragraphs, remove a docmem, reseed a seed docmem. | not yet covered |
| U-6 | A second browser window shows every change made in the first without a reload. | not yet covered |

## X — Experience

| ID | Criterion | Serves | Instrument |
|---|---|---|---|
| X-1 | A docmem exported to TOML, imported into an empty store and exported again gives the same text. Fails on any difference. | Durable, G-2 | not yet covered |
| X-2 | A queue of ten short tasks runs to the end with no one watching. Fails if the harness stops for any reason other than an empty queue, the budget, or a service failure. | G-1 | not yet covered |
| X-3 | With a small model, at least nine in ten tool-calling responses in a run parse and execute without an error reply. Fails below that over a run of fifty responses. | G-3, Plain | not yet covered |
| X-4 | After a run, the token keys on the tasks add up to the session total shown. Fails on any difference. | G-4 | not yet covered |

## Status

2026-11-30. The Rust crate has its node store, with every docmem tree operation, and the agent command layer: the pytool parser, block extraction, validate-then-execute over a response, the task and chat routers with every agent command, and the tool prompts. Those rows and the tree invariants are automated. Every other row is not yet covered, and R-56 is manual only.

Partial coverage:

- R-2: the TOML import half is not tested; TOML import is not built.
- R-3: the invariant is checked after one fixed sequence of create, move, copy, add summary and delete, not after any sequence; import is not built.
- R-6: only create root and create node are tested; TOML import, the other creation path, is not built.
- R-6: a missing context field cannot be written through the store's API, so the refusal is tested at the database (NOT NULL) only.
- R-10: delete subtree, move, copy and add summary are forced to fail partway; TOML import and reseed are not built.
- R-13: foreign-key enforcement is shown on a second connection with the pragma set; the store's own connection setting is not observed directly.
- R-60: the "execution error" branch is not tested: no Rust command fails by raising, since every store error comes back as a failed result.
- R-64: the client interface is not built, so its half is tested against the store, which the interface will call: the store accepts the long field.
- R-65: the message list is not built; the three prompts are tested as the one string `tool_prompts()` that it will send.
