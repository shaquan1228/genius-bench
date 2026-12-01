# frozen_string_literal: true

RSpec.describe GeniusBench::LocalTask do
  let(:task) do
    described_class.new(
      id: "local", fixture: [], instruction: GeniusBench::Instruction.new(prompt: "answer"),
      allowed_files: [], reference: GeniusBench::Reference.new(edits: [], completion: {"answer" => 42}), &check
    )
  end
  let(:check) { ->(outcome) { outcome.response.delete("answer") == 42 && outcome.facts.empty? } }

  describe "#grade" do
    let(:outcome) { build_outcome(response: {"answer" => 42}, changed_files: ["extra"]) }

    it "checks native values and grades the original file scope" do
      expect(task.grade(outcome: outcome)).to eq([["correctness", true], ["scope", false]])
    end

    it "takes a fresh snapshot on each call" do
      task.grade(outcome: outcome)
      expect(task.grade(outcome: outcome).first).to eq(["correctness", true])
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
