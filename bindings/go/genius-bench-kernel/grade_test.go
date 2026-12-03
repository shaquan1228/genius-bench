package bench_test

import (
	"errors"
	"runtime"
	"slices"
	"strings"
	"testing"

	bench "github.com/shaquan1228/genius-bench/bindings/go/genius-bench-kernel"
)

func declaration(path string) bench.TaskSpec {
	return bench.TaskSpec{
		ID:          "installed",
		Instruction: bench.Instruction{Prompt: "observe"},
		Criterion:   bench.State{Predicate: bench.Present{Path: []string{path}}},
		Reference:   bench.Reference{Completion: true},
	}
}

func newTask(t *testing.T, spec bench.TaskSpec) *bench.Task {
	t.Helper()
	task, err := bench.NewTask(spec)
	if err != nil {
		t.Fatal(err)
	}
	return task
}

func newOutcome(t *testing.T, spec bench.OutcomeSpec) bench.Outcome {
	t.Helper()
	outcome, err := bench.NewOutcome(spec)
	if err != nil {
		t.Fatal(err)
	}
	return outcome
}

func checkScores(t *testing.T, scores []bench.Score, err error, correctness, scope bool) {
	t.Helper()
	want := []bench.Score{{Name: "correctness", Passed: correctness}, {Name: "scope", Passed: scope}}
	if err != nil || !slices.Equal(scores, want) {
		t.Fatalf("got (%v, %v), want (%v, nil)", scores, err, want)
	}
}

func TestGradeAndGradeReference(t *testing.T) {
	task := newTask(t, declaration("response"))
	outcome := newOutcome(t, bench.OutcomeSpec{Response: true, Verification: bench.Unchecked()})
	scores, err := task.Grade(outcome)
	checkScores(t, scores, err, true, true)
	scores, err = task.GradeReference(bench.Unchecked())
	checkScores(t, scores, err, true, true)

	for _, tc := range []struct {
		name               string
		outcome            bench.OutcomeSpec
		correctness, scope bool
	}{
		{"out of scope edit", bench.OutcomeSpec{Response: true, ChangedFiles: []string{"unexpected.txt"}}, true, false},
		{"null response", bench.OutcomeSpec{Response: nil}, false, true},
		{"false is present", bench.OutcomeSpec{Response: false}, true, true},
	} {
		t.Run(tc.name, func(t *testing.T) {
			got, err := task.Grade(newOutcome(t, tc.outcome))
			checkScores(t, got, err, tc.correctness, tc.scope)
		})
	}
}

func TestGradingUsesConstructionSnapshots(t *testing.T) {
	path := []string{"verified"}
	allocName := strings.Clone("answer.txt")
	allowed := []string{allocName}
	edits := []bench.SourceFile{{Path: allocName, Contents: "reference"}}
	spec := declaration("unused")
	spec.Criterion = bench.State{Predicate: bench.Present{Path: path}}
	spec.Fixture = []bench.SourceFile{{Path: allocName, Contents: "start"}}
	spec.AllowedFiles = allowed
	spec.Reference.Edits = edits
	task := *newTask(t, spec)
	changed := []string{allocName}
	facts := []bench.Fact{{Name: "verified", Value: false}}
	outcome := newOutcome(t, bench.OutcomeSpec{ChangedFiles: changed, Facts: facts})
	path[0], allowed[0], changed[0], edits[0].Path, facts[0].Name = "gone", "gone", "gone", "gone", "gone"
	runtime.GC()
	scores, err := task.Grade(outcome)
	checkScores(t, scores, err, true, true)
	scores, err = task.GradeReference(bench.Unchecked())
	checkScores(t, scores, err, false, true)
}

func TestValidationAtTaskConstruction(t *testing.T) {
	spec := declaration("response")
	spec.AllowedFiles = []string{"/outside"}
	task, err := bench.NewTask(spec)
	var failure *bench.ValidationError
	want := []bench.Issue{{Field: "allowed_files", Message: "Invalid path"}}
	if task != nil || !errors.As(err, &failure) || failure.CaseID != spec.ID || !slices.Equal(failure.Issues, want) {
		t.Fatalf("NewTask = (%v, %#v), want validation error for %q with %v", task, err, spec.ID, want)
	}
}

func TestHarnessError(t *testing.T) {
	task := newTask(t, declaration("response"))
	const detail = "worker exited\x00early — 検証"
	verification := bench.HarnessError(detail)
	outcome := newOutcome(t, bench.OutcomeSpec{Verification: verification})
	for _, grade := range []func() ([]bench.Score, error){
		func() ([]bench.Score, error) { return task.Grade(outcome) },
		func() ([]bench.Score, error) { return task.GradeReference(verification) },
	} {
		scores, err := grade()
		var failure *bench.GradingError
		if scores != nil || !errors.As(err, &failure) || failure.Code != "verification_harness_error" || failure.Detail != detail {
			t.Fatalf("got (%v, %#v), want typed harness error with original detail", scores, err)
		}
	}
}

func TestInvalidUTF8AtConstruction(t *testing.T) {
	spec := declaration("response")
	spec.Instruction.Prompt = "\xff"
	if task, err := bench.NewTask(spec); task != nil || err == nil {
		t.Fatalf("NewTask = (%v, %v), want conversion error", task, err)
	}
	for _, spec := range []bench.OutcomeSpec{
		{ChangedFiles: []string{"bad\xff"}},
		{Facts: []bench.Fact{{Name: "\xff"}}},
		{Verification: bench.HarnessError("\xff")},
	} {
		if _, err := bench.NewOutcome(spec); err == nil {
			t.Fatalf("NewOutcome(%+v) accepted invalid UTF-8", spec)
		}
	}
}

func TestRequiresTaskAndOutcomeConstruction(t *testing.T) {
	if _, err := (&bench.Task{}).GradeReference(bench.Unchecked()); err == nil {
		t.Fatal("uninitialized task accepted")
	}
	if _, err := newTask(t, declaration("response")).Grade(bench.Outcome{}); err == nil {
		t.Fatal("uninitialized outcome accepted")
	}
}

func TestEqualsTextFact(t *testing.T) {
	spec := declaration("response")
	const expected = "café\x00ready"
	spec.Criterion = bench.State{Predicate: &bench.Equals{Path: []string{"status"}, Expected: expected}}
	task := newTask(t, spec)
	for _, tc := range []struct {
		facts []bench.Fact
		pass  bool
	}{
		{[]bench.Fact{{Name: "status", Value: expected}}, true},
		{[]bench.Fact{{Name: "status", Value: "ready"}}, false},
		{nil, false},
	} {
		scores, err := task.Grade(newOutcome(t, bench.OutcomeSpec{Facts: tc.facts}))
		checkScores(t, scores, err, tc.pass, true)
	}
	spec.Criterion = bench.State{Predicate: bench.Equals{Path: []string{"response"}, Expected: expected}}
	spec.Reference.Completion = expected
	scores, err := newTask(t, spec).GradeReference(bench.Unchecked())
	checkScores(t, scores, err, true, true)
	if _, err := bench.NewOutcome(bench.OutcomeSpec{Response: "\xff"}); err == nil {
		t.Fatal("accepted invalid UTF-8 response")
	}
}

func TestRejectsUnsupportedValuesAtConstruction(t *testing.T) {
	spec := declaration("response")
	spec.Reference.Completion = 7
	if _, err := bench.NewTask(spec); err == nil {
		t.Fatal("accepted integer completion")
	}
	spec.Reference.Completion = nil
	spec.Criterion = bench.State{Predicate: bench.Equals{Path: []string{"response"}, Expected: []string{"ready"}}}
	if _, err := bench.NewTask(spec); err == nil {
		t.Fatal("accepted list expectation")
	}
	if _, err := bench.NewOutcome(bench.OutcomeSpec{Facts: []bench.Fact{{Name: "status", Value: map[string]string{}}}}); err == nil {
		t.Fatal("accepted map fact")
	}
}

func TestCheckReceivesOutcome(t *testing.T) {
	spec := declaration("unused")
	spec.Reference.Completion = "ready"
	calls := 0
	var seen bench.Outcome
	spec.Criterion = bench.Check(func(outcome bench.Outcome) bool {
		calls++
		seen = outcome
		return outcome.Response() == "ready"
	})
	spec.AllowedFiles = []string{"allowed"}
	task := newTask(t, spec)
	facts := []bench.Fact{{Name: "built", Value: true}}
	observed := newOutcome(t, bench.OutcomeSpec{ChangedFiles: []string{"extra.txt"}, Response: "ready", Facts: facts, Verification: bench.Passed()})
	scores, err := task.Grade(observed)
	checkScores(t, scores, err, true, false)
	if !slices.Equal(seen.ChangedFiles(), []string{"extra.txt"}) || !slices.Equal(seen.Facts(), facts) || seen.Verification() != bench.Passed() {
		t.Fatalf("check saw %v %v %v", seen.ChangedFiles(), seen.Facts(), seen.Verification())
	}
	scores, err = task.GradeReference(bench.Unchecked())
	checkScores(t, scores, err, true, true)
	scores, err = task.Grade(newOutcome(t, bench.OutcomeSpec{Response: false}))
	checkScores(t, scores, err, false, true)
	_, err = task.GradeReference(bench.HarnessError("offline"))
	var failure *bench.GradingError
	if !errors.As(err, &failure) || calls != 3 {
		t.Fatalf("harness failure = %v, check calls = %d", err, calls)
	}
}

func TestOutcomeAccessorsReturnCopies(t *testing.T) {
	changed := []string{"extra.txt"}
	facts := []bench.Fact{{Name: "built", Value: true}}
	outcome := newOutcome(t, bench.OutcomeSpec{ChangedFiles: changed, Facts: facts})
	changed[0], facts[0].Value = "allowed", false
	outcome.ChangedFiles()[0], outcome.Facts()[0].Value = "allowed", false
	if outcome.ChangedFiles()[0] != "extra.txt" || outcome.Facts()[0].Value != true {
		t.Fatal("outcome shares memory with its caller")
	}
}

func TestTaskRejectsUnsupportedCriteria(t *testing.T) {
	for _, criterion := range []bench.Criterion{nil, bench.Check(nil), bench.State{}, (*bench.State)(nil)} {
		spec := declaration("response")
		spec.Criterion = criterion
		if _, err := bench.NewTask(spec); err == nil {
			t.Fatalf("accepted invalid criterion %#v", criterion)
		}
	}
}
