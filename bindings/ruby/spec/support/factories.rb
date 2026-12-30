# frozen_string_literal: true

module Factories
  def kernel(ruby)
    GeniusBench::Value.from_ruby(value: ruby)
  end

  def nest(value, depth)
    depth.times.reduce(value) { |inner, _| block_given? ? yield(inner) : kernel([inner]) }
  end

  def present(path = [])
    GeniusBench::Predicate::Present.new(path: path)
  end

  def build_file(path: "a.txt", contents: "data")
    GeniusBench::SourceFile.new(path: path, contents: contents)
  end

  def build_verifier(**fields)
    defaults = {
      inputs: ["a.txt"],
      files: [build_file(path: "private", contents: "secret")],
      tools: [build_file(path: "tool", contents: "public")],
      command: ["check"],
      stdin: "secret",
      timeout_seconds: 1
    }
    GeniusBench::Verifier.new(**defaults, **fields)
  end

  def build_text_rule(field: "reason", min_words: 1, max_words: 5)
    GeniusBench::TextRule.new(field: field, min_words: min_words, max_words: max_words)
  end

  def build_rubric(expected: [["answer", 42]], text_rule: nil)
    GeniusBench::Rubric.new(expected: expected, text_rule: text_rule)
  end

  def build_state(predicate = GeniusBench::Predicate::Equals.new(path: %w[response answer], expected: 42))
    GeniusBench::Criterion::State.new(predicate: predicate)
  end

  def build_reference(edits: [], completion: {"answer" => 42})
    GeniusBench::Reference.new(edits: edits, completion: completion)
  end

  def build_task(**fields)
    defaults = {
      id: "state",
      fixture: [],
      instruction: GeniusBench::Instruction.new(prompt: "observe"),
      criterion: build_state,
      allowed_files: [],
      reference: build_reference
    }
    GeniusBench::Task.new(**defaults, **fields)
  end

  def build_outcome(changed_files: [], verification: GeniusBench::Verification::Unchecked.new, response: nil, facts: [])
    GeniusBench::Outcome.new(changed_files: changed_files, verification: verification, response: response, facts: facts)
  end

  def invalid_task_error(**fields)
    build_task(id: "bad id", **fields)
    raise "Expected an invalid task declaration"
  rescue GeniusBench::ValidationError => error
    error
  end

  def scalars_of(fields)
    fields.map { |name, item| [name, item.value] }
  end
end
