# frozen_string_literal: true

require "json"

RSpec.describe "conformance cases" do
  def files(pairs)
    pairs.map { |path, contents| GeniusBench::SourceFile.new(path: path, contents: contents) }
  end

  def predicate(node)
    name, fields = node.first
    fields = fields.transform_keys(&:to_sym)
    fields[:checks] = fields[:checks].map { |key, check| [key, predicate(check)] } if fields.key?(:checks)
    fields[:check] = predicate(fields[:check]) if fields.key?(:check)
    GeniusBench::Predicate.const_get(name).new(**fields)
  end

  def criterion(node)
    name, fields = node.first
    case name
    when "State" then GeniusBench::Criterion::State.new(predicate: predicate(fields["predicate"]))
    when "Answer" then GeniusBench::Criterion::Answer.new(rubric: rubric(**fields["rubric"].transform_keys(&:to_sym)))
    when "Code" then GeniusBench::Criterion::Code.new(verifier: verifier(**fields["verifier"].transform_keys(&:to_sym)))
    end
  end

  def rubric(expected:, text_rule:)
    rule = text_rule && GeniusBench::TextRule.new(**text_rule.transform_keys(&:to_sym))
    GeniusBench::Rubric.new(expected: expected, text_rule: rule)
  end

  def verifier(files:, tools:, **fields)
    GeniusBench::Verifier.new(files: files(files), tools: files(tools), **fields)
  end

  def verification(node)
    return GeniusBench::Verification::HarnessError.new(detail: node["HarnessError"]) if node.is_a?(Hash)

    GeniusBench::Verification.const_get(node).new
  end

  def build_task(declaration)
    reference = declaration["reference"]
    GeniusBench::Task.new(
      id: declaration["id"],
      fixture: files(declaration["fixture"]),
      instruction: GeniusBench::Instruction.new(prompt: "observe"),
      criterion: criterion(declaration["criterion"]),
      allowed_files: declaration["allowed_files"],
      reference: GeniusBench::Reference.new(edits: files(reference["edits"]), completion: reference["completion"])
    )
  end

  def result(example_case)
    task = build_task(example_case["task"])
    outcome = example_case["outcome"].transform_keys(&:to_sym)
    outcome[:verification] = verification(outcome[:verification])
    {"scores" => task.grade(outcome: GeniusBench::Outcome.new(**outcome))}
  rescue GeniusBench::ValidationError => error
    {"issues" => error.issues.map { |issue| [issue.field, issue.message] }}
  rescue GeniusBench::GradingError => error
    {"harness_error" => error.detail}
  end

  directory = ENV.fetch("CONFORMANCE_CASES") { File.expand_path("../../../conformance", __dir__) }
  %w[basic.json full.json].each do |name|
    describe name do
      JSON.parse(File.read(File.join(directory, name), encoding: "UTF-8")).each do |example_case|
        it example_case["name"] do
          expect(result(example_case)).to eq(example_case["expect"])
        end
      end
    end
  end
end
