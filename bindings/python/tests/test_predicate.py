import pytest

import genius_bench as k
from contracts import PRESENT, UNSUPPORTED, SumTypeContract, ValueObjectContract
from factories import kernel, nest

LEAF = k.Predicate.Present(path=["a"])


def wrapper(operator):
    if operator == "Not":
        return lambda inner: k.Predicate.Not(check=inner)
    return lambda inner: getattr(k.Predicate, operator)(checks=[("x", inner)])


class TestPredicateIsAValueObject(ValueObjectContract):
    attribute = "path"

    def build(self):
        return k.Predicate.Words(path=["t"], min_words=1, max_words=2)


class TestPredicateVariants(SumTypeContract):
    base = k.Predicate
    names = {"Present", "Equals", "Within", "Contains", "Words", "All", "Any", "Not"}


class TestPresent:
    def test_matches_its_path(self):
        match LEAF:
            case k.Predicate.Present(path):
                assert path == ("a",)
            case _:
                pytest.fail("The variant did not match")


class TestEquals:
    def test_matches_its_path_and_expected_value(self):
        match k.Predicate.Equals(path=["a"], expected={"x": 1}):
            case k.Predicate.Equals(path, expected):
                assert (path, expected) == (("a",), kernel({"x": 1}))
            case _:
                pytest.fail("The variant did not match")

    def test_requires_keywords(self):
        with pytest.raises(TypeError):
            k.Predicate.Equals(["path"], 1)

    @pytest.mark.parametrize(("value", "error"), UNSUPPORTED)
    def test_rejects_an_unsupported_expected_value(self, value, error):
        with pytest.raises(error):
            k.Predicate.Equals(path=[], expected=value)


class TestWithin:
    def test_matches_its_path_and_allowed_values(self):
        match k.Predicate.Within(path=["a"], allowed=[1, "x", None]):
            case k.Predicate.Within(path, allowed):
                assert (path, allowed) == (
                    ("a",),
                    (kernel(1), kernel("x"), kernel(None)),
                )
            case _:
                pytest.fail("The variant did not match")

    @pytest.mark.parametrize(("value", "error"), UNSUPPORTED)
    def test_rejects_an_unsupported_allowed_value(self, value, error):
        with pytest.raises(error):
            k.Predicate.Within(path=[], allowed=[value])


class TestContains:
    def test_matches_its_path_and_item(self):
        match k.Predicate.Contains(path=["a"], item=1):
            case k.Predicate.Contains(path, item):
                assert (path, item) == (("a",), kernel(1))
            case _:
                pytest.fail("The variant did not match")

    @pytest.mark.parametrize(("value", "error"), UNSUPPORTED)
    def test_rejects_an_unsupported_item(self, value, error):
        with pytest.raises(error):
            k.Predicate.Contains(path=[], item=value)


class TestWords:
    def test_matches_its_path_and_bounds(self):
        match k.Predicate.Words(path=["a"], min_words=1, max_words=2):
            case k.Predicate.Words(path, low, high):
                assert (path, low, high) == (("a",), 1, 2)
            case _:
                pytest.fail("The variant did not match")


@pytest.mark.parametrize("operator", ["All", "Any"])
class TestAllAndAny:
    def test_matches_its_named_checks(self, operator):
        match getattr(k.Predicate, operator)(checks=[("leaf", LEAF)]):
            case k.Predicate.All(checks) | k.Predicate.Any(checks):
                assert checks == (("leaf", LEAF),)
            case _:
                pytest.fail("The variant did not match")

    def test_keeps_many_checks(self, operator):
        checks = [(str(index), PRESENT) for index in range(300)]
        assert len(getattr(k.Predicate, operator)(checks=checks).checks) == 300

    def test_holds_over_many_checks(self, operator):
        checks = [(str(index), PRESENT) for index in range(300)]
        assert getattr(k.Predicate, operator)(checks=checks).holds(observation=1)


class TestNot:
    def test_matches_its_check(self):
        match k.Predicate.Not(check=LEAF):
            case k.Predicate.Not(check):
                assert check == LEAF
            case _:
                pytest.fail("The variant did not match")

    @pytest.mark.parametrize(
        "check",
        [
            LEAF,
            k.Predicate.Equals(path=["a"], expected=1),
            k.Predicate.Within(path=["a"], allowed=[1]),
            k.Predicate.Contains(path=["a"], item=1),
            k.Predicate.Words(path=["a"], min_words=1, max_words=2),
            k.Predicate.All(checks=[("leaf", LEAF)]),
            k.Predicate.Any(checks=[("leaf", LEAF)]),
            k.Predicate.Not(check=LEAF),
        ],
        ids=lambda check: type(check).__name__,
    )
    def test_keeps_every_kind_of_check(self, check):
        assert k.Predicate.Not(check=check).check == check


@pytest.mark.parametrize("operator", ["Not", "All", "Any"])
class TestNesting:
    def test_evaluates_at_the_limit(self, operator):
        deepest = nest(PRESENT, 255, wrapper(operator))
        assert deepest.holds(observation=1) is (operator != "Not")

    def test_rejects_one_more_level(self, operator):
        deepest = nest(PRESENT, 255, wrapper(operator))
        with pytest.raises(ValueError, match="nesting"):
            wrapper(operator)(deepest)


class TestHolds:
    @pytest.mark.parametrize("observation", [{"a": 1}, kernel({"a": 1})])
    def test_accepts_native_and_kernel_observations(self, observation):
        assert LEAF.holds(observation=observation)

    @pytest.mark.parametrize(("value", "error"), UNSUPPORTED)
    def test_rejects_an_unsupported_observation(self, value, error):
        with pytest.raises(error):
            PRESENT.holds(observation=value)


class TestToPython:
    @pytest.mark.parametrize(
        ("predicate", "plain"),
        [
            (LEAF, {"kind": "present", "path": ["a"]}),
            (
                k.Predicate.Equals(path=["e"], expected=42),
                {"kind": "equals", "path": ["e"], "expected": 42},
            ),
            (
                k.Predicate.Within(path=["w"], allowed=[1, "x"]),
                {"kind": "within", "path": ["w"], "allowed": [1, "x"]},
            ),
            (
                k.Predicate.Contains(path=["c"], item={"id": 1}),
                {"kind": "contains", "path": ["c"], "item": {"id": 1}},
            ),
            (
                k.Predicate.Words(path=["r"], min_words=1, max_words=2),
                {"kind": "words", "path": ["r"], "min_words": 1, "max_words": 2},
            ),
            (
                k.Predicate.All(checks=[("leaf", LEAF)]),
                {
                    "kind": "all",
                    "checks": [["leaf", {"kind": "present", "path": ["a"]}]],
                },
            ),
            (k.Predicate.Any(checks=[]), {"kind": "any", "checks": []}),
            (
                k.Predicate.Not(check=LEAF),
                {"kind": "not", "check": {"kind": "present", "path": ["a"]}},
            ),
        ],
        ids=lambda case: case["kind"] if isinstance(case, dict) else "",
    )
    def test_names_the_variant_and_its_fields(self, predicate, plain):
        assert predicate.to_python() == plain
