# BoolE

BoolE recovers full adders from the Boolean netlist of a multiplier.
Upstream: [BoolE](https://github.com/Yu-Maryland/BoolE).

| Path       | Content                                                |
| ---------- | ------------------------------------------------------ |
| `app.rs`   | Glue between the application and the schedulers        |
| `domain/`  | Language, analysis, and cost function                  |
| `ruleset/` | Rewrite rules                                          |
| `bench/`   | Multiplier netlists                                    |
| `eval/`    | Scheduler profiles                                     |
| `runner/`  | Rust program that runs the schedulers on one benchmark |

## Run

In the `devanshdvj/ers-asplos27-artifact:eval-amd64` or `:eval-arm64` image, from the root of the repository:

```bash
./evaluation/run.sh boole applications/boole/eval/default.yaml results/boole_run_default
```

This runs 8 multiplier netlists.
The results and the log of each benchmark go to a new folder, `results/boole_run_default/`.
