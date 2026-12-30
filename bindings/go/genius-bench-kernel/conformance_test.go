//go:build genius_bench_source

package bench_test

import (
	"encoding/json"
	"errors"
	"os"
	"reflect"
	"testing"

	bench "github.com/shaquan1228/genius-bench/bindings/go/genius-bench-kernel"
)

type conformanceCase struct {
	Name string
	Task struct {
		ID        string
		Fixture   [][2]string
		Criterion struct {
			State struct{ Predicate conformancePredicate }
		}
		AllowedFiles []string `json:"allowed_files"`
		Reference    struct {
			Edits      [][2]string
			Completion any
		}
	}
	Outcome struct {
		ChangedFiles []string `json:"changed_files"`
		Verification any
		Response     any
		Facts        [][2]any
	}
	Expect map[string]any
}

type conformancePredicate struct {
	Present *bench.Present
	Equals  *bench.Equals
}

func (p conformancePredicate) build(t *testing.T) bench.Predicate {
	t.Helper()
	switch {
	case p.Present != nil:
		return *p.Present
	case p.Equals != nil:
		return *p.Equals
	default:
		t.Fatal("basic.json may only use Present and Equals")
		return nil
	}
}

func conformanceFiles(pairs [][2]string) []bench.SourceFile {
	files := make([]bench.SourceFile, len(pairs))
	for i, pair := range pairs {
		files[i] = bench.SourceFile{Path: pair[0], Contents: pair[1]}
	}
	return files
}

func conformanceVerification(t *testing.T, node any) bench.Verification {
	t.Helper()
	if fields, ok := node.(map[string]any); ok {
		return bench.HarnessError(fields["HarnessError"].(string))
	}
	build, ok := map[any]func() bench.Verification{
		"Unchecked":         bench.Unchecked,
		"Passed":            bench.Passed,
		"Failed":            bench.Failed,
		"InvalidSubmission": bench.InvalidSubmission,
		"TimedOut":          bench.TimedOut,
	}[node]
	if !ok {
		t.Fatalf("unknown verification %v", node)
	}
	return build()
}

func (c conformanceCase) result(t *testing.T) map[string]any {
	t.Helper()
	task, err := bench.NewTask(bench.TaskSpec{
		ID:           c.Task.ID,
		Fixture:      conformanceFiles(c.Task.Fixture),
		Instruction:  bench.Instruction{Prompt: "observe"},
		Criterion:    bench.State{Predicate: c.Task.Criterion.State.Predicate.build(t)},
		AllowedFiles: c.Task.AllowedFiles,
		Reference:    bench.Reference{Edits: conformanceFiles(c.Task.Reference.Edits), Completion: c.Task.Reference.Completion},
	})
	var validation *bench.ValidationError
	if errors.As(err, &validation) {
		issues := make([]any, len(validation.Issues))
		for i, issue := range validation.Issues {
			issues[i] = []any{issue.Field, issue.Message}
		}
		return map[string]any{"issues": issues}
	}
	if err != nil {
		t.Fatal(err)
	}
	facts := make([]bench.Fact, len(c.Outcome.Facts))
	for i, fact := range c.Outcome.Facts {
		facts[i] = bench.Fact{Name: fact[0].(string), Value: fact[1]}
	}
	scores, err := task.Grade(newOutcome(t, bench.OutcomeSpec{
		ChangedFiles: c.Outcome.ChangedFiles,
		Verification: conformanceVerification(t, c.Outcome.Verification),
		Response:     c.Outcome.Response,
		Facts:        facts,
	}))
	var grading *bench.GradingError
	if errors.As(err, &grading) {
		return map[string]any{"harness_error": grading.Detail}
	}
	if err != nil {
		t.Fatal(err)
	}
	rows := make([]any, len(scores))
	for i, score := range scores {
		rows[i] = []any{score.Name, score.Passed}
	}
	return map[string]any{"scores": rows}
}

func TestConformance(t *testing.T) {
	contents, err := os.ReadFile("../../../conformance/basic.json")
	if err != nil {
		t.Fatal(err)
	}
	var cases []conformanceCase
	if err := json.Unmarshal(contents, &cases); err != nil {
		t.Fatal(err)
	}
	if len(cases) == 0 {
		t.Fatal("no conformance cases")
	}
	for _, c := range cases {
		t.Run(c.Name, func(t *testing.T) {
			if got := c.result(t); !reflect.DeepEqual(got, c.Expect) {
				t.Fatalf("got %v, want %v", got, c.Expect)
			}
		})
	}
}
