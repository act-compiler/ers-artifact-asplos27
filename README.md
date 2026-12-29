# ERS: Making Equality Saturation Memory-Efficient

This is the artifact for our paper on ERS, a memory-efficient rewrite scheduler for equality saturation that selects only the important rewrites at each iteration.
It contains the schedulers, the eight applications, the paper's benchmarking data, and scripts that regenerate and rerun the evaluation in Docker.

**The trend to look for**: on average, ERS (Online) reaches the same or lower cost than Backoff at the same node limit, and similar quality at an up to 12x lower node limit.

## System Requirements

**Docker**

We use Docker images for environment setup.
To run the ERS artifact, install Docker using the [installation guide](https://docs.docker.com/engine/install/).

**Architecture Support**

- **amd64/x86_64**: every step.
- **arm64**: every step except the Herbie reruns and the upstream import, which run on amd64.

**GPU Support**

ERS (Learned) runs on an NVIDIA GPU with driver 580 or newer, or on the CPU.
For NVIDIA GPU usage, install the NVIDIA Container Toolkit using the [installation guide](https://docs.nvidia.com/datacenter/cloud-native/container-toolkit/latest/install-guide.html).

## ERS Artifact Overview

### Scripts

| Script                  | What it reproduces                                                                                                                       | Time                    |
| ----------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- | ----------------------- |
| `scripts/kick-tires.sh` | Tables 2, 3, 4, 6, 7, 8 and Figures 4, 5, from the paper's data                                                                          | A few seconds           |
| `scripts/lite.sh`       | Backoff, ERS (Online), ERS (Learned), and its mini model on Math, rerun from source                                                      | 2 minutes               |
| `scripts/full.sh`       | Backoff and ERS (Online) on all eight applications through its options, and ERS (Learned) on Math, RisingLight, Diospyros, and Szalinski | 4 hours without options |
| `scripts/train.sh`      | A mini ERS (Learned) model for Math, trained from scratch                                                                                | 2.5 hours on a GPU      |

`scripts/setup.sh` pulls the Docker images from Docker Hub, or builds them with `--build`.
`scripts/clean.sh` removes all generated files.

### Docker Images

| Docker image                                          | Environment installed                                     | Architecture | Used by                     | Built from       |
| ----------------------------------------------------- | --------------------------------------------------------- | ------------ | --------------------------- | ---------------- |
| `devanshdvj/ers-asplos27-artifact:amd64`              | Python, matplotlib, and numpy                             | amd64        | `kick-tires.sh`             | `artifact-ers/`  |
| `devanshdvj/ers-asplos27-artifact:arm64`              | Python, matplotlib, and numpy                             | arm64        | `kick-tires.sh`             | `artifact-ers/`  |
| `devanshdvj/ers-asplos27-artifact:eval-amd64` (11 GB) | Python, matplotlib, numpy, Rust, CBC, Racket, and PyTorch | amd64        | The reruns and the training | `artifact-eval/` |
| `devanshdvj/ers-asplos27-artifact:eval-arm64` (10 GB) | Python, matplotlib, numpy, Rust, CBC, and PyTorch         | arm64        | The reruns and the training | `artifact-eval/` |

### Generated Tables and Figures

| File                         | Paper reference    | Content                                                                  |
| ---------------------------- | ------------------ | ------------------------------------------------------------------------ |
| `tables/quality.csv`         | Table 2            | Cost reduction over Backoff at each default node limit                   |
| `tables/node-limits.csv`     | Table 3            | W/T/L over all node limits, and node-limit reduction at similar quality  |
| `tables/eqmap-families.csv`  | Table 4            | Cost reduction on EqMap by benchmark family                              |
| `tables/mini-models.csv`     | Table 6 (Appendix) | Cost reduction of the mini ERS (Learned) models                          |
| `tables/herbie-rulesets.csv` | Table 7 (Appendix) | Cost reduction on Herbie by ruleset                                      |
| `tables/diospyros-costs.csv` | Table 8 (Appendix) | Relative cost on Diospyros                                               |
| `plots/cost-grid.pdf`        | Figure 4           | Quality against node limit for Backoff and ERS (Online), per application |
| `plots/mcts-scatter.pdf`     | Figure 5           | Cost against e-graph size for ERS (Online), MCTS-GEB, and Random on Math |
| `tables/math-schedulers.csv` | Data for Figure 5  | Cost reduction and W/T/L of each scheduler on Math                       |

- **W/T/L**: wins, ties, and losses against Backoff on the same e-graph at the same node limit.
- **Capture**: the cost reduction of ERS (Learned) as a share of that of ERS (Online).
- **EqMap**: Tables 2 and 3 cover its 105 benchmarks outside EPFL, and Table 4 shows EPFL separately at 8K.

## Step-by-Step Instructions to Reproduce Results

### (Step 0) Setup the Docker Environment

```bash
./scripts/setup.sh   # pulls the plotting image for Step 1
```

Alternatively, build the images locally:

```bash
./scripts/setup.sh --build          # the plotting image
./scripts/setup.sh --full --build   # the evaluation image, in about ten minutes
```

### (Step 1) Kick the Tires: Quick Table and Figure Generation

```bash
./scripts/kick-tires.sh
```

This writes every table and figure above to `results/tables/` and `results/plots/`, and prints the tables.

### (Step 2) Lite Evaluation: Rerun Math

```bash
./scripts/lite.sh
```

The first run also pulls the evaluation image.
The outputs are in a new folder `results/lite_run_<timestamp>/`:

- `tables/` and `plots/`: the tables and figures, redrawn with the rerun results in place
- `comparison.csv`: every rerun result next to the paper's, where `ceres` is ERS (Online), `drs` is ERS (Learned), and `drs-mini` is its mini model
- `run.log`: the output of the script, with the number of matching results near the end

### (Step 3) Full Evaluation

```bash
./scripts/full.sh                         # Math, BoolE, Glenside, RisingLight, Diospyros: about 4 hours
./scripts/full.sh --run-szalinski         # Szalinski: about 3 hours
./scripts/full.sh --run-eqmap             # EqMap: about 7 hours
./scripts/full.sh --run-herbie            # Herbie with the Enumo ruleset: about 18 hours
./scripts/full.sh --run-herbie-rulesets   # Herbie with the Expert and Ruler rulesets: about 31 hours
```

Options combine, and the outputs are those of Step 2 in a new folder `results/full_run_<timestamp>/`.

### (Optional) Train a Model from Scratch

```bash
./scripts/train.sh
```

- It synthesizes 200 Math e-graphs, records the decisions of ERS (Online) on them, and trains a model for 40 epochs.
- It fits the decision threshold of the model on validation e-graphs.
- It runs the model on the 50 Math benchmarks, and prints its cost reduction and capture.
- The model and the log are in a new folder `results/train_run_<timestamp>/`.

### (Optional) Import the Upstream Sources

This imports the upstream sources again at their pinned commits, applies our patches, and checks that the result matches this repository.
It formats Herbie's Racket files, so it runs on amd64, in the `eval-amd64` image from `./scripts/setup.sh --full`.
It takes about half a minute in a git clone.

```bash
docker run --rm -v "$PWD:/ers" devanshdvj/ers-asplos27-artifact:eval-amd64 bash -c "external/setup.sh; rc=\$?; chown -R $(id -u):$(id -g) .; exit \$rc"
```

## Project Structure

- `applications/`: the eight applications, each with its language, ruleset, cost function, and benchmarks
- `schedulers/`: `backoff/`, `ceres/` for ERS (Online), `ceres_policy/` for ERS (Learned), `mcts-geb/`, and `random/`
- `drs/`: the ERS (Learned) models and their training
- `evaluation/`: the scripts that rerun the applications
- `results/`: the table and figure scripts, with the paper's data in `raw/<data set>/<scheduler>.jsonl`
- `external/`: the import of the upstream sources
