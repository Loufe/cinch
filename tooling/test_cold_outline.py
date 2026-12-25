"""Tail boundaries, weights and feedback validity for CT-210."""
import json
from pathlib import Path
import tempfile
import unittest

from callback_benchmark import run, digest
from cold_outline import outline
from cold_profile import apply, identity, replay


def fixture():
    calls = '\n'.join(f'  %x{i} = call i64 @mix(i64 %x{i-1}, i64 %x0)' for i in range(1, 9))
    return f'''declare i64 @mix(i64, i64)
define i64 @cinch.typed.f(i64 %x0, i64 %unused) #0 !prof !0 {{
entry:
  %cmp = icmp eq i64 %x0, 0
  br i1 %cmp, label %rare, label %often, !prof !1
rare:
{calls}
  br label %exit
often:
  %inc = add i64 %x0, 1
  br label %exit
exit:
  %r = phi i64 [ %inc, %often ], [ %x8, %rare ]
  ret i64 %r
}}
attributes #0 = {{ noinline }}
!0 = !{{!"function_entry_count", i64 1024}}
!1 = !{{!"branch_weights", i32 32, i32 992}}
'''


class ColdTest(unittest.TestCase):
    def test_exact_live_set(self):
        for ir in (fixture(), fixture().replace('%rare, label %often', '%often, label %rare')
                                      .replace('32 32, i32 992', '32 992, i32 32')):
            out = outline(ir)
            self.assertIn('call i64 @cinch.typed.f.cold.1(i64 %x0)', out)
            self.assertIn('cold noinline uwtable', out)
            self.assertEqual(out.count('call i64 @mix'), 8)
            self.assertEqual(outline(out), out)
            with tempfile.TemporaryDirectory() as tmp:
                work = Path(tmp)
                (work / 'test.ll').write_text(out)
                run(work, 'opt', '-passes=verify', '-disable-output', 'test.ll')

    def test_fallback(self):
        for before, after in [
            ('i32 32, i32 992', 'i32 33, i32 991'),
            ('i32 32, i32 992', 'i32 31, i32 992'),
            (', !prof !1', ''),
            ('%x1 = call', '%x1 = musttail call'),
            ('%x1 = call', '%x1 = tail call'),
            ('%x1 = call', '%slot = alloca i64\n  %x1 = call'),
            ('%cmp =', '%tmp = add i64 %x0, 1\n  %cmp ='),
            ('noinline', 'noinline optnone'),
            ('  ret i64 %r', '  %v = add i64 %r, 1\n  ret i64 %v'),
            ('@mix(i64 %x0,', '@llvm.unknown(i64 %x0,'),
        ]:
            ir = fixture().replace(before, after)
            if '%tmp =' in ir:
                ir = ir.replace('call i64 @mix(i64 %x0,', 'call i64 @mix(i64 %tmp,')
            with self.subTest(after=after):
                self.assertNotEqual(ir, fixture())
                self.assertEqual(outline(ir), ir)
        self.assertEqual(outline(fixture(), limit=0), fixture())

    def test_stale_feedback(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            client = root / 'client'
            client.mkdir()
            for path in (root / 'driver.o', root / 'layer.cpk', root / 'provider.o',
                         root / 'train.profdata', client / 'bench.ll'):
                path.write_bytes(b'v1')
            key = identity(client, root, ['tool'])
            stamp = root / 'identity.json'
            stamp.write_text(json.dumps(dict(inputs=key, sha256=digest(root / 'train.profdata'))))
            self.assertIsNotNone(replay(root, key))
            for field in key:
                stale = {**key, field: 'v2'}
                self.assertEqual(apply(client, 'scalar', root, stale), ())
                self.assertEqual((client / 'bench.ll').read_bytes(), b'v1')
            (root / 'train.profdata').write_bytes(b'v2')
            self.assertIsNone(replay(root, key))
            for bad in (b'', b'{', b'\xff', b'x' * 8193):
                stamp.write_bytes(bad)
                self.assertIsNone(replay(root, key))
