import unittest
import numpy as np

from conversation import (Word, windows, attach, tokens, restore_switches, choose,
                          english_agreement, flag_uncertain_endings, echoed_term,
                          restarted_phrase)
from voices import RATE, Span, regions, split_regions, cluster
from overlap import consensus, filtered


class ConversationTests(unittest.TestCase):
    def test_speech_window_boundaries_are_independent_of_speakers(self):
        x = np.ones(RATE * 25 + 32, dtype=np.float32)
        x[RATE*9:RATE*10] = 0
        spans = list(windows(x))
        self.assertTrue(9*RATE < spans[0][1] < 10*RATE)
        self.assertEqual(sum(b-a for a,b in spans), len(x))
        self.assertTrue(all(3*RATE <= b-a <= 14*RATE for a,b in spans))

    def test_words_in_gaps_preserved_exactly_once(self):
        groups = attach([Word(t,i) for i,t in enumerate("abcdefg")],
                        [Span(.4,2,0),Span(4,5.7,1)])
        self.assertEqual(["".join(w.text for w in g) for g in groups], ["abc","defg"])

    def test_join_malayalam_marks_and_punctuation(self):
        words = tokens([" ന","ീ"," ","വാ","?"],[0,.1,.2,.3,.4],2.,1.)
        self.assertEqual(words,[Word("നീ",2.),Word("വാ?",2.3)])

    def test_nested_voice_does_not_cut_main_speaker(self):
        spans = regions([dict(start=0,end=4,speaker=0),
                         dict(start=1,end=2,speaker=1)],4)
        self.assertEqual(spans,[Span(0.,4.,0,overlap=True)])

    def test_repeated_short_turns(self):
        parts = split_regions([Span(0.,1.8,0),Span(2.,3.8,1)])
        self.assertEqual(len(parts),4)
        v = np.array([[1,0],[0,1],[1,0],[0,1]],float)
        labels = cluster(v,[.9]*4)
        self.assertEqual([k for k,_ in labels], [0,1,0,1])

    def test_english_needs_confirmation(self):
        self.assertTrue(english_agreement("Please review this", "PLEASE REVIEW THIS."))
        self.assertFalse(english_agreement("meeting", ""))
        self.assertEqual(restore_switches("ടീം മീറ്റിംഗ്", "ടീം മീറ്റിംഗ്", "money"),"ടീം മീറ്റിംഗ്")
        self.assertEqual(restore_switches("ഒരു ടീം", "ഒരു team", "team"), "ഒരു team")

    def test_multiple_code_switches_keep_endings(self):
        self.assertEqual(restore_switches("ഓവൽ ഷേപ്പിലാ.", "ovel shape", "Oval"),"oval shape-ilaa.")
        self.assertEqual(restore_switches("സ്പേസിൽ", "space", "space"),"space-il")

    def test_prevent_changed_numbers_and_lost_questions(self):
        self.assertEqual(choose("Was it 3?", "Was it 8.", "", .9), "Was it 3?")
        self.assertEqual(choose("Ready?", "Ready", "", .9), "Ready?")
        self.assertEqual(choose("", "നാളെ?", "", .8),"നാളെ?")

    def test_flag_does_not_rewrite_unknown_question(self):
        rows = [dict(text="ശരിയാണ്",end=2.,speaker=0,flags=[]),
                dict(text="ശരിയല്ല",start=2.,speaker=1,flags=[])]
        flag_uncertain_endings(rows)
        self.assertIn("Check question ending",rows[0]["flags"])
        self.assertEqual(rows[0]["text"],"ശരിയാണ്")

    def test_agreement_is_required_for_overlap_candidates(self):
        self.assertFalse(consensus(["maybe later","other"],["maybe later"],""))
        self.assertFalse(consensus(["maybe later"]*2,["maybe later"],"maybe later."))
        self.assertEqual(consensus(["maybe later"]*2,["maybe later"],"yes"),"maybe later")

    def test_identical_channels_cancel(self):
        x = np.random.default_rng(3).normal(size=RATE).astype(np.float32)
        for signal in filtered(np.stack([x,x],axis=1),(0.,.45),(.5,1),256):
            self.assertTrue(np.max(np.abs(signal)) < .0001)

    def test_repeated_loanword_needs_context_and_agreement(self):
        args = ("ടീം എന്ന്", "ടീം തന്നെ വരും", "team തന്നെ വരും")
        self.assertEqual(echoed_term("our team", *args), "team തന്നെ വരും")
        self.assertFalse(echoed_term("other group", *args))
        self.assertFalse(echoed_term("our team", args[0], "ടീം വരില്ല", args[2]))
        self.assertFalse(echoed_term("our team", args[0], "ടീം 5 തന്നെ വരും", args[2]))

    def test_restart_needs_matching_audio_and_same_speaker(self):
        row = dict(speaker=0, end=3, text="വരും നമ്മുടെ അല്ല", draft="വരും നമ്മുടെ നാട്ടിലല്ല")
        following = dict(speaker=0, start=4, text="നമ്മുടെ നാട്ടിൽ എവിടെ")
        clips = ["വരും നമ്മുടെ നാട്ടിൽ?", "വരും നമ്മുടെ നാട്ടിൽ"]
        # A different draft ending alone is insufficient evidence.
        self.assertFalse(restarted_phrase(row, following, clips))
        row["draft"] = "വരും നമ്മുടെ നാട്ടിൽ അല്ല"
        self.assertEqual(restarted_phrase(row, following, clips), "വരും നമ്മുടെ നാട്ടിൽ…")
        self.assertFalse(restarted_phrase(row, following, [clips[0], "വരും"]))
        self.assertFalse(restarted_phrase(row, dict(following,speaker=1), clips))
        self.assertFalse(restarted_phrase(row, dict(following,start=10), clips))
        self.assertFalse(restarted_phrase(row, dict(following,text="നാളെ മതി"), clips))
