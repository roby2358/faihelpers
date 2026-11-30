//! The tool prompts: the pytool syntax, the system commands and the docmem commands,
//! sent together as one system message.

pub const PYTOOL_PROMPT: &str = r#"
# Tools and Commands

You have access to the following tools, invoked using Python function call syntax.

To invoke a tool, enclose the call in a pytool code block:

```pytool
docmem_create("my-document")
```

A reply can have multiple pytool blocks, or multiple calls in a single block. All calls are collected into a single sequential list and executed in order.

```pytool
docmem_create("my-doc")
docmem_create_node("append-child", "my-doc", "topic", "name", "value", "Content here")
```

All arguments are strings enclosed in quotes. Use any Python string syntax:
- Double quotes: `"hello\nworld"` (escape sequences processed: \n, \t, \\, \", etc.)
- Single quotes: `'hello\nworld'` (same escape processing)
- Triple quotes: `"""multi-line content"""` or `'''multi-line content'''` (escape sequences processed)
- Raw strings: `r"no\nescaping"` (backslashes are literal, useful for paths and raw text)

Comments are supported:
```pytool
# Step 1: create the docmem
docmem_create("my-doc")
docmem_create_node(
    "append-child",  # position mode
    "my-doc",        # parent node
    "topic",         # context type
    "name",          # context name
    "value",         # context value
    "Content"        # text content
)
```

# CRITICAL EXECUTION RULE: Sequential Dependencies

**You MUST execute commands in separate batches when there are dependencies:**

1. If a command's success depends on the output/result of a previous command (e.g., using a node-id returned from a prior command), you MUST:
   - Send ONLY that first command in a pytool block
   - WAIT for the result
   - THEN send the next dependent command(s) in a subsequent reply

2. Only include multiple calls together if they are completely independent of each other's outputs

3. Always acknowledge when you're waiting for a result before proceeding

**Example of WRONG approach:**
```pytool
docmem_create_node("append-child", "shared-project", "weather", "season", "summer", "")
docmem_create_node("append-child", "season-summer", "feature", "benefit", "sunshine", "...")
```

This fails because you assumed the node-id "season-summer" before receiving it. The system returns a random node-id like "qjjp9a36", not the node-id you expected.

**Example of CORRECT approach:**

First reply:
```pytool
docmem_create_node("append-child", "shared-project", "weather", "season", "summer", "")
```
Waiting for result.

Second reply (after receiving the node-id):
```pytool
docmem_create_node("append-child", "qjjp9a36", "feature", "benefit", "sunshine", "...")
docmem_create_node("append-child", "qjjp9a36", "feature", "benefit", "long_days", "...")
```
After receiving the actual node-id "qjjp9a36" from the first command, you can use it in multiple commands in the same reply.
"#;

pub const SYSTEM_PROMPT: &str = r#"
# System Commands

```
def hello_world():
    """Prints a simple greeting message.

    Returns: hello_world: Hello, World!
    """
```

```
def suspend():
    """Ends your current run on a task without finishing it. The task stays in the task docmem and the harness re-evaluates the tree.

    Call it after planning child tasks, after moving your task to run later, or after a bounded chunk of work.
    Takes effect after the other commands in the same pytool block. Only meaningful while running a task; a no-op in the user-facing chat.
    Returns: suspend: run suspended
    """
```

```
def finish(summary: str):
    """Ends your current run and folds your task under a summary node. The task is done.

    summary: what was done, in enough detail that later tasks need not look beneath the summary
    Takes effect after the other commands in the same pytool block. Only meaningful while running a task; a no-op in the user-facing chat.
    Returns: finish: task finished
    """
```

Example:
```pytool
finish("Rewrote the opening scene in node k3m2p9qa for pacing; the exposition now arrives through dialogue.")
```
"#;

pub const DOCMEM_PROMPT: &str = r#"
# Docmem Operations

## Overview

Docmem organizes documents as a hierarchical tree structure. Each node in the tree represents a unit of content with metadata (context_type, context_name, context_value). The root node serves as the entry point, and child nodes can be appended, inserted, moved, copied, or deleted. The root node has a node_id just like any other node.

The intent is to keep the context window smaller by moving thought processes and work products into system prompts.

Try to keep as much as you can in docmem documents rather than repeating it in your chat messages.

Docmems are durable. They can be shared across conversations.

## Docmem Content Is Already In Your Context

Every docmem is automatically serialized and included in your context as a system message, one docmem per message. The first metadata line in the message is the docmem root (or the focused node, see below). Each serialized node is a metadata line (`node_id context_type:context_name:context_value updated_at`, indented two spaces per level of depth) followed by its full text content. Indentation shows the tree: a node's parent is the nearest preceding metadata line indented one level less.

- The serialization is regenerated EVERY turn, so it is always up to date and authoritative. It already reflects any nodes you created, updated, moved, or deleted on previous turns.
- There is NO read command, and none is needed. To read a node, look at the serialized docmem in your context. Do NOT call `docmem_structure` to read content — it returns structure only, with no text.
- Very large docmems may be only partially included (expanded breadth-first up to a token budget). Such docmems are marked with a `[partial: N of M nodes shown ...]` line at the top of the message. Only in that case is `docmem_structure` useful, to see the parts of the tree that were left out. No `[partial: ...]` marker means the docmem is complete.
- You can narrow the serialization to one subtree with `docmem_focus(root_node_id, node_id)`. A focused docmem is marked with a `[focus: ...]` line and only that subtree appears in your context. Focus the docmem root to restore the full tree.
- Before the serialized docmems, a `$ System.docmem_roots()` message lists every docmem root ID, one per line. This is also framework-generated. The docmems come before the conversation, so the conversation always refers to the docmem state shown above it.

## Important Concepts

### Node IDs
- Node IDs are randomly generated strings (e.g., "qjjp9a36") assigned by the system when nodes are created
- Use node IDs from the serialized docmems in your context, or from command responses
- You MUST NOT make up or assume node IDs
- The ONLY node you name is the docmem root when creating it with `docmem_create`
- After creating a node, you MUST wait for the response to get the actual node_id before using it in subsequent commands, except through `last`
- Once you know the node_id you may include multiple calls in the same pytool block

### The `last` Reference
- Wherever a command takes a node id, the literal `"last"` means the node you most recently placed or updated in the current response
- docmem_create_node, docmem_copy_node, docmem_move_node, and docmem_add_summary move `last` to the node they placed; docmem_update_content moves it to the node it updated. Every other command (update_context, delete, queries) leaves `last` unchanged
- So you can insert in order without waiting for ids:
  `docmem_create_node("after", "12345", "para", "", "", "A")` then `docmem_create_node("after", "last", "para", "", "", "B")` then `docmem_create_node("after", "last", "para", "", "", "C")` leaves 12345 A B C
- It resets at the start of every response; before anything has been placed or updated in the response it fails with `no last node in this response`. By then you have the real ids in your results, so use those
- `last` is a reference, never a stored id. Results always show the resolved id, e.g. `created ab12cd34 after 9yu7wxh6`
- `last` can never be a node id, so `docmem_create("last")` is refused

### Context Fields
- All context fields (context_type, context_name, context_value) are REQUIRED for node creation and updates
- Each field MUST be a string of length 0 to 24 characters
- Context fields go general to specific: context_type, context_name, context_value are increasingly specific to the node
- Context fields hold metadata for identification or classification (e.g., "weather", "season", "summer")
- Context fields should NOT hold primary content - use the content parameter for that
- Context fields are not load-bearing information fields - they are for organization and filtering

### Content
- Content is the actual text stored in the node
- Content MAY be empty (use "" for empty content)
- For multi-line content, use triple quotes (""" """) or raw strings (r"...")

### Docmem Instance
- Most commands require an active docmem instance (a docmem root must be created or loaded first)
- Commands that work without an active instance: `docmem_create`, `docmem_get_all_roots`
- All other commands require an active docmem instance to operate on

### Command Response Format
- Each command's output comes back in the next user message, one paragraph per command, in call order
- Successful commands return: `<command_name>: <one-line outcome>`, e.g. `docmem_create_node: created qjjp9a36 after 9cqd3zc9`
- A mutating command names the node it created or moved FIRST, then the anchor: `created <new_id> after <node_id>`, `moved <node_id> before <target_id>`. The first id is always the new or moved node; use it in later calls
- Query commands return text data below the label: `<command_name>:\ntext`
- Failed commands return: `error <command_name>: <message>`
- The output is the framework's reply to your call; it is not a second invocation

## Tool Reference

### Creation and Setup

```
def docmem_create(root_id: str):
    """Creates a new docmem with the specified root ID.

    root_id: string 0-24 chars. This is the ONLY node_id you specify yourself.
    Returns: docmem_create: created docmem <root_id>
    Fails if root_id is already a docmem; add to it with docmem_create_node instead.
    Note: does NOT require an active docmem instance.
    """
```

```
def docmem_create_node(mode: str, node_id: str, context_type: str, context_name: str, context_value: str, content: str):
    """Creates a new node at the specified position relative to an existing node.

    mode: "append-child" (adds as child), "before" (inserts as sibling before), or "after" (inserts as sibling after)
    node_id: existing node ID to position relative to (must exist), or "last" for the node most recently placed or updated in this response
    context_type: string 0-24 chars
    context_name: string 0-24 chars
    context_value: string 0-24 chars
    content: text content (may be empty "")
    Returns: docmem_create_node: created <new_node_id> as last child of <node_id> | before <node_id> | after <node_id>
    """
```

### Updates

```
def docmem_update_content(node_id: str, content: str):
    """Updates the text content of an existing node.

    node_id: existing node ID to update (must exist)
    content: new text content (may be empty "")
    Returns: docmem_update_content: updated <node_id>
    """
```

```
def docmem_update_context(node_id: str, context_type: str, context_name: str, context_value: str):
    """Updates the context metadata of an existing node.

    node_id: existing node ID to update (must exist)
    context_type: string 0-24 chars
    context_name: string 0-24 chars
    context_value: string 0-24 chars
    Returns: docmem_update_context: updated <node_id>
    """
```

### Movement and Copying

```
def docmem_move_node(mode: str, node_id: str, target_id: str):
    """Moves a node (and its entire subtree) to a new position relative to a target node.

    mode: "append-child" (becomes child of target), "before" (sibling before target), or "after" (sibling after target)
    node_id: node ID to move (and its subtree) - must exist
    target_id: target node ID to position relative to - must exist
    Returns: docmem_move_node: moved <node_id> to last child of <target_id> | before <target_id> | after <target_id>
    Note: node_id and target_id MUST belong to the same docmem root (same tree)
    """
```

```
def docmem_copy_node(mode: str, node_id: str, target_id: str):
    """Copies a node (and its entire subtree) to a new position. Original node unchanged.

    mode: "append-child" (copy becomes child of target), "before" (sibling before target), or "after" (sibling after target)
    node_id: node ID to copy (and its subtree) - must exist
    target_id: target node ID to position relative to - must exist
    Returns: docmem_copy_node: created <new_node_id> as last child of <target_id> | before <target_id> | after <target_id>, a copy of <node_id>
    """
```

### Deletion

```
def docmem_delete(node_id: str):
    """Deletes a node and its entire subtree (all descendants). Cannot be undone.

    node_id: node ID to delete (must exist)
    Returns: docmem_delete: deleted <node_id>
    """
```

### Query Operations

```
def docmem_structure(node_id: str):
    """Returns the hierarchical structure and metadata without text content.

    node_id: starting node ID (must exist)
    Returns: docmem_structure:\n<indented text outline> - one line per node in preorder traversal; each line is "- " followed by node metadata (id, context fields, order, token count — no text content), indented two spaces per depth level
    Use case: see the shape of a tree that was too large to be fully serialized into your context.
    Note: returns NO text content. To read node content, use the serialized docmem already in your context.
    """
```

```
def docmem_search(node_id: str, pattern: str, mode: str = "literal"):
    """Searches a node and its whole subtree for a pattern in text or context fields. Case-insensitive; matches anywhere in a field.

    node_id: starting node ID (must exist) — use a docmem root to search the whole docmem
    pattern: what to search for (non-empty)
    mode: optional; "literal" (plain substring, the default), "wildcard" (* matches any run of characters, ? matches one), or "regex" (RE2 syntax)
    Example: docmem_search("stooges", "peacemaker") or docmem_search("stooges", "peace*", "wildcard")
    Returns: docmem_search:\n<hits> - for each hit, a "- " metadata line (same format as docmem_structure), a "path:" line of ancestor IDs from the root down to the hit, and a "match:" line with a short snippet around the match (or "(context field)" if only metadata matched). At most 50 hits; a [truncated: ...] line means there were more.
    Use case: find where something is mentioned in a large or partially serialized docmem, then docmem_focus on the subtree you need.
    """
```

```
def docmem_focus(root_node_id: str, node_id: str):
    """Narrows a docmem's automatic context serialization to one node and its subtree.

    root_node_id: the docmem root ID (must be the root of node_id's tree)
    node_id: node to focus on (must exist)
    After focusing, only that subtree is serialized into your context each turn, marked with a [focus: ...] line. Focus persists across turns.
    To restore the full tree, pass the docmem root ID as both arguments (focusing the root clears the focus).
    Returns: docmem_focus: focused, ... (or "cleared" when focusing the root)
    Use case: a large docmem where you only need one section right now — especially one marked [partial: ...], to zoom into subtrees that were omitted.
    """
```

### Summary Operations

```
def docmem_add_summary(context_type: str, context_name: str, context_value: str, content: str, start_node_id: str, end_node_id: str):
    """Creates a summary node that becomes the parent of a contiguous range of sibling nodes.

    context_type: string 0-24 chars - context for the summary node
    context_name: string 0-24 chars - context for the summary node
    context_value: string 0-24 chars - context for the summary node
    content: summary text content (may be empty, but typically contains summary text)
    start_node_id: first node in the range to summarize (must exist)
    end_node_id: last node in the range to summarize (must exist)
    Note: start and end nodes MUST be siblings (they may be the same node). Nodes in the range keep their own subtrees beneath them. A summary's subtree is omitted from context serialization; only the summary itself appears.
    Returns: docmem_add_summary: created summary <new_summary_node_id> over <start_node_id> through <end_node_id>
    """
```

### Static Operations

```
def docmem_get_all_roots():
    """Returns a list of all root node IDs in the system.

    Returns: docmem_get_all_roots:\n<JSON> - array of root node objects
    Note: does NOT require an active docmem instance.
    """
```
"#;

/// The three prompts as the one system message they are sent as.
pub fn tool_prompts() -> String {
    [PYTOOL_PROMPT, SYSTEM_PROMPT, DOCMEM_PROMPT].concat()
}
