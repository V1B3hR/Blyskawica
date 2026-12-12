"""Balanced pairs of linear signals with independent offsets and observation noise."""
import torch
from torch.utils.data import TensorDataset


def signal_pairs(count, seed):
    generator = torch.Generator().manual_seed(seed)
    labels = (torch.arange(count) % 2)[torch.randperm(count, generator=generator)]
    slow = torch.rand(count, 1, generator=generator) * 0.5
    gap = 0.5 + torch.rand(count, 1, generator=generator)
    slopes = slow + gap * (torch.arange(2) == labels[:, None])
    offsets = torch.randn(count, 2, 1, generator=generator) * 0.5
    noise = torch.randn(count, 2, 32, generator=generator) * 0.25
    signals = offsets + slopes[:, :, None] * torch.linspace(-1, 1, 32) + noise
    return TensorDataset(signals.flatten(1), labels)


def double_signal_pairs(dataset, order):
    signals, labels = dataset.tensors
    if order == "repeat":
        second, targets = signals, labels
    elif order == "swap":
        second = signals.reshape(-1, 2, 32).flip(1).reshape_as(signals)
        targets = 1 - labels
    else:
        raise ValueError(f"Unknown signal order: {order}")
    return TensorDataset(torch.cat([signals, second]), torch.cat([labels, targets]))
