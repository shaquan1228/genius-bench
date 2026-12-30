# frozen_string_literal: true

RSpec.describe GeniusBench::ValidationError do
  subject(:error) do
    invalid_task_error(
      fixture: [build_file(path: "../bad")],
      criterion: GeniusBench::Criterion::Code.new(verifier: build_verifier(inputs: [], files: [], tools: [], command: [], timeout_seconds: 0))
    )
  end

  it { is_expected.to be_a(ArgumentError) }

  describe "#case_id" do
    subject { error.case_id }

    it { is_expected.to eq("bad id") }
  end

  describe "#issues" do
    subject(:issues) { error.issues }

    it { is_expected.to be_frozen }
    it { is_expected.to all(be_a(GeniusBench::Issue)) }

    it "retains every applicable issue in order" do
      expect(issues.map(&:field)).to eq(%w[id fixture verifier.inputs verifier.command verifier.timeout_seconds])
    end
  end

  describe "#message" do
    subject { error.message }

    it { is_expected.to match(/case "bad id": id: Invalid case identity; fixture:/) }
  end
end
