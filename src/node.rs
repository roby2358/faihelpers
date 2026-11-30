//! The node and its single-node rules: ids, hash, token estimate, metadata line, order.

use rand::Rng;
use serde::Serialize;
use sha2::{Digest, Sha512};

pub const NODE_ID_LENGTH: usize = 8;
pub const NODE_ID_ALPHABET: &str = "23456789abcdefghijkmnpqrstuvwxyz";
pub const CHARS_PER_TOKEN: usize = 4;
pub const ORDER_STEP: f64 = 1.0;
pub const ORDER_WEIGHT: f64 = 0.2;

/// The context type of a node that stands in for the subtree beneath it.
pub const SUMMARY_CONTEXT_TYPE: &str = "summary";

/// The id no node may carry: the command layer's reference to the last placed node.
pub const RESERVED_ID: &str = "last";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Context {
    pub context_type: String,
    pub context_name: String,
    pub context_value: String,
}

impl Context {
    pub fn new(context_type: &str, context_name: &str, context_value: &str) -> Context {
        Context {
            context_type: context_type.to_string(),
            context_name: context_name.to_string(),
            context_value: context_value.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Node {
    pub id: String,
    pub parent_id: Option<String>,
    pub text: String,
    pub order_value: f64,
    pub token_count: i64,
    pub created_at: String,
    pub updated_at: String,
    pub context_type: String,
    pub context_name: String,
    pub context_value: String,
    pub readonly: bool,
    pub hash: String,
}

impl Node {
    pub fn context(&self) -> Context {
        Context::new(&self.context_type, &self.context_name, &self.context_value)
    }

    pub fn is_summary(&self) -> bool {
        self.context_type == SUMMARY_CONTEXT_TYPE
    }

    /// The hash of this node's hashed fields as they stand now.
    pub fn compute_hash(&self) -> String {
        node_hash(self.parent_id.as_deref(), &self.context(), &self.text, self.order_value)
    }
}

/// NODE_ID_LENGTH characters drawn at random from NODE_ID_ALPHABET.
pub fn generate_node_id() -> String {
    let alphabet = NODE_ID_ALPHABET.as_bytes();
    let mut rng = rand::rng();
    (0..NODE_ID_LENGTH)
        .map(|_| alphabet[rng.random_range(0..alphabet.len())] as char)
        .collect()
}

/// ceil(characters / CHARS_PER_TOKEN), counting Unicode characters.
pub fn estimate_tokens(text: &str) -> i64 {
    text.chars().count().div_ceil(CHARS_PER_TOKEN) as i64
}

/// Base64 SHA-512 of parent_id|context_type|context_name|context_value|text|order_value.
pub fn node_hash(parent_id: Option<&str>, context: &Context, text: &str, order_value: f64) -> String {
    let data = format!(
        "{}|{}|{}|{}|{}|{}",
        parent_id.unwrap_or(""),
        context.context_type,
        context.context_name,
        context.context_value,
        text,
        order_value
    );
    base64(&Sha512::digest(data.as_bytes()))
}

/// id, context string and updated_at, separated by single spaces.
pub fn metadata_line(node: &Node) -> String {
    format!(
        "{} {}:{}:{} {}",
        node.id, node.context_type, node.context_name, node.context_value, node.updated_at
    )
}

/// The order a fraction ORDER_WEIGHT into the gap from its lower bound.
pub fn interpolate(lower: f64, upper: f64) -> f64 {
    lower + (upper - lower) * ORDER_WEIGHT
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        let sextets = [n >> 18, n >> 12, n >> 6, n];
        for (i, s) in sextets.iter().enumerate() {
            let pad = i > chunk.len();
            out.push(if pad { '=' } else { TABLE[(s & 63) as usize] as char });
        }
    }
    out
}
