# frozen_string_literal: true

RSpec.describe GeniusBench::Case do
  build = proc do
    build_task(fixture: [build_file], criterion: GeniusBench::Criterion::Code.new(verifier: build_verifier)).project
  end

  it_behaves_like "a value object", build
  it_behaves_like "a class without a public constructor"

  subject(:projected) { instance_exec(&build) }

  it { is_expected.to have_attributes(case_id: "state", prompt: "observe") }

  it "omits the reference" do
    expect(projected).not_to respond_to(:reference)
  end

  it "omits the private checks" do
    expect(projected).not_to respond_to(:checks)
  end

  it "omits any consumer label" do
    expect(projected).not_to respond_to(:skill)
  end

  describe "#files" do
    subject { projected.files.map(&:path) }

    it { is_expected.to eq(%w[a.txt tool]) }
  end
end
