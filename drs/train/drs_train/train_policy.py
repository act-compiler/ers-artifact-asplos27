"""Trains the policy model to imitate the rule subsets that ERS (Online) found.

The target is the cheapest sound candidate. The epoch with the lowest validation loss is kept.
"""

import argparse
import json
import shutil
from pathlib import Path

import torch
import torch.nn.functional as F
from torch.utils.data import DataLoader

from drs_train.decisions import MaterializedDecisions, cap_candidates, collate_decisions
from drs_train.model import PolicyModel

ARCH = {
    'hidden': 128,
    'blocks': 5,
    'op_emb_dim': 32,
    'pos_emb_dim': 16,
    'rule_emb_dim': 64,
    'rule_head_hidden': 128,
    'local_heads': 4,
    'global_heads': 4,
    'alpha': 0.1,
}


def parse_args() -> argparse.Namespace:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--materialized', required=True, help='folder of drs_train.materialize')
    p.add_argument('--schema', required=True, help='operators, rules and features of the e-graphs')
    p.add_argument('--out', required=True, help='model folder to create')
    p.add_argument('--epochs', type=int, required=True)
    p.add_argument('--batch-size', type=int, required=True, help='decisions per batch')
    p.add_argument('--max-candidates', type=int, required=True, help='candidates read per decision')
    p.add_argument('--lr', type=float, required=True)
    p.add_argument('--seed', type=int, required=True)
    p.add_argument('--device', required=True)
    return p.parse_args()


def build_targets(mask, cost, finite, sound, decision_of):
    """The target masks, and the indices of the decisions that have one."""
    targets, valid = [], []
    for s in range(int(decision_of[-1]) + 1):
        idx = ((decision_of == s) & sound & finite).nonzero(as_tuple=True)[0]
        if idx.numel() == 0:
            continue
        tied = idx[cost[idx] == cost[idx].min()]
        targets.append(mask[tied[mask[tied].sum(dim=-1).argmin()]])
        valid.append(s)
    if not targets:
        return None, None
    return torch.stack(targets), torch.tensor(valid)


def forward(model, batch, device):
    """Logits and targets, or None if no decision has a target."""
    graphs, *candidates = batch
    target, valid = build_targets(*candidates)
    if target is None:
        return None
    logits = model(graphs.to(device))[valid.to(device)]
    return logits, target.to(device)


@torch.no_grad()
def validation_loss(model, loader, device) -> float:
    """Mean loss per rule."""
    model.eval()
    loss = 0.0
    rules = 0
    for batch in loader:
        out = forward(model, batch, device)
        if out is None:
            continue
        logits, target = out
        loss += F.binary_cross_entropy_with_logits(logits, target, reduction='sum').item()
        rules += target.numel()
    if not rules:
        raise SystemExit('train: no validation decision has a target')
    return loss / rules


if __name__ == '__main__':
    args = parse_args()
    torch.manual_seed(args.seed)
    device = torch.device(args.device)
    with open(args.schema) as f:
        schema = json.load(f)
    arch = {
        **ARCH,
        'num_ops': len(schema['reserved']) + len(schema['ops']),
        'num_rules': len(schema['rules']),
        'cls_feat_dim': len(schema['class_feats']),
        'enode_feat_dim': len(schema['enode_feats']),
        'rule_feat_dim': len(schema['rule_feats']),
    }
    model = PolicyModel(**arch).to(device)
    print(f'model: {sum(p.numel() for p in model.parameters())} parameters, random weights')

    data = {side: MaterializedDecisions(args.materialized, side) for side in ('train', 'val')}
    print(f'decisions: {len(data["train"])} train, {len(data["val"])} validation')
    sampler = torch.Generator().manual_seed(args.seed + 1)
    loaders = {
        side: DataLoader(
            dataset,
            batch_size=args.batch_size,
            shuffle=side == 'train',
            collate_fn=lambda batch: collate_decisions(
                [cap_candidates(decision, args.max_candidates, sampler) for decision in batch]
            ),
            pin_memory=device.type == 'cuda',
        )
        for side, dataset in data.items()
    }

    optimizer = torch.optim.Adam(model.parameters(), lr=args.lr)
    schedule = torch.optim.lr_scheduler.ReduceLROnPlateau(optimizer, patience=5, factor=0.5)

    out = Path(args.out)
    out.mkdir()
    settings = {
        k: getattr(args, k) for k in ('epochs', 'batch_size', 'max_candidates', 'lr', 'seed')
    }
    with open(out / 'config.json', 'w') as f:
        json.dump({**settings, **arch}, f, indent=2)
    shutil.copy(args.schema, out / 'schema.json')

    best = None
    for epoch in range(1, args.epochs + 1):
        model.train()
        losses = []
        for batch in loaders['train']:
            optimizer.zero_grad()
            result = forward(model, batch, device)
            if result is None:
                continue
            loss = F.binary_cross_entropy_with_logits(*result)
            loss.backward()
            torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
            optimizer.step()
            losses.append(loss.item())
        val_loss = validation_loss(model, loaders['val'], device)
        schedule.step(val_loss)
        print(
            f'epoch {epoch}/{args.epochs}: train loss {sum(losses) / len(losses):.4f}, '
            f'validation loss {val_loss:.4f}'
        )
        if best is None or val_loss < best['loss']:
            best = {'epoch': epoch, 'loss': val_loss}
            torch.save(model.state_dict(), out / 'model.pt')

    with open(out / 'metrics.json', 'w') as f:
        json.dump(best, f, indent=2)
    print(f'kept epoch {best["epoch"]}, validation loss {best["loss"]:.4f}')
