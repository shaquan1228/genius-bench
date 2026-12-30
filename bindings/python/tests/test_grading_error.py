import pytest

import genius_bench as k
from factories import build_outcome, build_task


@pytest.fixture
def error():
    verification = k.Verification.HarnessError(detail="worker missing")
    with pytest.raises(k.GradingError) as raised:
        build_task().assess(outcome=build_outcome(verification=verification))
    return raised.value


def test_is_a_runtime_error():
    assert issubclass(k.GradingError, RuntimeError)


def test_names_the_failure(error):
    assert error.failure == "verification_harness_error"


def test_keeps_the_detail(error):
    assert error.detail == "worker missing"


def test_formats_the_message_from_the_detail(error):
    assert str(error) == "Verification harness error: worker missing"
