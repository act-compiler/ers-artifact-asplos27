# Diospyros

Diospyros vectorizes small DSP kernels.
Upstream: [Diospyros](https://github.com/cucapra/diospyros).

| Path       | Content                                                |
| ---------- | ------------------------------------------------------ |
| `app.rs`   | Glue between the application and the schedulers        |
| `domain/`  | Language, analysis, and cost function                  |
| `ruleset/` | Rewrite rules                                          |
| `bench/`   | Kernel specifications                                  |
| `eval/`    | Scheduler profiles                                     |
| `runner/`  | Rust program that runs the schedulers on one benchmark |

## Run

In the `devanshdvj/ers-asplos27-artifact:eval-amd64` or `:eval-arm64` image, from the root of the repository:

```bash
./evaluation/run.sh diospyros applications/diospyros/eval/default.yaml results/diospyros_run_default
```

This runs 20 kernels: 2D convolution, matrix multiplication, quaternion product, and QR decomposition.
The results and the log of each benchmark go to a new folder, `results/diospyros_run_default/`.
