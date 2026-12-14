"""Paired signal-swap probe for a trained signal_pairs checkpoint."""
import argparse
import json
from copy import deepcopy
from pathlib import Path
from typing import Any

import torch

from adaptiveneuralnetwork.api.config import AdaptiveConfig
from adaptiveneuralnetwork.api.model import AdaptiveModel
from adaptiveneuralnetwork.central_nervous_system.workspace import GlobalWorkspace
from adaptiveneuralnetwork.data.signal_pairs import signal_pairs


def load_signal_model(path: str | Path) -> tuple[AdaptiveModel, dict[str, Any]]:
    checkpoint = torch.load(path, weights_only=True, map_location="cpu")
    provenance: dict[str, Any] = checkpoint["dataset_provenance"]
    if provenance["name"] != "signal_pairs":
        raise ValueError("Expected a signal_pairs checkpoint")
    seed = int(provenance["seed"])
    torch.manual_seed(seed)
    config_data: dict[str, Any] = dict(checkpoint["config"])
    config_data["device"] = "cpu"
    model = AdaptiveModel(AdaptiveConfig(**config_data))
    state = checkpoint["model_state_dict"]
    _, threads, capacity, hidden = state["dynamics.workspace.working_memory"].shape
    model.dynamics.workspace = GlobalWorkspace(hidden, threads, capacity)
    model.load_state_dict(state)
    model.eval()
    return model, provenance


@torch.no_grad()
def diagnose(path: str | Path) -> dict[str, Any]:
    model, provenance = load_signal_model(path)
    seed = provenance["seed"]
    inputs, labels = signal_pairs(provenance["samples_used"]["test"], seed + 1).tensors
    margins, flipped, activity_changes, projection_changes = [], [], [], []
    for batch in inputs.split(64):
        # Both alternatives start with identical recurrent state and random numbers.
        alternate = deepcopy(model)
        swapped = batch.reshape(-1, 2, 32).flip(1).reshape_as(batch)
        with torch.random.fork_rng(devices=[]):
            swapped_logits = alternate(swapped)
        logits = model(batch)
        margins.append(logits[:, 1] - logits[:, 0])
        flipped.append(swapped_logits[:, 1] - swapped_logits[:, 0])
        projection_changes.append((model.input_projection(batch) - model.input_projection(swapped)).abs().mean())
        activity_changes.append((model.node_state.activity - alternate.node_state.activity).abs().mean())
    margin, reverse = torch.cat(margins), torch.cat(flipped)
    original_right, swapped_right = margin > 0, reverse > 0
    return {
        "seed": seed,
        "pairs": len(labels),
        "original_right": int(original_right.sum()),
        "swapped_right": int(swapped_right.sum()),
        "flips": int((original_right != swapped_right).sum()),
        "correct": int((original_right == labels).sum()),
        "swapped_correct": int((swapped_right == 1 - labels).sum()),
        "margin_range": [margin.min().item(), margin.max().item()],
        "max_swap_margin_change": (margin - reverse).abs().max().item(),
        "mean_projection_change": torch.stack(projection_changes).mean().item(),
        "mean_activity_change": torch.stack(activity_changes).mean().item(),
        "paired_margin_correct": int(((margin > reverse) == labels).sum()),
        "paired_margin_ties": int((margin == reverse).sum()),
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkpoints", nargs="+")
    args = parser.parse_args()
    print(json.dumps([diagnose(path) for path in args.checkpoints], indent=2))
