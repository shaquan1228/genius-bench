import json
import struct

import pytest

import genius_bench as k
from contracts import UNSUPPORTED, SumTypeContract, ValueObjectContract
from factories import kernel, nest


class TestValueIsAValueObject(ValueObjectContract):
    attribute = "fields"

    def build(self):
        return kernel({"x": [1, 2.5]})


class TestValueVariants(SumTypeContract):
    base = k.Value
    names = {"Null", "Bool", "Int", "Float", "String", "List", "Record"}

    @pytest.mark.parametrize(
        ("value", "expected"),
        [
            (k.Value.Bool(value=False), False),
            (k.Value.Int(value=1), 1),
            (k.Value.Float(value=0.5), 0.5),
            (k.Value.String(value="x"), "x"),
        ],
    )
    def test_scalars_match_by_position(self, value, expected):
        match value:
            case (
                k.Value.Bool(scalar)
                | k.Value.Int(scalar)
                | k.Value.Float(scalar)
                | k.Value.String(scalar)
            ):
                assert scalar == expected
            case _:
                pytest.fail("The variant did not match")

    def test_null_matches_without_fields(self):
        match k.Value.Null():
            case k.Value.Null():
                pass
            case _:
                pytest.fail("Expected Null")

    def test_list_matches_its_items(self):
        match k.Value.List(items=[k.Value.Int(value=1), 2]):
            case k.Value.List(items):
                assert [item.value for item in items] == [1, 2]
            case _:
                pytest.fail("The variant did not match")

    def test_record_matches_its_fields(self):
        match k.Value.Record(fields=[("x", 1)]):
            case k.Value.Record(fields):
                assert [(name, item.value) for name, item in fields] == [("x", 1)]
            case _:
                pytest.fail("The variant did not match")

    def test_list_rejects_nesting_past_the_limit(self):
        with pytest.raises(ValueError, match="nesting"):
            nest(k.Value.Null(), 257, lambda inner: k.Value.List(items=[inner]))


class TestFromPython:
    @pytest.mark.parametrize(
        ("python", "variant"),
        [
            (None, k.Value.Null),
            (True, k.Value.Bool),
            (1, k.Value.Int),
            (1.5, k.Value.Float),
            ("x", k.Value.String),
            ([1], k.Value.List),
            ((1,), k.Value.List),
            ({}, k.Value.Record),
        ],
    )
    def test_picks_the_variant(self, python, variant):
        assert type(kernel(python)) is variant

    @pytest.mark.parametrize(
        "number", [-(2**63), -(2**53) - 1, 2**53 - 1, 2**53, 2**53 + 1, 2**63 - 1]
    )
    def test_keeps_integers_exact(self, number):
        assert kernel(number).value == number

    @pytest.mark.parametrize("number", [-(2**63) - 1, 2**63])
    def test_rejects_integers_outside_i64(self, number):
        with pytest.raises(OverflowError):
            kernel(number)

    @pytest.mark.parametrize(
        "bits",
        [
            0x3FB999999999999A,
            0x3FB999999999999B,
            0x4340000000000000,
            0x4340000000000001,
        ],
    )
    def test_keeps_float_bits(self, bits):
        encoded = bits.to_bytes(8, "big")
        number = struct.unpack(">d", encoded)[0]
        assert struct.pack(">d", kernel(number).value) == encoded

    def test_accepts_a_value(self):
        assert kernel(kernel([1])) == kernel([1])

    def test_accepts_a_record(self):
        assert kernel(k.Record(fields=[("x", 1)])) == kernel({"x": 1})

    def test_snapshots_nested_lists(self):
        nested = [1]
        converted = kernel({"values": nested})
        nested.append(2)
        assert len(converted.get(path=["values"]).items) == 1

    def test_keeps_shared_lists_as_separate_items(self):
        shared = [1]
        assert len(kernel([shared, shared]).items) == 2

    @pytest.mark.parametrize("unsupported", [object(), {1: "bad"}, {1, 2}])
    def test_rejects_unsupported_values(self, unsupported):
        with pytest.raises(TypeError):
            kernel(unsupported)

    def test_requires_the_value_keyword(self):
        with pytest.raises(TypeError):
            k.Value.from_python(1)

    def test_rejects_nesting_past_the_limit(self):
        with pytest.raises(ValueError, match="nesting"):
            kernel(nest(None, 300, lambda inner: [inner]))

    def test_accepts_values_composed_to_the_limit(self):
        assert isinstance(kernel(nest(kernel(None), 256)), k.Value.List)

    def test_rejects_values_composed_past_the_limit(self):
        deepest = nest(kernel(None), 256)
        with pytest.raises(ValueError, match="nesting"):
            kernel([deepest])

    @pytest.mark.parametrize("base", [list, tuple])
    def test_ignores_overridden_iteration(self, base):
        class Overridden(base):
            def __iter__(self):
                raise AssertionError("Overridden iterator")

        converted = kernel(Overridden((1, 2)))
        assert [item.value for item in converted.items] == [1, 2]


class TestFromPythonWithTheConversionProtocol:
    def test_converts_the_protocol_result(self):
        class Custom:
            def __kernel_value__(self):
                return {"answer": 42}

        assert kernel(Custom()).get(path=["answer"]).value == 42

    def test_propagates_an_exception_from_the_lookup(self):
        class Failing:
            @property
            def __kernel_value__(self):
                raise RuntimeError("lookup failed")

        with pytest.raises(RuntimeError, match="lookup failed"):
            kernel(Failing())

    def test_rejects_an_object_that_returns_itself(self):
        class Cycle:
            def __kernel_value__(self):
                return self

        with pytest.raises(ValueError, match="[Cc]ycl"):
            kernel(Cycle())

    def test_rejects_a_list_that_contains_itself(self):
        recursive = []
        recursive.append(recursive)
        with pytest.raises(ValueError, match="[Cc]ycl"):
            kernel(recursive)

    @pytest.mark.parametrize(
        "mutate",
        [
            pytest.param(lambda source: source.update(added=3), id="adds a key"),
            pytest.param(lambda source: source.pop("tail"), id="removes a key"),
        ],
    )
    def test_converts_a_dict_as_it_was_before_the_callback(self, mutate):
        class Mutating:
            def __kernel_value__(self):
                mutate(source)
                return 1

        source = {"hook": Mutating(), "tail": 2}
        fields = [(name, item.value) for name, item in kernel(source).fields]
        assert fields == [("hook", 1), ("tail", 2)]

    def test_converts_a_list_as_it_was_before_the_callback(self):
        class Mutating:
            def __kernel_value__(self):
                source.append(3)
                return 1

        source = [Mutating(), 2]
        assert [item.value for item in kernel(source).items] == [1, 2]


class TestGet:
    def test_follows_the_path(self):
        assert kernel({"a": {"b": 1}}).get(path=["a", "b"]).value == 1

    def test_returns_none_for_a_missing_path(self):
        assert kernel({}).get(path=["missing"]) is None

    def test_returns_an_explicit_null(self):
        assert isinstance(kernel({"null": None}).get(path=["null"]), k.Value.Null)

    def test_reads_the_first_field_when_a_name_repeats(self):
        duplicate = kernel(k.Record(fields=[("x", 1), ("x", 2)]))
        assert duplicate.get(path=["x"]).value == 1


class TestEqual:
    def test_accepts_a_native_value(self):
        assert kernel({"x": 1}).equal(other={"x": 1})

    def test_compares_the_first_field_when_a_name_repeats(self):
        duplicate = kernel(k.Record(fields=[("x", 1), ("x", 2)]))
        assert duplicate.equal(other={"x": 1})

    @pytest.mark.parametrize(("left", "right"), [(True, 1), (1, 1.0)])
    def test_keeps_scalar_types_apart(self, left, right):
        assert not kernel(left).equal(other=right)

    @pytest.mark.parametrize(("value", "error"), UNSUPPORTED)
    def test_rejects_an_unsupported_value(self, value, error):
        with pytest.raises(error):
            kernel(None).equal(other=value)


class TestEquality:
    def test_ignores_field_order(self):
        assert kernel({"a": 1, "b": 2}) == kernel({"b": 2, "a": 1})

    def test_ignores_repeated_fields(self):
        repeated = k.Value.Record(fields=[("a", 1), ("a", 9)])
        assert repeated == kernel({"a": 1})

    def test_compares_every_field(self):
        assert kernel({"a": 1, "b": 2}) != kernel({"a": 1})

    def test_keeps_integers_apart_from_floats(self):
        assert k.Value.Int(value=1) != k.Value.Float(value=1.0)

    def test_differs_from_the_native_value(self):
        assert kernel({"a": 1}) != {"a": 1}


class TestHash:
    def test_ignores_field_order_and_repeats(self):
        reordered = k.Value.Record(fields=[("b", 2), ("a", 1), ("a", 9)])
        assert hash(reordered) == hash(kernel({"a": 1, "b": 2}))

    def test_agrees_across_signed_zeros(self):
        assert hash(kernel(0.0)) == hash(kernel(-0.0))


class TestRepresentable:
    def test_accepts_plain_data(self):
        assert k.Value.representable(value={"a": [1, 2.5, None, True, "x"]})

    def test_accepts_nesting_at_the_limit(self):
        deepest = nest(0, k.NESTING_LIMIT, lambda inner: [inner])
        assert k.Value.representable(value=deepest)

    def test_rejects_nesting_past_the_limit(self):
        deep = nest(0, k.NESTING_LIMIT + 1, lambda inner: [inner])
        assert not k.Value.representable(value=deep)

    @pytest.mark.parametrize("value", [2**63, {1: "a"}, object()])
    def test_rejects_unsupported_values(self, value):
        assert not k.Value.representable(value=value)

    def test_rejects_a_cycle(self):
        cyclic = []
        cyclic.append(cyclic)
        assert not k.Value.representable(value=cyclic)

    def test_propagates_a_callback_exception(self):
        class Failing:
            def __kernel_value__(self):
                raise RuntimeError("callback failed")

        with pytest.raises(RuntimeError, match="callback failed"):
            k.Value.representable(value=Failing())


class TestToPython:
    def test_returns_plain_data(self):
        plain = {"a": [1, 2.5, None, True, "x"]}
        assert kernel(plain).to_python() == plain

    def test_keeps_the_first_field_when_a_name_repeats(self):
        repeated = k.Value.Record(fields=[("a", 1), ("a", 2)])
        assert repeated.to_python() == {"a": 1}

    def test_returns_data_json_can_encode(self):
        assert json.dumps(kernel({"a": [1, None]}).to_python()) == '{"a": [1, null]}'
