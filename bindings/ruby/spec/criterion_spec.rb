# frozen_string_literal: true

RSpec.describe GeniusBench::Criterion do
  it_behaves_like "a value object", proc { GeniusBench::Criterion::Answer.new(rubric: build_rubric) }
  it_behaves_like "a sum type", %w[Code Answer State]

  describe "::Code" do
    subject(:criterion) { described_class::Code.new(verifier: build_verifier) }

    it { is_expected.to be_a(described_class).and not_respond_to(:rubric, :predicate) }

    it "matches its verifier" do
      criterion => {verifier:}
      expect(verifier).to eq(build_verifier)
    end

    describe "#condition" do
      subject { criterion.condition }

      it { is_expected.to eq(GeniusBench::Predicate::Equals.new(path: ["verification"], expected: "passed")) }
    end
  end

  describe "::Answer" do
    subject(:criterion) { described_class::Answer.new(rubric: rubric) }

    let(:rubric) { build_rubric(text_rule: build_text_rule) }

    it { is_expected.to be_a(described_class).and not_respond_to(:verifier, :predicate) }

    it "matches its rubric" do
      criterion => {rubric:}
      expect(rubric).to eq(build_rubric(text_rule: build_text_rule))
    end

    describe "#condition" do
      subject(:condition) { criterion.condition }

      it { is_expected.to be_a(GeniusBench::Predicate::All) }

      it "checks the response, each field, and the text rule" do
        expect(condition.checks.map(&:first)).to eq(%w[response answer text])
      end

      it "binds the text rule to the field path" do
        expect(condition.checks[2][1].path).to eq(%w[response reason])
      end

      it "binds the text rule bounds" do
        expect(condition.checks[2][1]).to have_attributes(min_words: 1, max_words: 5)
      end
    end
  end

  describe "::State" do
    subject(:criterion) { build_state(present(["response"])) }

    it { is_expected.to be_a(described_class).and not_respond_to(:rubric, :verifier) }

    it "matches its predicate" do
      criterion => {predicate:}
      expect(predicate).to eq(present(["response"]))
    end

    describe "#condition" do
      subject { criterion.condition }

      it { is_expected.to eq(present(["response"])) }
    end
  end
end
