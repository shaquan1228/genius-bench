from dataclasses import fields, is_dataclass
from typing import NamedTuple, Protocol

from ._native import (
    _LocalDeclaration,
    Assessment,
    Case,
    Criterion,
    SourceFile,
    GradingError,
    Instruction,
    Issue,
    NESTING_LIMIT,
    Outcome,
    Predicate,
    Record,
    Reference,
    REQUIRED_SCORES,
    Rubric,
    Task,
    TextRule,
    ValidationError,
    Value,
    Verification,
    Verifier,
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
    "LocalTask",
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


class LocalTask:
    __slots__ = ("_declaration", "_check")

    def __init__(self, *, id, fixture, instruction, check, allowed_files, reference):
        if not callable(check):
            raise TypeError("check must be callable")
        self._declaration = _LocalDeclaration(
            id=id,
            fixture=fixture,
            instruction=instruction,
            allowed_files=allowed_files,
            reference=reference,
        )
        self._check = check

    def project(self):
        return self._declaration.project()

    def _evaluate(self, outcome):
        return self._check(
            CheckOutcome(
                outcome.changed_files,
                outcome.verification,
                outcome.response.to_python(),
                tuple((name, value.to_python()) for name, value in outcome.facts),
            )
        )

    def assess(self, *, outcome):
        return self._declaration.assess(outcome, self._evaluate)

    def grade(self, *, outcome):
        return self.assess(outcome=outcome).scores()

    def grade_reference(self, *, verification):
        return self.grade(outcome=self._declaration.reference_outcome(verification))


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
