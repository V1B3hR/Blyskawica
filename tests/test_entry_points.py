import os

"""
Tests for unified training and evaluation entry points.

These tests validate the configuration system and CLI interfaces
without requiring heavy dependencies like torch.
"""

# Test configuration loading without importing torch-dependent modules
import sys  # noqa: E402
import tempfile  # noqa: E402
from pathlib import Path  # noqa: E402

import pytest  # noqa: E402

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

# Import the config directly from train.py to avoid torch dependency
import eval as eval_module  # noqa: E402
import train  # noqa: E402


class TestConfigurationSystem:
    """Test configuration classes and serialization."""

    def test_dataset_config_defaults(self):
        """Test DatasetConfig with default values."""
        config = train.DatasetConfig()
        assert config.name == "mnist"
        assert config.batch_size == 64
        assert config.seed == 42

    def test_model_config_defaults(self):
        """Test ModelConfig with default values."""
        config = train.ModelConfig()
        assert config.name == "adaptive"
        assert config.hidden_dim == 128
        assert config.num_nodes == 64

    def test_workflow_config_to_dict(self):
        """Test WorkflowConfig conversion to dictionary."""
        config = train.WorkflowConfig()
        config_dict = config.to_dict()

        assert "dataset" in config_dict
        assert "model" in config_dict
        assert "optimizer" in config_dict
        assert "training" in config_dict
        assert "evaluation" in config_dict

    def test_workflow_config_from_dict(self):
        """Test WorkflowConfig creation from dictionary."""
        config_dict = {
            "dataset": {"name": "cifar10", "batch_size": 128},
            "model": {"hidden_dim": 256},
            "training": {"epochs": 20}
        }
        config = train.WorkflowConfig.from_dict(config_dict)

        assert config.dataset.name == "cifar10"
        assert config.dataset.batch_size == 128
        assert config.model.hidden_dim == 256
        assert config.training.epochs == 20

    def test_workflow_config_yaml_roundtrip(self):
        """Test saving and loading configuration from YAML."""
        config = train.WorkflowConfig()
        config.dataset.name = "test_dataset"
        config.model.hidden_dim = 512
        config.training.epochs = 15

        with tempfile.NamedTemporaryFile(mode='w', suffix='.yaml', delete=False) as f:
            yaml_path = f.name

        try:
            # Save to YAML
            config.to_yaml(yaml_path)

            # Load from YAML
            loaded_config = train.WorkflowConfig.from_yaml(yaml_path)

            assert loaded_config.dataset.name == "test_dataset"
            assert loaded_config.model.hidden_dim == 512
            assert loaded_config.training.epochs == 15
        finally:
            Path(yaml_path).unlink()

    def test_config_file_templates_valid(self):
        """Test that configuration file templates are valid."""
        config_dir = Path(__file__).parent.parent / "config" / "training"

        if not config_dir.exists():
            pytest.skip("Config directory not found")

        config_files = list(config_dir.glob("*.yaml"))
        assert len(config_files) > 0, "No config files found"

        for config_file in config_files:
            # Should load without errors
            config = train.WorkflowConfig.from_yaml(config_file)
            assert config is not None
            assert config.dataset.name is not None
            assert config.training.epochs > 0


class TestTrainScript:
    """Test train.py functionality."""

    def test_available_datasets_defined(self):
        """Test that AVAILABLE_DATASETS is defined."""
        assert hasattr(train, 'AVAILABLE_DATASETS')
        assert len(train.AVAILABLE_DATASETS) > 0
        assert "mnist" in train.AVAILABLE_DATASETS

    def test_create_parser(self):
        """Test argument parser creation."""
        parser = train.create_parser()
        assert parser is not None

        # Test help doesn't crash
        try:
            parser.parse_args(['--help'])
        except SystemExit:
            pass  # Expected for --help

    def test_load_config_with_dataset(self):
        """Test loading config with dataset argument."""
        # Create mock args
        class Args:
            config = None
            dataset = "mnist"
            data_path = None
            batch_size = None
            num_workers = None
            model = None
            hidden_dim = None
            num_nodes = None
            epochs = None
            learning_rate = None
            weight_decay = None
            device = None
            seed = None
            use_amp = False
            checkpoint_dir = None
            log_dir = None
            verbose = False
            output_dir = None

        config = train.load_config(Args())
        assert config.dataset.name == "mnist"

    def test_load_config_with_overrides(self):
        """Test loading config with CLI overrides."""
        class Args:
            config = None
            dataset = "cifar10"
            data_path = "/custom/path"
            batch_size = 256
            num_workers = 8
            model = None
            hidden_dim = 512
            num_nodes = None
            epochs = 25
            learning_rate = 0.01
            weight_decay = None
            device = "cpu"
            seed = 123
            use_amp = True
            checkpoint_dir = None
            log_dir = None
            verbose = True
            output_dir = None

        config = train.load_config(Args())
        assert config.dataset.name == "cifar10"
        assert config.dataset.data_path == "/custom/path"
        assert config.dataset.batch_size == 256
        assert config.dataset.num_workers == 8
        assert config.model.hidden_dim == 512
        assert config.training.epochs == 25
        assert config.optimizer.learning_rate == 0.01
        assert config.training.device == "cpu"
        assert config.training.seed == 123
        assert config.training.use_amp == True  # noqa: E712


class TestEvalScript:
    """Test eval.py functionality."""

    def test_create_parser(self):
        """Test argument parser creation."""
        parser = eval_module.create_parser()
        assert parser is not None

        # Test help doesn't crash
        try:
            parser.parse_args(['--help'])
        except SystemExit:
            pass  # Expected for --help

    def test_load_eval_config(self):
        """Test loading evaluation config."""
        class Args:
            config = None
            dataset = "mnist"
            data_path = None
            batch_size = 64
            device = "cpu"
            output_dir = None
            save_predictions = False
            metrics = None

        config = eval_module.load_eval_config(Args())
        assert config.dataset.name == "mnist"
        assert config.evaluation.batch_size == 64
        assert config.training.device == "cpu"


def test_training_checkpoint_and_public_evaluation(tmp_path, monkeypatch):
    import json
    import struct
    import subprocess

    import torch

    root = Path(train.__file__).parent
    env = dict(os.environ, PYTHONIOENCODING="utf-8", OMP_NUM_THREADS="1")

    def cli(script, *args, success=True):
        result = subprocess.run(
            [sys.executable, str(root / script), *args], cwd=tmp_path,
            env=env, capture_output=True, encoding="utf-8", timeout=120,
        )
        assert (result.returncode == 0) == success, result.stdout + result.stderr

    cli("train.py", "--dataset", "cifar10", success=False)
    cli("train.py", "--dataset", "annomi", "--data-path", "missing", success=False)
    cli("eval.py", "--checkpoint", "missing.pt", success=False)
    assert not list(tmp_path.rglob("*.pt"))
    assert not list(tmp_path.rglob("*.json"))

    raw = tmp_path / "data/MNIST/raw"
    raw.mkdir(parents=True)
    for split in ("train", "t10k"):
        (raw / f"{split}-images-idx3-ubyte").write_bytes(
            struct.pack(">IIII", 2051, 4, 28, 28) + bytes(range(196)) * 16
        )
        (raw / f"{split}-labels-idx1-ubyte").write_bytes(
            struct.pack(">II", 2049, 4) + bytes(range(4))
        )

    for dataset, hidden, count in [("mnist", 8, 4), ("synthetic", 128, 100)]:
        cli("train.py", "--dataset", dataset, "--epochs", "1", "--batch-size", str(count),
            "--num-workers", "0", "--device", "cpu", "--hidden-dim", str(hidden),
            "--num-nodes", "4", "--checkpoint-dir", "saved", "--output-dir", "reports")
        checkpoint = tmp_path / "saved" / f"model_{dataset}.pt"
        saved = torch.load(checkpoint, weights_only=True)
        report = json.loads((tmp_path / "reports" / f"learning_curve_{dataset}.json").read_text())
        assert saved["config"]["hidden_dim"] == hidden
        assert saved["dataset_provenance"] == report["dataset_provenance"]
        assert report["dataset_provenance"]["samples_used"] == {"train": count, "validation": 0, "test": 0}
    cli("eval.py", "--checkpoint", "saved/model_mnist.pt", "--dataset", "mnist",
        "--batch-size", "4", "--output-dir", "evaluated")
    result = json.loads(next((tmp_path / "evaluated").glob("*.json")).read_text())
    assert result["metrics"]["loss"] >= 0

    from adaptiveneuralnetwork.api.config import AdaptiveConfig
    from adaptiveneuralnetwork.api.model import AdaptiveModel
    from adaptiveneuralnetwork.eval.run_deterministic_eval import load_model_and_data

    monkeypatch.chdir(tmp_path)
    path = "saved/model_mnist.pt"
    torch.manual_seed(321)
    loaded, loader = load_model_and_data(path, "mnist", 4, torch.device("cpu"))
    saved = torch.load(path, weights_only=True)
    torch.manual_seed(321)
    reference = AdaptiveModel(AdaptiveConfig(**saved["config"])).eval()
    from adaptiveneuralnetwork.central_nervous_system.workspace import GlobalWorkspace
    reference.dynamics.workspace = GlobalWorkspace(8, capacity=5)
    reference.load_state_dict(saved["model_state_dict"])
    for name, tensor in loaded.state_dict().items():
        assert torch.equal(tensor, saved["model_state_dict"][name])
    inputs, _ = next(iter(loader))
    with torch.no_grad():
        torch.manual_seed(123)
        actual = loaded(inputs)
        torch.manual_seed(123)
        torch.testing.assert_close(actual, reference(inputs))


def test_signal_pairs_are_balanced_reproducible_and_independent():
    import torch

    from adaptiveneuralnetwork.data.signal_pairs import signal_pairs

    inputs, labels = signal_pairs(512, 42).tensors
    repeated = signal_pairs(512, 42)
    assert torch.equal(inputs, repeated.tensors[0])
    assert torch.equal(labels, repeated.tensors[1])
    assert labels.bincount().tolist() == [256, 256]
    other_inputs, _ = signal_pairs(512, 43).tensors
    assert torch.cat([inputs, other_inputs]).unique(dim=0).size(0) == 1024
    slopes = inputs.reshape(-1, 2, 32) @ torch.linspace(-1, 1, 32)
    assert (slopes.argmax(1) == labels).float().mean() > 0.95


def test_matched_signal_training_sets():
    import torch

    from adaptiveneuralnetwork.data.signal_pairs import double_signal_pairs, signal_pairs

    base = signal_pairs(512, 42)
    inputs, labels = base.tensors
    repeat, repeat_labels = double_signal_pairs(base, "repeat").tensors
    swapped, swap_labels = double_signal_pairs(base, "swap").tensors
    assert repeat.shape == swapped.shape == (1024, 64)
    assert torch.equal(repeat[:512], inputs) and torch.equal(repeat[512:], inputs)
    assert torch.equal(swapped[:512], inputs)
    assert torch.equal(swapped[512:, :32], inputs[:, 32:])
    assert torch.equal(swapped[512:, 32:], inputs[:, :32])
    assert torch.equal(repeat_labels, labels.repeat(2))
    assert torch.equal(swap_labels, torch.cat((labels, 1 - labels)))


def test_signed_mean_changes_only_model_readout():
    from dataclasses import replace

    import torch

    from adaptiveneuralnetwork.api.config import AdaptiveConfig
    from adaptiveneuralnetwork.api.model import AdaptiveModel

    cfg = AdaptiveConfig(num_nodes=16, hidden_dim=32, input_dim=64, output_dim=2)
    for seed in (42, 142, 242):
        torch.manual_seed(seed)
        baseline = AdaptiveModel(cfg)
        rng_after_baseline = torch.get_rng_state()
        torch.manual_seed(seed)
        signed = AdaptiveModel(replace(cfg, readout="signed_hidden_mean"))
        assert torch.equal(torch.get_rng_state(), rng_after_baseline)
        for key, value in baseline.state_dict().items():
            if not key.startswith("output_projection."):
                assert torch.equal(signed.state_dict()[key], value)
        with torch.no_grad():
            logits = signed(torch.randn(4, 64))
            expected = signed.output_projection(signed.node_state.hidden_state.mean(dim=1))
            torch.testing.assert_close(logits, expected)


if __name__ == "__main__":
    pytest.main([__file__, "-v"])
