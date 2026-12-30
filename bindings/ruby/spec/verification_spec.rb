# frozen_string_literal: true

RSpec.describe GeniusBench::Verification do
  it_behaves_like "a value object", proc { GeniusBench::Verification::HarnessError.new(detail: "lost") }
  it_behaves_like "a sum type", %w[Unchecked Passed Failed InvalidSubmission TimedOut HarnessError]

  {
    "Unchecked" => "unchecked", "Passed" => "passed", "Failed" => "failed",
    "InvalidSubmission" => "invalid_submission", "TimedOut" => "timed_out"
  }.each do |name, status|
    describe "::#{name}" do
      subject(:verification) { described_class.const_get(name).new }

      it { is_expected.to be_a(described_class) }
      it { is_expected.to have_attributes(status: status) }
      it { is_expected.to be_frozen }
      it { is_expected.not_to respond_to(:detail) }

      it "rejects a detail", contract: true do
        expect { described_class.const_get(name).new(detail: "x") }.to raise_error(ArgumentError)
      end
    end
  end

  describe "::HarnessError" do
    subject(:verification) { described_class::HarnessError.new(detail: "worker missing") }

    it { is_expected.to be_a(described_class) }
    it { is_expected.to have_attributes(status: "harness_error", detail: "worker missing") }

    it "matches its detail" do
      verification => {detail:}
      expect(detail).to eq("worker missing")
    end

    context "with a non-string detail", contract: true do
      it "raises TypeError" do
        expect { described_class::HarnessError.new(detail: 1) }.to raise_error(TypeError)
      end
    end

    context "with a positional detail", contract: true do
      it "raises ArgumentError" do
        expect { described_class::HarnessError.new("lost") }.to raise_error(ArgumentError)
      end
    end
  end

  describe "#status" do
    subject { described_class::Passed.new.status }

    it { is_expected.to be_frozen }
  end

  describe "#==" do
    subject { described_class::Passed.new }

    it { is_expected.not_to eq(described_class::Failed.new) }
  end
end
