# schedulers

The schedulers that choose which rewrites to apply, and the harness that evaluates them.

| Folder          | Contents                                             | `kind` in a profile |
| --------------- | ---------------------------------------------------- | ------------------- |
| `backoff/`      | Backoff, egg's `BackoffScheduler`                    | `backoff`           |
| `ceres/`        | ERS (Online), and the recording of its decisions     | `ceres`             |
| `ceres_policy/` | ERS (Learned)                                        | `ceres-policy`      |
| `mcts-geb/`     | MCTS-GEB                                             | `mcts-geb`          |
| `random/`       | Random                                               | `random`            |
| `model_io/`     | E-graph features, and the client of the model server |                     |
| `api/`          | The `Domain` and `Scheduler` traits                  |                     |
| `eval/`         | Runs the schedulers of a profile, writes the rows    |                     |

## Adding an application

- `Domain`: implement this trait for the language, analysis, and cost function, as `applications/math/app.rs` does.
- `load_schedulers`: reads a profile such as `applications/math/eval/default.yaml`.
- `Arm::evaluate`: runs one scheduler of the profile on an e-graph.
- `append_jsonl`: writes the result as one row.
- `applications/math/runner/src/runner.rs` puts these steps together.

## Adding a scheduler

- `Scheduler`: implement this trait, whose `run` returns the final e-graph.
- `build_scheduler` in `eval/lib.rs`: give the scheduler a `kind`.
