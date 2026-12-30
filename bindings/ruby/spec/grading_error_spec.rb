# frozen_string_literal: true

RSpec.describe GeniusBench::GradingError do
  subject(:error) do
    build_task.grade(outcome: build_outcome(verification: GeniusBench::Verification::HarnessError.new(detail: "worker missing")))
  rescue described_class => error
    error
  end

  it { is_expected.to be_a(RuntimeError) }
  it { is_expected.to have_attributes(failure: "verification_harness_error", detail: "worker missing") }

  describe "#message" do
    subject { error.message }

    it { is_expected.to eq("Verification harness error: worker missing") }
  end
end
