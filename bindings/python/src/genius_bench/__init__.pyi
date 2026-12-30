from collections.abc import Callable, Sequence
from types import GenericAlias
from typing import (
    Final,
    Generic,
    Literal,
    NamedTuple,
    Protocol,
    Self,
    TypeAlias,
    final,
    overload,
)

from typing_extensions import TypeVar, disjoint_base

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

PlainValue: TypeAlias = (
    None | bool | int | float | str | list["PlainValue"] | dict[str, "PlainValue"]
)

class KernelValue(Protocol):
    """An object that converts itself to a kernel value.

    Implement `__kernel_value__` on a domain type to pass it wherever a value is accepted.
    """
    def __kernel_value__(self) -> object:
        """Returns this object as a kernel value or plain Python data."""

@disjoint_base
class Value:
    """A JSON-shaped value: null, bool, int, float, str, list, or string-keyed record.

    An `Int` never equals a `Float`, and a `Bool` never equals an `Int`.
    Match on the nested variant classes to read a value.
    """
    @staticmethod
    def from_python(*, value: object) -> ValueVariant:
        """Converts Python data to a value.

        Args:
            value: None, a bool, int, float, str, list, tuple, string-keyed dict,
                `Record`, `Value`, or an object implementing `KernelValue`.

        Returns:
            The matching variant.

        Raises:
            TypeError: The data contains an unsupported type.
            OverflowError: An integer does not fit in 64 bits.
            ValueError: The data is cyclic or nests `NESTING_LIMIT` levels or more.
        """
    @staticmethod
    def representable(*, value: object) -> bool:
        """Returns whether `from_python` would accept `value`."""
    def get(self, *, path: Sequence[str]) -> ValueVariant | None:
        """Follows record field names from this value.

        Args:
            path: Field names, outermost first.

        Returns:
            The value at the path, or None if a field is missing. A present null
            returns `Value.Null`.
        """
    def equal(self, *, other: object) -> bool:
        """Returns whether this value equals `other`, converting `other` first."""
    def to_python(self) -> PlainValue:
        """Returns this value as plain Python data."""
    @final
    class Null(Value):
        """The null value."""

        __match_args__: Final = ()
        def __new__(cls) -> Self: ...

    @final
    class Bool(Value):
        """A boolean.

        Attributes:
            value: The boolean.
        """

        __match_args__: Final = ("value",)
        def __new__(cls, *, value: bool) -> Self: ...
        @property
        def value(self) -> bool: ...

    @final
    class Int(Value):
        """A signed 64-bit integer.

        Attributes:
            value: The integer.
        """

        __match_args__: Final = ("value",)
        def __new__(cls, *, value: int) -> Self: ...
        @property
        def value(self) -> int: ...

    @final
    class Float(Value):
        """A 64-bit float.

        Attributes:
            value: The float.
        """

        __match_args__: Final = ("value",)
        def __new__(cls, *, value: float) -> Self: ...
        @property
        def value(self) -> float: ...

    @final
    class String(Value):
        """A string.

        Attributes:
            value: The string.
        """

        __match_args__: Final = ("value",)
        def __new__(cls, *, value: str) -> Self: ...
        @property
        def value(self) -> str: ...

    @final
    class List(Value):
        """An ordered list.

        Attributes:
            items: The items, in order.
        """

        __match_args__: Final = ("items",)
        def __new__(cls, *, items: Sequence[object]) -> Self: ...
        @property
        def items(self) -> tuple[ValueVariant, ...]: ...

    @final
    class Record(Value):
        """Named fields. When a name repeats, the first field wins on lookup.

        Attributes:
            fields: Name and value pairs, in order.
        """

        __match_args__: Final = ("fields",)
        def __new__(cls, *, fields: Sequence[tuple[str, object]]) -> Self: ...
        @property
        def fields(self) -> tuple[tuple[str, ValueVariant], ...]: ...

ValueVariant: TypeAlias = (
    Value.Null
    | Value.Bool
    | Value.Int
    | Value.Float
    | Value.String
    | Value.List
    | Value.Record
)

@final
class Record:
    """A record that keeps its fields in order, duplicate names included.

    Use it where a dict would lose order or duplicates.

    Attributes:
        fields: Name and value pairs, in order.
    """
    def __new__(cls, *, fields: Sequence[tuple[str, object]]) -> Self: ...
    @property
    def fields(self) -> tuple[tuple[str, ValueVariant], ...]: ...
    def __kernel_value__(self) -> Value.Record:
        """Returns this record as a `Value.Record`."""
    def to_python(self) -> dict[str, PlainValue]:
        """Returns the record as a dict. The first field wins for a repeated name."""

@disjoint_base
class Predicate:
    """An assertion over an observation. Every criterion compiles to one.

    Paths are record field names from the observation root, outermost first.
    """
    def holds(self, *, observation: object) -> bool:
        """Returns whether the predicate holds for `observation`, converting it first."""
    def to_python(self) -> dict[str, PlainValue]:
        """Returns the predicate as plain Python data."""
    @final
    class Present(Predicate):
        """Holds when the path exists and is not null.

        Attributes:
            path: The field names to follow.
        """

        __match_args__: Final = ("path",)
        def __new__(cls, *, path: Sequence[str]) -> Self: ...
        @property
        def path(self) -> tuple[str, ...]: ...

    @final
    class Equals(Predicate):
        """Holds when the value at the path equals `expected`.

        Attributes:
            path: The field names to follow.
            expected: The required value.
        """

        __match_args__: Final = ("path", "expected")
        def __new__(cls, *, path: Sequence[str], expected: object) -> Self: ...
        @property
        def path(self) -> tuple[str, ...]: ...
        @property
        def expected(self) -> ValueVariant: ...

    @final
    class Within(Predicate):
        """Holds when the path is a list whose every item is in `allowed`.

        Attributes:
            path: The field names to follow.
            allowed: The permitted items.
        """

        __match_args__: Final = ("path", "allowed")
        def __new__(cls, *, path: Sequence[str], allowed: Sequence[object]) -> Self: ...
        @property
        def path(self) -> tuple[str, ...]: ...
        @property
        def allowed(self) -> tuple[ValueVariant, ...]: ...

    @final
    class Contains(Predicate):
        """Holds when the path is a list containing `item`.

        Attributes:
            path: The field names to follow.
            item: The required item.
        """

        __match_args__: Final = ("path", "item")
        def __new__(cls, *, path: Sequence[str], item: object) -> Self: ...
        @property
        def path(self) -> tuple[str, ...]: ...
        @property
        def item(self) -> ValueVariant: ...

    @final
    class Words(Predicate):
        """Holds when the path is a string whose word count is within the bounds.

        Attributes:
            path: The field names to follow.
            min_words: The fewest words allowed.
            max_words: The most words allowed.
        """

        __match_args__: Final = ("path", "min_words", "max_words")
        def __new__(
            cls, *, path: Sequence[str], min_words: int, max_words: int
        ) -> Self: ...
        @property
        def path(self) -> tuple[str, ...]: ...
        @property
        def min_words(self) -> int: ...
        @property
        def max_words(self) -> int: ...

    @final
    class All(Predicate):
        """Holds when every named check holds.

        Attributes:
            checks: Name and predicate pairs.
        """

        __match_args__: Final = ("checks",)
        def __new__(cls, *, checks: Sequence[tuple[str, Predicate]]) -> Self: ...
        @property
        def checks(self) -> tuple[tuple[str, PredicateVariant], ...]: ...

    @final
    class Any(Predicate):
        """Holds when at least one named check holds.

        Attributes:
            checks: Name and predicate pairs.
        """

        __match_args__: Final = ("checks",)
        def __new__(cls, *, checks: Sequence[tuple[str, Predicate]]) -> Self: ...
        @property
        def checks(self) -> tuple[tuple[str, PredicateVariant], ...]: ...

    @final
    class Not(Predicate):
        """Holds when `check` does not.

        Attributes:
            check: The negated predicate.
        """

        __match_args__: Final = ("check",)
        def __new__(cls, *, check: Predicate) -> Self: ...
        @property
        def check(self) -> PredicateVariant: ...

PredicateVariant: TypeAlias = (
    Predicate.Present
    | Predicate.Equals
    | Predicate.Within
    | Predicate.Contains
    | Predicate.Words
    | Predicate.All
    | Predicate.Any
    | Predicate.Not
)

@disjoint_base
class Verification:
    """What verification found.

    Typed so a harness fault never reads as a failed candidate.

    Attributes:
        status: The snake_case status name used in observations.
    """
    @property
    def status(
        self,
    ) -> Literal[
        "unchecked",
        "passed",
        "failed",
        "invalid_submission",
        "timed_out",
        "harness_error",
    ]: ...
    def to_python(self) -> dict[str, PlainValue]:
        """Returns the verification as plain Python data."""
    @final
    class Unchecked(Verification):
        """The task has no verifier, or it was not run."""

        __match_args__: Final = ()
        def __new__(cls) -> Self: ...
        @property
        def status(self) -> Literal["unchecked"]: ...

    @final
    class Passed(Verification):
        """The verifier ran and the candidate passed."""

        __match_args__: Final = ()
        def __new__(cls) -> Self: ...
        @property
        def status(self) -> Literal["passed"]: ...

    @final
    class Failed(Verification):
        """The verifier ran and the candidate failed."""

        __match_args__: Final = ()
        def __new__(cls) -> Self: ...
        @property
        def status(self) -> Literal["failed"]: ...

    @final
    class InvalidSubmission(Verification):
        """The candidate's submission was missing or malformed."""

        __match_args__: Final = ()
        def __new__(cls) -> Self: ...
        @property
        def status(self) -> Literal["invalid_submission"]: ...

    @final
    class TimedOut(Verification):
        """The verifier exceeded its timeout."""

        __match_args__: Final = ()
        def __new__(cls) -> Self: ...
        @property
        def status(self) -> Literal["timed_out"]: ...

    @final
    class HarnessError(Verification):
        """The verification harness itself failed. Grading raises `GradingError`.

        Attributes:
            detail: What the harness reported.
        """

        __match_args__: Final = ("detail",)
        def __new__(cls, *, detail: str) -> Self: ...
        @property
        def status(self) -> Literal["harness_error"]: ...
        @property
        def detail(self) -> str: ...

VerificationVariant: TypeAlias = (
    Verification.Unchecked
    | Verification.Passed
    | Verification.Failed
    | Verification.InvalidSubmission
    | Verification.TimedOut
    | Verification.HarnessError
)

@final
class Outcome:
    """What the harness observed after a candidate ran.

    Args:
        changed_files: Paths the candidate changed.
        verification: The verification result.
        response: The candidate's structured response.
        facts: Other named observations, such as a tool trace or environment state.

    Raises:
        ValueError: The response or a fact nests `NESTING_LIMIT` - 1 levels or more.
    """
    def __new__(
        cls,
        *,
        changed_files: Sequence[str],
        verification: Verification,
        response: object,
        facts: Sequence[tuple[str, object]],
    ) -> Self: ...
    @property
    def changed_files(self) -> tuple[str, ...]: ...
    @property
    def verification(self) -> VerificationVariant: ...
    @property
    def response(self) -> ValueVariant: ...
    @property
    def facts(self) -> tuple[tuple[str, ValueVariant], ...]: ...
    def observation(self) -> ValueVariant:
        """Returns the record predicates read.

        Its fields are `changed_files`, `verification`, `response`, then each fact.
        """
    def to_python(self) -> dict[str, PlainValue]:
        """Returns the outcome as plain Python data."""

@disjoint_base
class Assessment:
    """A predicate's result over an observation, keeping what it saw.

    Constructing `Assessment` evaluates the predicate. An `All` predicate becomes
    an `Assessment.All` of named parts; any other becomes an `Assessment.Check`.

    Args:
        predicate: The predicate to evaluate.
        observation: The data to evaluate it against.
    """
    def __new__(cls, *, predicate: Predicate, observation: object) -> Assessment: ...
    def passed(self) -> bool:
        """Returns whether the assessment holds."""
    def observed(self) -> ValueVariant | None:
        """Returns the value a single check read, or None for `All` or a missing path."""
    def scores(self) -> tuple[tuple[str, bool], ...]:
        """Returns one score per named check, or a single `passed` score for a lone check."""
    def to_python(self) -> dict[str, PlainValue]:
        """Returns the assessment as plain Python data."""
    @final
    class Check(Assessment):
        """One predicate evaluated against an observation.

        Attributes:
            predicate: The evaluated predicate.
            observation: The observation it read.
        """

        __match_args__: Final = ("predicate", "observation")
        def __new__(cls, *, predicate: Predicate, observation: object) -> Self: ...
        @property
        def predicate(self) -> PredicateVariant: ...
        @property
        def observation(self) -> ValueVariant: ...

    @final
    class All(Assessment):
        """Named assessments that pass only when every one passes.

        Attributes:
            checks: Name and assessment pairs.
        """

        __match_args__: Final = ("checks",)
        def __new__(cls, *, checks: Sequence[tuple[str, Assessment]]) -> Self: ...
        @property
        def checks(self) -> tuple[tuple[str, AssessmentVariant], ...]: ...

AssessmentVariant: TypeAlias = Assessment.Check | Assessment.All

@final
class SourceFile:
    """A named text file.

    Attributes:
        path: A relative path of ASCII letters, digits, `_`, `-`, and `.`.
        contents: The file's text.
    """
    def __new__(cls, *, path: str, contents: str) -> Self: ...
    @property
    def path(self) -> str: ...
    @property
    def contents(self) -> str: ...
    def to_python(self) -> dict[str, PlainValue]:
        """Returns the file as plain Python data."""

@final
class Instruction:
    """The prompt given to the candidate.

    Attributes:
        prompt: The prompt text.
    """
    def __new__(cls, *, prompt: str) -> Self: ...
    @property
    def prompt(self) -> str: ...
    def to_python(self) -> dict[str, PlainValue]:
        """Returns the instruction as plain Python data."""

@final
class Verifier:
    """A private executable check run on files the candidate produced.

    Attributes:
        inputs: Fixture paths the verifier reads from the candidate's workspace.
        files: Private files for the verifier, hidden from the candidate.
        tools: Files for the verifier that the candidate also sees.
        command: The program and arguments to run.
        stdin: Text written to the command's standard input.
        timeout_seconds: The longest the command may run.
    """
    def __new__(
        cls,
        *,
        inputs: Sequence[str],
        files: Sequence[SourceFile],
        tools: Sequence[SourceFile],
        command: Sequence[str],
        stdin: str,
        timeout_seconds: int,
    ) -> Self: ...
    @property
    def inputs(self) -> tuple[str, ...]: ...
    @property
    def files(self) -> tuple[SourceFile, ...]: ...
    @property
    def tools(self) -> tuple[SourceFile, ...]: ...
    @property
    def command(self) -> tuple[str, ...]: ...
    @property
    def stdin(self) -> str: ...
    @property
    def timeout_seconds(self) -> int: ...
    def to_python(self) -> dict[str, PlainValue]:
        """Returns the verifier as plain Python data."""

@final
class TextRule:
    """A word-count bound on one text field of the response.

    Attributes:
        field: The response field holding the text.
        min_words: The fewest words allowed.
        max_words: The most words allowed.
    """
    def __new__(cls, *, field: str, min_words: int, max_words: int) -> Self: ...
    @property
    def field(self) -> str: ...
    @property
    def min_words(self) -> int: ...
    @property
    def max_words(self) -> int: ...
    def to_python(self) -> dict[str, PlainValue]:
        """Returns the rule as plain Python data."""

@final
class Rubric:
    """Expected response fields plus an optional text rule.

    Attributes:
        expected: Field names and the values they must equal.
        text_rule: A word-count rule for another field, or None.
    """
    def __new__(
        cls, *, expected: Sequence[tuple[str, object]], text_rule: TextRule | None
    ) -> Self: ...
    @property
    def expected(self) -> tuple[tuple[str, ValueVariant], ...]: ...
    @property
    def text_rule(self) -> TextRule | None: ...
    def to_python(self) -> dict[str, PlainValue]:
        """Returns the rubric as plain Python data."""

@disjoint_base
class Criterion:
    """A declarative success condition.

    Unlike a check function, it can be exported with `to_python` and compared
    by value.
    """
    def condition(self) -> PredicateVariant:
        """Returns the predicate this criterion grades correctness with."""
    def to_python(self) -> dict[str, PlainValue]:
        """Returns the criterion as plain Python data."""
    @final
    class Code(Criterion):
        """Correct when the verifier reports that the candidate's files pass.

        Attributes:
            verifier: The private check to run.
        """

        __match_args__: Final = ("verifier",)
        def __new__(cls, *, verifier: Verifier) -> Self: ...
        @property
        def verifier(self) -> Verifier: ...

    @final
    class Answer(Criterion):
        """Correct when the structured response satisfies the rubric.

        Attributes:
            rubric: The expected fields and text rule.
        """

        __match_args__: Final = ("rubric",)
        def __new__(cls, *, rubric: Rubric) -> Self: ...
        @property
        def rubric(self) -> Rubric: ...

    @final
    class State(Criterion):
        """Correct when the predicate holds over the whole observation.

        Attributes:
            predicate: The predicate over the observation.
        """

        __match_args__: Final = ("predicate",)
        def __new__(cls, *, predicate: Predicate) -> Self: ...
        @property
        def predicate(self) -> PredicateVariant: ...

CriterionVariant: TypeAlias = Criterion.Code | Criterion.Answer | Criterion.State

@final
class Reference:
    """A known-good answer, used to check that a task can be passed.

    Attributes:
        edits: Files as a correct candidate would leave them.
        completion: A correct response.
    """
    def __new__(cls, *, edits: Sequence[SourceFile], completion: object) -> Self: ...
    @property
    def edits(self) -> tuple[SourceFile, ...]: ...
    @property
    def completion(self) -> ValueVariant: ...
    def to_python(self) -> dict[str, PlainValue]:
        """Returns the reference as plain Python data."""

@final
class Case:
    """The public part of a task: what a candidate may see.

    Attributes:
        case_id: The task ID.
        prompt: The prompt.
        files: Fixture files and any verifier tools, never private checks or the reference.
    """
    @property
    def case_id(self) -> str: ...
    @property
    def prompt(self) -> str: ...
    @property
    def files(self) -> tuple[SourceFile, ...]: ...
    def to_python(self) -> dict[str, PlainValue]:
        """Returns the case as plain Python data."""

@final
class Issue:
    """One problem in a task declaration.

    Attributes:
        field: The declaration field at fault, such as `reference.edits`.
        message: What is wrong with it.
    """
    @property
    def field(self) -> str: ...
    @property
    def message(self) -> str: ...
    def to_python(self) -> dict[str, PlainValue]:
        """Returns the issue as plain Python data."""

class ValidationError(ValueError):
    """A rejected task declaration.

    Attributes:
        case_id: The task ID, when one was declared.
        issues: Every problem found.
    """

    case_id: str | None
    issues: tuple[Issue, ...]

class GradingError(RuntimeError):
    """A harness fault that prevents grading, distinct from an incorrect candidate.

    Attributes:
        failure: A stable name for the failure.
        detail: What the harness reported.
    """

    failure: Literal["verification_harness_error"]
    detail: str

class CheckOutcome(NamedTuple):
    """The outcome passed to a check function, as plain Python data.

    Lists and tuples both arrive as lists, and records as dicts.

    Attributes:
        changed_files: Paths the candidate changed.
        verification: The verification result.
        response: The candidate's response.
        facts: Other named observations.
    """

    changed_files: tuple[str, ...]
    verification: VerificationVariant
    response: PlainValue
    facts: tuple[tuple[str, PlainValue], ...]

_Callback: TypeAlias = Callable[[CheckOutcome], bool]
_TaskCriterion = TypeVar(
    "_TaskCriterion", covariant=True, default=CriterionVariant | _Callback
)

@final
class Task(Generic[_TaskCriterion]):
    """A validated task declaration.

    A task holds an instruction, fixture files, a criterion, the files the
    candidate may change, and a reference answer.

    The criterion is a declarative `Criterion`, or a check function that takes a
    `CheckOutcome` and returns a bool. A task with a check function compares by
    identity and cannot be exported with `to_python`.

    Args:
        id: Lowercase letters, digits, and hyphens, starting with a letter.
        fixture: The files the candidate starts with.
        instruction: The prompt.
        criterion: What decides correctness.
        allowed_files: The paths the candidate may change.
        reference: A known-good answer.

    Raises:
        ValidationError: The declaration is invalid. `issues` lists every problem.
        TypeError: `criterion` is neither a `Criterion` nor callable.
    """
    @overload
    def __new__(
        cls,
        *,
        id: str,
        fixture: Sequence[SourceFile],
        instruction: Instruction,
        criterion: Criterion,
        allowed_files: Sequence[str],
        reference: Reference,
    ) -> Task[CriterionVariant]: ...
    @overload
    def __new__(
        cls,
        *,
        id: str,
        fixture: Sequence[SourceFile],
        instruction: Instruction,
        criterion: _Callback,
        allowed_files: Sequence[str],
        reference: Reference,
    ) -> Task[_Callback]: ...
    @property
    def id(self) -> str: ...
    @property
    def fixture(self) -> tuple[SourceFile, ...]: ...
    @property
    def instruction(self) -> Instruction: ...
    @property
    def criterion(self) -> _TaskCriterion: ...
    @property
    def allowed_files(self) -> tuple[str, ...]: ...
    @property
    def reference(self) -> Reference: ...
    def checks(self) -> Verifier | None:
        """Returns the verifier of a `Code` criterion, or None."""
    def project(self) -> Case:
        """Returns the public case, leaving out private checks and the reference."""
    def assess(self, *, outcome: Outcome) -> AssessmentVariant:
        """Assesses correctness and scope, keeping the observation behind each check.

        Args:
            outcome: What the harness observed.

        Returns:
            An `Assessment.All` with `correctness` and `scope` parts.

        Raises:
            GradingError: Verification reported a harness error.
            Exception: Whatever a check function raises.
        """
    def grade(self, *, outcome: Outcome) -> tuple[tuple[str, bool], ...]:
        """Returns the correctness and scope scores, in that order.

        Args:
            outcome: What the harness observed.

        Raises:
            GradingError: Verification reported a harness error.
            Exception: Whatever a check function raises.
        """
    def grade_reference(
        self, *, verification: Verification
    ) -> tuple[tuple[str, bool], ...]:
        """Grades the reference answer under `verification`.

        Raises:
            GradingError: `verification` is a harness error.
        """
    def to_python(self) -> dict[str, PlainValue]:
        """Returns the task as plain Python data.

        Raises:
            TypeError: The criterion is a check function.
        """
    def __class_getitem__(cls, key: object) -> GenericAlias: ...

REQUIRED_SCORES: Final[tuple[str, str]]
NESTING_LIMIT: Final[int]

def version() -> str:
    """Returns the installed core's version."""

def source_hash() -> str:
    """Returns a SHA-256 of the core's source, identifying the compiled grading policy."""

def from_dataclass(*, value: object) -> ValueVariant:
    """Converts a dataclass instance to a `Value.Record`, field by field."""

def from_pydantic(*, value: object) -> ValueVariant:
    """Converts a Pydantic 2 model to a `Value.Record`, field by field."""
