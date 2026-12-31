#!/usr/bin/env python3
"""Locale parity guard (NR2-14, partial).

Full single-source generation of the Rust + TypeScript locale tables is
deferred; this script at least fails when the language sets drift:
Rust `Language::ALL` codes vs preview locale keys in localesA/B.ts,
and when a Rust LocaleExtras field is missing from any language block.
Run: python3 scripts/check-locale-parity.py
"""
import pathlib
import re
import sys

root = pathlib.Path(__file__).resolve().parent.parent

mod = (root / "src/i18n/mod.rs").read_text()
all_block = re.search(r"pub const ALL: \[Self; 44\] = \[(.*?)\];", mod, re.S)
rust_langs = re.findall(r"Self::(\w+)", all_block.group(1))
codes = dict(re.findall(r'Self::(\w+) => "(\w+)"', mod.split("native_name")[0]))
rust_codes = {codes[name] for name in rust_langs}

ts_codes = set()
for name in ("localesA.ts", "localesB.ts"):
    text = (root / "src/preview" / name).read_text()
    ts_codes.update(re.findall(r"^  (\w+): \{", text, re.M))
# Preview tables cover non-English languages; English is the base type.
missing_ts = rust_codes - {"en"} - ts_codes
extra_ts = ts_codes - rust_codes
if missing_ts or extra_ts:
    print(f"preview locale drift: missing={sorted(missing_ts)} extra={sorted(extra_ts)}")
    sys.exit(1)

fields = re.findall(r"pub (\w+): &'static str,", mod.split("impl LocaleExtras")[0])
for name in ("locales_a.rs", "locales_b.rs"):
    text = (root / "src/i18n" / name).read_text()
    blocks = re.split(r"Language::\w+ => LocaleExtras \{", text)[1:]
    for block in blocks:
        body = block.split("},")[0]
        for field in fields:
            if f"{field}:" not in body:
                print(f"{name}: LocaleExtras block missing field {field}")
                sys.exit(1)
print(f"locale parity ok: {len(rust_codes)} languages, {len(fields)} extras fields")
