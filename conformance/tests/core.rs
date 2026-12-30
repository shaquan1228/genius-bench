use genius_bench_kernel::{
    Criterion, File, GradingFailure, Instruction, Outcome, Predicate, Reference, Rubric, Task,
    TextRule, Value, Verification, Verifier,
};
use serde_json::{Value as Json, json};

fn cases(name: &str) -> Vec<Json> {
    let path = format!("{}/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn list<T>(json: &Json, convert: impl Fn(&Json) -> T) -> Vec<T> {
    json.as_array().unwrap().iter().map(convert).collect()
}

fn named<T>(json: &Json, convert: impl Fn(&Json) -> T) -> Vec<(String, T)> {
    list(json, |pair| (text(&pair[0]), convert(&pair[1])))
}

fn text(json: &Json) -> String {
    json.as_str().unwrap().into()
}

fn integer(json: &Json) -> i64 {
    json.as_i64().unwrap()
}

fn variant(json: &Json) -> (&str, &Json) {
    let (name, fields) = json.as_object().unwrap().iter().next().unwrap();
    (name, fields)
}

fn value(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(flag) => Value::Bool(*flag),
        Json::Number(number) => number
            .as_i64()
            .map_or_else(|| Value::Float(number.as_f64().unwrap()), Value::Int),
        Json::String(text) => Value::String(text.clone()),
        Json::Array(items) => Value::List(items.iter().map(value).collect()),
        Json::Object(fields) => Value::Record(
            fields
                .iter()
                .map(|(name, item)| (name.clone(), value(item)))
                .collect(),
        ),
    }
}

fn predicate(json: &Json) -> Predicate {
    let (name, fields) = variant(json);
    let path = || list(&fields["path"], text);
    match name {
        "Present" => Predicate::Present { path: path() },
        "Equals" => Predicate::Equals {
            path: path(),
            expected: value(&fields["expected"]),
        },
        "Within" => Predicate::Within {
            path: path(),
            allowed: list(&fields["allowed"], value),
        },
        "Contains" => Predicate::Contains {
            path: path(),
            item: value(&fields["item"]),
        },
        "Words" => Predicate::Words {
            path: path(),
            min_words: integer(&fields["min_words"]),
            max_words: integer(&fields["max_words"]),
        },
        "All" => Predicate::All {
            checks: named(&fields["checks"], predicate),
        },
        "Any" => Predicate::Any {
            checks: named(&fields["checks"], predicate),
        },
        "Not" => Predicate::Not {
            check: Box::new(predicate(&fields["check"])),
        },
        _ => panic!("unknown predicate {name}"),
    }
}

fn files(json: &Json) -> Vec<File> {
    named(json, text)
        .into_iter()
        .map(|(path, contents)| File { path, contents })
        .collect()
}

fn criterion(json: &Json) -> Criterion {
    let (name, fields) = variant(json);
    match name {
        "State" => Criterion::State {
            predicate: predicate(&fields["predicate"]),
        },
        "Answer" => {
            let rubric = &fields["rubric"];
            let rule = &rubric["text_rule"];
            Criterion::Answer {
                rubric: Rubric {
                    expected: named(&rubric["expected"], value),
                    text_rule: rule.is_object().then(|| TextRule {
                        field: text(&rule["field"]),
                        min_words: integer(&rule["min_words"]),
                        max_words: integer(&rule["max_words"]),
                    }),
                },
            }
        }
        "Code" => {
            let verifier = &fields["verifier"];
            Criterion::Code {
                verifier: Verifier {
                    inputs: list(&verifier["inputs"], text),
                    files: files(&verifier["files"]),
                    tools: files(&verifier["tools"]),
                    command: list(&verifier["command"], text),
                    stdin: text(&verifier["stdin"]),
                    timeout_seconds: integer(&verifier["timeout_seconds"]),
                },
            }
        }
        _ => panic!("unknown criterion {name}"),
    }
}

fn verification(json: &Json) -> Verification {
    match json.as_str() {
        Some("Unchecked") => Verification::Unchecked,
        Some("Passed") => Verification::Passed,
        Some("Failed") => Verification::Failed,
        Some("InvalidSubmission") => Verification::InvalidSubmission,
        Some("TimedOut") => Verification::TimedOut,
        Some(name) => panic!("unknown verification {name}"),
        None => Verification::HarnessError {
            detail: text(&json["HarnessError"]),
        },
    }
}

fn result(case: &Json) -> Json {
    let task = &case["task"];
    let task = Task::new(
        text(&task["id"]),
        files(&task["fixture"]),
        Instruction {
            prompt: "observe".into(),
        },
        criterion(&task["criterion"]),
        list(&task["allowed_files"], text),
        Reference {
            edits: files(&task["reference"]["edits"]),
            completion: value(&task["reference"]["completion"]),
        },
    );
    let task = match task {
        Ok(task) => task,
        Err(failure) => {
            let issues: Vec<_> = failure
                .issues
                .iter()
                .map(|issue| json!([issue.field, issue.message]))
                .collect();
            return json!({ "issues": issues });
        }
    };
    let outcome = &case["outcome"];
    let outcome = Outcome {
        changed_files: list(&outcome["changed_files"], text),
        verification: verification(&outcome["verification"]),
        response: value(&outcome["response"]),
        facts: named(&outcome["facts"], value),
    };
    match task.grade(&outcome) {
        Ok(scores) => json!({ "scores": scores }),
        Err(GradingFailure::VerificationHarnessError { detail }) => {
            json!({ "harness_error": detail })
        }
    }
}

#[test]
fn core_matches_every_conformance_case() {
    for file in ["basic.json", "full.json"] {
        for case in cases(file) {
            assert_eq!(result(&case), case["expect"], "{file}: {}", case["name"]);
        }
    }
}
