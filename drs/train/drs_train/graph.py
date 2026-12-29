"""Turns the state tensors of an e-graph into a graph for the model."""

import torch
from torch_geometric.data import HeteroData


def edge_index(edges: list[list[int]], source: int, target: int) -> torch.Tensor:
    if not edges:
        return torch.empty((2, 0), dtype=torch.long)
    pairs = [[edge[source], edge[target]] for edge in edges]
    return torch.tensor(pairs, dtype=torch.long).t().contiguous()


def graph_from_tensors(tensors: dict) -> HeteroData:
    data = HeteroData()
    data['cls'].x = torch.tensor(tensors['class_feats'], dtype=torch.float)
    data['enode'].op = torch.tensor(tensors['enode_ops'], dtype=torch.long)
    data['enode'].x = torch.tensor(tensors['enode_feats'], dtype=torch.float)

    members = tensors['member_edges']
    data['cls', 'member', 'enode'].edge_index = edge_index(members, 0, 1)
    data['enode', 'rev_member', 'cls'].edge_index = edge_index(members, 1, 0)

    children = tensors['child_edges']
    positions = torch.tensor([position for _, _, position in children], dtype=torch.long)
    data['enode', 'child', 'cls'].edge_index = edge_index(children, 0, 1)
    data['enode', 'child', 'cls'].edge_attr = positions
    data['cls', 'rev_child', 'enode'].edge_index = edge_index(children, 1, 0)

    data.rule_feats = torch.tensor([tensors['rule_feats']], dtype=torch.float)
    return data
