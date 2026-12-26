import unittest

import numpy as np

from worker import RATE, spans


class WindowTests(unittest.TestCase):
    def test_turns_partition_audio(self):
        audio = np.zeros(18 * RATE + 17, dtype=np.float32)
        turns = [
            dict(speaker=0, start=0.25, end=9),
            dict(speaker=1, start=10, end=17.99),
        ]
        parts = list(spans(audio, turns))
        self.assertEqual(parts[0][0], 0)
        self.assertEqual(parts[-1][1], len(audio))
        self.assertEqual(max(b for a,b,s in parts if s == 0), 9.5 * RATE)
        self.assertEqual(min(a for a,b,s in parts if s == 1), 9.5 * RATE)
        self.assertTrue(all(0 < b-a <= 6*RATE for a,b,_ in parts))
        self.assertTrue(all(p[1] == q[0] for p,q in zip(parts, parts[1:])))

    def test_unknown_speaker_and_short_tail(self):
        audio = np.zeros(6 * RATE + 1, dtype=np.float32)
        parts = list(spans(audio, []))
        self.assertEqual(len(parts), 2)
        self.assertEqual(sum(b-a for a,b,_ in parts), len(audio))

    def test_choose_quiet_interval(self):
        audio = np.ones(9 * RATE, dtype=np.float32)
        audio[5*RATE:5*RATE+1600] = 0
        cut = next(spans(audio, []))[1]
        self.assertTrue(5*RATE < cut < 5*RATE + 1600)
