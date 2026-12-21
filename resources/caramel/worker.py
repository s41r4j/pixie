"""Pixie's offline Caramel-2 worker. Stdin and stdout carry JSON lines."""

import base64
import contextlib
import json
import re
from pathlib import Path
import sys
import time

# Keep native synthesis diagnostics away from the line protocol.
protocol = sys.stdout
sys.stdout = sys.stderr

import numpy as np
from caramel import CaramelEngine, VOICES


def emit(**data):
    print(json.dumps(data), file=protocol, flush=True)


def phrases(text):
    for phrase in re.split(r"(?<=[.!?;])\s+", text.strip()):
        words = phrase.split()
        for start in range(0, len(words), 24):
            yield " ".join(words[start:start + 24])


started = time.monotonic()
engine = CaramelEngine(Path(sys.argv[1]))
emit(ready=True, load_ms=round((time.monotonic() - started) * 1000))
for line in sys.stdin:
    try:
        request = json.loads(line)
        voice = request["voice"]
        tone = request.get("tone", "normal")
        if voice not in VOICES:
            raise ValueError("Unknown Caramel-2 voice")
        for phrase in phrases(request["text"]):
            stream = engine.stream(phrase, voice, style=tone)
            with contextlib.closing(stream):
                for chunk in stream:
                    samples = np.rint(np.clip(chunk, -1.0, 1.0) * 32767).astype("<i2")
                    emit(pcm=base64.b64encode(samples.tobytes()).decode("ascii"))
        emit(done=True)
    except Exception as error:
        emit(error=str(error))
