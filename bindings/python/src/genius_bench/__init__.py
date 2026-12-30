from dataclasses import fields, is_dataclass
from typing import Generic as _Generic
from typing import NamedTuple, Protocol
from typing import TypeVar as _TypeVar

from ._native import (
    NESTING_LIMIT,
    REQUIRED_SCORES,
    Assessment,
    Case,
    Criterion,
    GradingError,
    Instruction,
    Issue,
    Outcome,
    Predicate,
    Record,
    Reference,
    Rubric,
    SourceFile,
    TextRule,
    ValidationError,
    Value,
    Verification,
    Verifier,
    _TaskDeclaration,
    source_hash,
    version,
)

__all__ = [
    "Assessment",
    "AssessmentVariant",
    "Case",
    "Criterion",
    "CriterionVariant",
    "SourceFile",
    "GradingError",
    "Instruction",
    "Issue",
    "KernelValue",
    "CheckOutcome",
    "NESTING_LIMIT",
    "Outcome",
    "PlainValue",
    "Predicate",
    "PredicateVariant",
    "Record",
    "Reference",
    "REQUIRED_SCORES",
    "Rubric",
    "Task",
    "TextRule",
    "ValidationError",
    "Value",
    "ValueVariant",
    "Verification",
    "VerificationVariant",
    "Verifier",
    "from_dataclass",
    "from_pydantic",
    "source_hash",
    "version",
]


PlainValue = (
    None | bool | int | float | str | list["PlainValue"] | dict[str, "PlainValue"]
)

ValueVariant = (
    Value.Null
    | Value.Bool
    | Value.Int
    | Value.Float
    | Value.String
    | Value.List
    | Value.Record
)
PredicateVariant = (
    Predicate.Present
    | Predicate.Equals
    | Predicate.Within
    | Predicate.Contains
    | Predicate.Words
    | Predicate.All
    | Predicate.Any
    | Predicate.Not
)
VerificationVariant = (
    Verification.Unchecked
    | Verification.Passed
    | Verification.Failed
    | Verification.InvalidSubmission
    | Verification.TimedOut
    | Verification.HarnessError
)
AssessmentVariant = Assessment.Check | Assessment.All
CriterionVariant = Criterion.Code | Criterion.Answer | Criterion.State


class CheckOutcome(NamedTuple):
    changed_files: tuple[str, ...]
    verification: VerificationVariant
    response: PlainValue
    facts: tuple[tuple[str, PlainValue], ...]


_T = _TypeVar("_T", covariant=True)


class Task(_TaskDeclaration, _Generic[_T]):
    __slots__ = ("_criterion",)

    def __new__(cls, *, id, fixture, instruction, criterion, allowed_files, reference):
        portable = isinstance(criterion, Criterion)
        if not portable and (not callable(criterion) or isinstance(criterion, type)):
            raise TypeError("criterion must be a Criterion or a callable")
        task = super().__new__(
            cls,
            id=id,
            fixture=fixture,
            instruction=instruction,
            criterion=criterion if portable else None,
            allowed_files=allowed_files,
            reference=reference,
        )
        object.__setattr__(task, "_criterion", criterion)
        return task

    def __setattr__(self, name, value):
        raise AttributeError("Task is immutable")

    def __delattr__(self, name):
        raise AttributeError("Task is immutable")

    @property
    def criterion(self):
        return self._criterion

    def __eq__(self, other):
        if not isinstance(other, Task):
            return NotImplemented
        if callable(self.criterion) or callable(other.criterion):
            return self is other
        return super().__eq__(other)

    def __ne__(self, other):
        if not isinstance(other, Task):
            return NotImplemented
        return not self == other

    def __hash__(self):
        return object.__hash__(self) if callable(self.criterion) else super().__hash__()

    def _evaluate(self, outcome):
        return self.criterion(
            CheckOutcome(
                outcome.changed_files,
                outcome.verification,
                outcome.response.to_python(),
                tuple((name, value.to_python()) for name, value in outcome.facts),
            )
        )

    def assess(self, *, outcome):
        return self._assess(outcome, self._evaluate)

    def grade(self, *, outcome):
        return self.assess(outcome=outcome).scores()

    def grade_reference(self, *, verification):
        return self.grade(outcome=self._reference_outcome(verification))


class KernelValue(Protocol):
    def __kernel_value__(self) -> object: ...


def from_dataclass(*, value):
    if isinstance(value, type) or not is_dataclass(value):
        raise TypeError("Expected a dataclass instance")
    active = set()

    def project(item):
        declaration = is_dataclass(item) and not isinstance(item, type)
        if not declaration and not isinstance(item, (list, tuple, dict)):
            return item
        identity = id(item)
        if identity in active:
            raise ValueError("Cyclic dataclass value")
        active.add(identity)
        try:
            if declaration:
                return {
                    field.name: project(getattr(item, field.name))
                    for field in fields(item)
                }
            if isinstance(item, dict):
                return {name: project(child) for name, child in item.items()}
            return [project(child) for child in item]
        finally:
            active.remove(identity)

    return Value.from_python(value=project(value))


def from_pydantic(*, value):
    from pydantic import BaseModel

    if not isinstance(value, BaseModel):
        raise TypeError("Expected a Pydantic BaseModel instance")
    return Value.from_python(value=value.model_dump(mode="python"))
