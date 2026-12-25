"""CT-210. Exercise LLVM 20's real cold section and half-open FDE ranges."""
from pathlib import Path
import tempfile
import unittest

from callback_benchmark import CLANG, run
from cold_machine import _coverage, inspect


class MachineTest(unittest.TestCase):
    def test_partial_coverage(self):
        self.assertFalse(_coverage(4, 12, [(4, 9), (10, 13)])["fde_covered"])
        self.assertTrue(_coverage(4, 12, [(9, 12), (1, 9)])["fde_covered"])
        self.assertFalse(_coverage(4, 12, [(0, 4), (12, 16)])["fde_covered"])

    def test_split(self):
        with tempfile.TemporaryDirectory() as directory:
            work = Path(directory)
            (work / "observer.c").write_text("long observer(long n) {return n+1;} int main(){return 0;}")
            (work / "test.ll").write_text(IR)
            run(work, "opt", "-S", "-passes=hotcoldsplit", "-hotcoldsplit-threshold=0",
                "-enable-cold-section", "test.ll", "-o", "split.ll")
            run(work, CLANG, "-O2", "-c", "split.ll", "-o", "bench.o")
            run(work, CLANG, "bench.o", "observer.c", "-o", "bench")
            symbol = "cinch.typed.m.Main.step"
            row = inspect(work, symbol)
            self.assertEqual([h["symbol"] for h in row["helpers"]], [symbol + ".cold.1"])
            self.assertGreater(row["cold_bytes"], 0)
            self.assertTrue(row["all_fde_covered"])
            self.assertEqual(row["hot"]["calls"], 0)
            self.assertEqual(row["hot"]["spills"], 1)
            self.assertEqual(row["hot"]["reloads"], 1)


IR = '''
target triple = "x86_64-pc-linux-gnu"
declare i64 @observer(i64) cold
define i64 @cinch.typed.m.Main.step(i64 %v) uwtable {
  %slot = alloca i64, align 8
  store volatile i64 %v, ptr %slot
  %x = load volatile i64, ptr %slot
  %tag = and i64 %x, 63
  %rare = icmp eq i64 %tag, 0
  br i1 %rare, label %slow, label %fast, !prof !0
fast:
  %ans = add i64 %x, 17
  ret i64 %ans
slow:
  %a = call i64 @observer(i64 %x)
  %b = call i64 @observer(i64 %a)
  %c = call i64 @observer(i64 %b)
  %d = call i64 @observer(i64 %c)
  %e = call i64 @observer(i64 %d)
  %f = call i64 @observer(i64 %e)
  %g = call i64 @observer(i64 %f)
  ret i64 %g
}
!0 = !{!"branch_weights", i32 1, i32 2000000}
'''
