import pytest

import genius_bench as k
from factories import build_outcome, build_task


@pytest.fixture
def observed():
    seen = []

    def check(outcome):
        seen.append(outcome)
        return True

    build_task(criterion=check).grade(
        outcome=build_outcome(
            changed_files=["a.txt"],
            response={"pair": ("a", "b")},
            facts=[("trace", {"id": 1})],
        )
    )
    return seen[0]


def test_is_the_type_a_check_receives(observed):
    assert type(observed) is k.CheckOutcome


def test_keeps_changed_files_as_a_tuple(observed):
    assert observed.changed_files == ("a.txt",)


def test_keeps_the_verification(observed):
    assert observed.verification == k.Verification.Unchecked()


def test_converts_the_response_to_plain_data(observed):
    assert observed.response == {"pair": ["a", "b"]}


def test_converts_facts_to_plain_data(observed):
    assert observed.facts == (("trace", {"id": 1}),)
