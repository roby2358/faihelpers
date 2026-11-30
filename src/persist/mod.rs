//! Moving docmems in and out of the store as text: TOML export and import, and text import.

pub mod toml;
mod text;

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;

use crate::error::{Result, StoreError};
use crate::node::{Context, Node, ORDER_STEP, RESERVED_ID};
use crate::store::{delete_subtree_in, find_in, fresh_id_excluding, insert, new_node, Store};
use toml::Section;

pub use text::TextMode;

/// The sections of one docmem, checked against each other: the root, then every other
/// section in preorder with its order among its siblings.
struct Plan {
    root: Section,
    descendants: Vec<(Section, f64)>,
}

impl Store {
    /// One section per node of the docmem in preorder.
    pub fn export_toml(&self, root_id: &str) -> Result<String> {
        let nodes = self.nodes(root_id)?;
        if nodes[0].parent_id.is_some() {
            return Err(StoreError::NotRoot { id: root_id.to_string() });
        }
        Ok(toml::write_docmem(&nodes))
    }

    /// Every docmem, by root created_at, each led by a comment naming its root.
    pub fn export_all_toml(&self) -> Result<String> {
        let docmems = self
            .roots()?
            .into_iter()
            .map(|root| Ok((root.id.clone(), self.export_toml(&root.id)?)))
            .collect::<Result<Vec<_>>>()?;
        Ok(toml::write_dump(&docmems))
    }

    /// Imports a text holding exactly one docmem, replacing a docmem with the same root id,
    /// in one transaction. Returns the root id.
    pub fn import_toml(&mut self, text: &str) -> Result<String> {
        let sections: Vec<Section> = toml::parse(text)?.into_iter().flatten().collect();
        let plan = plan(sections)?;
        self.import_plan(plan)
    }

    /// Imports a dump of several docmems, each led by a "# docmem <id>" comment. Every
    /// docmem is checked before any is written; each is then imported in its own transaction.
    pub fn import_dump(&mut self, text: &str) -> Result<Vec<String>> {
        let plans = toml::parse(text)?.into_iter().map(plan).collect::<Result<Vec<Plan>>>()?;
        if plans.is_empty() {
            return Err(StoreError::NoSections);
        }
        plans.into_iter().map(|p| self.import_plan(p)).collect()
    }

    /// A writable root named "<name without extension>.<timestamp>" holding one readonly
    /// node per non-empty piece of the text. Returns the root id.
    pub fn import_text(&mut self, name: &str, text: &str, mode: TextMode) -> Result<String> {
        let pieces = mode.pieces(text);
        if pieces.is_empty() {
            return Err(StoreError::NothingToImport);
        }
        let now = self.now();
        let root_id = format!("{}.{}", text::stem(name), now.replace([':', '.'], "-"));
        let context = mode.context();
        let tx = self.conn_mut().transaction()?;
        if find_in(&tx, &root_id)?.is_some() {
            return Err(StoreError::IdTaken { id: root_id });
        }
        insert(&tx, &new_node(root_id.clone(), None, "", 0.0, &Context::new("root", "purpose", "document"), &now))?;
        let mut pending = HashSet::new();
        for (i, piece) in pieces.iter().enumerate() {
            let id = fresh_id_excluding(&tx, &pending)?;
            pending.insert(id.clone());
            let mut node = new_node(id, Some(root_id.clone()), piece, (i + 1) as f64 * ORDER_STEP, &context, &now);
            node.readonly = true;
            insert(&tx, &node)?;
        }
        tx.commit()?;
        self.report_new_docmem(&root_id);
        Ok(root_id)
    }

    fn import_plan(&mut self, plan: Plan) -> Result<String> {
        let now = self.now();
        let tx = self.conn_mut().transaction()?;
        replace_root(&tx, &plan.root.id)?;
        insert(&tx, &placed(&plan.root, plan.root.id.clone(), None, 0.0, &now))?;
        let ids = assign_ids(&tx, &plan)?;
        for (section, order_value) in &plan.descendants {
            let parent_id = section.parent_id.as_ref().map(|p| ids[p].clone());
            insert(&tx, &placed(section, ids[&section.id].clone(), parent_id, *order_value, &now))?;
        }
        tx.commit()?;
        self.report_new_docmem(&plan.root.id);
        Ok(plan.root.id)
    }
}

/// Checks the sections of one docmem: unique ids, one root, every parent present and
/// every section reachable from the root. Siblings are ordered by position in the file.
fn plan(sections: Vec<Section>) -> Result<Plan> {
    let mut seen = HashSet::new();
    if let Some(dup) = sections.iter().find(|s| !seen.insert(s.id.clone())) {
        return Err(StoreError::DuplicateId { id: dup.id.clone() });
    }
    let roots: Vec<&Section> = sections.iter().filter(|s| s.parent_id.is_none()).collect();
    let root = match roots[..] {
        [] if sections.is_empty() => return Err(StoreError::NoSections),
        [] => return Err(StoreError::NoRoot),
        [root] => root.clone(),
        _ => return Err(StoreError::MultipleRoots { ids: roots.iter().map(|s| s.id.clone()).collect() }),
    };
    if root.id == RESERVED_ID {
        return Err(StoreError::ReservedId);
    }
    let mut children: HashMap<&str, Vec<&Section>> = HashMap::new();
    for section in &sections {
        let Some(parent_id) = section.parent_id.as_deref() else { continue };
        if !seen.contains(parent_id) {
            return Err(StoreError::OrphanNode { id: section.id.clone(), parent_id: parent_id.to_string() });
        }
        children.entry(parent_id).or_default().push(section);
    }
    let descendants = preorder(&root.id, &children);
    let reached: HashSet<&str> = descendants.iter().map(|(d, _)| d.id.as_str()).collect();
    if let Some(stray) = sections.iter().find(|s| s.parent_id.is_some() && !reached.contains(s.id.as_str())) {
        return Err(StoreError::Unreachable { id: stray.id.clone() });
    }
    Ok(Plan { root, descendants })
}

fn preorder<'a>(root_id: &str, children: &HashMap<&str, Vec<&'a Section>>) -> Vec<(Section, f64)> {
    let mut out = Vec::new();
    let mut stack: Vec<(&'a Section, f64)> = Vec::new();
    push_children(&mut stack, children, root_id);
    while let Some((section, order_value)) = stack.pop() {
        push_children(&mut stack, children, &section.id);
        out.push((section.clone(), order_value));
    }
    out
}

/// Pushes a parent's children so that the first is popped first, each with its order.
fn push_children<'a>(stack: &mut Vec<(&'a Section, f64)>, children: &HashMap<&str, Vec<&'a Section>>, parent_id: &str) {
    let kids = children.get(parent_id).map(Vec::as_slice).unwrap_or_default();
    for (i, kid) in kids.iter().enumerate().rev() {
        stack.push((*kid, (i + 1) as f64 * ORDER_STEP));
    }
}

/// Deletes the docmem the root id names, if any; refuses an id held by a non-root node.
fn replace_root(conn: &Connection, root_id: &str) -> Result<()> {
    let Some(existing) = find_in(conn, root_id)? else {
        return Ok(());
    };
    if existing.parent_id.is_some() {
        return Err(StoreError::NotRoot { id: root_id.to_string() });
    }
    delete_subtree_in(conn, root_id)
}

/// The store id of each section: the file's id where it is free, else a new one.
fn assign_ids(conn: &Connection, plan: &Plan) -> Result<HashMap<String, String>> {
    let mut pending: HashSet<String> = plan.descendants.iter().map(|(s, _)| s.id.clone()).collect();
    pending.insert(plan.root.id.clone());
    let mut ids = HashMap::from([(plan.root.id.clone(), plan.root.id.clone())]);
    for (section, _) in &plan.descendants {
        let taken = section.id == RESERVED_ID || find_in(conn, &section.id)?.is_some();
        let id = if taken { fresh_id_excluding(conn, &pending)? } else { section.id.clone() };
        pending.insert(id.clone());
        ids.insert(section.id.clone(), id);
    }
    Ok(ids)
}

fn placed(section: &Section, id: String, parent_id: Option<String>, order_value: f64, now: &str) -> Node {
    let mut node = new_node(id, parent_id, &section.text, order_value, &section.context, now);
    node.readonly = section.readonly;
    node
}
