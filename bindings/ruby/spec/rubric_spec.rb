# frozen_string_literal: true

RSpec.describe GeniusBench::Rubric do
  it_behaves_like "a value object", proc { build_rubric }

  describe ".new" do
    subject(:rubric) { build_rubric(expected: expected) }

    let(:expected) { [["answer", kernel(42)]] }

    it { is_expected.to have_attributes(text_rule: nil) }

    it "exposes the expected fields" do
      expect(scalars_of(rubric.expected)).to eq([["answer", 42]])
    end

    context "with a native expected value" do
      let(:expected) { {answer: 42} }

      it "converts the expected value" do
        expect(scalars_of(rubric.expected)).to eq([["answer", 42]])
      end
    end

    context "with an unsupported expected value", contract: true do
      let(:expected) { [["answer", Object.new]] }

      it "raises TypeError" do
        expect { rubric }.to raise_error(TypeError)
      end
    end

    context "with a text rule" do
      subject { build_rubric(text_rule: build_text_rule) }

      it { is_expected.to have_attributes(text_rule: build_text_rule) }
    end
  end
end
