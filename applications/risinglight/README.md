# RisingLight

RisingLight optimizes the query plans of a SQL database.
Upstream: [RisingLight](https://github.com/risinglightdb/risinglight).

| Path       | Content                                                |
| ---------- | ------------------------------------------------------ |
| `app.rs`   | Glue between the application and the schedulers        |
| `domain/`  | Language, analysis, and cost function                  |
| `ruleset/` | Rewrite rules                                          |
| `bench/`   | Query plans and their database schema                  |
| `eval/`    | Scheduler profiles                                     |
| `runner/`  | Rust program that runs the schedulers on one benchmark |

## Run

In the `devanshdvj/ers-asplos27-artifact:eval-amd64` or `:eval-arm64` image, from the root of the repository:

```bash
./evaluation/run.sh risinglight applications/risinglight/eval/default.yaml results/risinglight_run_default
```

This runs 22 query plans, one per TPC-H query.
The results and the log of each benchmark go to a new folder, `results/risinglight_run_default/`.
