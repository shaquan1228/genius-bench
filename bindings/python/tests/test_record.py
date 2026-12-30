import pytest

import genius_bench as k
from contracts import ValueObjectContract
from factories import kernel, nest


def wrap(inner):
    return k.Record(fields=[("x", inner)])


class TestRecordIsAValueObject(ValueObjectContract):
    attribute = "fields"

    def build(self):
        return k.Record(fields=[("x", 1), ("x", 2)])


class TestNew:
    def test_keeps_every_repeated_field(self):
        assert len(k.Record(fields=[("x", 1), ("x", 2)]).fields) == 2

    def test_returns_fields_as_a_tuple(self):
        assert isinstance(k.Record(fields=[("x", 1)]).fields, tuple)

    def test_snapshots_nested_lists(self):
        fields = [("x", [1])]
        record = k.Record(fields=fields)
        fields[0][1].append(2)
        assert len(record.fields[0][1].items) == 1

    def test_converts_the_fields_as_they_were_before_a_callback(self):
        class Mutating:
            def __kernel_value__(self):
                source.append(("added", 3))
                source[1] = ("replaced", 4)
                return 1

        source = [("hook", Mutating()), ("tail", 2)]
        fields = [(name, item.value) for name, item in k.Record(fields=source).fields]
        assert fields == [("hook", 1), ("tail", 2)]

    def test_ignores_overridden_iteration(self):
        class Overridden(list):
            def __iter__(self):
                raise AssertionError("Overridden iterator")

        assert k.Record(fields=Overridden([("x", 1)])).fields[0][1].value == 1

    def test_accepts_any_iterable_of_pairs(self):
        assert k.Record(fields=iter([("x", 1)])) == wrap(1)

    def test_accepts_nesting_at_the_limit(self):
        assert isinstance(kernel(nest(kernel(None), 256, wrap)), k.Value.Record)

    def test_rejects_nesting_past_the_limit(self):
        deepest = nest(kernel(None), 256, wrap)
        with pytest.raises(ValueError, match="nesting"):
            wrap(deepest)


class TestEquality:
    def test_compares_the_first_field_when_a_name_repeats(self):
        repeated = k.Record(fields=[("a", 1), ("a", 2)])
        assert repeated == k.Record(fields=[("a", 1)])


class TestKernelValue:
    def test_returns_a_record_value(self):
        assert isinstance(wrap(1).__kernel_value__(), k.Value.Record)


class TestToPython:
    def test_keeps_the_first_field_when_a_name_repeats(self):
        repeated = k.Record(fields=[("a", 1), ("a", 2)])
        assert repeated.to_python() == {"a": 1}
