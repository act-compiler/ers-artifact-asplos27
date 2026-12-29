# Glenside

Glenside maps tensor programs onto hardware accelerators.
Upstream: [Glenside](https://github.com/gussmith23/glenside).

| Path       | Content                                                |
| ---------- | ------------------------------------------------------ |
| `app.rs`   | Glue between the application and the schedulers        |
| `domain/`  | Language, analysis, and cost function                  |
| `ruleset/` | Rewrite rules                                          |
| `bench/`   | Tensor programs and their input shapes                 |
| `eval/`    | Scheduler profiles                                     |
| `runner/`  | Rust program that runs the schedulers on one benchmark |

## Run

In the `devanshdvj/ers-asplos27-artifact:eval-amd64` or `:eval-arm64` image, from the root of the repository:

```bash
./evaluation/run.sh glenside applications/glenside/eval/default.yaml results/glenside_run_default
```

This runs 4 tensor programs: a matrix multiplication, two 2D convolutions, and a multilayer perceptron.
The results and the log of each benchmark go to a new folder, `results/glenside_run_default/`.
