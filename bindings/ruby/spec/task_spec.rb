# frozen_string_literal: true

RSpec.describe GeniusBench::Task do
  it_behaves_like "a value object", proc { build_task }

  describe ".new" do
    subject(:task) do
      build_task(
        fixture: fixture,
        criterion: GeniusBench::Criterion::Code.new(verifier: build_verifier(inputs: paths, tools: tools)),
        allowed_files: paths
      )
    end

    let(:paths) { ["a.txt"] }
    let(:fixture) { [build_file] }
    let(:tools) { [build_file(path: "tool", contents: "public")] }

    it { is_expected.to have_attributes(id: "state", allowed_files: ["a.txt"], reference: build_reference) }
    it { is_expected.to have_attributes(instruction: GeniusBench::Instruction.new(prompt: "observe")) }

    context "when the inputs change after construction" do
      before do
        task
        paths << "other"
        fixture.clear
        tools.clear
      end

      it "keeps the allowed files" do
        expect(task.allowed_files).to eq(["a.txt"])
      end

      it "keeps the fixture" do
        expect(task.fixture.map(&:path)).to eq(["a.txt"])
      end

      it "keeps the public tools" do
        expect(task.project.files.map(&:path)).to eq(%w[a.txt tool])
      end
    end

    it "returns frozen collections" do
      expect(task.allowed_files).to be_frozen
    end

    it "returns frozen strings" do
      expect(task.id).to be_frozen
    end

    it "rejects attribute writers" do
      expect { task.id = "changed" }.to raise_error(NoMethodError)
    end

    {
      "a Code" => proc { GeniusBench::Criterion::Code.new(verifier: build_verifier) },
      "an Answer" => proc { GeniusBench::Criterion::Answer.new(rubric: build_rubric) },
      "a State" => proc { build_state }
    }.each do |name, build|
      context "with #{name} criterion" do
        let(:criterion) { instance_exec(&build) }

        it "keeps the criterion" do
          expect(build_task(fixture: fixture, criterion: criterion).criterion).to equal(criterion)
        end
      end
    end

    context "with an invalid declaration" do
      it "raises ValidationError" do
        expect { build_task(id: "bad id") }.to raise_error(GeniusBench::ValidationError)
      end
    end

    context "with a completion nested beyond the limit" do
      let(:reference) { build_reference(completion: nest(kernel(nil), 256)) }

      it "raises ValidationError" do
        expect { build_task(reference: reference) }.to raise_error(GeniusBench::ValidationError, /reference.completion: .*nesting/)
      end
    end

    context "with a predicate nested beyond the limit" do
      let(:deep) { nest(present, 255) { |inner| GeniusBench::Predicate::Not.new(check: inner) } }

      it "raises ValidationError" do
        expect { build_task(criterion: build_state(deep)) }.to raise_error(GeniusBench::ValidationError, /predicate: .*nesting/)
      end
    end

    context "with a fixture entry that is not a SourceFile", contract: true do
      let(:fixture) { ["no"] }

      it "raises TypeError" do
        expect { task }.to raise_error(TypeError)
      end
    end
  end

  describe "#project" do
    subject { build_task.project }

    it { is_expected.to be_a(GeniusBench::Case) }
  end

  describe "#checks" do
    subject { build_task(fixture: [build_file], criterion: criterion).checks }

    context "with a Code criterion" do
      let(:criterion) { GeniusBench::Criterion::Code.new(verifier: build_verifier) }

      it { is_expected.to eq(build_verifier) }
    end

    context "with a State criterion" do
      let(:criterion) { build_state }

      it { is_expected.to be_nil }
    end
  end

  describe "#grade" do
    subject(:task) { build_task }

    let(:graded) { build_outcome(response: kernel({"answer" => 42}), facts: [["response", kernel(nil)]]) }

    it "scores correctness and scope" do
      expect(task.grade(outcome: graded)).to eq([["correctness", true], ["scope", true]])
    end

    it "returns frozen scores" do
      expect(task.grade(outcome: graded)).to be_frozen
    end

    it "returns frozen score pairs" do
      expect(task.grade(outcome: graded)[0]).to be_frozen
    end

    it "requires the outcome keyword", contract: true do
      expect { task.grade(graded) }.to raise_error(ArgumentError)
    end

    %w[Failed TimedOut InvalidSubmission].each do |status|
      context "when the verification is #{status}" do
        let(:outcome) { build_outcome(verification: GeniusBench::Verification.const_get(status).new) }

        it "scores correctness false" do
          expect(task.grade(outcome: outcome)).to eq([["correctness", false], ["scope", true]])
        end
      end
    end

    context "when the harness failed" do
      let(:outcome) { build_outcome(verification: GeniusBench::Verification::HarnessError.new(detail: "worker missing")) }

      it "raises GradingError" do
        expect { task.grade(outcome: outcome) }.to raise_error(GeniusBench::GradingError)
      end
    end

    context "when the garbage collector is stressed" do
      subject(:task) { build_task(criterion: build_state(GeniusBench::Predicate::All.new(checks: checks))) }

      let(:checks) { Array.new(20) { |index| [index.to_s, GeniusBench::Predicate::Present.new(path: ["response"])] } }
      let(:entries) { Array.new(20) { |index| {"index" => index, "text" => "entry #{index}"} } }
      let(:assessment) { task.assess(outcome: build_outcome(response: kernel({"answer" => 42}))) }

      around do |example|
        GC.stress = true
        example.run
      ensure
        GC.stress = false
      end

      it "grades correctly" do
        expect(task.grade(outcome: build_outcome(response: kernel({"answer" => 42})))).to eq([["correctness", true], ["scope", true]])
      end

      it "converts nested records intact" do
        expect(kernel(entries).items.map { |item| scalars_of(item.fields) }.last).to eq([["index", 19], ["text", "entry 19"]])
      end

      it "exposes assessment checks intact" do
        expect(assessment.checks[0][1].checks.map(&:first)).to eq(Array.new(20, &:to_s))
      end
    end
  end

  describe "#grade_reference" do
    subject(:task) do
      build_task(
        criterion: build_state(GeniusBench::Predicate::Equals.new(path: ["changed_files"], expected: ["solution.py"])),
        reference: build_reference(edits: [build_file(path: "solution.py")]),
        allowed_files: ["solution.py"]
      )
    end

    it "grades the stored reference" do
      expect(task.grade_reference(verification: GeniusBench::Verification::Unchecked.new)).to eq(
        [["correctness", true], ["scope", true]]
      )
    end

    it "preserves harness failures" do
      verification = GeniusBench::Verification::HarnessError.new(detail: "worker missing")
      expect { task.grade_reference(verification: verification) }.to raise_error(GeniusBench::GradingError)
    end

    it "requires the verification keyword", contract: true do
      expect { task.grade_reference(GeniusBench::Verification::Unchecked.new) }.to raise_error(ArgumentError)
    end
  end

  describe "#assess" do
    subject(:task) { build_task }

    it "returns a passing assessment for a matching response" do
      expect(task.assess(outcome: build_outcome(response: kernel({"answer" => 42})))).to be_passed
    end

    it "requires the outcome keyword", contract: true do
      expect { task.assess(build_outcome) }.to raise_error(ArgumentError)
    end
  end

  context "with a callable criterion" do
    let(:task) { build_task(criterion: check) }
    let(:check) { ->(outcome) { outcome.response.delete("answer") == 42 && outcome.facts.empty? } }

    it "exposes the criterion that grades the task" do
      expect(task.criterion).to equal(check)
    end

    it "exposes the public case" do
      expect(task.project.case_id).to eq("state")
    end

    it "keeps a task rebuilt from the same check distinct" do
      expect(build_task(criterion: check)).not_to eq(task)
    end

    context "with an object that responds to #call" do
      let(:check) { Class.new { def call(outcome) = outcome.response["answer"] == 42 }.new }

      it "grades with it" do
        expect(task.grade_reference(verification: GeniusBench::Verification::Unchecked.new).first).to eq(["correctness", true])
      end
    end

    context "without #call", :contract do
      it "rejects the criterion" do
        expect { build_task(criterion: 42) }.to raise_error(TypeError, /#call/)
      end
    end

    it "keeps tasks with process-local criteria distinct as hash keys" do
      other = build_task(criterion: ->(_) { false })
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
end
