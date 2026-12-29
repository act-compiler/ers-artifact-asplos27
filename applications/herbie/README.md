# Herbie

Herbie rewrites floating-point expressions to make them more accurate.
Upstream: [Herbie](https://github.com/herbie-fp/herbie).

| Path       | Content                                         |
| ---------- | ----------------------------------------------- |
| `app.rs`   | Glue between the application and the schedulers |
| `domain/`  | Language, analysis, and cost function           |
| `ruleset/` | One folder per ruleset                          |
| `bench/`   | Floating-point expressions                      |
| `eval/`    | Scheduler profiles                              |
| `runner/`  | Herbie, which calls the schedulers              |

## Run

In the `devanshdvj/ers-asplos27-artifact:eval-amd64` image, from the root of the repository:

```bash
./evaluation/run-herbie.sh enumo applications/herbie/eval/default.yaml results/herbie_run_default
```

This runs 28 floating-point expressions with the `enumo` ruleset.
The results and the log of each benchmark go to a new folder, `results/herbie_run_default/`.
