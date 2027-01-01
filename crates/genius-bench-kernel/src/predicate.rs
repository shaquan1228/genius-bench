use crate::{Value, support};

/* Predicate: the assertion algebra every criterion compiles to. One evaluator grades
file edits, structured replies, tool traces, and environment state.
https://arxiv.org/abs/2307.13854 (WebArena: exact_match, must_include, located state)
https://arxiv.org/abs/2406.13352 (AgentDojo: utility and security as separate predicates) */
/// An assertion over an observation. Every criterion compiles to one.
#[derive(Clone, Debug, PartialEq, Hash)]
pub enum Predicate {
    /// Holds when the path exists and is not null.
    Present {
        /// Record field names from the observation root.
        path: Vec<String>,
    },
    /// Holds when the value at the path equals `expected`. An integer never equals a float.
    Equals {
        /// Record field names from the observation root.
        path: Vec<String>,
        /// The required value.
        expected: Value,
    },
    /// Holds when the path is a list whose every item is in `allowed`.
    Within {
        /// Record field names from the observation root.
        path: Vec<String>,
        /// The permitted items.
        allowed: Vec<Value>,
    },
    /// Holds when the path is a list containing `item`.
    Contains {
        /// Record field names from the observation root.
        path: Vec<String>,
        /// The required item.
        item: Value,
    },
    /// Holds when the path is a string whose word count is within the bounds.
    Words {
        /// Record field names from the observation root.
        path: Vec<String>,
        /// The fewest words allowed.
        min_words: i64,
        /// The most words allowed.
        max_words: i64,
    },
    /// Holds when every named check holds.
    All {
        /// The named checks.
        checks: Vec<(String, Self)>,
    },
    /// Holds when at least one named check holds.
    Any {
        /// The named checks.
        checks: Vec<(String, Self)>,
    },
    /// Holds when the check does not.
    Not {
        /// The negated check.
        check: Box<Self>,
    },
}

impl Predicate {
    /// Returns the path a leaf predicate reads, or `None` for `All`, `Any`, and `Not`.
    pub fn path(&self) -> Option<&[String]> {
        match self {
            Self::Present { path }
            | Self::Equals { path, .. }
            | Self::Within { path, .. }
            | Self::Contains { path, .. }
            | Self::Words { path, .. } => Some(path),
            Self::All { .. } | Self::Any { .. } | Self::Not { .. } => None,
        }
    }

    /// Returns the number of predicate levels, counting this one.
    pub fn nesting_depth(&self) -> usize {
        let mut deepest = 0;
        let mut pending = vec![(self, 1)];
        while let Some((predicate, depth)) = pending.pop() {
            deepest = deepest.max(depth);
            match predicate {
                Self::All { checks } | Self::Any { checks } => {
                    pending.extend(checks.iter().map(|(_, check)| (check, depth + 1)));
                }
                Self::Not { check } => pending.push((check.as_ref(), depth + 1)),
                Self::Present { .. }
                | Self::Equals { .. }
                | Self::Within { .. }
                | Self::Contains { .. }
                | Self::Words { .. } => {}
            }
        }
        deepest
    }

    /// Returns whether the predicate holds for `observation`.
    pub fn holds(&self, observation: &Value) -> bool {
        match self {
            Self::Present { path } => observation
                .get(path)
                .is_some_and(|value| *value != Value::Null),
            Self::Equals { path, expected } => {
                observation.get(path).is_some_and(|value| value == expected)
            }
            Self::Within { path, allowed } => match observation.get(path) {
                Some(Value::List(items)) => items.iter().all(|value| allowed.contains(value)),
                _ => false,
            },
            Self::Contains { path, item } => match observation.get(path) {
                Some(Value::List(items)) => items.contains(item),
                _ => false,
            },
            Self::Words {
                path,
                min_words,
                max_words,
            } => match observation.get(path) {
                Some(Value::String(text)) => {
                    let word_count = support::word_count(text);
                    (*min_words..=*max_words).contains(&word_count)
                }
                _ => false,
            },
            Self::All { checks } => checks.iter().all(|(_, check)| check.holds(observation)),
            Self::Any { checks } => checks.iter().any(|(_, check)| check.holds(observation)),
            Self::Not { check } => !check.holds(observation),
        }
    }
}
