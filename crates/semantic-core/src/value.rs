/* Value: one JSON-shaped domain for inputs, expectations, and observations, so tasks
state goals over files, tool traces, database state, or structured replies alike.
https://arxiv.org/abs/2406.12045 (tau-bench grades a final database state)
https://arxiv.org/abs/2307.13854 (WebArena grades answers and located page state) */
use std::hash::{Hash, Hasher};

/// A JSON-shaped value used for responses, facts, expectations, and observations.
#[derive(Clone, Debug)]
pub enum Value {
    /// No value.
    Null,
    /// A boolean.
    Bool(bool),
    /// A signed 64-bit integer, never equal to a float.
    Int(i64),
    /// A 64-bit float.
    Float(f64),
    /// A string.
    String(String),
    /// An ordered list.
    List(Vec<Value>),
    /// Named fields. When a name repeats, the first field wins.
    Record(Vec<(String, Value)>),
}

impl Value {
    /// Creates a list of strings.
    pub fn strings(values: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self::List(
            values
                .into_iter()
                .map(|item| Self::String(item.into()))
                .collect(),
        )
    }

    /// Follows record field names from this value, returning `None` when one is missing.
    pub fn get<Segment>(&self, path: &[Segment]) -> Option<&Self>
    where
        Segment: AsRef<str>,
    {
        let mut current = self;
        for segment in path {
            let Self::Record(fields) = current else {
                return None;
            };
            let field_name: &str = segment.as_ref();
            let (_, child) = fields.iter().find(|(key, _)| key == field_name)?;
            current = child;
        }
        Some(current)
    }

    /// Returns how many lists and records nest inside one another, counting this value.
    pub fn nesting_depth(&self) -> usize {
        let mut deepest = 0;
        let mut pending = vec![(self, 0)];
        while let Some((value, depth)) = pending.pop() {
            match value {
                Self::List(items) => {
                    deepest = deepest.max(depth + 1);
                    pending.extend(items.iter().map(|item| (item, depth + 1)));
                }
                Self::Record(fields) => {
                    deepest = deepest.max(depth + 1);
                    pending.extend(fields.iter().map(|(_, item)| (item, depth + 1)));
                }
                _ => {}
            }
        }
        deepest
    }

    /// Returns whether two values are equal, comparing records by field name.
    pub fn equal(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Bool(left), Self::Bool(right)) => left == right,
            (Self::Int(left), Self::Int(right)) => left == right,
            (Self::Float(left), Self::Float(right)) => left == right,
            (Self::String(left), Self::String(right)) => left == right,
            (Self::List(left), Self::List(right)) => left == right,
            (Self::Record(left), Self::Record(right)) => {
                fn first(fields: &[(String, Value)]) -> std::collections::BTreeMap<&str, &Value> {
                    let mut unique = std::collections::BTreeMap::new();
                    for (name, value) in fields {
                        unique.entry(name.as_str()).or_insert(value);
                    }
                    unique
                }
                first(left) == first(right)
            }
            _ => false,
        }
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        self.equal(other)
    }
}

impl PartialEq<&str> for Value {
    fn eq(&self, other: &&str) -> bool {
        matches!(self, Self::String(text) if text == *other)
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::String(text.to_owned())
    }
}

impl Hash for Value {
    fn hash<H: Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            Self::Null => {}
            Self::Bool(value) => value.hash(state),
            Self::Int(value) => value.hash(state),
            Self::Float(value) => (if *value == 0.0 { 0.0 } else { *value })
                .to_bits()
                .hash(state),
            Self::String(value) => value.hash(state),
            Self::List(items) => items.hash(state),
            Self::Record(fields) => {
                let mut unique = std::collections::BTreeMap::new();
                for (name, value) in fields {
                    unique.entry(name.as_str()).or_insert(value);
                }
                unique.hash(state);
            }
        }
    }
}
