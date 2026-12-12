"""Run one arm of the matched-budget signal-pair comparison."""
import argparse
import random
from pathlib import Path

import numpy as np
import torch

from train import WorkflowConfig, train_with_config


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("order", choices=["repeat", "swap"])
    parser.add_argument("seed", type=int)
    parser.add_argument("--readout", choices=["activity", "signed_hidden_mean"], default="activity")
    args = parser.parse_args()
    random.seed(args.seed)
    np.random.seed(args.seed)
    torch.set_num_threads(1)
    config = WorkflowConfig()
    config.dataset.name = "signal_pairs"
    config.dataset.num_workers = 0
    config.dataset.batch_size = 32
    config.model.input_dim, config.model.output_dim = 64, 2
    config.model.num_nodes, config.model.hidden_dim = 16, 32
    config.model.readout = args.readout
    config.training.device = "cpu"
    config.training.epochs = 5
    config.training.seed = config.dataset.seed = args.seed
    config.optimizer.learning_rate = 0.003
    directory = "signal-order-comparison" if args.readout == "activity" else "signal-signed-comparison"
    root = Path("target", directory) / str(args.seed) / args.order
    config.training.checkpoint_dir = str(root / "weights")
    config.evaluation.output_dir = str(root)
    train_with_config(config, signal_order=args.order, signal_test_seed=args.seed + 10000)


if __name__ == "__main__":
    main()
