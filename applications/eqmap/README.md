# EqMap

EqMap maps a circuit onto fewer FPGA lookup tables.
Upstream: [EqMap](https://github.com/cornell-zhang/eqmap), with circuits from [hdl-benchmarks](https://github.com/ispras/hdl-benchmarks) and the [EPFL benchmarks](https://github.com/lsils/benchmarks).

| Path       | Content                                                |
| ---------- | ------------------------------------------------------ |
| `app.rs`   | Glue between the application and the schedulers        |
| `domain/`  | Language, analysis, and cost function                  |
| `ruleset/` | Rewrite rules                                          |
| `bench/`   | Circuits                                               |
| `eval/`    | Scheduler profiles                                     |
| `runner/`  | Rust program that runs the schedulers on one benchmark |

## Run

In the `devanshdvj/ers-asplos27-artifact:eval-amd64` or `:eval-arm64` image, from the root of the repository:

```bash
./evaluation/run.sh eqmap applications/eqmap/eval/default.yaml results/eqmap_run_default
```

This runs 124 circuits: 105 Verilog netlists and 19 expressions in the LutLang language.
The results and the log of each benchmark go to a new folder, `results/eqmap_run_default/`.
