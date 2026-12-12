"""Compare saved matched-budget readouts on their original and a fresh test split."""
import json
from pathlib import Path

import torch

from scripts.diagnose_signal_swap import load_signal_model
from scripts.probe_signal_readout import collect, score


def main():
    torch.set_num_threads(1)
    rows = []
    for seed in (42, 142, 242):
        for order in ("repeat", "swap"):
            row = {"seed": seed, "order": order, "fresh_test_seed": seed + 50000}
            for readout, directory in (("activity", "signal-order-comparison"),
                                       ("signed_hidden_mean", "signal-signed-comparison")):
                root = Path("target", directory, str(seed), order)
                report = json.loads((root / "learning_curve_signal_pairs.json").read_text())
                exercise = report["signal_exercise"]
                assert exercise["optimizer_steps"] == 160 and exercise["pairs"] == 512
                assert exercise["test_seed"] == seed + 10000 and exercise["order"] == order
                model, _ = load_signal_model(root / "weights/model_signal_pairs.pt")
                assert model.config.readout == readout
                features, truth = collect(model, row["fresh_test_seed"])
                row[readout] = {"before": exercise["correct_before"], "after": exercise["correct_after"],
                                "fresh_after": score(features[2], truth)}
            rows.append(row)
            print(seed, order, [(row[r]["before"]["both"], row[r]["after"]["both"],
                                 row[r]["fresh_after"]["both"]) for r in ("activity", "signed_hidden_mean")])
    path = Path("target/signal-signed-comparison/comparison.json")
    path.write_text(json.dumps({"optimizer_steps": 160, "pairs_per_test_split": 512, "runs": rows}, indent=2))


if __name__ == "__main__":
    main()
