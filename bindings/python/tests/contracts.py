import pytest

import genius_bench as k


class ValueObjectContract:
    """Behavior of every immutable class. Subclasses define build()."""

    def test_equals_a_twin(self):
        assert self.build() == self.build()

    def test_hashes_like_a_twin(self):
        assert hash(self.build()) == hash(self.build())

    def test_differs_from_another_type(self):
        assert self.build() != object()

    def test_rejects_new_attributes(self):
        with pytest.raises(AttributeError):
            self.build().extra = 1

    def test_rejects_attribute_changes(self):
        with pytest.raises(AttributeError):
            setattr(self.build(), self.attribute, "changed")


class SumTypeContract:
    """Behavior of every class with variants. Subclasses define base and names."""

    def variants(self):
        return [
            member
            for member in vars(self.base).values()
            if isinstance(member, type) and issubclass(member, self.base)
        ]

    def test_nests_one_class_per_core_variant(self):
        assert {variant.__name__ for variant in self.variants()} == self.names

    def test_places_variants_in_the_native_module(self):
        modules = {variant.__module__ for variant in self.variants()}
        assert modules == {"genius_bench._native"}

    def test_qualifies_variant_names(self):
        qualified = {variant.__qualname__ for variant in self.variants()}
        assert qualified == {f"{self.base.__name__}.{name}" for name in self.names}

    def test_variants_cannot_be_subclassed(self):
        for variant in self.variants():
            with pytest.raises(TypeError):
                type("Extended", (variant,), {})

    def test_cannot_be_created_without_a_variant(self):
        with pytest.raises(TypeError):
            self.base()

    @pytest.mark.parametrize(
        "name", ["kind", "scalar", "detail", "path", "checks", "predicate"]
    )
    def test_keeps_variant_fields_off_the_base(self, name):
        assert not hasattr(self.base, name)


UNSUPPORTED = [
    pytest.param(object(), TypeError, id="unsupported type"),
    pytest.param(2**64, OverflowError, id="integer outside i64"),
]

GRADED = (("correctness", True), ("scope", True))
INCORRECT = (("correctness", False), ("scope", True))
PRESENT = k.Predicate.Present(path=[])
