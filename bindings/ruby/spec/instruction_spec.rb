# frozen_string_literal: true

RSpec.describe GeniusBench::Instruction do
  it_behaves_like "a value object", proc { GeniusBench::Instruction.new(prompt: "change") }

  describe ".new" do
    subject { described_class.new(prompt: "observe") }

    it { is_expected.to have_attributes(prompt: "observe") }

    context "with a positional prompt", contract: true do
      it "raises ArgumentError" do
        expect { described_class.new("observe") }.to raise_error(ArgumentError)
      end
    end

    context "without a prompt", contract: true do
      it "raises ArgumentError" do
        expect { described_class.new }.to raise_error(ArgumentError)
      end
    end

    context "with a prompt that only converts through to_str", contract: true do
      let(:convertible) { Object.new.tap { |object| def object.to_str = "a" } }

      it "raises TypeError" do
        expect { described_class.new(prompt: convertible) }.to raise_error(TypeError)
      end
    end
  end
end
