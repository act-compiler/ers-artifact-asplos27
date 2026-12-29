# Szalinski

Szalinski recovers structured CAD programs from flat solid models.
Upstream: [Szalinski](https://github.com/uwplse/szalinski).

| Path       | Content                                                |
| ---------- | ------------------------------------------------------ |
| `app.rs`   | Glue between the application and the schedulers        |
| `domain/`  | Language, analysis, and cost function                  |
| `ruleset/` | Rewrite rules                                          |
| `bench/`   | Solid models                                           |
| `eval/`    | Scheduler profiles                                     |
| `runner/`  | Rust program that runs the schedulers on one benchmark |

## Run

In the `devanshdvj/ers-asplos27-artifact:eval-amd64` or `:eval-arm64` image, from the root of the repository:

```bash
./evaluation/run.sh szalinski applications/szalinski/eval/default.yaml results/szalinski_run_default
```

This runs 13 solid models.
The results and the log of each benchmark go to a new folder, `results/szalinski_run_default/`.
