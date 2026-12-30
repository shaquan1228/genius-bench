# frozen_string_literal: true

RSpec.describe GeniusBench::Reference do
  it_behaves_like "a value object", proc { build_reference(edits: [build_file]) }

  describe ".new" do
    subject(:reference) { described_class.new(edits: [build_file], completion: completion) }

    let(:completion) { "done" }

    it "exposes the edits" do
      expect(reference.edits.map(&:path)).to eq(["a.txt"])
    end

    it "exposes the completion" do
      expect(reference.completion.value).to eq("done")
    end

    context "with nil as the completion" do
      let(:completion) { nil }

      it "keeps an explicit null" do
        expect(reference.completion).to be_a(GeniusBench::Value::Null)
      end
    end
  end
end
