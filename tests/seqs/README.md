# ![Pulseq Logo](https://pulseq.github.io/logo.png) Test Sequences

Originally from [pulseq-frame/test-seqs](https://github.com/pulseq-frame/test-seqs). Every `.seq` file in this folder is parsed and interpreted by `tests/seq_files.rs`.

This repository contains [pulseq](https://pulseq.github.io/) sequences that can be used to test importers, simulations etc. To add a sequence, put the `.seq` file anywhere below this folder.

## PyPulseq Example Sequences

The example .seq files provided by [pypulseq](https://github.com/imr-framework/pypulseq) 1.2, 1.3, 1.4.0, 1.4.2, 1.5.0.post1 and 1.5.0.post2 are included in `pypulseq/<version>/`.

Versions from 1.4.2 on are generated with `generate_examples.py`, which creates a separate virtual environment per pypulseq version (using `uv` if available), downloads the example scripts from the matching git tag and runs all of them:

```
python tests/seqs/pypulseq/generate/generate_examples.py 1.4.2.post2 1.5.0.post2
```

In 1.4.2.post2, `write_2Dt1_mprage.py` and `write_3Dt1_mprage.py` fail inside pypulseq (block duration not on the raster), so these two files are missing for that version.

The older versions (up to 1.5.0.post1) were generated with `generate.py`, which runs the per-version scripts next to it (written for Windows).

## Single-shot Spiral TSE

The included `spiral-TSE/ssTSE.seq` is an output of [Jürgen Hennig's single-shot-spiral-TSE](https://github.com/HennigJue/single-shot-spiral-TSE). The code provides multiple sequence options, in the future more .seq files might be included for different settings.
