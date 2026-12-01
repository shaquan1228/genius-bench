# frozen_string_literal: true

require "genius_bench"

task = GeniusBench::LocalTask.new(
  id: "response-only",
  fixture: [],
  instruction: GeniusBench::Instruction.new(prompt: "Reply ready without editing files."),
  allowed_files: [],
  reference: GeniusBench::Reference.new(edits: [], completion: "ready")
) { |outcome| outcome.response == "ready" }
outcome = GeniusBench::Outcome.new(
  changed_files: ["extra.txt"],
  verification: GeniusBench::Verification::Unchecked.new,
  response: "ready",
  facts: []
)
task.grade(outcome: outcome).each do |name, passed|
  puts "#{name} #{passed}"
end
