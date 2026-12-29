"""The policy model: a graph transformer that gives every rule one logit."""

import inspect
import json
import math
from pathlib import Path

import torch
import torch.nn.functional as F
from torch import nn
from torch_geometric.data import HeteroData
from torch_geometric.nn import GATv2Conv, HeteroConv
from torch_geometric.utils import to_dense_batch

_EDGE_TYPES = [
    ('cls', 'member', 'enode'),
    ('enode', 'rev_member', 'cls'),
    ('enode', 'child', 'cls'),
    ('cls', 'rev_child', 'enode'),
]
_POS_EDGE_TYPES = {('enode', 'child', 'cls'), ('cls', 'rev_child', 'enode')}

MAX_CHILD_POS = 8


class GraphGPSBlock(nn.Module):
    """Local GATv2 per relation, global attention, then a residual feed-forward."""

    def __init__(
        self,
        hidden: int,
        pos_emb_dim: int,
        local_heads: int,
        global_heads: int,
        alpha: float,
    ):
        super().__init__()
        assert hidden % global_heads == 0
        self.alpha = alpha
        self.global_heads = global_heads
        self.head_dim = hidden // global_heads
        self.local_conv = HeteroConv(
            {
                edge_type: GATv2Conv(
                    (hidden, hidden),
                    hidden,
                    heads=local_heads,
                    concat=False,
                    edge_dim=pos_emb_dim if edge_type in _POS_EDGE_TYPES else None,
                    add_self_loops=False,  # class and e-node indices are unrelated
                )
                for edge_type in _EDGE_TYPES
            },
            aggr='sum',
        )
        self.q_proj = nn.Linear(hidden, hidden)
        self.k_proj = nn.Linear(hidden, hidden)
        self.v_proj = nn.Linear(hidden, hidden)
        self.out_proj = nn.Linear(hidden, hidden)
        self.ffn = nn.Sequential(
            nn.Linear(hidden, 2 * hidden), nn.ReLU(), nn.Linear(2 * hidden, hidden)
        )
        self.norm_cls = nn.LayerNorm(hidden)
        self.norm_enode = nn.LayerNorm(hidden)
        self.norm_virtual = nn.LayerNorm(hidden)

    def _global_attn(self, seq: torch.Tensor, mask: torch.Tensor) -> torch.Tensor:
        """seq: [B, N, hidden]; mask: [B, N] bool, True = real node."""
        b, n, h = seq.shape
        q = self.q_proj(seq).view(b, n, self.global_heads, self.head_dim).transpose(1, 2)
        k = self.k_proj(seq).view(b, n, self.global_heads, self.head_dim).transpose(1, 2)
        v = self.v_proj(seq).view(b, n, self.global_heads, self.head_dim).transpose(1, 2)
        attn_mask = mask[:, None, None, :]  # [B, 1, 1, N]
        out = F.scaled_dot_product_attention(q, k, v, attn_mask=attn_mask)
        out = out.transpose(1, 2).reshape(b, n, h)
        return self.out_proj(out)

    def forward(
        self,
        x_dict: dict[str, torch.Tensor],
        edge_index_dict: dict[tuple[str, str, str], torch.Tensor],
        edge_attr_dict: dict[tuple[str, str, str], torch.Tensor],
        virtual: torch.Tensor,
        batch_dict: dict[str, torch.Tensor],
        num_graphs: int,
        h0_dict: dict[str, torch.Tensor],
        h0_virtual: torch.Tensor,
    ) -> tuple[dict[str, torch.Tensor], torch.Tensor]:
        local_out = self.local_conv(x_dict, edge_index_dict, edge_attr_dict=edge_attr_dict)

        dense_cls, mask_cls = to_dense_batch(
            x_dict['cls'], batch_dict['cls'], batch_size=num_graphs
        )
        dense_enode, mask_enode = to_dense_batch(
            x_dict['enode'], batch_dict['enode'], batch_size=num_graphs
        )
        dense_virtual = virtual.unsqueeze(1)
        mask_virtual = torch.ones(num_graphs, 1, dtype=torch.bool, device=virtual.device)

        seq = torch.cat([dense_cls, dense_enode, dense_virtual], dim=1)
        mask = torch.cat([mask_cls, mask_enode, mask_virtual], dim=1)
        attn_out = self._global_attn(seq, mask)

        n_cls, n_enode = dense_cls.size(1), dense_enode.size(1)
        global_cls = attn_out[:, :n_cls, :][mask_cls]
        global_enode = attn_out[:, n_cls : n_cls + n_enode, :][mask_enode]
        global_virtual = attn_out[:, -1, :]

        fused_cls = local_out['cls'] + global_cls
        fused_enode = local_out['enode'] + global_enode

        out_cls = self.norm_cls(self.ffn(fused_cls) + self.alpha * h0_dict['cls'])
        out_enode = self.norm_enode(self.ffn(fused_enode) + self.alpha * h0_dict['enode'])
        out_virtual = self.norm_virtual(self.ffn(global_virtual) + self.alpha * h0_virtual)

        return {'cls': out_cls, 'enode': out_enode}, out_virtual


def _rule_attn_readout(
    cls_x: torch.Tensor,
    enode_x: torch.Tensor,
    batch_dict: dict[str, torch.Tensor],
    num_graphs: int,
    query: torch.Tensor,
    node_key: nn.Linear,
    node_value: nn.Linear,
) -> torch.Tensor:
    """Each rule attends over the graph's nodes. Returns [B, R, d]."""
    dense_k_cls, mask_cls = to_dense_batch(
        node_key(cls_x), batch_dict['cls'], batch_size=num_graphs
    )
    dense_k_enode, mask_enode = to_dense_batch(
        node_key(enode_x), batch_dict['enode'], batch_size=num_graphs
    )
    dense_v_cls, _ = to_dense_batch(node_value(cls_x), batch_dict['cls'], batch_size=num_graphs)
    dense_v_enode, _ = to_dense_batch(
        node_value(enode_x), batch_dict['enode'], batch_size=num_graphs
    )
    dense_k = torch.cat([dense_k_cls, dense_k_enode], dim=1)
    dense_v = torch.cat([dense_v_cls, dense_v_enode], dim=1)
    mask = torch.cat([mask_cls, mask_enode], dim=1)
    scores = torch.einsum('rd,bnd->brn', query, dense_k) / math.sqrt(query.size(-1))
    scores = scores.masked_fill(~mask.unsqueeze(1), float('-inf'))
    weights = F.softmax(scores, dim=-1)
    return torch.einsum('brn,bnd->brd', weights, dense_v)


class PolicyModel(nn.Module):
    def __init__(
        self,
        num_ops: int,
        num_rules: int,
        hidden: int,
        blocks: int,
        op_emb_dim: int,
        cls_feat_dim: int,
        enode_feat_dim: int,
        rule_feat_dim: int,
        pos_emb_dim: int,
        rule_emb_dim: int,
        local_heads: int,
        global_heads: int,
        alpha: float,
        rule_boundary: bool = False,
        rule_head_hidden: int = 128,
    ):
        super().__init__()
        self.num_rules = num_rules
        self.num_blocks = blocks
        self.rule_boundary = rule_boundary

        self.op_emb = nn.Embedding(num_ops, op_emb_dim)
        self.enode_encoder = nn.Linear(op_emb_dim + enode_feat_dim, hidden)
        self.cls_encoder = nn.Linear(cls_feat_dim, hidden)
        self.child_pos_emb = nn.Embedding(MAX_CHILD_POS, pos_emb_dim)
        self.virtual_init = nn.Parameter(torch.zeros(hidden))

        # One block, applied `blocks` times
        self.block = GraphGPSBlock(hidden, pos_emb_dim, local_heads, global_heads, alpha)

        self.rule_emb = nn.Embedding(num_rules, rule_emb_dim)
        if rule_boundary:
            # An extra rule whose logit is the selection boundary
            self.boundary_emb = nn.Parameter(torch.randn(1, rule_emb_dim))

        self.node_key = nn.Linear(hidden, rule_emb_dim)
        self.node_value = nn.Linear(hidden, rule_emb_dim)
        self.rule_head = nn.Sequential(
            nn.Linear(2 * rule_emb_dim + rule_feat_dim, rule_head_hidden),
            nn.ReLU(),
            nn.Linear(rule_head_hidden, 1),
        )

    def _encode(self, data: HeteroData) -> tuple[torch.Tensor, torch.Tensor]:
        """Embeddings of the classes and the e-nodes, their maximum over the blocks."""
        cls_h = self.cls_encoder(data['cls'].x)
        enode_h = self.enode_encoder(
            torch.cat([self.op_emb(data['enode'].op), data['enode'].x], dim=-1)
        )
        x_dict = {'cls': cls_h, 'enode': enode_h}
        h0_dict = {'cls': cls_h, 'enode': enode_h}

        pos = data['enode', 'child', 'cls'].edge_attr.clamp(max=MAX_CHILD_POS - 1)
        pos_emb = self.child_pos_emb(pos)
        edge_attr_dict = {
            ('enode', 'child', 'cls'): pos_emb,
            ('cls', 'rev_child', 'enode'): pos_emb,
        }

        virtual = self.virtual_init.unsqueeze(0).expand(data.num_graphs, -1)
        h0_virtual = virtual

        all_cls, all_enode = [], []
        for _ in range(self.num_blocks):
            x_dict, virtual = self.block(
                x_dict,
                data.edge_index_dict,
                edge_attr_dict,
                virtual,
                data.batch_dict,
                data.num_graphs,
                h0_dict,
                h0_virtual,
            )
            all_cls.append(x_dict['cls'])
            all_enode.append(x_dict['enode'])
        return torch.stack(all_cls).max(dim=0).values, torch.stack(all_enode).max(dim=0).values

    def forward(self, data: HeteroData) -> torch.Tensor:
        """Returns logits [B, R]."""
        cls_x, enode_x = self._encode(data)

        rule_table = self.rule_emb.weight
        rule_feats = data.rule_feats
        if self.rule_boundary:
            rule_table = torch.cat([rule_table, self.boundary_emb], dim=0)
            rule_feats = F.pad(rule_feats, (0, 0, 0, 1))
        rule_context = _rule_attn_readout(
            cls_x,
            enode_x,
            data.batch_dict,
            data.num_graphs,
            rule_table,
            self.node_key,
            self.node_value,
        )
        rule_emb = rule_table.unsqueeze(0).expand(data.num_graphs, -1, -1)
        logits = self.rule_head(torch.cat([rule_context, rule_emb, rule_feats], dim=-1)).squeeze(-1)
        if self.rule_boundary:
            logits = logits[:, : self.num_rules] - logits[:, self.num_rules :]
        return logits


def load_model(folder: str | Path) -> PolicyModel:
    """Reads config.json and model.pt; config keys that the model lacks are ignored."""
    with open(Path(folder, 'config.json')) as f:
        config = json.load(f)
    parameters = inspect.signature(PolicyModel).parameters
    model = PolicyModel(**{key: value for key, value in config.items() if key in parameters})
    model.load_state_dict(torch.load(Path(folder, 'model.pt'), map_location='cpu'))
    return model.eval()
