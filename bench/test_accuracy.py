import unittest
from evaluate import normalize, score_session, wer, cer


class Accuracy(unittest.TestCase):
    def test_vowel_signs(self):
        self.assertEqual(len(set(map(normalize, ["കി","കീ","കു","കൂ"]))), 4)
        self.assertEqual(wer("കി","കീ"), 1)
        self.assertEqual(cer("കി","കീ"), 0.5)
        self.assertEqual(normalize("വന്‍"), "വന്‍")

    def test_reference_is_required(self):
        for metric in (wer, cer):
            with self.assertRaises(ValueError):
                metric("...", "")

    def test_separate_scripts(self):
        session = {"options":{"script":"manglish"}, "transcript":{
            "segments":[{"text":"ഇന്ന് meeting"}],
            "cleaned":"[00:00] Speaker 1: Innu meeting.",
            "review":{"rows":[{"text":"ഇന്ന് meeting","draft":"ഇന്ന്", "strict":"ഇന്ന് meeting"}]}}}
        scored = score_session(session, "ഇന്ന് meeting", "Innu meeting")
        self.assertEqual(scored["whisper"]["wer"], 0)
        self.assertEqual(scored["manglish"]["wer"], 0)
        self.assertEqual(scored["draft"]["wer"], 0.5)
        self.assertIsNone(score_session(session, "ഇന്ന് meeting")["manglish"]["wer"])
        self.assertIsNone(score_session(session)["whisper"]["wer"])
        session["transcript"]["review"]["rows"][0]["engine"] = "Koyal"
        new = score_session(session, "ഇന്ന് meeting")
        self.assertEqual(new["long_context"]["wer"], 0.5)
        self.assertEqual(new["reviewed"]["wer"], 0)
