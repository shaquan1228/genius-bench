# frozen_string_literal: true

require "genius_bench"

task = GeniusBench::Task.new(
  id: "response-only",
  fixture: [],
  instruction: GeniusBench::Instruction.new(prompt: "Reply ready without editing files."),
  criterion: ->(outcome) { outcome.response == "ready" },
  allowed_files: [],
  reference: GeniusBench::Reference.new(edits: [], completion: "ready")
)
outcome = GeniusBench::Outcome.new(
  changed_files: ["extra.txt"],
  verification: GeniusBench::Verification::Unchecked.new,
  response: "ready",
  facts: []
)
task.grade(outcome: outcome).each do |name, passed|
  puts "#{name} #{passed}"
end
