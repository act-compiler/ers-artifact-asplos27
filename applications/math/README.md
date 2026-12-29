# Math

Math simplifies symbolic expressions with derivatives and integrals.
Upstream: [egg](https://github.com/egraphs-good/egg).

| Path       | Content                                                |
| ---------- | ------------------------------------------------------ |
| `app.rs`   | Glue between the application and the schedulers        |
| `domain/`  | Language, analysis, and cost function                  |
| `ruleset/` | Rewrite rules                                          |
| `bench/`   | Symbolic expressions                                   |
| `eval/`    | Scheduler profiles                                     |
| `runner/`  | Rust program that runs the schedulers on one benchmark |

## Run

In the `devanshdvj/ers-asplos27-artifact:eval-amd64` or `:eval-arm64` image, from the root of the repository:

```bash
./evaluation/run.sh math applications/math/eval/default.yaml results/math_run_default
```

This runs 50 symbolic expressions.
The results and the log of each benchmark go to a new folder, `results/math_run_default/`.
