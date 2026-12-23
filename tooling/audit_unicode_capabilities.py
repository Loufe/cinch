#!/usr/bin/env python3
"""Map every actual pinned Unicode/UTF8 API declaration to implemented or pending concrete Cinch capabilities."""
from __future__ import annotations
import argparse
import json
from pathlib import Path
import re
import subprocess
ROOT=Path(__file__).resolve().parents[1]


def unicode_capability(declaration: str, aliases: dict) -> list[str]:
    """Preserve every current returned table capability while identifying historical version records."""
    name=declaration.split()[1]
    if declaration.startswith('const '):
        names={'LowerCase':'Lower','UpperCase':'Upper','TitleCase':'Title','MaxCase':'case-count','MaxASCII':'max-ascii','MaxLatin1':'max-latin1','MaxRune':'unicode-max-codepoint / unicode-max-rune','ReplacementChar':'replacement','UpperLower':'upper-lower','Version':'unicode/version (17.0.0 current edition only)'}
        return [names[name]]
    if declaration.startswith('func '):
        name=name.split('(')[0]
        specials={'In':'in-code','Is':'range-contains-code','IsOneOf':'is-one-of-code','SimpleFold':'simple-fold-code','To':'to-code','ToLower':'to-lower-code','ToUpper':'to-upper-code','ToTitle':'to-title-code'}
        return [specials[name] if name in specials else 'unicode-is-'+name[2:].lower()+'-code']
    if declaration.startswith('method '):
        name=declaration.split()[2].split('(')[0]
        return ['unicode-special-to-'+name[2:].lower()+'-code']
    if declaration.startswith('var '):
        if name in aliases:return [f'unicode-table "{name}"','names/table-count/name/names','unicode-range16/32-count/at/ranges','latin-offset','range-contains-code']
        names={'Categories':'category','Scripts':'script','Properties':'property','FoldCategory':'fold-category','FoldScript':'fold-script','CategoryAliases':'unicode-category-canonical / unicode-category-alias-at / unicode-category-aliases','CaseRanges':'unicode-case-range-at / unicode-case-ranges','TurkishCase':'turkish-case','AzeriCase':'azeri-case','GraphicRanges':'graphic-ranges','PrintRanges':'print-ranges'}
        return [names[name]]
    if declaration.startswith('type CaseRange'):return ['UnicodeCaseRange / MkUnicodeCaseRange','kernel/case-range-low/high/upper/lower/title','unicode-special-case checked construction']
    if declaration.startswith('type Range16'):return ['UnicodeRange16 / MkUnicodeRange16','range/range16-low/high/stride']
    if declaration.startswith('type Range32'):return ['UnicodeRange32 / MkUnicodeRange32','range/range32-low/high/stride']
    if declaration.startswith('type RangeTable'):return ['Table','unicode-range-table / unicode-range-table-with-offset','unicode-range16/32-ranges / count / at','latin-offset']
    if declaration.startswith('type SpecialCase'):return ['SpecialCase','unicode-special-case / unicode-special-case-count / unicode-special-case-range-at','kernel/special-to-upper/lower/title-code']
    raise ValueError('unmapped Unicode declaration: '+declaration)


def utf8_capability(declaration: str) -> tuple[list[str],str]:
    """Map every raw numeric/byte and sealed-valid text capability with explicit encoding refusal policy."""
    name=declaration.split()[1].split('(')[0]
    constants={'MaxRune':'max-rune','RuneError':'rune-error','RuneSelf':'rune-self','UTFMax':'max-width'}
    if declaration.startswith('const '):return [constants[name]],'implemented'
    methods={'AppendRune':'Text.Utf8.utf8-append-rune (fresh Bytes; I32 numeric input; invalid values encode U+FFFD)','DecodeLastRune':'utf8-last','DecodeRune':'utf8-first / utf8-decode-at','EncodeRune':'Text.Utf8.utf8-encode-into / Text.Utf8.utf8-encode-rune (I32 numeric input; invalid values encode U+FFFD; capacity refusal is atomic None)','FullRune':'full-rune','RuneCount':'count','RuneLen':'rune-length','RuneStart':'rune-start','Valid':'valid','ValidRune':'valid-rune'}
    if name in methods:return [methods[name]],'implemented'
    strings={'DecodeLastRuneInString':'Text.Utf8.utf8-last-text / Data.String.string-utf8-last','DecodeRuneInString':'Text.Utf8.utf8-first-text / Data.String.string-utf8-first','FullRuneInString':'Text.Utf8.utf8-full-rune-text (valid immutable String nonempty test)','RuneCountInString':'Text.Utf8.utf8-count-text / Data.String.string-length','ValidString':'Text.Utf8.utf8-valid-text (String valid-UTF8 invariant); arbitrary byte validation remains utf8/valid'}
    return [strings[name]],'implemented'


def main() -> None:
    """Audit cumulative actual SDK declarations without editing the shared stdlib inventory."""
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--sdk',type=Path,default=Path('/tmp/cinch-go-current/go'));parser.add_argument('--output',type=Path,default=ROOT/'tooling/data/unicode-capabilities.json');args=parser.parse_args()
    if args.sdk.joinpath('VERSION').read_text().splitlines()[0]!='go1.27.4':raise ValueError('unexpected pinned SDK')
    public=json.loads(subprocess.check_output([str(ROOT/'tooling/cinch-tooling.sh'),'stdlib-declarations','--sdk',str(args.sdk)],text=True));data=json.loads((ROOT/'tooling/data/unicode17-tables.json').read_text());packages=[]
    for package in ['unicode','unicode/utf8']:
        rows=[]
        for declaration in public[package]:
            capabilities,status=(unicode_capability(declaration,data['exported_aliases']),'implemented') if package=='unicode' else utf8_capability(declaration)
            rows.append({'declaration':declaration,'capabilities':capabilities,'status':status})
        entry={'package':package,'declaration_count':len(rows),'rows':rows}
        if package=='unicode/utf8':
            assert len(rows)==23, 'Pinned UTF8 compatibility declaration set changed'
            entry['validation_status']='Exact compiler, source and parent-gate epochs are recorded in validation_evidence; source changes require requalification.'
            entry['validation_evidence']=['compiler/evidence/stdlib/stdlib-string-combined-native-family-results.json','compiler/evidence/stdlib/stdlib-utf8-text-final-native-validation-results.json','compiler/evidence/stdlib/stdlib-string-phase2-parent-results.json']
            entry['string_dependency']={'module':'Data.String','sha256':'e5b79f9ddb1266a75a198096921b62e4fd6db172fc9111496f37bf7fa9cd04d6','source_hash':'416560347689830784','admitted_interface_hash':'14621555996612796731'}
        packages.append(entry)
    output={'pinned_sdk':'go1.27.4','unicode_version':'17.0.0','packages':packages,'policies':['Current Unicode edition is versioned; cumulative historical Version constant records do not create obsolete table sets.','Char is scalar-only; numeric range membership includes surrogate code points.','Built-in tables and catalogs are immutable; custom metadata is checked before private owned storage is allocated.','Simple mappings preserve one scalar; no normalization, expansion or full case folding is supplied by this package.','Raw byte APIs retain malformed/non-UTF8 input; text adapters use public immutable String scalar/count observations without copying or exposing backing. Exact combined String seed/distribution and consumer epochs are recorded in the linked validation receipts.','Invalid decoding consumes one byte as U+FFFD; invalid numeric encoding emits U+FFFD; rune-length reports None for invalid numbers.','Append and repair outputs are unconditionally fresh; encode-into capacity refusal writes nothing.']}
    args.output.parent.mkdir(parents=True,exist_ok=True);args.output.write_text(json.dumps(output,indent=2)+'\n')
    print([(row['package'],row['declaration_count']) for row in packages])


if __name__=='__main__':main()
