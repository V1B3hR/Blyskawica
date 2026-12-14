"""Probe frozen signal classifiers on disjoint fit/test pairs, scoring both orders."""
import json
from copy import deepcopy
from pathlib import Path

import torch

from adaptiveneuralnetwork.data.signal_pairs import signal_pairs
from scripts.diagnose_signal_swap import load_signal_model


@torch.no_grad()
def collect(template, seed):
    inputs, labels = signal_pairs(512, seed).tensors
    model = deepcopy(template)
    features = []
    torch.manual_seed(74)
    for batch in inputs.split(64):
        alternate = deepcopy(model)
        swapped = batch.reshape(-1, 2, 32).flip(1).reshape_as(batch)
        def observe(network, x):
            captured = []
            hook = network.output_projection.register_forward_pre_hook(
                lambda _, args: captured.append(args[0].clone())
            )
            logits = network(x)
            hook.remove()
            assert len(captured) == 1 and torch.equal(network.output_projection(captured[0]), logits)
            return network.input_projection(x), captured[0], logits.argmax(1), network.node_state.hidden_state.mean(1)
        with torch.random.fork_rng(devices=[]):
            reverse = observe(alternate, swapped)
        normal = observe(model, batch)
        features.append([torch.stack(pair, dim=1) for pair in zip(normal, reverse, strict=True)])
    return [torch.cat(parts) for parts in zip(*features, strict=True)], torch.stack((labels, 1-labels), dim=1)


def probe(train, labels, test):
    train = train.flatten(0, 1).double()
    mean, scale = train.mean(0), train.std(0).clamp_min(1e-10)
    x = (train - mean) / scale
    y = labels.flatten().double() * 2 - 1
    weights = torch.linalg.solve(x.T @ x + 0.1 * torch.eye(x.size(1), dtype=x.dtype), x.T @ y)
    return (((test.double() - mean) / scale) @ weights > 0).long()


def score(predicted, labels):
    correct = predicted == labels
    return {"correct_orders": int(correct.sum()), "both": int(correct.all(1).sum())}


def main():
    torch.set_num_threads(1)
    root = Path("target/signal-order-comparison")
    rows = []
    for seed in (42, 142, 242):
        for arm in ("repeat", "swap"):
            model, _ = load_signal_model(root / str(seed) / arm / "weights/model_signal_pairs.pt")
            fit, y = collect(model, 30001)
            test, truth = collect(model, 40001)
            row = {"seed": seed, "arm": arm, "head": score(test[2], truth)}
            for index, name in enumerate(("input_projection", "last_layer_input")):
                row[name] = score(probe(fit[index], y, test[index]), truth)
            row["hidden_mean"] = score(probe(fit[3], y, test[3]), truth)
            # Remove the shared offset for this diagnostic only. Requires both presentations.
            row["paired_last_layer_input"] = score(probe(
                fit[1] - fit[1].flip(1), y, test[1] - test[1].flip(1)
            ), truth)
            # Shuffle whole pairs while preserving complementary labels within each pair.
            perm = torch.randperm(len(y), generator=torch.Generator().manual_seed(970))
            row["shuffled_fit_labels"] = score(probe(fit[1], y[perm], test[1]), truth)
            rows.append(row)
    result = {"fit_seed": 30001, "test_seed": 40001, "pairs_per_split": 512, "rows": rows}
    (root / "readout_probe.json").write_text(json.dumps(result, indent=2))
    for row in rows:
        print(row)


if __name__ == "__main__":
    main()
