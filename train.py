#!/usr/bin/env python3
"""
Unified Training Entry Point for Adaptive Neural Network

This script provides a consolidated training interface that replaces multiple
scattered training scripts. It supports:
- Configuration-driven workflows (YAML/JSON)
- Multiple datasets (MNIST, Kaggle datasets, custom)
- CLI with subcommands
- Flexible parameter overrides

Usage:
    # Train with config file
    python train.py --config config/training/mnist.yaml
    
    # Train with dataset name and custom parameters
    python train.py --dataset mnist --epochs 20 --batch-size 128
    
    # List available datasets
    python train.py --list-datasets
    
Examples:
    python train.py --config config/training/kaggle_default.yaml
    python train.py --dataset annomi --data-path data/annomi --epochs 10
    python train.py --config config/training/quick_test.yaml --device cpu
"""  # noqa: W293

import argparse
import json
import logging
import sys
from dataclasses import asdict, dataclass, field
from pathlib import Path
from typing import Any

import yaml

# Configure logging
logging.basicConfig(
    level=logging.INFO,
    format='%(asctime)s - %(name)s - %(levelname)s - %(message)s'
)
logger = logging.getLogger(__name__)


# Inline configuration classes to avoid package dependencies
@dataclass
class DatasetConfig:
    """Configuration for dataset loading and preprocessing."""
    name: str = "mnist"
    data_path: str | None = None
    batch_size: int = 64
    num_workers: int = 4
    shuffle: bool = True
    train_split: float = 0.8
    val_split: float = 0.1
    test_split: float = 0.1
    seed: int = 42
    augmentation: bool = False
    augmentation_params: dict[str, Any] = field(default_factory=dict)


@dataclass
class ModelConfig:
    """Configuration for model architecture."""
    name: str = "adaptive"
    input_dim: int = 784
    hidden_dim: int = 128
    output_dim: int = 10
    num_nodes: int = 64
    readout: str = "activity"
    dropout: float = 0.1
    activation: str = "relu"
    model_params: dict[str, Any] = field(default_factory=dict)


@dataclass
class OptimizerConfig:
    """Configuration for optimizer."""
    name: str = "adam"
    learning_rate: float = 1e-3
    weight_decay: float = 1e-4
    momentum: float = 0.9
    betas: tuple = (0.9, 0.999)
    eps: float = 1e-8
    scheduler: str | None = None
    scheduler_params: dict[str, Any] = field(default_factory=dict)


@dataclass
class TrainingConfig:
    """Configuration for training process."""
    epochs: int = 10
    max_steps: int | None = None
    gradient_accumulation_steps: int = 1
    max_grad_norm: float = 1.0
    use_amp: bool = False
    checkpoint_dir: str = "checkpoints"
    save_every_n_epochs: int = 1
    keep_last_n_checkpoints: int = 3
    log_every_n_steps: int = 10
    log_dir: str = "logs"
    verbose: bool = False
    device: str = "cuda"
    seed: int = 42
    early_stopping: bool = False
    early_stopping_patience: int = 5
    early_stopping_metric: str = "val_loss"


class EmotionalAdaptiveLR:
    """
    Adapts the learning rate based on the neurochemical state of the network.
    Curiosity (Dopamine) increases LR for exploratory learning.
    Stability (Serotonin) stabilizes LR for consolidation.
    Stress (Cortisol) decreases LR to prevent 'panic training' during attacks.
    """
    def __init__(self, base_lr: float, neurochemistry: Any):
        self.base_lr = base_lr
        self.neuro = neurochemistry

    def get_lr(self) -> float:
        # Dopamine (0.0 - 2.0) -> Multiplier 1.0 to 2.0
        dopamine_boost = 1.0 + (max(0, self.neuro.dopamine - 0.2) * 0.5)

        # Cortisol (0.0 - 2.0) -> Penalty 1.0 to 0.2
        cortisol_penalty = max(0.2, 1.0 - (self.neuro.cortisol * 0.4))

        # Serotonin (0.0 - 1.0) -> Damping factor
        serotonin_stability = 0.9 + (self.neuro.serotonin * 0.1)

        return self.base_lr * dopamine_boost * cortisol_penalty * serotonin_stability



@dataclass
class EvaluationConfig:
    """Configuration for model evaluation."""
    metrics: list[str] = field(default_factory=lambda: ["accuracy", "loss"])
    batch_size: int = 128
    save_predictions: bool = False
    output_dir: str = "outputs"


@dataclass
class WorkflowConfig:
    """Complete workflow configuration combining all components."""
    dataset: DatasetConfig = field(default_factory=DatasetConfig)
    model: ModelConfig = field(default_factory=ModelConfig)
    optimizer: OptimizerConfig = field(default_factory=OptimizerConfig)
    training: TrainingConfig = field(default_factory=TrainingConfig)
    evaluation: EvaluationConfig = field(default_factory=EvaluationConfig)

    @classmethod
    def from_yaml(cls, yaml_path: str | Path) -> "WorkflowConfig":
        """Load configuration from YAML file."""
        yaml_path = Path(yaml_path)
        with open(yaml_path) as f:
            config_dict = yaml.safe_load(f)
        return cls.from_dict(config_dict)

    @classmethod
    def from_json(cls, json_path: str | Path) -> "WorkflowConfig":
        """Load configuration from JSON file."""
        json_path = Path(json_path)
        with open(json_path) as f:
            config_dict = json.load(f)
        return cls.from_dict(config_dict)

    @classmethod
    def from_dict(cls, config_dict: dict[str, Any]) -> "WorkflowConfig":
        """Create configuration from dictionary."""
        dataset_config = DatasetConfig(**config_dict.get("dataset", {}))
        model_config = ModelConfig(**config_dict.get("model", {}))
        optimizer_config = OptimizerConfig(**config_dict.get("optimizer", {}))
        training_config = TrainingConfig(**config_dict.get("training", {}))
        evaluation_config = EvaluationConfig(**config_dict.get("evaluation", {}))

        return cls(
            dataset=dataset_config,
            model=model_config,
            optimizer=optimizer_config,
            training=training_config,
            evaluation=evaluation_config
        )

    def to_yaml(self, yaml_path: str | Path) -> None:
        """Save configuration to YAML file."""
        yaml_path = Path(yaml_path)
        yaml_path.parent.mkdir(parents=True, exist_ok=True)
        config_dict = self.to_dict()

        # Convert tuples to lists for YAML serialization
        if isinstance(config_dict.get('optimizer', {}).get('betas'), tuple):
            config_dict['optimizer']['betas'] = list(config_dict['optimizer']['betas'])

        with open(yaml_path, "w") as f:
            yaml.dump(config_dict, f, default_flow_style=False, indent=2, sort_keys=False)

    def to_dict(self) -> dict[str, Any]:
        """Convert configuration to dictionary."""
        return {
            "dataset": asdict(self.dataset),
            "model": asdict(self.model),
            "optimizer": asdict(self.optimizer),
            "training": asdict(self.training),
            "evaluation": asdict(self.evaluation)
        }


# Dataset registry
AVAILABLE_DATASETS = {
    "mnist": "MNIST handwritten digits (28x28 grayscale images)",
    "annomi": "ANNOMI Motivational Interviewing dataset (text)",
    "signal_pairs": "Identify the faster rising of two noisy signals",
    "synthetic": "Synthetic dataset for testing",
    "curriculum": "Phase 2A Curriculum (Hardware Awareness -> Ethics)",
}


def list_datasets():
    """Display available datasets."""
    print("\n" + "=" * 70)
    print("Available Datasets")
    print("=" * 70)
    for name, description in AVAILABLE_DATASETS.items():
        print(f"  {name:20s} - {description}")
    print("=" * 70 + "\n")


def create_parser() -> argparse.ArgumentParser:
    """Create argument parser for training script."""
    parser = argparse.ArgumentParser(
        description="Unified training script for Adaptive Neural Network",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""
Examples:
  %(prog)s --config config/training/mnist.yaml
  %(prog)s --dataset annomi --data-path data/annomi --epochs 10
  %(prog)s --config config/training/quick_test.yaml --device cpu
  %(prog)s --list-datasets
        """
    )

    # Configuration file or dataset selection
    config_group = parser.add_mutually_exclusive_group()
    config_group.add_argument(
        "--config", "-c",
        type=str,
        help="Path to YAML/JSON configuration file"
    )
    config_group.add_argument(
        "--dataset", "-d",
        type=str,
        choices=list(AVAILABLE_DATASETS.keys()),
        help="Dataset name (will use default configuration)"
    )

    # List datasets
    parser.add_argument(
        "--list-datasets",
        action="store_true",
        help="List available datasets and exit"
    )

    # Dataset parameters
    parser.add_argument("--data-path", type=str, help="Path to dataset")
    parser.add_argument("--batch-size", type=int, help="Training batch size")
    parser.add_argument("--num-workers", type=int, help="Number of data loader workers")

    # Model parameters
    parser.add_argument("--model", type=str, help="Model name")
    parser.add_argument("--hidden-dim", type=int, help="Hidden dimension size")
    parser.add_argument("--num-nodes", type=int, help="Number of nodes")

    # Training parameters
    parser.add_argument("--epochs", type=int, help="Number of training epochs")
    parser.add_argument("--learning-rate", "--lr", type=float, help="Learning rate")
    parser.add_argument("--weight-decay", type=float, help="Weight decay")
    parser.add_argument("--device", type=str, help="Device (cuda/cpu)")
    parser.add_argument("--seed", type=int, help="Random seed")

    # Advanced options
    parser.add_argument("--use-amp", action="store_true", help="Use automatic mixed precision")
    parser.add_argument("--checkpoint-dir", type=str, help="Checkpoint directory")
    parser.add_argument("--log-dir", type=str, help="Log directory")
    parser.add_argument("--verbose", "-v", action="store_true", help="Verbose output")

    # Output
    parser.add_argument("--output-dir", type=str, help="Output directory for results")
    parser.add_argument("--save-config", type=str, help="Save resolved configuration to file")

    return parser


def load_config(args: argparse.Namespace) -> WorkflowConfig:
    """Load and merge configuration from file and CLI arguments."""
    # Load base configuration
    if args.config:
        logger.info(f"Loading configuration from: {args.config}")
        config_path = Path(args.config)
        if config_path.suffix in ['.yaml', '.yml']:
            config = WorkflowConfig.from_yaml(config_path)
        elif config_path.suffix == '.json':
            config = WorkflowConfig.from_json(config_path)
        else:
            raise ValueError(f"Unsupported config format: {config_path.suffix}")
    elif args.dataset:
        logger.info(f"Using default configuration for dataset: {args.dataset}")
        # Create default configuration
        config = WorkflowConfig()
        config.dataset.name = args.dataset
        if args.dataset == "signal_pairs":
            config.model.input_dim = 64
            config.model.output_dim = 2
    else:
        raise ValueError("Either --config or --dataset must be specified")

    # Override with CLI arguments
    if args.data_path is not None:
        config.dataset.data_path = args.data_path
    if args.batch_size is not None:
        config.dataset.batch_size = args.batch_size
    if args.num_workers is not None:
        config.dataset.num_workers = args.num_workers

    if args.model is not None:
        config.model.name = args.model
    if args.hidden_dim is not None:
        config.model.hidden_dim = args.hidden_dim
    if args.num_nodes is not None:
        config.model.num_nodes = args.num_nodes

    if args.epochs is not None:
        config.training.epochs = args.epochs
    if args.learning_rate is not None:
        config.optimizer.learning_rate = args.learning_rate
    if args.weight_decay is not None:
        config.optimizer.weight_decay = args.weight_decay
    if args.device is not None:
        config.training.device = args.device
    if args.seed is not None:
        config.training.seed = args.seed
        config.dataset.seed = args.seed

    if args.use_amp:
        config.training.use_amp = True
    if args.checkpoint_dir is not None:
        config.training.checkpoint_dir = args.checkpoint_dir
    if args.log_dir is not None:
        config.training.log_dir = args.log_dir
    if args.verbose:
        config.training.verbose = True

    if args.output_dir is not None:
        config.evaluation.output_dir = args.output_dir

    return config


def print_config(config: WorkflowConfig):
    """Pretty print configuration."""
    print("\n" + "=" * 70)
    print("Training Configuration")
    print("=" * 70)
    print(f"Dataset:     {config.dataset.name}")
    print(f"Data Path:   {config.dataset.data_path or 'default'}")
    print(f"Batch Size:  {config.dataset.batch_size}")
    print(f"Model:       {config.model.name}")
    print(f"Hidden Dim:  {config.model.hidden_dim}")
    print(f"Num Nodes:   {config.model.num_nodes}")
    print(f"Optimizer:   {config.optimizer.name}")
    print(f"LR:          {config.optimizer.learning_rate}")
    print(f"Epochs:      {config.training.epochs}")
    print(f"Device:      {config.training.device}")
    print(f"Seed:        {config.training.seed}")
    print(f"AMP:         {config.training.use_amp}")
    print("=" * 70 + "\n")


def train_with_config(config: WorkflowConfig, *, signal_order=None, signal_test_seed=None):
    """Execute training with the given configuration."""
    logger.info("Starting training...")
    logger.info(f"Dataset: {config.dataset.name}")

    try:
        import torch
        from torch.utils.data import DataLoader, TensorDataset

        from adaptiveneuralnetwork.training.trainer import Trainer

        # 1. Resolve seed
        torch.manual_seed(config.training.seed)

        # Common DataLoader kwargs from config (F-02: respect num_workers, pin_memory)
        _use_cuda = config.training.device != "cpu" and torch.cuda.is_available()
        _loader_kwargs = {
            "batch_size": config.dataset.batch_size,
            "shuffle": config.dataset.shuffle,
            "num_workers": config.dataset.num_workers,
            "pin_memory": _use_cuda,
            "persistent_workers": config.dataset.num_workers > 0,
            "prefetch_factor": 2 if config.dataset.num_workers > 0 else None,
        }

        # 2. Load dataset
        held_out = None
        if config.dataset.name == "signal_pairs":
            from adaptiveneuralnetwork.data.signal_pairs import signal_pairs
            if (config.model.input_dim, config.model.output_dim) != (64, 2):
                raise ValueError("signal_pairs requires 64 inputs and two classes")
            source = "Two linear slopes, independent Gaussian offsets and noise (std=0.25)"
            train_dataset = signal_pairs(512, config.training.seed)
            test_seed = config.training.seed + 1 if signal_test_seed is None else signal_test_seed
            held_out = signal_pairs(512, test_seed)
            if signal_order is not None:
                from adaptiveneuralnetwork.data.signal_pairs import double_signal_pairs
                train_dataset = double_signal_pairs(train_dataset, signal_order)
        elif config.dataset.name == "mnist":
            from torchvision import datasets, transforms
            source = str(config.dataset.data_path or "data")
            transform = transforms.Compose([
                transforms.ToTensor(),
                transforms.Normalize((0.1307,), (0.3081,)),
                torch.flatten,
            ])
            train_dataset = datasets.MNIST(source, train=True, download=True, transform=transform)
        elif config.dataset.name == "annomi":
            from adaptiveneuralnetwork.data.kaggle_datasets import load_annomi_dataset
            source = str(config.dataset.data_path or "data/annomi")
            train_dataset = load_annomi_dataset(source)
        elif config.dataset.name == "curriculum":
            from blyskawica_start import start_blyskawica
            logger.info("Delegating to main Phase 2A curriculum training...")
            start_blyskawica()
            return

        elif config.dataset.name == "synthetic":
            source = "torch.randn / torch.randint"
            X = torch.randn(100, config.model.input_dim)
            y = torch.randint(0, config.model.output_dim, (100,))
            train_dataset = TensorDataset(X, y)
        else:
            raise ValueError(f"No training loader for dataset {config.dataset.name!r}")
        train_loader = DataLoader(train_dataset, **_loader_kwargs)
        provenance = {
            "name": config.dataset.name,
            "source": source,
            "samples_used": {"train": len(train_dataset), "validation": 0, "test": len(held_out) if held_out is not None else 0},
            "seed": config.training.seed,
        }

        # 3. Instantiate Model
        from adaptiveneuralnetwork.api.config import AdaptiveConfig
        from adaptiveneuralnetwork.api.model import AdaptiveModel

        adaptive_config = AdaptiveConfig(
            input_dim=config.model.input_dim,
            hidden_dim=config.model.hidden_dim,
            output_dim=config.model.output_dim,
            num_nodes=config.model.num_nodes,
            readout=config.model.readout,
            device=config.training.device
        )
        model = AdaptiveModel(adaptive_config)

        # 4. Optimizer and Trainer Setup
        optimizer = torch.optim.Adam(
            model.parameters(),
            lr=config.optimizer.learning_rate,
            weight_decay=config.optimizer.weight_decay
        )
        criterion = torch.nn.CrossEntropyLoss()

        trainer = Trainer(
            model=model,
            optimizer=optimizer,
            criterion=criterion,
            device=config.training.device,
            use_amp=config.training.use_amp,
            gradient_accumulation_steps=config.training.gradient_accumulation_steps,
            max_grad_norm=config.training.max_grad_norm,
            seed=config.training.seed
        )

        # Probe the supervised workflow without changing model state or consuming training RNG.
        from copy import deepcopy
        from tempfile import TemporaryFile
        if config.training.epochs < 1 or config.training.gradient_accumulation_steps < 1:
            raise ValueError("Training requires positive epochs and accumulation steps")
        if not (0 < config.optimizer.learning_rate < float("inf")):
            raise ValueError("Learning rate must be finite and positive")
        for folder in (config.training.checkpoint_dir, config.evaluation.output_dir):
            Path(folder).mkdir(parents=True, exist_ok=True)
            with TemporaryFile(dir=folder) as probe:
                probe.write(b"ok")
                probe.flush()
        rng_devices = [torch.device(config.training.device)] if _use_cuda else []
        with torch.random.fork_rng(devices=rng_devices):
            sample, label = next(iter(DataLoader(train_dataset, batch_size=min(4, config.dataset.batch_size))))
            probe_model = deepcopy(model)
            logits = probe_model(sample.to(config.training.device))
            probe_loss = criterion(logits, label.to(config.training.device))
            if not torch.isfinite(probe_loss):
                raise ValueError("Non-finite loss during training readiness check")
            probe_loss.backward()
            gradients = [p.grad for p in probe_model.parameters() if p.grad is not None]
            if not gradients or not all(g.isfinite().all() for g in gradients):
                raise ValueError("Missing or non-finite readiness gradients")
            del probe_model, gradients, probe_loss, logits
        logger.info("Training readiness check passed")

        comparison = {}
        if held_out is not None:
            evaluation_template = deepcopy(model).eval()
            def evaluate_signals():
                with torch.random.fork_rng(devices=rng_devices), torch.no_grad():
                    torch.random.default_generator.manual_seed(config.training.seed)
                    if _use_cuda:
                        with torch.cuda.device(config.training.device):
                            torch.cuda.manual_seed(config.training.seed)
                    evaluator = deepcopy(evaluation_template)
                    evaluator.load_state_dict(model.state_dict())
                    correct = swapped_correct = both_correct = 0
                    for inputs, labels in DataLoader(held_out, batch_size=64):
                        inputs = inputs.to(config.training.device)
                        if signal_order is not None:
                            swapped_inputs = inputs.reshape(-1, 2, 32).flip(1).reshape_as(inputs)
                            with torch.random.fork_rng(devices=rng_devices):
                                alternate = deepcopy(evaluator)
                                swapped = alternate(swapped_inputs).argmax(1).cpu()
                        predicted = evaluator(inputs).argmax(1).cpu()
                        correct += (predicted == labels).sum().item()
                        if signal_order is not None:
                            swapped_correct += (swapped == 1 - labels).sum().item()
                            both_correct += ((predicted == labels) & (swapped == 1 - labels)).sum().item()
                    if signal_order is not None:
                        return {"original": correct, "swapped": swapped_correct, "both": both_correct}
                    return correct
            # For equally spaced samples the centered time dot product ranks OLS slopes.
            signals, labels = held_out.tensors
            time = torch.linspace(-1, 1, 32)
            scores = signals.reshape(-1, 2, 32) @ (time - time.mean())
            slope_correct = (scores.argmax(1) == labels).sum().item()
            comparison = {"test_seed": test_seed, "pairs": len(held_out),
                          "slope_reference_correct": slope_correct, "correct_before": evaluate_signals()}

        if signal_order is not None:
            optimizer_steps = 0
            def count_step(*_):
                nonlocal optimizer_steps
                optimizer_steps += 1
            optimizer.register_step_post_hook(count_step)
        # 5. Fit Model
        metrics_history = trainer.fit(train_loader, num_epochs=config.training.epochs)

        if held_out is not None:
            comparison["correct_after"] = evaluate_signals()
            if signal_order is not None:
                comparison.update(order=signal_order, optimizer_steps=optimizer_steps)

        # 6. Save model checkpoint
        checkpoint_dir = Path(config.training.checkpoint_dir)
        checkpoint_dir.mkdir(parents=True, exist_ok=True)
        checkpoint_path = checkpoint_dir / f"model_{config.dataset.name}.pt"

        torch.save({
            'model_state_dict': model.state_dict(),
            'format_version': 1,
            'config': asdict(adaptive_config),
            'dataset_provenance': provenance
        }, checkpoint_path)

        # 7. Save learning curve benchmark metrics JSON
        output_dir = Path(config.evaluation.output_dir)
        output_dir.mkdir(parents=True, exist_ok=True)
        benchmark_file = output_dir / f"learning_curve_{config.dataset.name}.json"
        with open(benchmark_file, "w") as f:
            json.dump({
                "dataset": config.dataset.name,
                "batch_size": config.dataset.batch_size,
                "epochs": config.training.epochs,
                "dataset_provenance": provenance,
                "readiness_check": "passed",
                **({"signal_exercise": comparison} if comparison else {}),
                "metrics_history": metrics_history
            }, f, indent=2)

        logger.info("Training completed successfully!")
        logger.info(f"Model saved to: {checkpoint_path}")
        logger.info(f"Benchmark results saved to: {benchmark_file}")

    except Exception as e:
        logger.error(f"Training failed: {e}", exc_info=True)
        raise


def main():
    """Main entry point."""
    parser = create_parser()
    args = parser.parse_args()

    # Handle list datasets
    if args.list_datasets:
        list_datasets()
        return 0

    # Validate arguments
    if not args.config and not args.dataset:
        parser.print_help()
        print("\nError: Either --config or --dataset must be specified")
        return 1

    try:
        # Load configuration
        config = load_config(args)

        # Set logging level
        if config.training.verbose:
            logging.getLogger().setLevel(logging.DEBUG)

        # Print configuration
        print_config(config)

        # Save configuration if requested
        if args.save_config:
            config.to_yaml(args.save_config)
            logger.info(f"Configuration saved to: {args.save_config}")

        # Execute training
        train_with_config(config)

        return 0

    except Exception as e:
        logger.error(f"Training failed: {e}", exc_info=True)
        return 1


if __name__ == "__main__":
    sys.exit(main())
