# frozen_string_literal: true

RSpec.describe GeniusBench::TextRule do
  it_behaves_like "a value object", proc { build_text_rule }

  describe ".new" do
    subject { build_text_rule }

    it { is_expected.to have_attributes(field: "reason", min_words: 1, max_words: 5) }

    context "with non-integer bounds", contract: true do
      [1.5, Rational(3, 2), true, "2", nil].each do |invalid|
        it "raises TypeError for #{invalid.inspect}" do
          expect { build_text_rule(max_words: invalid) }.to raise_error(TypeError)
        end
      end
    end
  end
end
