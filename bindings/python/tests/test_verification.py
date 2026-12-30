import pytest

import genius_bench as k
from contracts import SumTypeContract, ValueObjectContract

STATUSES = {
    "Unchecked": "unchecked",
    "Passed": "passed",
    "Failed": "failed",
    "InvalidSubmission": "invalid_submission",
    "TimedOut": "timed_out",
}


class TestVerificationIsAValueObject(ValueObjectContract):
    attribute = "detail"

    def build(self):
        return k.Verification.HarnessError(detail="lost")


class TestVerificationVariants(SumTypeContract):
    base = k.Verification
    names = {*STATUSES, "HarnessError"}


@pytest.mark.parametrize(("name", "status"), STATUSES.items())
class TestStatusesWithoutFields:
    def test_reports_its_status(self, name, status):
        assert getattr(k.Verification, name)().status == status

    def test_has_no_detail(self, name, status):
        assert not hasattr(getattr(k.Verification, name)(), "detail")

    def test_converts_to_its_kind(self, name, status):
        assert getattr(k.Verification, name)().to_python() == {"kind": status}


class TestHarnessError:
    def test_reports_its_status(self):
        assert k.Verification.HarnessError(detail="x").status == "harness_error"

    def test_matches_its_detail(self):
        match k.Verification.HarnessError(detail="worker missing"):
            case k.Verification.HarnessError(detail):
                assert detail == "worker missing"
            case _:
                pytest.fail("The variant did not match")

    def test_compares_its_detail(self):
        one = k.Verification.HarnessError(detail="x")
        assert one != k.Verification.HarnessError(detail="y")

    def test_requires_the_detail_keyword(self):
        with pytest.raises(TypeError):
            k.Verification.HarnessError("positional")

    def test_converts_to_its_kind_and_detail(self):
        plain = k.Verification.HarnessError(detail="offline").to_python()
        assert plain == {"kind": "harness_error", "detail": "offline"}
