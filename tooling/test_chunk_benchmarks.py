"""Small independent oracles for the continuation and allocation measurements."""
import unittest

import continuation_workload as streams
import contract_workload as lists
import potential_workload as trees
from chunk_benchmark import boundaries, header_blocks
from contract_traffic import instrument


class ChunkTests(unittest.TestCase):
    def test_exact_stop_and_short_tail(self):
        for count, chunk, stop in boundaries():
            with self.subTest(count=count, chunk=chunk, stop=stop):
                n = min(count, stop or count)
                chunks = len(range(0, n, chunk))
                a, b, total, original = 17, 91, 0, 0
                mask = 2**64 - 1
                for i in range(1, n + 1):
                    a = (a * 1664525 + 1013904223) & mask
                    b = (b * 1664525 + 1013904223) & mask
                    total = (33 * total + i + 1) & mask
                    original = (33 * original + i) & mask
                for case in streams.CASES:
                    outputs = [a, b, n, int(n != count), chunks if case == "observed" else 0]
                    self.assertTrue(streams.validate(case, count, outputs, chunk=chunk, stop=stop))
                    outputs[-1] += 1
                    self.assertFalse(streams.validate(case, count, outputs, chunk=chunk, stop=stop))
                for case in lists.CASES:
                    outputs = [total, original if case == "retained" else 0, n, chunks,
                               n if case == "observed" else 0]
                    self.assertTrue(lists.validate(case, count, outputs, chunk=chunk, stop=stop))
                    outputs[0] = 0
                    if case == "choice":
                        self.assertTrue(lists.validate(case, count, outputs, chunk=chunk, stop=stop, select=0))
                    outputs[-1] += 1
                    self.assertFalse(lists.validate(case, count, outputs, chunk=chunk, stop=stop))

    def test_traffic_excludes_header_and_runtime(self):
        ir = '''
!7 = !{!"cinch.field", !1, i64 0}
!5 = !{!7, !7, i64 0}
define i64 @"cinch.typed.m.Main.next"(ptr %p) {
  %h = load i64, ptr %p, !tbaa !50
  %x = load i64, ptr %p, !tbaa !5
  %u = call i1 @cinch.typed.rc.unique(ptr %p)
  ret i64 %x
}
define i64 @runtime(ptr %p) {
  %x = load i64, ptr %p, !tbaa !5
  ret i64 %x
}
'''
        output = instrument(ir)
        self.assertEqual(output.count("call void @contract_field_read"), 1)
        self.assertEqual(output.count("call void @contract_reuse"), 1)
        with self.assertRaises(ValueError):
            instrument(ir.replace("cinch.field", "other"))

    def test_tree_work_and_faults_are_independent(self):
        # Build bottom up, counting constructors rather than using the
        # closed form. Check uneven branches and wrapping arithmetic.
        rows = [(1, 1, 1)]
        for n in range(1, 514):
            left, right = rows[n // 2], rows[(n - 1) // 2]
            row = [left[0] + right[0] + 1]
            for tag in (1, 2):
                value = left[tag] * 33 * 37 * 41 + n * 37 * 41 + tag * 41 + right[tag]
                row.append(value % (1 << 64))
            frames, correct, wrong = row
            self.assertNotEqual(correct, wrong)
            for case in trees.CASES:
                rate, base = trees.coefficients(case)
                expected = {"producer": 0, "hidden": frames + n, "sparse": n}.get(case, frames)
                self.assertEqual(rate * n + base, expected)
                self.assertEqual(trees.validate(case, n, [correct]), case != "wrong")
                self.assertEqual(trees.validate(case, n, [wrong]), case == "wrong")
            rows.append(row)

    def test_counts_are_exact(self):
        self.assertEqual(header_blocks("blocks=8 header-blocks=12 freed=12"), 12)
        with self.assertRaises(RuntimeError):
            header_blocks("blocks=8")


if __name__ == "__main__":
    unittest.main()
