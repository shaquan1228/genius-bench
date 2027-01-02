# frozen_string_literal: true

RSpec.describe GeniusBench::Value do
  it_behaves_like "a value object", proc { kernel({"x" => [1, 2.5]}) }
  it_behaves_like "a sum type", %w[Null Bool Int Float String List Record]
  it_behaves_like "a class without a public constructor"

  describe "::Null" do
    subject(:value) { described_class::Null.new }

    it { is_expected.to eq(kernel(nil)) }

    it "deconstructs without fields" do
      expect(value.deconstruct_keys(nil)).to eq({})
    end
  end

  {"Bool" => false, "Int" => 1, "Float" => 0.5, "String" => "x"}.each do |name, scalar|
    describe "::#{name}" do
      subject(:value) { described_class.const_get(name).new(value: scalar) }

      it { is_expected.to eq(kernel(scalar)) }

      it "matches its scalar" do
        value => {value: matched}
        expect(matched).to eq(scalar)
      end
    end
  end

  describe "::List" do
    subject(:value) { described_class::List.new(items: [described_class::Int.new(value: 1), 2]) }

    it { is_expected.to eq(kernel([1, 2])) }

    it "matches its items" do
      value => {items:}
      expect(items.map(&:value)).to eq([1, 2])
    end
  end

  describe "::Record" do
    subject(:value) { described_class::Record.new(fields: [["x", 1]]) }

    it { is_expected.to eq(kernel({"x" => 1})) }

    it "matches its fields" do
      value => {fields:}
      expect(scalars_of(fields)).to eq([["x", 1]])
    end
  end
  describe ".from_ruby" do
    context "with scalars" do
      {
        nil => described_class::Null, true => described_class::Bool, false => described_class::Bool,
        1 => described_class::Int, 1.5 => described_class::Float, "x" => described_class::String
      }.each do |ruby, variant|
        it "converts #{ruby.inspect} to #{variant}" do
          expect(kernel(ruby)).to be_an_instance_of(variant)
        end
      end

      it "returns the integer unchanged" do
        expect(kernel(7).value).to eq(7)
      end

      it "has no value for null" do
        expect(kernel(nil)).not_to respond_to(:value)
      end
    end

    context "with integers at the i64 bounds" do
      [-(2**63), -(2**53) - 1, 2**53 - 1, 2**53, 2**53 + 1, 2**63 - 1].each do |number|
        it "keeps #{number} exact" do
          expect(kernel(number).value).to eql(number)
        end
      end
    end

    context "with integers outside i64" do
      [-(2**63) - 1, 2**63].each do |number|
        it "raises RangeError for #{number}" do
          expect { kernel(number) }.to raise_error(RangeError)
        end
      end
    end

    context "with floats" do
      [0x3FB999999999999A, 0x3FB999999999999B, 0x4340000000000000, 0x4340000000000001].each do |bits|
        it "keeps bit pattern #{bits.to_s(16)}" do
          number = [bits].pack("Q>").unpack1("G")
          expect([kernel(number).value].pack("G")).to eq([bits].pack("Q>"))
        end
      end
    end

    context "with strings" do
      it "keeps UTF-8 text" do
        expect(kernel("héllo 日本語").value).to eq("héllo 日本語")
      end

      it "accepts String subclasses" do
        text = Class.new(String).new("hello")
        expect(kernel(text).value).to eq("hello")
      end

      it "transcodes compatible encodings" do
        expect(kernel("héllo".encode("ISO-8859-1")).value).to eq("héllo")
      end

      it "rejects binary strings with high bytes" do
        expect { kernel("héllo".b) }.to raise_error(EncodingError)
      end

      it "rejects invalid UTF-8" do
        expect { kernel((+"\xff").force_encoding("UTF-8")) }.to raise_error(EncodingError)
      end

      it "returns frozen scalars" do
        expect(kernel("x").value).to be_frozen
      end
    end

    context "with containers" do
      subject(:converted) { kernel({"values" => nested, :null => nil}) }

      let(:nested) { [1] }

      it "snapshots nested arrays before later mutation" do
        converted
        nested << 2
        expect(converted.get(path: ["values"]).items.size).to eq(1)
      end

      it "returns nil for a missing path" do
        expect(converted.get(path: ["missing"])).to be_nil
      end

      it "keeps an explicit null distinct from missing" do
        expect(converted.get(path: ["null"])).to be_a(GeniusBench::Value::Null)
      end

      it "accepts symbol keys as names" do
        expect(scalars_of(kernel({x: 1}).fields)).to eq([["x", 1]])
      end

      it "rejects names that collide after symbol conversion" do
        expect { kernel({"x" => 1, :x => 2}) }.to raise_error(ArgumentError, /Duplicate record field/)
      end

      it "keeps shared sub-structures as separate items" do
        expect(kernel([nested, nested]).items.size).to eq(2)
      end
    end

    context "with a to_kernel_value object" do
      let(:custom) { Object.new.tap { |object| def object.to_kernel_value = {"answer" => 42} } }

      it "converts the protocol result" do
        expect(kernel(custom).get(path: ["answer"]).value).to eq(42)
      end
    end

    context "with cycles" do
      let(:recursive) { [].tap { |array| array << array } }
      let(:self_returning) { Object.new.tap { |object| def object.to_kernel_value = self } }

      it "rejects a self-containing array", contract: true do
        expect { kernel(recursive) }.to raise_error(ArgumentError, /[Cc]ycl/)
      end

      it "rejects a protocol object returning itself" do
        expect { kernel(self_returning) }.to raise_error(ArgumentError, /[Cc]ycl/)
      end
    end

    context "with unsupported values", contract: true do
      [Object.new, {1 => "bad"}, Set.new([1, 2]), :symbol].each do |unsupported|
        it "raises TypeError for #{unsupported.class}" do
          expect { kernel(unsupported) }.to raise_error(TypeError)
        end
      end
    end

    context "with the keyword contract", contract: true do
      it "rejects a positional value" do
        expect { described_class.from_ruby(1) }.to raise_error(ArgumentError)
      end

      it "rejects extra keywords" do
        expect { described_class.from_ruby(value: 1, extra: 2) }.to raise_error(ArgumentError)
      end
    end

    context "when a callback mutates a hash during conversion" do
      let(:tail) { "tail " * 1024 }
      let(:source) { {"hook" => hook, "tail" => tail.dup} }
      let(:hook) do
        source_reference = -> { source }
        action = mutation
        Object.new.tap do |object|
          object.define_singleton_method(:to_kernel_value) do
            action.call(source_reference.call)
            GC.start
            GC.compact if GC.respond_to?(:compact)
            1
          end
        end
      end

      context "when it adds a key" do
        let(:mutation) { ->(hash) { hash["added"] = 3 } }

        it "converts the snapshot" do
          expect(scalars_of(kernel(source).fields)).to eq([["hook", 1], ["tail", tail]])
        end
      end

      context "when it removes a heap value" do
        let(:mutation) { ->(hash) { hash.delete("tail") } }

        it "keeps the removed value alive" do
          expect(scalars_of(kernel(source).fields)).to eq([["hook", 1], ["tail", tail]])
        end
      end
    end

    context "when a callback mutates an array during conversion" do
      let(:tail) { "tail " * 1024 }
      let(:source) { [hook, tail.dup] }
      let(:hook) do
        source_reference = -> { source }
        Object.new.tap do |object|
          object.define_singleton_method(:to_kernel_value) do
            source_reference.call << 3
            GC.start
            1
          end
        end
      end

      it "converts the snapshot" do
        expect(kernel(source).items.map(&:value)).to eq([1, tail])
      end
    end

    context "when a callback clears the array being converted" do
      let(:items) { Array.new(64) { |index| "item #{index}" } }
      let(:source) { [hook, *items] }
      let(:hook) do
        source_reference = -> { source }
        Object.new.tap do |object|
          object.define_singleton_method(:to_kernel_value) do
            source_reference.call.clear
            GC.start
            "hooked"
          end
        end
      end

      it "converts every snapshot element" do
        expect(kernel(source).items.map(&:value)).to eq(["hooked", *items])
      end
    end

    context "with containers that override iteration", contract: true do
      let(:list) do
        Class.new(Array) do
          def each = raise("Overridden array iterator")
          def [](*) = raise("Overridden array reader")
        end
      end
      let(:mapping) do
        Class.new(Hash) do
          def each = raise("Overridden hash iterator")
          def each_pair = raise("Overridden hash iterator")
        end
      end

      it "reads arrays natively" do
        expect(kernel(list.new([1, 2])).items.map(&:value)).to eq([1, 2])
      end

      it "reads hashes natively" do
        expect(scalars_of(kernel(mapping[{"x" => 1}]).fields)).to eq([["x", 1]])
      end
    end

    context "with nesting beyond the limit" do
      let(:deep) { nest(nil, 300) { |inner| [inner] } }

      it "raises ArgumentError" do
        expect { kernel(deep) }.to raise_error(ArgumentError, /nesting/)
      end
    end

    context "with native values composed to the limit" do
      let(:deepest) { nest(kernel(nil), 256) }

      it "accepts the limit" do
        expect(kernel(deepest)).to be_a(GeniusBench::Value::List)
      end

      it "rejects one more level" do
        expect { kernel([deepest]) }.to raise_error(ArgumentError, /nesting/)
      end
    end
  end

  describe "#to_ruby" do
    subject { described_class.from_ruby(value: {"list" => [1, 2.5, nil, true, "x"], "record" => {"a" => false}}).to_ruby }

    it { is_expected.to eq({"list" => [1, 2.5, nil, true, "x"], "record" => {"a" => false}}) }

    context "when a name repeats" do
      subject { described_class::Record.new(fields: [["a", 1], ["a", 2]]).to_ruby }

      it { is_expected.to eq({"a" => 1}) }
    end
  end

  describe "#value" do
    it "exists only on scalar variants" do
      expect { kernel([]).value }.to raise_error(NoMethodError)
    end
  end

  describe "#items" do
    it "exists only on lists" do
      expect { kernel(1).items }.to raise_error(NoMethodError)
    end

    it "returns a frozen snapshot" do
      expect(kernel([1]).items).to be_frozen
    end
  end

  describe "#fields" do
    it "exists only on records" do
      expect { kernel(1).fields }.to raise_error(NoMethodError)
    end
  end

  describe "#equal_to?" do
    let(:duplicate) { kernel(GeniusBench::Record.new(fields: [["x", 1], ["x", 2]])) }

    it "uses first-field record semantics" do
      expect(duplicate).to be_equal_to(other: kernel({"x" => 1}))
    end

    it "keeps booleans distinct from integers" do
      expect(kernel(true)).not_to be_equal_to(other: kernel(1))
    end

    it "keeps integers distinct from floats" do
      expect(kernel(1)).not_to be_equal_to(other: kernel(1.0))
    end

    it "treats NaN as unequal to itself" do
      nan = kernel(Float::NAN)
      expect(nan).not_to be_equal_to(other: nan)
    end

    it "treats signed zeros as equal" do
      expect(kernel(-0.0)).to be_equal_to(other: kernel(0.0))
    end

    it "treats infinities as equal" do
      expect(kernel(Float::INFINITY)).to be_equal_to(other: kernel(Float::INFINITY))
    end

    it "leaves identity equality to Ruby" do
      expect(duplicate).not_to equal(kernel(GeniusBench::Record.new(fields: [["x", 1], ["x", 2]])))
    end

    it "compares a native value" do
      expect(kernel({"x" => 1})).to be_equal_to(other: {"x" => 1})
    end

    it "rejects an unsupported value", contract: true do
      expect { duplicate.equal_to?(other: Object.new) }.to raise_error(TypeError)
    end
  end

  describe "#==" do
    subject(:value) { kernel({"x" => 1, "y" => [1.5, nil]}) }

    it { is_expected.to eq(kernel({"y" => [1.5, nil], "x" => 1})) }
    it { is_expected.not_to eq(kernel({"x" => 1})) }
    it { is_expected.not_to eq({"x" => 1, "y" => [1.5, nil]}) }
    it { is_expected.to eql(kernel({"x" => 1, "y" => [1.5, nil]})) }

    it "keeps NaN unequal to itself" do
      nan = kernel(Float::NAN)
      expect(nan).not_to eq(nan)
    end
  end

  describe "#hash" do
    it "agrees with == across field order" do
      expect(kernel({"x" => 1, "y" => 2}).hash).to eq(kernel({"y" => 2, "x" => 1}).hash)
    end

    it "agrees with == across signed zeros" do
      expect(kernel(-0.0).hash).to eq(kernel(0.0).hash)
    end

    it "agrees with == across duplicate fields" do
      duplicate = kernel(GeniusBench::Record.new(fields: [["x", 1], ["x", 2]]))
      expect(duplicate.hash).to eq(kernel({"x" => 1}).hash)
    end

    it "deduplicates equal values in a Hash" do
      expect({kernel([1]) => true, kernel([1]) => false}.size).to eq(1)
    end
  end

  describe "#inspect" do
    subject { kernel([1, "x"]).inspect }

    it { is_expected.to eq('#<GeniusBench::Value::List List([Int(1), String("x")])>') }
  end
end
