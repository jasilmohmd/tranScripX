# Local bilingual review

The Windows worker runs once per recording. It reads 16 kHz mono PCM16, finds pauses in longer passages and decodes speech before assigning words to speakers. Parakeet and Zipformer check English passages. Koyal reads Malayalam, and Gama and English readings help check mixed words. TitaNet compares short voice samples to refine speaker changes. The worker rechecks short replies against longer readings and flags disagreements, possible overlaps and uncertain speakers. The specialist models run on the CPU. Whisper uses CUDA when built with that feature.

For brief interruptions inside another speaker's turn, the worker can compare stereo channel differences with nearby solo speech in the first 20 minutes. It shows matching readings from several filters as separate replay suggestions. They can still be fragments of the main voice. The main transcript assigns one speaker at a time. Speaker numbers are estimates. Short or quiet sections can be missed.

Without the Koyal directory, the worker uses the previous Vartha pipeline with IndicConformer and speaker-based cuts. Fast mode and Hindi use Whisper. Whisper also provides a fallback if the worker fails. Check the displayed status and replay uncertain audio before relying on the text.

## Current speech checkpoint

The v3 worker checks a repeated English term against the previous speaker's spelling, the sounds in both Malayalam readings and the bilingual alternative. It can also recover an interrupted phrase when two shorter decodes agree, the longer reading supports the phrase and the same speaker repeats it shortly afterwards. It marks the cutoff with an ellipsis and leaves the second voice as a separate suggestion. These are review aids. An uncertain question ending stays flagged and is excluded from note selection.

Re-import a recording to evaluate new worker changes. Existing sessions keep their original readings. Keep the previous results for comparison, listen to the flagged audio and check any change on another recording. See the [benchmark procedure](../bench/README.md) and [session handoff](../HANDOFF.md).

## Provenance

The local model setup uses [Koyal Malayalam 120M ONNX by Adalat AI](https://huggingface.co/adalat-ai/koyal-ml-120m-1.0-onnx), distributed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The full precision model files are unmodified.

The decoder, reconciliation and regression files under `review/vartha/` are adapted from the local Vartha repository, `tools/live-test`, implementation `4a541dd` at documentation checkpoint `6970778`. Model paths support the tranScripX models directory. The custom Gama implementation uses PyTorch weights-only loading. It is not verified as equivalent to NeMo. The scoring conventions follow Vartha's `scripts/evaluation.py`.

No top-level Vartha license was present at that checkpoint. Keep these files private pending permission and attribution review. The tranScripX MIT notice only addresses original tranScripX work. No permission to redistribute the imported code or weights is asserted. The model sources, revision identifiers and file digests are in `provision.py`. It downloads weights only during explicit setup. No model weights are tracked in Git.

## Checks

From the project root in PowerShell, run each test suite separately because Vartha uses local module names.

```powershell
.\.review-venv\Scripts\python.exe review\provision.py --check
.\.review-venv\Scripts\python.exe -m unittest discover -s review\vartha
.\.review-venv\Scripts\python.exe -m unittest discover -s review
.\.review-venv\Scripts\python.exe -m unittest discover -s bench
```

To exercise the desktop UI through the backend, install Playwright Core for Node and Edge, and generate the synthetic audio with `scripts/make_test_audio.ps1` if needed. Run `node scripts/test-studio.cjs` for Whisper and set `$env:TEST_FULL='1'` for the specialist models plus local Qwen. The test uses a separate database and deletes only its synthetic recording. Use no private data in place of that synthetic fixture.
