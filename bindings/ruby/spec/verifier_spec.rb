# frozen_string_literal: true

RSpec.describe GeniusBench::Verifier do
  it_behaves_like "a value object", proc { build_verifier }

  describe ".new" do
    subject(:verifier) { build_verifier }

    it { is_expected.to have_attributes(inputs: ["a.txt"], command: ["check"], stdin: "secret", timeout_seconds: 1) }

    it "exposes private files" do
      expect(verifier.files.map(&:path)).to eq(["private"])
    end

    it "exposes public tools" do
      expect(verifier.tools.map(&:path)).to eq(["tool"])
    end

    context "with a fractional timeout", contract: true do
      it "raises TypeError" do
        expect { build_verifier(timeout_seconds: 1.9) }.to raise_error(TypeError)
      end
    end

    context "with a file that is not a SourceFile", contract: true do
      it "raises TypeError" do
        expect { build_verifier(files: ["no"]) }.to raise_error(TypeError)
      end
    end
  end
end
