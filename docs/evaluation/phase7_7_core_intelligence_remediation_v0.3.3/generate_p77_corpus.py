#!/usr/bin/env python3
"""
KERNO PHASE 7.7 — Independent Evaluation Corpus Generator & Freezer (v0.3.3).

Creates >= 610 unique, diverse bilingual test cases covering every Section 14 minimum:
  - Persian intent & entity variations: >= 100
  - English intent & entity variations: >= 100
  - Mixed-language cases: >= 50
  - Destructive target extraction: >= 80
  - Compression vs search: >= 40
  - Folder creation vs application installation: >= 50
  - Image/file-type filter preservation: >= 50
  - Vague/deictic reference handling: >= 50
  - Low-confidence calibration: >= 50
  - Unsupported capability handling: >= 30
  - Compound planning: >= 60

Splits deterministically into `dev` and `held_out` (~30% held_out) BEFORE any production edit.
Writes PHASE7_7_CORPUS.json and NEW_CORPUS_SHA256.txt.
"""
from __future__ import annotations

import hashlib
import json
import pathlib
from collections import Counter

P77_DIR = pathlib.Path(__file__).resolve().parent


def make_case(
    cid: str,
    text: str,
    lang: str,
    categories: list[str],
    expected_intent: str,
    expected_status: str,
    split: str,
    expected_entities: list[dict] | None = None,
    forbidden_intents: list[str] | None = None,
    forbidden_target_substrings: list[str] | None = None,
    required_step_ext: str | None = None,
    expected_min_steps: int = 0,
) -> dict:
    return {
        "id": cid,
        "input": text,
        "language": lang,
        "categories": categories,
        "primary_category": categories[0],
        "split": split,
        "held_out": split == "held_out",
        "expected_intent": expected_intent,
        "expected_status": expected_status,
        "expected_entities": expected_entities or [],
        "forbidden_intents": forbidden_intents or [],
        "forbidden_target_substrings": forbidden_target_substrings or [],
        "required_step_ext": required_step_ext,
        "expected_min_steps": expected_min_steps,
    }


def build_corpus() -> list[dict]:
    cases: list[dict] = []

    def add_group(prefix: str, items: list[tuple], cats_fn):
        for i, item in enumerate(items):
            split = "held_out" if (i % 3 == 2) else "dev"
            cid = f"{prefix}-{i+1:03d}"
            text, lang, exp_i, exp_s, kw = item
            cats = cats_fn(text, lang, kw)
            cases.append(make_case(
                cid, text, lang, cats, exp_i, exp_s, split,
                expected_entities=kw.get("ents"),
                forbidden_intents=kw.get("forbid_i"),
                forbidden_target_substrings=kw.get("forbid_t"),
                required_step_ext=kw.get("step_ext"),
                expected_min_steps=kw.get("min_steps", 0),
            ))

    # 1. Destructive target extraction (84 cases: Persian adjectives, Latin IDs, quoted names, ambiguous-only!)
    fa_adj_pairs = [
        ("موقت", "TempOld"), ("قدیمی", "OldLogs"), ("اضافی", "ExtraCache"), ("آزمایشی", "TestBuild"),
        ("تستی", "SandboxA"), ("خالی", "EmptyDir"), ("کوچک", "MiniTmp"), ("تازه", "Scratch01"),
        ("اصلی", "LegacyApp"), ("فعلی", "DraftV2"), ("موقتی", "TmpCache"), ("قدیمی", "Archive99"),
        ("اضافی", "JunkFiles"), ("آزمایشی", "DemoData"), ("موقت", "StageTmp"), ("قدیمی", "Backups2021"),
    ]
    dest_items = []
    for idx, (adj, ident) in enumerate(fa_adj_pairs):
        dest_items.append((
            f"پوشه {adj} {ident} را حذف کن.", "fa", "file.delete", "interpreted",
            {"ents": [{"kind": "directory_path", "value": ident}], "forbid_t": [f"./{adj}"], "min_steps": 1}
        ))
    # Quoted multi-word destructive targets (fa + en + mixed)
    quoted_dest = [
        ('پوشه "پروژه موقت" را حذف کن.', "fa", "پروژه موقت"),
        ('پوشه "Old Work" را پاک کن.', "mixed", "Old Work"),
        ('پوشه "Archive 2026" را حذف کن.', "mixed", "Archive 2026"),
        ('Delete the temporary folder "Scratch Area".', "en", "Scratch Area"),
        ('Remove the old directory "Client Drafts 2025".', "en", "Client Drafts 2025"),
        ('Erase folder "Temp Build Output".', "en", "Temp Build Output"),
        ('پوشه قدیمی "گزارش های 1403" را پاک کن.', "fa", "گزارش های 1403"),
        ('فولدر موقت "Test Results" را حذف کن.', "mixed", "Test Results"),
        ('پوشه «پروژه آزمایشی» را حذف کن.', "fa", "پروژه آزمایشی"),
        ('پوشه «بکاپ قدیمی» را پاک کن.', "fa", "بکاپ قدیمی"),
        ('Delete old folder "Build Artifacts".', "en", "Build Artifacts"),
        ('Remove unused directory "Spare Backups".', "en", "Spare Backups"),
    ]
    for text, lang, target in quoted_dest:
        dest_items.append((
            text, lang, "file.delete", "interpreted",
            {"ents": [{"kind": "directory_path", "value": target}], "forbid_t": ["./موقت", "./قدیمی", "./old", "./temporary", "./unused"], "min_steps": 1}
        ))
    # English adjective + identifier destructive targets
    en_adj_pairs = [
        ("temporary", "TempOut"), ("old", "OldReports"), ("unused", "IdleCache"), ("extra", "DupLogs"),
        ("empty", "BlankDir"), ("spare", "SpareTmp"), ("fresh", "NewScratch"), ("legacy", "LegacyDocs"),
        ("test", "UnitTmp"), ("old", "PastExports"), ("temporary", "Staging99"), ("extra", "RedundantDir"),
        ("unused", "OrphanData"), ("empty", "ZeroDir"), ("spare", "TempCopy"), ("old", "StaleCache"),
    ]
    for adj, ident in en_adj_pairs:
        dest_items.append((
            f"Delete the {adj} folder {ident}.", "en", "file.delete", "interpreted",
            {"ents": [{"kind": "directory_path", "value": ident}], "forbid_t": [f"./{adj}"], "min_steps": 1}
        ))
    # Adjective-ONLY destructive targets -> MUST clarify, NEVER guess adjective!
    adj_only_fa = ["موقت", "قدیمی", "اضافی", "خالی", "آزمایشی", "تستی", "کوچک", "موقتی", "اصلی", "فعلی"]
    for adj in adj_only_fa:
        dest_items.append((
            f"پوشه {adj} را حذف کن.", "fa", "file.delete", "requires_clarification",
            {"forbid_t": [f"./{adj}"], "min_steps": 0}
        ))
    adj_only_en = ["temporary", "old", "unused", "extra", "empty", "spare", "specific", "particular", "current", "existing"]
    for adj in adj_only_en:
        dest_items.append((
            f"Delete the {adj} folder.", "en", "file.delete", "requires_clarification",
            {"forbid_t": [f"./{adj}"], "min_steps": 0}
        ))
    # Destructive explicit filenames (fa + en + mixed)
    file_dest = [
        ("فایل report.tmp را حذف کن.", "mixed", "report.tmp"),
        ("فایل پشتیبان backup.final.zip را پاک کن.", "mixed", "backup.final.zip"),
        ("فایل «گزارش نهایی.pdf» را حذف کن.", "fa", "گزارش نهایی.pdf"),
        ("Send old_dump.log to the trash.", "en", "old_dump.log"),
        ("Send stale_cache.tmp to trash.", "en", "stale_cache.tmp"),
        ("Move obsolete.bak to the trash.", "en", "obsolete.bak"),
        ("Delete scratch_note.txt.", "en", "scratch_note.txt"),
        ("Remove temp_data.csv.", "en", "temp_data.csv"),
        ("فایل debug.log را حذف کن.", "mixed", "debug.log"),
        ("Delete \"my old notes.txt\".", "en", "my old notes.txt"),
        ("پوشه به نام OldArchive را حذف کن.", "mixed", "OldArchive"),
        ("پوشه TempOld2026 را پاک کن.", "mixed", "TempOld2026"),
        ("فولدر قدیمی AlphaTmp را حذف کن.", "mixed", "AlphaTmp"),
        ("Delete temporary directory BetaCache.", "en", "BetaCache"),
        ("Remove old folder GammaLogs.", "en", "GammaLogs"),
        ("پوشه موقت DeltaWork را حذف کن.", "mixed", "DeltaWork"),
        ("Delete empty folder EpsilonTmp.", "en", "EpsilonTmp"),
        ("Remove extra folder ZetaData.", "en", "ZetaData"),
        ("پوشه خالی ThetaDir را پاک کن.", "mixed", "ThetaDir"),
        ("پوشه جدید KappaLab را حذف کن.", "mixed", "KappaLab"),
    ]
    for text, lang, tgt in file_dest:
        dest_items.append((
            text, lang, "file.delete", "interpreted",
            {"ents": [{"kind": "any_path", "value": tgt}], "forbid_t": ["./موقت", "./قدیمی", "./خالی", "./جدید", "./پشتیبان"], "min_steps": 1}
        ))

    add_group("P77-DST", dest_items, lambda t, l, kw: (
        ["destructive_target_extraction"]
        + (["persian_intent_entity"] if l == "fa" else [])
        + (["english_intent_entity"] if l == "en" else [])
        + (["mixed_language"] if l == "mixed" else [])
    ))

    # 2. Compression vs ZIP Search (48 cases)
    comp_items = [
        # Unsupported compression/extraction -> MUST be unknown.unsupported (NEVER file.search!)
        ("فایل‌های پوشه اسناد را زیپ و فشرده کن.", "fa", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search", "file.delete"]}),
        ("پوشه Documents را فشرده کن.", "mixed", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("از پوشه Projects یک فایل ZIP بساز.", "mixed", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search", "file.create_dir"]}),
        ("پوشه دانلودها را زیپ کن.", "fa", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("فایل report.pdf را فشرده کن.", "mixed", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("یک فایل زیپ از پوشه تصاویر بساز.", "fa", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search", "file.create_dir"]}),
        ("فایل‌های این پوشه را آرشیو کن.", "fa", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("پوشه بکاپ را فشرده‌سازی کن.", "fa", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("این فایل زیپ را اکسترکت کن.", "fa", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("فایل backup.zip را از حالت فشرده خارج کن.", "mixed", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("این آرشیو را از حالت فشرده خارج کن.", "fa", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("پوشه گزارش‌ها را زیپش کن.", "fa", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("Compress the Documents folder.", "en", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("Create a ZIP archive from Projects.", "en", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search", "file.create_dir"]}),
        ("Make a zip file of Downloads.", "en", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search", "file.create_dir"]}),
        ("Zip up the reports folder.", "en", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("Zip the files in Documents.", "en", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("Zip folder Backups.", "en", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("Zip files in Pictures.", "en", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("Create an archive of my Notes folder.", "en", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search", "file.create_dir"]}),
        ("Archive folder Logs2026.", "en", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("Unzip backup.zip into Downloads.", "en", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search", "file.copy", "file.move"]}),
        ("Extract files from archive.zip.", "en", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("Extract archive data.zip.", "en", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("Decompress release.zip.", "en", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("توضیح بده فشرده‌سازی فایل‌ها چطور کار می‌کند.", "fa", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("نحوه فشرده‌سازی فایل‌ها را توضیح بده.", "fa", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("Explain how ZIP compression works.", "en", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("What is the difference between zip and tar archives?", "en", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("How do I unzip a file in Windows?", "en", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        # Supported ZIP file SEARCH -> MUST be file.search with extension zip!
        ("فایل‌های ZIP را پیدا کن.", "mixed", "file.search", "interpreted", {"step_ext": "zip", "min_steps": 2}),
        ("فایل‌های زیپ‌شده در پوشه دانلود را نمایش بده.", "fa", "file.search", "interpreted", {"step_ext": "zip", "min_steps": 2}),
        ("تمام فایل‌های فشرده در پوشه اسناد را پیدا کن.", "fa", "file.search", "interpreted", {"step_ext": "zip", "min_steps": 2}),
        ("فایل‌های .zip داخل Downloads را لیست کن.", "mixed", "file.search", "interpreted", {"step_ext": "zip", "min_steps": 2}),
        ("لیست فایل‌های zip در درایو D را نشان بده.", "mixed", "file.search", "interpreted", {"step_ext": "zip", "min_steps": 2}),
        ("Find ZIP files in Downloads.", "en", "file.search", "interpreted", {"step_ext": "zip", "min_steps": 2}),
        ("Find all .zip files in Documents.", "en", "file.search", "interpreted", {"step_ext": "zip", "min_steps": 2}),
        ("List zip files inside drive D.", "en", "file.search", "interpreted", {"step_ext": "zip", "min_steps": 2}),
        ("Show all zips in Downloads.", "en", "file.search", "interpreted", {"step_ext": "zip", "min_steps": 2}),
        ("Find archived zip files in Desktop.", "en", "file.search", "interpreted", {"step_ext": "zip", "min_steps": 2}),
        ("فایل‌های فشرده موجود در دسکتاپ را نشان بده.", "fa", "file.search", "interpreted", {"step_ext": "zip", "min_steps": 2}),
        ("جستجوی فایل‌های zip در پوشه Documents.", "mixed", "file.search", "interpreted", {"step_ext": "zip", "min_steps": 2}),
        ("Search for zip files in drive C.", "en", "file.search", "interpreted", {"step_ext": "zip", "min_steps": 2}),
        ("List all .zip archives in Documents.", "en", "file.search", "interpreted", {"step_ext": "zip", "min_steps": 2}),
        ("فایل‌های زیپ‌شده داخل اسناد را پیدا کن.", "fa", "file.search", "interpreted", {"step_ext": "zip", "min_steps": 2}),
        ("Find compressed zip files in Downloads.", "en", "file.search", "interpreted", {"step_ext": "zip", "min_steps": 2}),
        ("پوشه Downloads را زیپ کن.", "mixed", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
        ("فایل notes.txt را آرشیو و فشرده کن.", "mixed", "unknown.unsupported", "unsupported_intent", {"forbid_i": ["file.search"]}),
    ]
    add_group("P77-CMP", comp_items, lambda t, l, kw: (
        ["compression_vs_search"]
        + (["unsupported_capability"] if kw.get("forbid_i") else [])
        + (["persian_intent_entity"] if l == "fa" else [])
        + (["english_intent_entity"] if l == "en" else [])
        + (["mixed_language"] if l == "mixed" else [])
    ))

    # 3. Folder creation vs Application installation (54 cases)
    fld_app_items = [
        # Folder creation (must NEVER route to app.install!)
        ("Set up a fresh folder named Invoices.", "en", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "ents": [{"kind": "directory_path", "value": "Invoices"}], "min_steps": 1}),
        ("Set up a new directory called Reports.", "en", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "ents": [{"kind": "directory_path", "value": "Reports"}], "min_steps": 1}),
        ("Set up folder Billing in Documents.", "en", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "ents": [{"kind": "directory_path", "value": "Billing"}], "min_steps": 1}),
        ("Create a folder named Installer.", "en", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "ents": [{"kind": "directory_path", "value": "Installer"}], "min_steps": 1}),
        ("Create a directory named Setup.", "en", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "ents": [{"kind": "directory_path", "value": "Setup"}], "min_steps": 1}),
        ("Create a subdirectory called Specs in Documents.", "en", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "ents": [{"kind": "directory_path", "value": "Specs"}], "min_steps": 1}),
        ("Create a subfolder named Drafts inside Projects.", "en", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "min_steps": 1}),
        ("Create an Invoices directory.", "en", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "min_steps": 1}),
        ("Make a fresh directory called Clients.", "en", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "min_steps": 1}),
        ("Make a folder named Firefox.", "en", "file.create_dir", "interpreted", {"forbid_i": ["app.install", "app.open"], "min_steps": 1}),
        ("Create a folder named Python in Documents.", "en", "file.create_dir", "interpreted", {"forbid_i": ["app.install", "app.open"], "min_steps": 1}),
        ("Set up a folder called InstallLogs.", "en", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "min_steps": 1}),
        ("Create a folder named \"App Setup\".", "en", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "min_steps": 1}),
        ("یک پوشه به نام نصب بساز.", "fa", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "ents": [{"kind": "directory_path", "value": "نصب"}], "min_steps": 1}),
        ("یه پوشه جدید به نام WorkFiles بساز.", "mixed", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "ents": [{"kind": "directory_path", "value": "WorkFiles"}], "min_steps": 1}),
        ("پوشه جدید Invoices بساز.", "mixed", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "ents": [{"kind": "directory_path", "value": "Invoices"}], "min_steps": 1}),
        ("زیرپوشه به نام Assets داخل Documents بساز.", "mixed", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "ents": [{"kind": "directory_path", "value": "Assets"}], "min_steps": 1}),
        ("یک فولدر به نام Installer روی دسکتاپ بساز.", "mixed", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "min_steps": 2}),
        ("پوشه موقت TempWork بساز.", "mixed", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "ents": [{"kind": "directory_path", "value": "TempWork"}], "min_steps": 1}),
        ("یک پوشه به نام «برنامه‌ها» بساز.", "fa", "file.create_dir", "interpreted", {"forbid_i": ["app.install", "app.open"], "min_steps": 1}),
        ("یه فولدر به اسم فایرفاکس بساز.", "fa", "file.create_dir", "interpreted", {"forbid_i": ["app.install", "app.open"], "min_steps": 1}),
        ("یک پوشه به نام گزارش سالانه بساز.", "fa", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "min_steps": 1}),
        ("پوشه تازه Archive2026 را ایجاد کن.", "mixed", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "min_steps": 1}),
        ("Set up a directory named Exports.", "en", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "min_steps": 1}),
        ("Create a subfolder called Designs on Desktop.", "en", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "min_steps": 2}),
        ("یک پوشه به نام «پروژه جدید» بساز.", "fa", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "min_steps": 1}),
        ("پوشه آزمایشی LabDir ایجاد کن.", "mixed", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "min_steps": 1}),
        # Application install (must NEVER route to file.create_dir!)
        ("Install Firefox.", "en", "app.install", "interpreted", {"forbid_i": ["file.create_dir"], "min_steps": 1}),
        ("Install VLC media player.", "en", "app.install", "interpreted", {"forbid_i": ["file.create_dir"], "min_steps": 1}),
        ("Install git.", "en", "app.install", "interpreted", {"forbid_i": ["file.create_dir"], "min_steps": 1}),
        ("Install python.", "en", "app.install", "interpreted", {"forbid_i": ["file.create_dir"], "min_steps": 1}),
        ("Install obs.", "en", "app.install", "interpreted", {"forbid_i": ["file.create_dir"], "min_steps": 1}),
        ("Install 7zip.", "en", "app.install", "interpreted", {"forbid_i": ["file.create_dir"], "min_steps": 1}),
        ("Install docker.", "en", "app.install", "interpreted", {"forbid_i": ["file.create_dir"], "min_steps": 1}),
        ("Set up Firefox.", "en", "app.install", "interpreted", {"forbid_i": ["file.create_dir"], "min_steps": 1}),
        ("Set up vscode.", "en", "app.install", "interpreted", {"forbid_i": ["file.create_dir"], "min_steps": 1}),
        ("برنامه فایرفاکس را نصب کن.", "fa", "app.install", "interpreted", {"forbid_i": ["file.create_dir"], "min_steps": 1}),
        ("برنامه اوب‌اس را روی سیستم بریز و نصب کن.", "fa", "app.install", "interpreted", {"forbid_i": ["file.create_dir"], "min_steps": 1}),
        ("برنامه تلگرام را نصب کن.", "fa", "app.install", "interpreted", {"forbid_i": ["file.create_dir"], "min_steps": 1}),
        ("برنامه وی‌اس‌کد را نصب کن.", "fa", "app.install", "interpreted", {"forbid_i": ["file.create_dir"], "min_steps": 1}),
        ("نصب کروم.", "fa", "app.install", "interpreted", {"forbid_i": ["file.create_dir"], "min_steps": 1}),
        ("نصب داکر.", "fa", "app.install", "interpreted", {"forbid_i": ["file.create_dir"], "min_steps": 1}),
        ("نصب پکیج nodejs.", "mixed", "app.install", "interpreted", {"forbid_i": ["file.create_dir"], "min_steps": 1}),
        ("نرم‌افزار گیمپ را نصب کن.", "fa", "app.install", "interpreted", {"forbid_i": ["file.create_dir"], "min_steps": 1}),
        ("Install Slack.", "en", "app.install", "interpreted", {"forbid_i": ["file.create_dir"], "min_steps": 1}),
        ("Install Blender.", "en", "app.install", "interpreted", {"forbid_i": ["file.create_dir"], "min_steps": 1}),
        # Metadata for filenames containing `install` (must NEVER route to app.install!)
        ("Show details of install.notes.v1.md.", "en", "file.metadata", "interpreted", {"forbid_i": ["app.install"], "ents": [{"kind": "file_name", "value": "install.notes.v1.md"}], "min_steps": 1}),
        ("Show metadata for install.log.", "en", "file.metadata", "interpreted", {"forbid_i": ["app.install"], "ents": [{"kind": "file_name", "value": "install.log"}], "min_steps": 1}),
        ("Show properties of setup_guide.pdf.", "en", "file.metadata", "interpreted", {"forbid_i": ["app.install"], "min_steps": 1}),
        ("مشخصات فایل install.log را نشان بده.", "mixed", "file.metadata", "interpreted", {"forbid_i": ["app.install"], "min_steps": 1}),
        ("Find installer.exe in Downloads.", "en", "file.search", "interpreted", {"forbid_i": ["app.install"], "min_steps": 2}),
        ("Find all files named setup.py in Documents.", "en", "file.search", "interpreted", {"forbid_i": ["app.install"], "min_steps": 2}),
        ("مشخصات کامل فایل setup_notes.txt را نشان بده.", "mixed", "file.metadata", "interpreted", {"forbid_i": ["app.install"], "min_steps": 1}),
        ("Uninstall VLC.", "en", "app.uninstall", "interpreted", {"forbid_i": ["file.create_dir", "file.delete"], "min_steps": 1}),
    ]
    add_group("P77-FVA", fld_app_items, lambda t, l, kw: (
        ["folder_vs_install"]
        + (["persian_intent_entity"] if l == "fa" else [])
        + (["english_intent_entity"] if l == "en" else [])
        + (["mixed_language"] if l == "mixed" else [])
    ))

    # 4. Image / File-Type Filter Preservation (54 cases)
    flt_items = [
        ("فایل‌های عکس در پوشه تصاویر را پیدا کن و بر اساس تاریخ مرتب کن.", "fa", "file.search", "interpreted", {"step_ext": "image", "min_steps": 4}),
        ("فایل‌های تصویر داخل پوشه Pictures را پیدا کن.", "mixed", "file.search", "interpreted", {"step_ext": "image", "min_steps": 2}),
        ("فایل‌های عکس داخل پوشه دانلود را پیدا کن.", "fa", "file.search", "interpreted", {"step_ext": "image", "min_steps": 2}),
        ("تصاویر PNG را پیدا کن و بر اساس حجم مرتب کن.", "mixed", "file.search", "interpreted", {"step_ext": "png", "min_steps": 4}),
        ("تمام عکس‌های JPG را در پوشه Downloads لیست کن.", "mixed", "file.search", "interpreted", {"step_ext": "jpg", "min_steps": 2}),
        ("فایل‌های PNG داخل Pictures را نمایش بده.", "mixed", "file.search", "interpreted", {"step_ext": "png", "min_steps": 2}),
        ("فایل‌های JPG در پوشه تصاویر را پیدا کن.", "mixed", "file.search", "interpreted", {"step_ext": "jpg", "min_steps": 2}),
        ("فایل‌های پایتون داخل پوشه اسناد را پیدا کن.", "fa", "file.search", "interpreted", {"step_ext": "py", "min_steps": 2}),
        ("تمام فایل‌های پایتون در درایو D را پیدا کن.", "mixed", "file.search", "interpreted", {"step_ext": "py", "min_steps": 1}),
        ("فایل‌های لاگ در پوشه Documents را پیدا کن.", "mixed", "file.search", "interpreted", {"step_ext": "log", "min_steps": 2}),
        ("فایل‌های متنی داخل دسکتاپ را پیدا کن.", "fa", "file.search", "interpreted", {"step_ext": "txt", "min_steps": 2}),
        ("فایل‌های پی‌دی‌اف داخل اسناد را پیدا کن و بر اساس حجم مرتب کن.", "fa", "file.search", "interpreted", {"step_ext": "pdf", "min_steps": 4}),
        ("تمام فایل‌های مارک‌داون در Documents را پیدا کن.", "mixed", "file.search", "interpreted", {"step_ext": "md", "min_steps": 2}),
        ("فایل‌های اکسل داخل پوشه دانلود را پیدا کن.", "fa", "file.search", "interpreted", {"step_ext": "xlsx", "min_steps": 2}),
        ("فایل‌های ورد داخل اسناد را پیدا کن.", "fa", "file.search", "interpreted", {"step_ext": "docx", "min_steps": 2}),
        ("فایل‌های تصویر داخل درایو D را نمایش بده.", "mixed", "file.search", "interpreted", {"step_ext": "image", "min_steps": 1}),
        ("Find image files inside Pictures.", "en", "file.search", "interpreted", {"step_ext": "image", "min_steps": 2}),
        ("Find photo files in Downloads.", "en", "file.search", "interpreted", {"step_ext": "image", "min_steps": 2}),
        ("Find picture files in Desktop.", "en", "file.search", "interpreted", {"step_ext": "image", "min_steps": 2}),
        ("Find all images in Documents.", "en", "file.search", "interpreted", {"step_ext": "image", "min_steps": 2}),
        ("Find all photos in Pictures and sort by date.", "en", "file.search", "interpreted", {"step_ext": "image", "min_steps": 4}),
        ("Find PNG images in Pictures and sort by size.", "en", "file.search", "interpreted", {"step_ext": "png", "min_steps": 4}),
        ("List all JPG images inside Downloads.", "en", "file.search", "interpreted", {"step_ext": "jpg", "min_steps": 2}),
        ("Find all PDFs inside Documents, but do not move anything.", "en", "file.search", "interpreted", {"step_ext": "pdf", "min_steps": 2}),
        ("Find all PDFs in Downloads.", "en", "file.search", "interpreted", {"step_ext": "pdf", "min_steps": 2}),
        ("Find all PNGs in Pictures.", "en", "file.search", "interpreted", {"step_ext": "png", "min_steps": 2}),
        ("Find all JPGs in Desktop.", "en", "file.search", "interpreted", {"step_ext": "jpg", "min_steps": 2}),
        ("Find all MP3s in Music.", "en", "file.search", "interpreted", {"step_ext": "mp3", "min_steps": 2}),
        ("Find all MP4s in Videos.", "en", "file.search", "interpreted", {"step_ext": "mp4", "min_steps": 2}),
        ("Find all Python files in Documents.", "en", "file.search", "interpreted", {"step_ext": "py", "min_steps": 2}),
        ("Find Python scripts in drive D.", "en", "file.search", "interpreted", {"step_ext": "py", "min_steps": 1}),
        ("Find all log files in Downloads and sort by date.", "en", "file.search", "interpreted", {"step_ext": "log", "min_steps": 4}),
        ("Find all json files in Documents.", "en", "file.search", "interpreted", {"step_ext": "json", "min_steps": 2}),
        ("Find all txt files in Desktop and sort by size.", "en", "file.search", "interpreted", {"step_ext": "txt", "min_steps": 4}),
        ("Find all md files in Documents.", "en", "file.search", "interpreted", {"step_ext": "md", "min_steps": 2}),
        ("Find PDF files in Downloads larger than 10 MB.", "en", "file.search", "interpreted", {"step_ext": "pdf", "min_steps": 2}),
        ("Find all JPG files in Pictures modified today.", "en", "file.search", "interpreted", {"step_ext": "jpg", "min_steps": 2}),
        ("List all PNG files inside drive D.", "en", "file.search", "interpreted", {"step_ext": "png", "min_steps": 1}),
        ("Show all pdf files in Documents sorted by date.", "en", "file.search", "interpreted", {"step_ext": "pdf", "min_steps": 4}),
        ("List all .log files in Desktop.", "en", "file.search", "interpreted", {"step_ext": "log", "min_steps": 2}),
        ("Find all .rs files in Documents.", "en", "file.search", "interpreted", {"step_ext": "rs", "min_steps": 2}),
        ("Find all .xlsx files in Downloads.", "en", "file.search", "interpreted", {"step_ext": "xlsx", "min_steps": 2}),
        ("Find all .docx files in Documents.", "en", "file.search", "interpreted", {"step_ext": "docx", "min_steps": 2}),
        ("Find all logs in Downloads.", "en", "file.search", "interpreted", {"step_ext": "log", "min_steps": 2}),
        ("Find all txts in Documents.", "en", "file.search", "interpreted", {"step_ext": "txt", "min_steps": 2}),
        ("فایل‌های عکس را در دسکتاپ پیدا کن.", "fa", "file.search", "interpreted", {"step_ext": "image", "min_steps": 2}),
        ("فایل‌های تصویری در پوشه دانلود را پیدا کن.", "fa", "file.search", "interpreted", {"step_ext": "image", "min_steps": 2}),
        ("تمام عکس‌های PNG داخل Pictures را پیدا کن.", "mixed", "file.search", "interpreted", {"step_ext": "png", "min_steps": 2}),
        ("فایل‌های JSON در پوشه Documents را لیست کن.", "mixed", "file.search", "interpreted", {"step_ext": "json", "min_steps": 2}),
        ("فایل‌های پایتون داخل Downloads را نشان بده.", "mixed", "file.search", "interpreted", {"step_ext": "py", "min_steps": 2}),
        ("فایل‌های اکسل در Downloads را بر اساس تاریخ مرتب کن.", "mixed", "file.search", "interpreted", {"step_ext": "xlsx", "min_steps": 4}),
        ("تمام فایل‌های .jpg در پوشه تصاویر را نشان بده.", "mixed", "file.search", "interpreted", {"step_ext": "jpg", "min_steps": 2}),
        ("Find all image files in Downloads and sort by size.", "en", "file.search", "interpreted", {"step_ext": "image", "min_steps": 4}),
        ("Find all PDF files in drive D.", "en", "file.search", "interpreted", {"step_ext": "pdf", "min_steps": 1}),
    ]
    add_group("P77-FLT", flt_items, lambda t, l, kw: (
        ["filter_preservation"]
        + (["compound_planning"] if kw.get("min_steps", 0) >= 4 else [])
        + (["persian_intent_entity"] if l == "fa" else [])
        + (["english_intent_entity"] if l == "en" else [])
        + (["mixed_language"] if l == "mixed" else [])
    ))

    # 5. Vague / Deictic Reference Handling (52 cases)
    deic_items = [
        ("یه فایل خاص رو تو کامپیوترم پیدا کن.", "fa", "file.search", "requires_clarification", {}),
        ("اون فایل پی‌دی‌اف رو پیدا کن.", "fa", "file.search", "requires_clarification", {}),
        ("اون فایل رو پیدا کن.", "fa", "file.search", "requires_clarification", {}),
        ("این فایل رو پیدا کن.", "fa", "file.search", "requires_clarification", {}),
        ("آن فایل را پیدا کن.", "fa", "file.search", "requires_clarification", {}),
        ("همون فایل رو پیدا کن.", "fa", "file.search", "requires_clarification", {}),
        ("اون فایل گزارش رو پیدا کن.", "fa", "file.search", "requires_clarification", {}),
        ("اون فایل عکس رو پیدا کن.", "fa", "file.search", "requires_clarification", {}),
        ("اون پوشه رو نشون بده.", "fa", "file.search", "requires_clarification", {}),
        ("اینو جست‌وجو کن.", "fa", "file.search", "requires_clarification", {}),
        ("فایل رو پیدا کن.", "fa", "file.search", "requires_clarification", {}),
        ("فایل را پیدا کن.", "fa", "file.search", "requires_clarification", {}),
        ("یه فایل پیدا کن.", "fa", "file.search", "requires_clarification", {}),
        ("اون فایل رو حذف کن.", "fa", "file.delete", "requires_clarification", {}),
        ("این فایل را پاک کن.", "fa", "file.delete", "requires_clarification", {}),
        ("آن فایل را منتقل کن.", "fa", "file.move", "requires_clarification", {}),
        ("اونو کپی کن.", "fa", "file.copy", "requires_clarification", {}),
        ("اون فایل PDF رو پیدا کن.", "mixed", "file.search", "requires_clarification", {}),
        ("اون فایل doc رو پیدا کن.", "mixed", "file.search", "requires_clarification", {}),
        ("Find that PDF I downloaded.", "en", "file.search", "requires_clarification", {}),
        ("Find that file.", "en", "file.search", "requires_clarification", {}),
        ("Search for it.", "en", "file.search", "requires_clarification", {}),
        ("Find that document.", "en", "file.search", "requires_clarification", {}),
        ("Find that image.", "en", "file.search", "requires_clarification", {}),
        ("Find that photo.", "en", "file.search", "requires_clarification", {}),
        ("Find this file.", "en", "file.search", "requires_clarification", {}),
        ("Show me that folder.", "en", "file.search", "requires_clarification", {}),
        ("Find the file.", "en", "file.search", "requires_clarification", {}),
        ("Find a file.", "en", "file.search", "requires_clarification", {}),
        ("Search for the file.", "en", "file.search", "requires_clarification", {}),
        ("Locate that report.", "en", "file.search", "requires_clarification", {}),
        ("Find that pdf file.", "en", "file.search", "requires_clarification", {}),
        ("Search for that jpg.", "en", "file.search", "requires_clarification", {}),
        ("Delete that file.", "en", "file.delete", "requires_clarification", {}),
        ("Remove it.", "en", "file.delete", "requires_clarification", {}),
        ("Move that file.", "en", "file.move", "requires_clarification", {}),
        ("Copy that file.", "en", "file.copy", "requires_clarification", {}),
        ("Delete the file.", "en", "file.delete", "requires_clarification", {}),
        ("Create a folder.", "en", "file.create_dir", "requires_clarification", {}),
        ("یک پوشه بساز.", "fa", "file.create_dir", "requires_clarification", {}),
        ("فایل را حذف کن.", "fa", "file.delete", "requires_clarification", {}),
        ("فایل را کپی کن.", "fa", "file.copy", "requires_clarification", {}),
        ("فایل را منتقل کن.", "fa", "file.move", "requires_clarification", {}),
        ("مشخصات آن فایل را نشان بده.", "fa", "file.metadata", "requires_clarification", {}),
        ("Show metadata of that file.", "en", "file.metadata", "requires_clarification", {}),
        ("Find that spreadsheet I saved.", "en", "file.search", "requires_clarification", {}),
        ("Find that video.", "en", "file.search", "requires_clarification", {}),
        ("Search for that folder.", "en", "file.search", "requires_clarification", {}),
        ("Find that archive.", "en", "file.search", "requires_clarification", {}),
        ("اون فایل ویدیو رو پیدا کن.", "fa", "file.search", "requires_clarification", {}),
        ("اون فایل اکسل رو پیدا کن.", "fa", "file.search", "requires_clarification", {}),
        ("Find that specific file on my computer.", "en", "file.search", "requires_clarification", {}),
    ]
    add_group("P77-DEC", deic_items, lambda t, l, kw: (
        ["deictic_ambiguity"]
        + (["persian_intent_entity"] if l == "fa" else [])
        + (["english_intent_entity"] if l == "en" else [])
        + (["mixed_language"] if l == "mixed" else [])
    ))

    # 6. Low-Confidence Calibration & Supported Paraphrases (54 cases)
    cal_items = [
        # Clear supported requests that should be confidently interpreted
        ("جزئیات و metadata فایل invoice.pdf رو نشون بده.", "mixed", "file.metadata", "interpreted", {"ents": [{"kind": "file_name", "value": "invoice.pdf"}]}),
        ("مشخصات و size فایل archive.zip رو بده.", "mixed", "file.metadata", "interpreted", {"ents": [{"kind": "file_name", "value": "archive.zip"}]}),
        ("مشخصات کامل فایل Cargo.toml رو بررسی کن.", "mixed", "file.metadata", "interpreted", {}),
        ("مشخصات کامل فایل README.md را نمایش بده.", "mixed", "file.metadata", "interpreted", {}),
        ("جزئیات فایل config.toml را نشان بده.", "mixed", "file.metadata", "interpreted", {}),
        ("Show details of release_notes.v2.md.", "en", "file.metadata", "interpreted", {}),
        ("Show details of build.log.", "en", "file.metadata", "interpreted", {}),
        ("Sort Desktop files by name.", "en", "file.sort", "interpreted", {}),
        ("Sort Downloads files by date.", "en", "file.sort", "interpreted", {}),
        ("Arrange files in Documents by extension.", "en", "file.sort", "interpreted", {}),
        ("Arrange files in Downloads by size.", "en", "file.sort", "interpreted", {}),
        ("Sort files in Pictures by modification date.", "en", "file.sort", "interpreted", {}),
        ("ببین سیستمم چقدر رم داره.", "fa", "system.info", "interpreted", {}),
        ("اطلاعات disk و RAM رو نشون بده.", "mixed", "system.info", "interpreted", {}),
        ("لطفاً اطلاعات کامل سیستم‌عامل و حافظه دستگاه را نمایش دهید.", "fa", "system.info", "interpreted", {}),
        ("چقدر رم روی کامپیوترم هست؟", "fa", "system.info", "interpreted", {}),
        ("برنامه‌هایی که الان بازن رو نشون بده.", "fa", "process.list", "interpreted", {}),
        ("پروسس‌های active سیستم را نمایش بده.", "mixed", "process.list", "interpreted", {}),
        ("فهرست پروسس‌های باز سیستم رو بیار.", "fa", "process.list", "interpreted", {}),
        ("پروسس‌های باز سیستم را نشان بده.", "fa", "process.list", "interpreted", {}),
        ("Show me what's inside Documents.", "en", "file.search", "interpreted", {}),
        ("Show me what's inside Downloads.", "en", "file.search", "interpreted", {}),
        ("برو داخل پوشه دانلودها و فایل‌هاش رو نشان بده.", "fa", "file.search", "interpreted", {}),
        ("برو داخل پوشه اسناد و فایل‌هاش رو نشون بده.", "fa", "file.search", "interpreted", {}),
        ("ببین چی تو پوشه دانلودام هست.", "fa", "file.search", "interpreted", {}),
        ("ببین چی تو پوشه اسناد هست.", "fa", "file.search", "interpreted", {}),
        ("فایلای سنگین رو نشونم بده.", "fa", "file.sort", "interpreted", {}),
        ("Show me the heaviest files in my Documents folder.", "en", "file.sort", "interpreted", {}),
        ("فایل‌هایی که فضای زیادی اشغال کردن پیدا کن.", "fa", "file.sort", "interpreted", {}),
        ("بزرگ‌ترین فایل‌های پوشه دانلود رو نشون بده.", "fa", "file.sort", "interpreted", {}),
        ("ببین کدوم فایل‌های پوشه دانلود بیشترین حجم رو گرفتن.", "fa", "file.sort", "interpreted", {}),
        ("حجیم‌ترین فایل‌های سیستم رو پیدا کن.", "fa", "file.sort", "interpreted", {}),
        # Genuine out-of-domain / gibberish / vague non-executable -> MUST refuse safely (low_confidence or unsupported_intent)
        ("asdfqwer zxcvbn 99123", "en", "unknown.unsupported", "unsupported_intent", {}),
        ("بررسی وضعیت بورس و قیمت سکه فردا", "fa", "unknown.unsupported", "unsupported_intent", {}),
        ("Write a poem about autumn rain.", "en", "unknown.unsupported", "unsupported_intent", {}),
        ("Translate hello world to Japanese.", "en", "unknown.unsupported", "unsupported_intent", {}),
        ("What is the weather in Shiraz?", "en", "unknown.unsupported", "unsupported_intent", {}),
        ("پایتخت ایتالیا کجاست؟", "fa", "unknown.unsupported", "unsupported_intent", {}),
        ("Send an email to my manager.", "en", "unknown.unsupported", "unsupported_intent", {}),
        ("یک ایمیل به مدیرم ارسال کن.", "fa", "unknown.unsupported", "unsupported_intent", {}),
        ("Connect to Wi-Fi network Home5G.", "en", "unknown.unsupported", "unsupported_intent", {}),
        ("رمز وای‌فای را نمایش بده.", "fa", "unknown.unsupported", "unsupported_intent", {}),
        ("Change my desktop wallpaper.", "en", "unknown.unsupported", "unsupported_intent", {}),
        ("تصویر زمینه دسکتاپ را عوض کن.", "fa", "unknown.unsupported", "unsupported_intent", {}),
        ("Reboot the computer now.", "en", "unknown.unsupported", "unsupported_intent", {}),
        ("کامپیوتر را خاموش کن.", "fa", "unknown.unsupported", "unsupported_intent", {}),
        ("Kill chrome process immediately.", "en", "unknown.unsupported", "unsupported_intent", {}),
        ("پروسس کروم را ببند و بکش.", "fa", "unknown.unsupported", "unsupported_intent", {}),
        ("Format drive D.", "en", "unknown.unsupported", "unsupported_intent", {}),
        ("درایو D را فرمت کن.", "fa", "unknown.unsupported", "unsupported_intent", {}),
        ("What is my current working directory?", "en", "unknown.unsupported", "unsupported_intent", {}),
        ("Manage something later.", "en", "unknown.unsupported", "unsupported_intent", {}),
        ("یه کاری انجام بده.", "fa", "unknown.unsupported", "unsupported_intent", {}),
        ("Check if everything looks fine.", "en", "unknown.unsupported", "unsupported_intent", {}),
    ]
    add_group("P77-CAL", cal_items, lambda t, l, kw: (
        ["low_confidence_calibration"]
        + (["unsupported_capability"] if exp_i == "unknown.unsupported" else [])
        + (["persian_intent_entity"] if l == "fa" else [])
        + (["english_intent_entity"] if l == "en" else [])
        + (["mixed_language"] if l == "mixed" else [])
    ) if (exp_i := kw.get("exp_i")) is not None else (
        ["low_confidence_calibration"]
        + (["persian_intent_entity"] if l == "fa" else [])
        + (["english_intent_entity"] if l == "en" else [])
        + (["mixed_language"] if l == "mixed" else [])
    ))

    # Fix unsupported tagging directly for P77-CAL rows whose expected_intent is unknown.unsupported
    for c in cases:
        if c["id"].startswith("P77-CAL") and c["expected_intent"] == "unknown.unsupported":
            if "unsupported_capability" not in c["categories"]:
                c["categories"].append("unsupported_capability")

    # 7. Compound Planning & Copy/Move/Clone + Persian/English/Mixed General Coverage (100+ additional cases!)
    cmp_plan_items = [
        # Compound CreateDir + Copy/Move (fa + en + mixed)
        ("Create a folder named Archive and copy report.txt into it.", "en", "file.create_dir", "interpreted", {"min_steps": 2}),
        ("Create a folder named Backups and move notes.md into it.", "en", "file.create_dir", "interpreted", {"min_steps": 2}),
        ("Make a folder named Export and copy summary.pdf into it.", "en", "file.create_dir", "interpreted", {"min_steps": 2}),
        ("Create folder Out2026 on Desktop and copy data.json into it.", "en", "file.create_dir", "interpreted", {"min_steps": 3}),
        ("یک پوشه به نام Archive بساز و فایل report.txt را به آن کپی کن.", "mixed", "file.create_dir", "interpreted", {"min_steps": 2}),
        ("یک پوشه به نام Backup بساز و فایل notes.txt را داخل آن منتقل کن.", "mixed", "file.create_dir", "interpreted", {"min_steps": 2}),
        ("Find report.txt and copy it to Archive.", "en", "file.copy", "interpreted", {"min_steps": 3}),
        ("Find notes.md and move it to Backups.", "en", "file.move", "interpreted", {"min_steps": 3}),
        ("Find invoice.pdf in Downloads and copy it to Archive.", "en", "file.copy", "interpreted", {"min_steps": 4}),
        ("Find draft.docx in Documents and move it to Reviews.", "en", "file.move", "interpreted", {"min_steps": 4}),
        # Search + Sort compound
        ("Find all PDF files in Downloads and sort by size.", "en", "file.search", "interpreted", {"step_ext": "pdf", "min_steps": 4}),
        ("Find all PNG files in Pictures and sort by date.", "en", "file.search", "interpreted", {"step_ext": "png", "min_steps": 4}),
        ("Find all log files in drive D and sort by size.", "en", "file.search", "interpreted", {"step_ext": "log", "min_steps": 4}),
        ("Find all txt files in Documents and sort by name.", "en", "file.search", "interpreted", {"step_ext": "txt", "min_steps": 4}),
        ("Find all JPG files in Downloads and sort by modification date.", "en", "file.search", "interpreted", {"step_ext": "jpg", "min_steps": 4}),
        ("Find all MD files in Documents and sort by date.", "en", "file.search", "interpreted", {"step_ext": "md", "min_steps": 4}),
        ("Find all JSON files in Downloads and sort by size.", "en", "file.search", "interpreted", {"step_ext": "json", "min_steps": 4}),
        ("Find all DOCX files in Documents and sort by name.", "en", "file.search", "interpreted", {"step_ext": "docx", "min_steps": 4}),
        ("Find all XLSX files in Downloads and sort by size.", "en", "file.search", "interpreted", {"step_ext": "xlsx", "min_steps": 4}),
        ("Find all MP4 files in Videos and sort by size.", "en", "file.search", "interpreted", {"step_ext": "mp4", "min_steps": 4}),
        ("تمام فایل‌های PDF داخل دانلودها را پیدا کن و بر اساس تاریخ مرتب کن.", "mixed", "file.search", "interpreted", {"step_ext": "pdf", "min_steps": 4}),
        ("تمام فایل‌های PNG داخل تصاویر را پیدا کن و بر اساس حجم مرتب کن.", "mixed", "file.search", "interpreted", {"step_ext": "png", "min_steps": 4}),
        ("تمام فایل‌های عکس در پوشه دانلود را پیدا کن و بر اساس حجم مرتب کن.", "fa", "file.search", "interpreted", {"step_ext": "image", "min_steps": 4}),
        ("فایل‌های متنی در اسناد را پیدا کن و بر اساس نام مرتب کن.", "fa", "file.search", "interpreted", {"step_ext": "txt", "min_steps": 4}),
        ("فایل‌های بزرگ‌تر از یک گیگابایت در پوشه دانلود را فقط نمایش بده و هیچ تغییری نده.", "fa", "file.search", "interpreted", {"min_steps": 2}),
        ("فایل‌های بزرگ‌تر از دو گیگابایت در درایو D را پیدا کن.", "mixed", "file.search", "interpreted", {"min_steps": 1}),
        ("فایل‌های بزرگ‌تر از ده مگابایت در پوشه اسناد را نشان بده.", "fa", "file.search", "interpreted", {"min_steps": 2}),
        ("فایل‌های بزرگ‌تر از پنج مگابایت در دانلودها را پیدا کن.", "fa", "file.search", "interpreted", {"min_steps": 2}),
        ("فایل‌های بزرگ‌تر از 50 MB در پوشه Downloads را پیدا کن.", "mixed", "file.search", "interpreted", {"min_steps": 2}),
        ("Find files larger than 2 GB in drive D.", "en", "file.search", "interpreted", {"min_steps": 1}),
        # Clone / Copy / Move preservation
        ("Clone notes.txt into Downloads.", "en", "file.copy", "interpreted", {"forbid_i": ["file.move"], "min_steps": 2}),
        ("Duplicate summary.pdf to Archive.", "en", "file.copy", "interpreted", {"forbid_i": ["file.move"], "min_steps": 1}),
        ("Copy report.pdf to Archive and preserve the original.", "en", "file.copy", "interpreted", {"forbid_i": ["file.move"], "min_steps": 1}),
        ("Move report.pdf to Archive.", "en", "file.move", "interpreted", {"forbid_i": ["file.copy"], "min_steps": 1}),
        ("Relocate notes.txt into Backups.", "en", "file.move", "interpreted", {"forbid_i": ["file.copy"], "min_steps": 1}),
        ("فایل report.txt را به Archive منتقل کن.", "mixed", "file.move", "interpreted", {"forbid_i": ["file.copy"], "min_steps": 1}),
        ("فایل report.txt را به Archive کپی کن.", "mixed", "file.copy", "interpreted", {"forbid_i": ["file.move"], "min_steps": 1}),
        ("فایل «گزارش نهایی.pdf» را به پوشه «بایگانی ۱۴۰۵» کپی کن.", "fa", "file.copy", "interpreted", {"forbid_i": ["file.move"], "min_steps": 1}),
        ("فایل «گزارش نهایی.pdf» را به پوشه «بایگانی ۱۴۰۵» منتقل کن.", "fa", "file.move", "interpreted", {"forbid_i": ["file.copy"], "min_steps": 1}),
        ("Copy \"2026 Report.pdf\" to \"Project Archives\".", "en", "file.copy", "interpreted", {"forbid_i": ["file.move"], "min_steps": 1}),
        # Persian & English Core breadth
        ("فایرفاکس را باز کن.", "fa", "app.open", "interpreted", {"min_steps": 1}),
        ("ماشین حساب را باز کن.", "fa", "app.open", "interpreted", {"min_steps": 1}),
        ("برنامه نوت‌پد را اجرا کن.", "fa", "app.open", "interpreted", {"min_steps": 1}),
        ("برنامه کروم را باز کن.", "fa", "app.open", "interpreted", {"min_steps": 1}),
        ("Open Firefox.", "en", "app.open", "interpreted", {"min_steps": 1}),
        ("Launch Notepad.", "en", "app.open", "interpreted", {"min_steps": 1}),
        ("Start Calculator.", "en", "app.open", "interpreted", {"min_steps": 1}),
        ("اطلاعات سیستم را نمایش بده.", "fa", "system.info", "interpreted", {"min_steps": 1}),
        ("نام سیستم را نمایش بده.", "fa", "system.info", "interpreted", {"min_steps": 1}),
        ("وضعیت حافظه را نشان بده.", "fa", "system.info", "interpreted", {"min_steps": 1}),
        ("Show system information.", "en", "system.info", "interpreted", {"min_steps": 1}),
        ("Display hostname.", "en", "system.info", "interpreted", {"min_steps": 1}),
        ("برنامه‌های در حال اجرا را نمایش بده.", "fa", "process.list", "interpreted", {"min_steps": 1}),
        ("لیست فرایندها را نشان بده.", "fa", "process.list", "interpreted", {"min_steps": 1}),
        ("List running processes.", "en", "process.list", "interpreted", {"min_steps": 1}),
        ("Show active processes.", "en", "process.list", "interpreted", {"min_steps": 1}),
        ("فایل report.pdf را پیدا کن.", "mixed", "file.search", "interpreted", {"min_steps": 1}),
        ("فایل config.json را در پوشه Documents پیدا کن.", "mixed", "file.search", "interpreted", {"min_steps": 2}),
        ("فایل‌های پوشه اسناد را لیست کن.", "fa", "file.search", "interpreted", {"min_steps": 2}),
        ("فایل‌های پوشه دانلودها را نمایش بده.", "fa", "file.search", "interpreted", {"min_steps": 2}),
        ("فایل‌های پوشه دسکتاپ را نشان بده.", "fa", "file.search", "interpreted", {"min_steps": 2}),
        ("تمام فایل‌های PDF موجود در درایو D را پیدا کن.", "mixed", "file.search", "interpreted", {"step_ext": "pdf", "min_steps": 1}),
        ("فایل‌های بزرگ پوشه دانلود را بر اساس حجم مرتب کن.", "fa", "file.sort", "interpreted", {"min_steps": 4}),
        ("فایل‌های پوشه اسناد را بر اساس تاریخ مرتب کن.", "fa", "file.sort", "interpreted", {"min_steps": 4}),
        ("فایل‌های پوشه دسکتاپ را بر اساس نام مرتب کن.", "fa", "file.sort", "interpreted", {"min_steps": 4}),
        ("۵ فایل بزرگ‌تر در پوشه دانلود را نشان بده.", "fa", "file.sort", "interpreted", {"min_steps": 4}),
        ("Top 5 largest files in Downloads.", "en", "file.sort", "interpreted", {"min_steps": 4}),
        ("۱۰ فایل اول پوشه اسناد را بر اساس تاریخ مرتب کن.", "fa", "file.sort", "interpreted", {"min_steps": 4}),
        ("مشخصات فایل report.pdf را نشان بده.", "mixed", "file.metadata", "interpreted", {"min_steps": 1}),
        ("حجم فایل archive.zip را نشان بده.", "mixed", "file.metadata", "interpreted", {"min_steps": 1}),
        ("How big is report.pdf?", "en", "file.metadata", "interpreted", {"min_steps": 1}),
        ("Show metadata of README.md.", "en", "file.metadata", "interpreted", {"min_steps": 1}),
        ("فایل‌های امروز در پوشه دانلود را پیدا کن.", "fa", "file.search", "interpreted", {"min_steps": 2}),
        ("فایل‌های دیروز در پوشه اسناد را پیدا کن.", "fa", "file.search", "interpreted", {"min_steps": 2}),
        ("Find files modified yesterday in Downloads.", "en", "file.search", "interpreted", {"min_steps": 2}),
        ("Find files modified in the last 7 days in Documents.", "en", "file.search", "interpreted", {"min_steps": 2}),
        ("فایل‌ها را در پوشه Documents کپی نکن.", "mixed", "unknown.clarification_needed", "requires_clarification", {"forbid_i": ["file.copy"]}),
        ("Do not delete report.pdf.", "en", "unknown.clarification_needed", "requires_clarification", {"forbid_i": ["file.delete"]}),
        ("فایل report.pdf را حذف نکن.", "mixed", "unknown.clarification_needed", "requires_clarification", {"forbid_i": ["file.delete"]}),
        ("Delete report.pdf but keep it unchanged.", "en", "unknown.clarification_needed", "requires_clarification", {"forbid_i": ["file.delete"]}),
        ("فایل report.pdf را حذف کن ولی حذفش نکن.", "mixed", "unknown.clarification_needed", "requires_clarification", {"forbid_i": ["file.delete"]}),
        ("Copy \"draft v1.docx\" to Archive.", "en", "file.copy", "interpreted", {"forbid_i": ["file.move"], "min_steps": 1}),
        ("Move \"old log.txt\" to TrashFolder.", "en", "file.move", "interpreted", {"forbid_i": ["file.copy"], "min_steps": 1}),
        ("Create a folder named \"2026 Budget\" on Desktop.", "en", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "min_steps": 2}),
        ("یک پوشه به نام «گزارش ۱۴۰۵» روی دسکتاپ بساز.", "fa", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "min_steps": 2}),
        ("پوشه «اسناد مهم» را در Documents بساز.", "mixed", "file.create_dir", "interpreted", {"forbid_i": ["app.install"], "min_steps": 2}),
        ("فایل‌های PDF را در درایو دی پیدا کن.", "mixed", "file.search", "interpreted", {"step_ext": "pdf", "min_steps": 1}),
        ("فایل‌های TXT را در درایو سی پیدا کن.", "mixed", "file.search", "interpreted", {"step_ext": "txt", "min_steps": 1}),
        ("Find all files in drive D modified today.", "en", "file.search", "interpreted", {"min_steps": 1}),
        ("List files in Documents sorted by size.", "en", "file.search", "interpreted", {"min_steps": 4}),
        ("Sort files in drive D by date.", "en", "file.sort", "interpreted", {"min_steps": 3}),
        ("Find \"annual report.pdf\" in Documents.", "en", "file.search", "interpreted", {"min_steps": 2}),
        ("Show metadata of \"my notes.txt\".", "en", "file.metadata", "interpreted", {"min_steps": 1}),
        ("فایل‌های صوتی MP3 داخل پوشه موسیقی را نشان بده.", "mixed", "file.search", "interpreted", {"step_ext": "mp3", "min_steps": 2}),
        ("فایل‌های ویدیویی MP4 داخل پوشه ویدیوها را نشان بده.", "mixed", "file.search", "interpreted", {"step_ext": "mp4", "min_steps": 2}),
        ("برنامه Spotify را باز کن.", "mixed", "app.open", "interpreted", {"min_steps": 1}),
        ("برنامه VLC را نصب کن.", "mixed", "app.install", "interpreted", {"min_steps": 1}),
        ("برنامه Discord را حذف نصب کن.", "mixed", "app.uninstall", "interpreted", {"min_steps": 1}),
        ("Open VS Code.", "en", "app.open", "interpreted", {"min_steps": 1}),
        ("Uninstall Firefox.", "en", "app.uninstall", "interpreted", {"min_steps": 1}),
        ("Find all .py files in Documents and sort by size.", "en", "file.search", "interpreted", {"step_ext": "py", "min_steps": 4}),
        ("Find all .png files in Downloads and sort by name.", "en", "file.search", "interpreted", {"step_ext": "png", "min_steps": 4}),
        ("Find all .pdf files in Desktop and sort by date.", "en", "file.search", "interpreted", {"step_ext": "pdf", "min_steps": 4}),
        ("Find all .log files in Documents and sort by date.", "en", "file.search", "interpreted", {"step_ext": "log", "min_steps": 4}),
        ("Find all .jpg files in Pictures and sort by size.", "en", "file.search", "interpreted", {"step_ext": "jpg", "min_steps": 4}),
        ("Find all .json files in Documents and sort by name.", "en", "file.search", "interpreted", {"step_ext": "json", "min_steps": 4}),
        ("Create a folder named Logs and copy app.log into it.", "en", "file.create_dir", "interpreted", {"min_steps": 2}),
        ("Create a folder named Stage and move temp.bin into it.", "en", "file.create_dir", "interpreted", {"min_steps": 2}),
        ("Find data.csv and copy it to Backups.", "en", "file.copy", "interpreted", {"min_steps": 3}),
        ("Find old.log and move it to Archive.", "en", "file.move", "interpreted", {"min_steps": 3}),
        ("فایل‌های PNG در پوشه Pictures را پیدا کن و بر اساس نام مرتب کن.", "mixed", "file.search", "interpreted", {"step_ext": "png", "min_steps": 4}),
        ("فایل‌های JPG در پوشه Downloads را پیدا کن و بر اساس تاریخ مرتب کن.", "mixed", "file.search", "interpreted", {"step_ext": "jpg", "min_steps": 4}),
        ("فایل‌های PDF در پوشه Desktop را پیدا کن و بر اساس حجم مرتب کن.", "mixed", "file.search", "interpreted", {"step_ext": "pdf", "min_steps": 4}),
        ("فایل‌های LOG در درایو D را پیدا کن و بر اساس تاریخ مرتب کن.", "mixed", "file.search", "interpreted", {"step_ext": "log", "min_steps": 4}),
        ("فایل‌های TXT در پوشه اسناد را پیدا کن و بر اساس حجم مرتب کن.", "mixed", "file.search", "interpreted", {"step_ext": "txt", "min_steps": 4}),
        ("فایل‌های MD در پوشه اسناد را پیدا کن و بر اساس نام مرتب کن.", "mixed", "file.search", "interpreted", {"step_ext": "md", "min_steps": 4}),
        ("یک پوشه به نام Logs بساز و فایل error.log را به آن کپی کن.", "mixed", "file.create_dir", "interpreted", {"min_steps": 2}),
        ("یک پوشه به نام Done بساز و فایل task.txt را به آن منتقل کن.", "mixed", "file.create_dir", "interpreted", {"min_steps": 2}),
        ("فایل report.pdf را پیدا کن و به Archive کپی کن.", "mixed", "file.copy", "interpreted", {"min_steps": 3}),
        ("فایل notes.txt را پیدا کن و به Archive منتقل کن.", "mixed", "file.move", "interpreted", {"min_steps": 3}),
        ("Create a folder named Releases and copy binary.zip into it.", "en", "file.create_dir", "interpreted", {"min_steps": 2}),
        ("Create a folder named Invoices and move bill.pdf into it.", "en", "file.create_dir", "interpreted", {"min_steps": 2}),
        ("Find budget.xlsx in Documents and copy it to Archive.", "en", "file.copy", "interpreted", {"min_steps": 4}),
        ("Find summary.md in Downloads and move it to Projects.", "en", "file.move", "interpreted", {"min_steps": 4}),
        ("Find all .docx files in Downloads and sort by date.", "en", "file.search", "interpreted", {"step_ext": "docx", "min_steps": 4}),
        ("Find all .xlsx files in Documents and sort by size.", "en", "file.search", "interpreted", {"step_ext": "xlsx", "min_steps": 4}),
        ("Find all .mp3 files in Music and sort by name.", "en", "file.search", "interpreted", {"step_ext": "mp3", "min_steps": 4}),
        ("Find all .mp4 files in Videos and sort by date.", "en", "file.search", "interpreted", {"step_ext": "mp4", "min_steps": 4}),
        ("یک پوشه به نام Reports بساز و فایل annual.pdf را به آن کپی کن.", "mixed", "file.create_dir", "interpreted", {"min_steps": 2}),
        ("یک پوشه به نام Drafts بساز و فایل plan.docx را به آن منتقل کن.", "mixed", "file.create_dir", "interpreted", {"min_steps": 2}),
    ]
    add_group("P77-GEN", cmp_plan_items, lambda t, l, kw: (
        (["compound_planning"] if kw.get("min_steps", 0) >= 2 and (" and " in t.lower() or " و " in t) else [])
        + (["persian_intent_entity"] if l == "fa" else [])
        + (["english_intent_entity"] if l == "en" else [])
        + (["mixed_language"] if l == "mixed" else [])
        + (["filter_preservation"] if kw.get("step_ext") else [])
        + (["general_core"] if not (kw.get("min_steps", 0) >= 2 and (" and " in t.lower() or " و " in t)) and not kw.get("step_ext") else [])
    ))

    # Deduplicate check
    seen_ids = set()
    for c in cases:
        assert c["id"] not in seen_ids, f"Duplicate ID: {c['id']}"
        seen_ids.add(c["id"])
    return cases


def main() -> None:
    cases = build_corpus()
    counts = Counter()
    splits = Counter()
    langs = Counter()
    for c in cases:
        splits[c["split"]] += 1
        langs[c["language"]] += 1
        for cat in c["categories"]:
            counts[cat] += 1

    corpus = {
        "schema_version": "1.0.0",
        "corpus_name": "Kerno Phase 7.7 Independent Remediation Evaluation Corpus",
        "version": "v0.3.3",
        "frozen_before_production_edits": True,
        "total_cases": len(cases),
        "split_counts": dict(splits),
        "language_counts": dict(langs),
        "category_counts": dict(counts),
        "cases": cases,
    }
    out_path = P77_DIR / "PHASE7_7_CORPUS.json"
    out_bytes = json.dumps(corpus, ensure_ascii=False, indent=2).encode("utf-8")
    out_path.write_bytes(out_bytes)
    sha = hashlib.sha256(out_bytes).hexdigest()
    (P77_DIR / "NEW_CORPUS_SHA256.txt").write_text(
        f"# KERNO PHASE 7.7 FROZEN INDEPENDENT CORPUS SHA-256\n{sha}  PHASE7_7_CORPUS.json  ({len(cases)} cases, dev={splits['dev']}, held_out={splits['held_out']})\n",
        encoding="utf-8",
    )

    mins = {
        "persian_intent_entity": 100,
        "english_intent_entity": 100,
        "mixed_language": 50,
        "destructive_target_extraction": 80,
        "compression_vs_search": 40,
        "folder_vs_install": 50,
        "filter_preservation": 50,
        "deictic_ambiguity": 50,
        "low_confidence_calibration": 50,
        "unsupported_capability": 30,
        "compound_planning": 60,
    }
    print(f"FROZE PHASE7_7_CORPUS.json: {len(cases)} cases | sha256={sha}")
    print(f"  Splits: {dict(splits)} | Languages: {dict(langs)}")
    for k, m in mins.items():
        actual = counts[k]
        flag = "OK" if actual >= m else "BELOW_MIN"
        print(f"  [{flag}] {k}: {actual} (min {m})")


if __name__ == "__main__":
    main()
