# frozen_string_literal: true

RSpec.describe GeniusBench::Task, "with a callable criterion" do
  let(:declaration) do
    {
      id: "local", fixture: [], instruction: GeniusBench::Instruction.new(prompt: "answer"),
      allowed_files: [], reference: GeniusBench::Reference.new(edits: [], completion: {"answer" => 42}),
      criterion: check
    }
  end
  let(:task) { described_class.new(**declaration) }
  let(:check) { ->(outcome) { outcome.response.delete("answer") == 42 && outcome.facts.empty? } }

  it "exposes the criterion that grades the task" do
    expect(task.criterion).to equal(check)
  end

  it "exposes the public case" do
    expect(task.project.case_id).to eq("local")
  end

  it "keeps a task rebuilt from the same check distinct" do
    expect(described_class.new(**declaration)).not_to eq(task)
  end

  context "with an object that responds to #call" do
    let(:check) { Class.new { def call(outcome) = outcome.response["answer"] == 42 }.new }

    it "grades with it" do
      expect(task.grade_reference(verification: GeniusBench::Verification::Unchecked.new).first).to eq(["correctness", true])
    end
  end

  context "without #call", :contract do
    it "rejects the criterion" do
      expect { described_class.new(**declaration.merge(criterion: 42)) }.to raise_error(TypeError, /#call/)
    end
  end

  it "keeps tasks with process-local criteria distinct as hash keys" do
    other = described_class.new(**declaration.merge(criterion: ->(_) { false }))
    expect({task => :first, other => :second}.fetch(task)).to eq(:first)
  end

  describe "#grade" do
    let(:outcome) { build_outcome(response: {"answer" => 42}, changed_files: ["extra"]) }

    it "checks native values and grades the original file scope" do
      expect(task.grade(outcome: outcome)).to eq([["correctness", true], ["scope", false]])
    end

    it "takes a fresh snapshot on each call" do
      task.grade(outcome: outcome)
      expect(task.grade(outcome: outcome).first).to eq(["correctness", true])
    end

    context "with Symbol record keys" do
      let(:outcome) { build_outcome(response: {answer: 42}) }

      it "passes String keys to the check" do
        expect(task.grade(outcome: outcome).first).to eq(["correctness", true])
      end
    end

    context "when the check clears the facts" do
      let(:check) { ->(outcome) { outcome.facts.clear.empty? } }
      let(:outcome) { build_outcome(facts: [["built", true]]) }

      it "leaves the caller's facts intact" do
        task.grade(outcome: outcome)
        expect(outcome.facts.size).to eq(1)
      end
    end
  end

  describe "#grade_reference" do
    subject(:grade) { task.grade_reference(verification: verification) }

    let(:verification) { GeniusBench::Verification::Unchecked.new }

    it { is_expected.to eq([["correctness", true], ["scope", true]]) }

    context "when the check raises" do
      let(:check) { ->(_) { raise "callback failed" } }

      it "propagates the exception" do
        expect { grade }.to raise_error(RuntimeError, "callback failed")
      end

      context "with a failed verifier harness" do
        let(:verification) { GeniusBench::Verification::HarnessError.new(detail: "worker") }

        it "reports the harness failure before running the check" do
          expect { grade }.to raise_error(GeniusBench::GradingError, /worker/)
        end
      end
    end

    context "when the check returns a string", :contract do
      let(:check) { ->(_) { "ready" } }

      it "requires a boolean" do
        expect { grade }.to raise_error(TypeError, /true or false/)
      end
    end
  end
end
