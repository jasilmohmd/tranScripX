# Local bilingual review

The Windows worker runs once per recording, after Whisper and speaker separation. It reads 16 kHz mono PCM16, divides adjacent speakers at their midpoint, and looks for quiet intervals around five seconds inside each turn. It compares two nearby sections from the same speaker at a time. It returns a bilingual draft, Strict reading, Full phrases reading and optional alternative. The specialist models run on the CPU. Whisper uses CUDA when built with that feature. Closing the worker before generating notes frees model memory.

The app uses the Full phrases result when available. Whisper stays available for comparison and is used if the worker fails or is unavailable. No model has established superior accuracy on spontaneous code switching here. A difference between readings is a reason to listen again. Short or very quiet sections may be missed. Overlapping speech is assigned to one speaker. Speaker numbers are estimates.

## Provenance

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
