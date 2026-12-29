"""The recorded decisions: an e-graph, and the rule subsets that the search scored on it."""

import json
from pathlib import Path
from typing import NamedTuple

import torch
from torch.utils.data import Dataset
from torch_geometric.data import Batch, HeteroData

from drs_train.graph import graph_from_tensors


class DecisionLines(NamedTuple):
    """Byte offsets of a decision's lines in a recording."""

    path: Path
    state: int
    candidates: list[int]


class Decision(NamedTuple):
    """The last four hold one entry per rule subset."""

    graph: HeteroData
    mask: torch.Tensor
    cost: torch.Tensor
    finite: torch.Tensor
    sound: torch.Tensor


def index_recording(path: Path) -> list[DecisionLines]:
    states: dict[tuple[int, int], int] = {}
    candidates: dict[tuple[int, int], list[int]] = {}
    offset = 0
    with open(path, 'rb') as f:
        for line in f:
            record = json.loads(line)
            key = (record['episode'], record['decision'])
            if record.get('pre_state'):
                states[key] = offset
            else:
                candidates.setdefault(key, []).append(offset)
            offset += len(line)
    return [DecisionLines(path, states[key], lines) for key, lines in candidates.items()]


def load_decision(lines: DecisionLines) -> Decision | None:
    """None if the e-graph is empty or has under two candidates."""
    with open(lines.path, 'rb') as f:
        f.seek(lines.state)
        tensors = json.loads(f.readline())['tensors']
        if not tensors['class_feats'] or len(lines.candidates) < 2:
            return None
        records = []
        for offset in lines.candidates:
            f.seek(offset)
            records.append(json.loads(f.readline()))
    costs = [record['cost'] for record in records]
    return Decision(
        graph_from_tensors(tensors),
        torch.tensor([record['mask'] for record in records], dtype=torch.float),
        torch.tensor([0.0 if cost is None else cost for cost in costs], dtype=torch.float),
        torch.tensor([cost is not None for cost in costs], dtype=torch.bool),
        torch.tensor([record['sound'] for record in records], dtype=torch.bool),
    )


class MaterializedDecisions(Dataset):
    """The decisions of one side, 'train' or 'val', that drs_train.materialize wrote."""

    def __init__(self, folder: str | Path, side: str):
        with open(Path(folder, 'manifest.json')) as f:
            self.files = [Path(folder, name) for name in json.load(f)[side]]

    def __len__(self) -> int:
        return len(self.files)

    def __getitem__(self, i: int) -> Decision:
        # A pickled Decision, so weights_only cannot read it
        return torch.load(self.files[i], weights_only=False)


def cap_candidates(decision: Decision, count: int, generator: torch.Generator) -> Decision:
    """A random sample of the candidates that keeps the best one."""
    n = decision.mask.size(0)
    if n <= count:
        return decision
    cost = decision.cost.clone()
    cost[~decision.finite | ~decision.sound] = float('inf')
    best = int(cost.argmin())
    order = torch.randperm(n, generator=generator)
    keep = torch.cat([torch.tensor([best]), order[order != best][: count - 1]])
    return Decision(decision.graph, *(values[keep] for values in decision[1:]))


def collate_decisions(batch: list[Decision]) -> tuple:
    """The graphs, the candidates of all decisions, and the decision of each candidate."""
    graphs = Batch.from_data_list([decision.graph for decision in batch])
    mask, cost, finite, sound = (torch.cat(values) for values in list(zip(*batch))[1:])
    sizes = torch.tensor([decision.mask.size(0) for decision in batch])
    return graphs, mask, cost, finite, sound, torch.repeat_interleave(sizes)
