//! R-14 TOML interchange format: the exporter writes each section in the project's dialect.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

#[test]
fn an_export_follows_the_section_format() {
    let (mut store, raw, _) = file_store("r14_format");
    store.create_root("my \"doc\"", &Context::new("root", "purpose", "document")).unwrap();
    let root = "my \"doc\"";
    let plain = store.create_node(Placement::AppendChild, root, "plain text", &note_context()).unwrap();
    let multi = store.create_node(Placement::AppendChild, &plain.id, "a\nb", &note_context()).unwrap();
    let quoted = store
        .create_node(Placement::AppendChild, root, "say \"\"\"hi\"\"\" \\ ok", &Context::new("task", "q\"x", "c:\\d"))
        .unwrap();
    raw.execute("UPDATE nodes SET readonly = 1 WHERE id = ?1", [&quoted.id]).unwrap();
    let expected = format!(
        "[\"my \\\"doc\\\"\"]\n\
         parent-node-id=\n\
         context=\"root:purpose:document\"\n\
         content=\"\"\n\
         \n\
         [{plain}]\n\
         parent-node-id=\"my \\\"doc\\\"\"\n\
         context=\"note::\"\n\
         content=\"plain text\"\n\
         \n\
         [{multi}]\n\
         parent-node-id={plain}\n\
         context=\"note::\"\n\
         content=\"\"\"\na\nb\n\"\"\"\n\
         \n\
         [{quoted}]\n\
         parent-node-id=\"my \\\"doc\\\"\"\n\
         context=\"task:q\\\"x:c:\\\\d\"\n\
         content=\"\"\"\nsay \\\"\"\"hi\\\"\"\" \\ ok\n\"\"\"\n\
         readonly=1",
        plain = plain.id,
        multi = multi.id,
        quoted = quoted.id,
    );
    assert_eq!(store.export_toml(root).unwrap(), expected);
}

#[test]
fn an_export_of_all_docmems_leads_each_with_a_comment_naming_its_root() {
    let mut store = memory_store();
    docmem(&mut store, "one");
    docmem(&mut store, "two");
    let expected = "# docmem one\n[one]\nparent-node-id=\ncontext=\"root:purpose:document\"\ncontent=\"\"\n\n\
                    # docmem two\n[two]\nparent-node-id=\ncontext=\"root:purpose:document\"\ncontent=\"\"";
    assert_eq!(store.export_all_toml().unwrap(), expected);
}

#[test]
fn export_refuses_a_node_that_is_not_a_root() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    let child = append(&mut store, "doc", "x");
    let err = store.export_toml(&child.id).unwrap_err();
    assert!(matches!(err, StoreError::NotRoot { .. }), "{err:?}");
}
