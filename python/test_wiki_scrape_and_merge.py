import importlib.util
import json
import unittest
from pathlib import Path
from unittest import mock


MODULE_PATH = Path(__file__).with_name("wiki_scrape_and_merge.py")
SPEC = importlib.util.spec_from_file_location("wiki_scrape_and_merge", MODULE_PATH)
wiki = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
SPEC.loader.exec_module(wiki)

FIXTURES_DIR = Path(__file__).parent / "fixtures" / "wiki"


def subtitle(index, speaker, text):
    return {
        "Index": index,
        "Start Time": "00:00:00,000",
        "End Time": "00:00:01,000",
        "Speaker": speaker,
        "Text": text,
    }


class WikitextParsingTests(unittest.TestCase):
    def test_loads_table_and_legacy_transcript_fixtures(self):
        table = (FIXTURES_DIR / "table-transcript.txt").read_text(encoding="utf-8")
        legacy = (FIXTURES_DIR / "legacy-transcript.txt").read_text(encoding="utf-8")

        self.assertEqual(
            wiki.parse_transcript_from_wikitext(table),
            [("LPC", "Hello, there."), ("Pam", "Can I help you?")],
        )
        self.assertEqual(
            wiki.parse_transcript_from_wikitext(legacy),
            [
                (None, "[ring]"),
                (None, "Squaresville."),
                ("LPC", "Hi."),
                (None, "Hello?"),
                ("LPC", "Yes, I was calling about my overalls."),
            ],
        )

    def test_extracts_unquoted_table_attributes(self):
        cell = '| style=width:13%; text-align:right; |Man (2):'
        self.assertEqual(wiki._extract_speaker_name(wiki._extract_cell_content(cell)), "Man (2)")

    def test_parses_styled_transcript_table(self):
        source = """
== Transcript ==
{| class="wikitable"
|-
| style=width:13%; text-align:right; |[[Caller|<span>LPC</span>]]:
| style="width:87%;" | Hello, there.
|}
== Notes ==
"""
        self.assertEqual(wiki.parse_transcript_from_wikitext(source), [("LPC", "Hello, there.")])

    def test_parses_legacy_bold_lpc_and_plain_respondent_lines(self):
        source = """{{Track_Info|title1 = Squaresville|length = 2:25}}
''[ring]''

Squaresville.

<b>Hi.</b>

Hello?

'''Yes, I was calling about my overalls.'''
==See also==
"""
        self.assertEqual(
            wiki.parse_transcript_from_wikitext(source),
            [(None, "[ring]"), (None, "Squaresville."), ("LPC", "Hi."),
             (None, "Hello?"), ("LPC", "Yes, I was calling about my overalls.")],
        )

    def test_does_not_parse_arbitrary_article_prose_as_legacy_transcript(self):
        self.assertEqual(wiki.parse_transcript_from_wikitext("A normal article paragraph."), [])

    def test_reports_incomplete_legacy_transcript_status(self):
        source = "{{Track_Info|title1=x}}{{TranscriptIncomplete}}\n\n'''Hello.'''"
        rows = wiki.parse_transcript_from_wikitext(source)
        self.assertEqual(wiki.transcript_page_status(source, rows)["scrape_status"], "transcript_incomplete")
        self.assertEqual(wiki.transcript_page_status(source, rows)["parser"], "legacy_prose")

    def test_transcript_needed_heading_is_not_scraped_as_dialogue(self):
        source = "{{Track_Info|title1=x}}\n== Track transcription ==\n{{TranscriptNeeded}}"
        rows = wiki.parse_transcript_from_wikitext(source)
        self.assertEqual(rows, [])
        self.assertEqual(wiki.transcript_page_status(source, rows)["scrape_status"], "transcript_needed")

    def test_single_article_paragraph_is_not_a_legacy_transcript(self):
        source = '{{Track_Info|title1=x}}\n"X" is a track released on an album.'
        self.assertEqual(wiki.parse_transcript_from_wikitext(source), [])

    def test_cleans_external_link_labels(self):
        raw = "Call [https://example.test/wiki/Person Evonne Goolagong] today."
        self.assertEqual(wiki._clean_wiki_text(raw), "Call Evonne Goolagong today.")

    def test_short_wiki_speaker_does_not_replace_existing_full_name(self):
        self.assertEqual(
            wiki._prefer_existing_specific_speaker("Alex Trebek", "Alex"),
            "Alex Trebek",
        )
        self.assertEqual(wiki._prefer_existing_specific_speaker("SPEAKER_01", "Alex"), "Alex")

    def test_all_caps_wiki_speaker_does_not_replace_existing_name_case(self):
        self.assertEqual(
            wiki._prefer_existing_specific_speaker("Eddie Money", "EDDIE MONEY"),
            "Eddie Money",
        )
        self.assertEqual(
            wiki._prefer_existing_specific_speaker("eddie money", "EDDIE MONEY"),
            "eddie money",
        )


class AlignmentTests(unittest.TestCase):
    def test_fixture_alignment_preserves_indexes_and_speaker_labels(self):
        table = (FIXTURES_DIR / "table-transcript.txt").read_text(encoding="utf-8")
        entries = json.loads((FIXTURES_DIR / "subtitles.json").read_text(encoding="utf-8"))
        source = wiki.parse_transcript_from_wikitext(table)

        aligned = wiki.align_wiki_to_json(source, entries)

        self.assertEqual([item["json_index"] for item in aligned], [1, 2, 3])
        by_index = {item["json_index"]: item for item in aligned}
        self.assertEqual(by_index[1]["wiki_speaker"], "LPC")
        self.assertEqual(by_index[2]["wiki_speaker"], "LPC")
        self.assertEqual(by_index[3]["wiki_speaker"], "Pam")

    def test_splits_one_wiki_turn_across_timestamped_subtitles(self):
        source = [(None, "Hey, uh, sir, I think you called the other day. What I do is set up an interview, okay?")]
        entries = [
            subtitle(1, "SPEAKER_02", "Hey, sir, I think you called the other day."),
            subtitle(2, "SPEAKER_02", "What I do is set up an interview."),
        ]
        aligned = wiki.align_wiki_to_json(source, entries)
        self.assertEqual(len(aligned), 2)
        self.assertTrue(all(item["text_split_from_group"] for item in aligned))
        self.assertEqual(aligned[0]["wiki_text"], "Hey, uh, sir, I think you called the other day.")
        self.assertEqual(aligned[1]["wiki_text"], "What I do is set up an interview, okay?")
        self.assertEqual(aligned[0]["wiki_group_text"], source[0][1])

    def test_grouped_fragments_use_their_combined_timestamp_span(self):
        source = [("LPC", "Hello there.", "00:00:01,000", "00:00:05,000")]
        entries = [
            dict(subtitle(1, "SPEAKER_00", "Hello"), **{
                "Start Time": "00:00:01,000", "End Time": "00:00:03,000"
            }),
            dict(subtitle(2, "SPEAKER_00", "there."), **{
                "Start Time": "00:00:03,000", "End Time": "00:00:05,000"
            }),
        ]
        aligned = wiki.align_wiki_to_json(source, entries)
        self.assertEqual(len(aligned), 2)
        self.assertEqual(aligned[0]["timestamp_delta"], 0.0)
        self.assertFalse(aligned[0]["timestamp_mismatch"])

    def test_alignment_does_not_group_by_incorrect_diariser_code(self):
        wiki_lines = [
            ("Pam", "This is Pam, can I help you?"),
            ("LPC", "Let's talk procedure for a second."),
        ]
        entries = [
            subtitle(1, "SPEAKER_00", "Sure."),
            subtitle(2, "SPEAKER_01", "This is Pam."),
            subtitle(3, "SPEAKER_00", "Can I help you?"),
            subtitle(4, "SPEAKER_00", "Let's talk procedure for a second."),
        ]
        aligned = {item["json_index"]: item for item in wiki.align_wiki_to_json(wiki_lines, entries)}
        self.assertEqual(aligned[1]["match_type"], "unmatched_json")
        self.assertEqual(aligned[2]["wiki_speaker"], "Pam")
        self.assertEqual(aligned[3]["wiki_speaker"], "Pam")
        self.assertEqual(aligned[4]["wiki_speaker"], "LPC")

    def test_duplicate_subtitle_indices_are_rejected(self):
        entries = [subtitle(1, "SPEAKER_00", "One"), subtitle(1, "SPEAKER_00", "Two")]
        with self.assertRaisesRegex(ValueError, "duplicate Index 1"):
            wiki.align_wiki_to_json([("LPC", "One")], entries)

    def test_grouped_fragments_count_as_one_mapping_observation(self):
        alignments = [
            {
                "json_speaker": "SPEAKER_00",
                "wiki_speaker": "LPC",
                "similarity": 0.9,
                "wiki_indices": [3],
            },
            {
                "json_speaker": "SPEAKER_00",
                "wiki_speaker": "LPC",
                "similarity": 0.9,
                "wiki_indices": [3],
            },
        ]
        mapping, details = wiki.deduce_speaker_mapping_details(alignments)
        self.assertEqual(mapping, {"SPEAKER_00": "LPC"})
        self.assertEqual(details["SPEAKER_00"]["observations"], 1)

    def test_ambiguous_speaker_mapping_is_not_accepted(self):
        alignments = [
            {"json_speaker": "SPEAKER_00", "wiki_speaker": "LPC", "similarity": 0.9, "wiki_indices": [1]},
            {"json_speaker": "SPEAKER_00", "wiki_speaker": "Pam", "similarity": 0.8, "wiki_indices": [2]},
        ]
        mapping, details = wiki.deduce_speaker_mapping_details(alignments)
        self.assertEqual(mapping, {})
        self.assertFalse(details["SPEAKER_00"]["accepted"])

    def test_unclear_wiki_text_requires_review(self):
        self.assertTrue(wiki._contains_uncertainty("[unclear], this is Pam"))
        self.assertFalse(wiki._contains_uncertainty("This is Pam"))


class ArgumentTests(unittest.TestCase):
    def test_generated_data_uses_the_unified_kebab_case_layout(self):
        self.assertEqual(wiki.DATA_DIR, wiki.PROJECT_ROOT / "analysis" / "wiki")
        self.assertEqual(wiki.SNAPSHOTS_DIR.relative_to(wiki.DATA_DIR), Path("scrapes"))
        self.assertEqual(wiki.COMPARE_DIR.relative_to(wiki.DATA_DIR), Path("comparisons"))
        self.assertEqual(wiki.BACKUP_DIR.relative_to(wiki.DATA_DIR), Path("merge-backups"))
        self.assertEqual(wiki.LATEST_FILE.relative_to(wiki.DATA_DIR), Path("latest-scrape"))

    def test_generated_run_id_is_a_unix_timestamp_in_milliseconds(self):
        with mock.patch.object(wiki.time, "time_ns", return_value=1_775_667_781_123_456_789):
            self.assertEqual(wiki._unix_timestamp_ms(), "1775667781123")

    def test_ratio_must_be_in_range(self):
        with self.assertRaises(Exception):
            wiki._ratio_arg("1.1")

    def test_snapshot_cannot_escape_cache_directory(self):
        with self.assertRaisesRegex(ValueError, "Snapshot IDs"):
            wiki._validate_snapshot_name("../outside")

    def test_snapshot_id_requires_a_unix_timestamp_prefix(self):
        with self.assertRaisesRegex(ValueError, "13-digit Unix timestamp"):
            wiki._validate_snapshot_name("my-label")
        self.assertEqual(
            wiki._validate_snapshot_name("1775667781123-my-label"),
            "1775667781123-my-label",
        )

    def test_album_specific_wiki_title_is_tried_first(self):
        self.assertEqual(
            wiki.candidate_wiki_titles("Brian", "longmont-potion-castle-7"),
            ["Brian (LPC 7)", "Brian"],
        )

    def test_merge_accepts_track_coverage_threshold(self):
        args = wiki.build_parser().parse_args(["merge", "--min-coverage", "0.8"])
        self.assertEqual(args.min_coverage, 0.8)

    def test_numbered_search_result_cannot_cross_match_parts(self):
        def results(query):
            if query.endswith(" 1"):
                return ["Steve's Meat Market 2"]
            return ["Steve's Meat Market 2", "Steve's Meat Market 1"]

        with mock.patch.object(wiki, "search_wiki_titles", side_effect=results):
            self.assertEqual(
                wiki.best_search_match("Steves Meat Market 1", "longmont-potion-castle-ii"),
                "Steve's Meat Market 1",
            )


class RequestTests(unittest.TestCase):
    def test_network_failure_is_not_reported_as_a_missing_page(self):
        with mock.patch.object(wiki.urllib.request, "urlopen", side_effect=wiki.urllib.error.URLError("offline")):
            with self.assertRaises(wiki.WikiRequestError):
                wiki._request_json("https://example.test/api", attempts=1)


if __name__ == "__main__":
    unittest.main()
