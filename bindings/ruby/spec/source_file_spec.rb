# frozen_string_literal: true

RSpec.describe GeniusBench::SourceFile do
  it_behaves_like "a value object", proc { build_file }

  describe ".new" do
    subject(:file) { described_class.new(path: "a.txt", contents: "data") }

    it { is_expected.to have_attributes(path: "a.txt", contents: "data") }

    it "returns frozen strings" do
      expect(file.path).to be_frozen
    end

    context "with a non-string path", contract: true do
      it "raises TypeError" do
        expect { described_class.new(path: 1, contents: "") }.to raise_error(TypeError)
      end
    end
  end
end
