package bench

import (
	"errors"
	"fmt"
	"slices"
	"strings"
	"unicode/utf8"
)

type SourceFile struct {
	Path, Contents string
}

type Instruction struct {
	Prompt string
}

type Reference struct {
	Edits      []SourceFile
	Completion any
}

type Criterion interface{ criterion() }
type Predicate interface{ predicate() }

type Check func(Outcome) bool

type State struct{ Predicate Predicate }
type Present struct{ Path []string }

type Equals struct {
	Path     []string
	Expected any
}

func (Equals) predicate()  {}
func (Present) predicate() {}
func (State) criterion()   {}
func (Check) criterion()   {}

type TaskSpec struct {
	ID           string
	Fixture      []SourceFile
	Instruction  Instruction
	Criterion    Criterion
	AllowedFiles []string
	Reference    Reference
}

type Fact struct {
	Name  string
	Value any
}

type OutcomeSpec struct {
	ChangedFiles []string
	Verification Verification
	Response     any
	Facts        []Fact
}

type outcomeFact struct {
	name  string
	value scalar
}

type observation struct {
	changedFiles []string
	verification Verification
	response     scalar
	facts        []outcomeFact
}

type Outcome struct {
	spec     OutcomeSpec
	observed *observation
}

func NewOutcome(spec OutcomeSpec) (Outcome, error) {
	observed, err := spec.observation()
	if err != nil {
		return Outcome{}, err
	}
	spec.ChangedFiles = observed.changedFiles
	spec.Facts = slices.Clone(spec.Facts)
	return Outcome{spec: spec, observed: &observed}, nil
}

func (outcome Outcome) ChangedFiles() []string     { return slices.Clone(outcome.spec.ChangedFiles) }
func (outcome Outcome) Verification() Verification { return outcome.spec.Verification }
func (outcome Outcome) Response() any              { return outcome.spec.Response }
func (outcome Outcome) Facts() []Fact              { return slices.Clone(outcome.spec.Facts) }

func (spec OutcomeSpec) observation() (observation, error) {
	response, err := scalarFrom(spec.Response)
	if err != nil {
		return observation{}, fmt.Errorf("response: %w", err)
	}
	for _, path := range spec.ChangedFiles {
		if !utf8.ValidString(path) {
			return observation{}, errors.New("changed file path contains invalid UTF-8")
		}
	}
	facts := make([]outcomeFact, len(spec.Facts))
	for i, fact := range spec.Facts {
		value, err := scalarFrom(fact.Value)
		if err != nil {
			return observation{}, fmt.Errorf("fact %q: %w", fact.Name, err)
		}
		facts[i] = outcomeFact{name: fact.Name, value: value}
		if !utf8.ValidString(fact.Name) {
			return observation{}, errors.New("fact name contains invalid UTF-8")
		}
	}
	if !utf8.ValidString(spec.Verification.detail) {
		return observation{}, errors.New("verification detail contains invalid UTF-8")
	}
	return observation{changedFiles: slices.Clone(spec.ChangedFiles), verification: spec.Verification, response: response, facts: facts}, nil
}

type Score struct {
	Name   string
	Passed bool
}

type Issue struct {
	Field, Message string
}

type ValidationError struct {
	CaseID string
	Issues []Issue
}

func (e *ValidationError) Error() string {
	issues := make([]string, len(e.Issues))
	for i, issue := range e.Issues {
		issues[i] = issue.Field + ": " + issue.Message
	}
	return fmt.Sprintf("invalid task %q: %s", e.CaseID, strings.Join(issues, "; "))
}

type GradingError struct {
	Code, Detail string
}

func (e *GradingError) Error() string {
	return e.Code + ": " + e.Detail
}
