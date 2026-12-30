# frozen_string_literal: true

RSpec.describe GeniusBench::Issue do
  it_behaves_like "a value object", proc { invalid_task_error.issues[0] }
  it_behaves_like "a class without a public constructor"

  subject(:issue) { invalid_task_error.issues[0] }

  it { is_expected.to have_attributes(field: "id", message: "Invalid case identity") }

  it "rejects attribute writers" do
    expect { issue.field = "changed" }.to raise_error(NoMethodError)
  end
end
