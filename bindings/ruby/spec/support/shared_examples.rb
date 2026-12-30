# frozen_string_literal: true

RSpec.shared_examples "a value object" do |build|
  subject(:object) { instance_exec(&build) }

  let(:twin) { instance_exec(&build) }

  it { is_expected.to be_frozen }

  it "rejects new instance variables" do
    expect { object.instance_variable_set(:@extra, 1) }.to raise_error(FrozenError)
  end

  describe "#==" do
    it { is_expected.to eq(twin) }
    it { is_expected.not_to equal(twin) }
    it { is_expected.not_to eq(Object.new) }
  end

  describe "#eql?" do
    it { is_expected.to eql(twin) }
  end

  describe "#hash" do
    it "agrees with ==" do
      expect(object.hash).to eq(twin.hash)
    end
  end

  describe "#inspect" do
    it "names the class" do
      expect(object.inspect).to start_with("#<#{object.class} ")
    end
  end
end

RSpec.shared_examples "a sum type" do |names|
  it "nests exactly one subclass per core variant" do
    nested = described_class.constants(false).map { |name| described_class.const_get(name) }.grep(Class).select { |constant| constant < described_class }
    expect(nested.map(&:name)).to match_array(names.map { |name| "#{described_class.name}::#{name}" })
  end

  it "keeps variant fields off the base class" do
    expect(described_class.public_instance_methods(false)).not_to include(:kind, :scalar, :detail, :path, :checks, :predicate)
  end
end

RSpec.shared_examples "a class without a public constructor" do
  describe ".new" do
    it "raises TypeError" do
      expect { described_class.new }.to raise_error(TypeError, /allocator undefined/)
    end
  end
end
