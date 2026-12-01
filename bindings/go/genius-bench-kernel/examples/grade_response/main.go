package main

import (
	"fmt"
	"log"

	bench "github.com/shaquan1228/genius-bench/bindings/go/genius-bench-kernel"
)

func main() {
	task, err := bench.NewTask(bench.TaskSpec{
		ID:          "response-only",
		Instruction: bench.Instruction{Prompt: "Reply ready without editing files."},
		Criterion:   bench.State{Predicate: bench.Equals{Path: []string{"response"}, Expected: bench.String("ready")}},
		Reference:   bench.Reference{Completion: bench.String("ready")},
	})
	if err != nil {
		log.Fatal(err)
	}
	outcome, err := bench.NewOutcome(bench.OutcomeSpec{
		ChangedFiles: []string{"extra.txt"},
		Verification: bench.Unchecked(),
		Response:     bench.String("ready"),
	})
	if err != nil {
		log.Fatal(err)
	}
	scores, err := task.Grade(outcome)
	if err != nil {
		log.Fatal(err)
	}
	for _, score := range scores {
		fmt.Println(score.Name, score.Passed)
	}
}
