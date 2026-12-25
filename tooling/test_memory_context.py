"""CT-209. A profile can select a context, never establish its ownership."""
import hashlib
import unittest

from memory_context import analyze, instrument, specialize


# Keep the escaping call first so site ordinals cannot be assigned after
# filtering. Both contexts call the same allocator through the same factory.
IR = '''declare ptr @cinch.typed.alloc.ctor(i64, i64)
declare void @cinch.typed.rc.drop.leaf.obj(i64)
declare void @cinch.typed.rc.drop.obj(i64)
declare i64 @"fixture/provider.stash"(i64)
declare i64 @"fixture/provider.recover.lent"(i64)
declare void @retain(ptr)
declare void @observe(i64)

define i64 @"cinch.typed.m.Main.cold"(i64 %arg0) noinline {
entry:
  %v1 = call i64 @"cinch.typed.m.Main.factory"(i64 %arg0)
  %v2 = call i64 @"fixture/provider.stash"(i64 %v1)
  %v3 = call i64 @"fixture/provider.recover.lent"(i64 %v2)
  call void @cinch.typed.rc.drop.obj(i64 %v2)
  ret i64 %v3
}
define i64 @"cinch.typed.m.Main.hot"(i64 %arg0) noinline {
entry:
  %v1 = call i64 @"cinch.typed.m.Main.factory"(i64 %arg0)
  %ptr2 = inttoptr i64 %v1 to ptr
  %v3 = load i64, ptr %ptr2, align 8
  %ptr4 = inttoptr i64 %v1 to ptr
  %ptr5 = getelementptr i64, ptr %ptr4, i64 2
  %v6 = load i64, ptr %ptr5, align 8
  %v7 = call i64 @"cinch.typed.cinch.prim.wrappingAddI64"(i64 %v3, i64 %v6)
  call void @cinch.typed.rc.drop.leaf.obj(i64 %v1)
  ret i64 %v7
}
define i64 @"cinch.typed.cinch.prim.wrappingAddI64"(i64 %arg0, i64 %arg1) alwaysinline nofree willreturn memory(none) {
entry:
  %scalar0 = add i64 %arg0, %arg1
  ret i64 %scalar0
}
define i64 @"cinch.typed.cinch.prim.wrappingMulI64"(i64 %arg0, i64 %arg1) alwaysinline nofree willreturn memory(none) {
entry:
  %scalar0 = mul i64 %arg0, %arg1
  ret i64 %scalar0
}
define i64 @"cinch.typed.m.Main.factory"(i64 %arg0) noinline {
entry:
  %v1 = call i64 @"cinch.typed.cinch.prim.wrappingAddI64"(i64 %arg0, i64 1)
  %v2 = call i64 @"cinch.typed.cinch.prim.wrappingMulI64"(i64 %arg0, i64 3)
  %v3 = call i64 @"cinch.typed.cinch.prim.wrappingAddI64"(i64 %arg0, i64 9)
  %ptr4 = call ptr @cinch.typed.alloc.ctor(i64 32, i64 0)
  store i64 %arg0, ptr %ptr4, align 8
  %ptr5 = getelementptr i64, ptr %ptr4, i64 1
  store i64 %v1, ptr %ptr5, align 8
  %ptr6 = getelementptr i64, ptr %ptr4, i64 2
  store i64 %v2, ptr %ptr6, align 8
  %ptr7 = getelementptr i64, ptr %ptr4, i64 3
  store i64 %v3, ptr %ptr7, align 8
  %v8 = ptrtoint ptr %ptr4 to i64
  ret i64 %v8
}
'''

DROP = "  call void @cinch.typed.rc.drop.leaf.obj(i64 %v1)\n"
WORKER = "@__cinch_memory_worker_"


def profile(ir, rows="0 10 0\n1 10000 10000"):
    digest = hashlib.sha256(ir.encode()).hexdigest()
    return f"cinch-memory-v1 {digest}\n{rows}\n"


def body(ir, name):
    return ir.split(f'@"cinch.typed.m.Main.{name}"(i64 %arg0) noinline {{', 1)[1].split("\n}", 1)[0]


class MemoryContextTests(unittest.TestCase):
    def test_only_the_proven_caller_changes(self):
        for ir, hot in [(IR, "hot"), (IR.replace("hot", "inspect").replace("factory", "make"), "inspect")]:
            with self.subTest(caller=hot):
                self.assertEqual([(site.local, site.size) for site in analyze(ir)],
                                 [(False, 32), (True, 32)])
                measured = instrument(ir)
                self.assertIn("@__cinch_memory_counts", measured)
                self.assertNotIn(WORKER, measured)
                for result in (specialize(ir, profile(ir)), specialize(ir, None, static=True)):
                    self.assertIn(WORKER, body(result, hot))
                    self.assertEqual(body(result, "cold"), body(ir, "cold"))
                    self.assertNotIn("@__cinch_memory_counts", result)

    def test_worker_preserves_order_even_for_unused_fields(self):
        # Replace two producers whose results the local consumer discards.
        effect = '@"cinch.typed.m.Main.tick"'
        ir = IR.replace('@"cinch.typed.cinch.prim.wrappingAddI64"(i64 %arg0, i64 ',
                        effect + '(i64 %arg0, i64 ')
        ir += f'declare i64 {effect}(i64, i64)\n'
        out = specialize(ir, profile(ir))
        worker = out.split('define internal { i64, i64 } ' + WORKER)[1]
        prefix = body(ir, 'factory').split('  %ptr4 =')[0]
        self.assertEqual(prefix.count(effect), 2)
        self.assertTrue(prefix in worker)
        self.assertNotIn('alloc.ctor', worker)

    def test_repeated_field_and_wide_demand(self):
        repeated = IR.replace('ptr %ptr4, i64 2', 'ptr %ptr4, i64 0', 1)
        out = specialize(repeated, profile(repeated))
        self.assertIn('define internal i64 ' + WORKER, out)
        self.assertEqual(body(out, 'hot').count('add i64 %v1, 0'), 2)
        wide = IR.replace(DROP, '  %third = getelementptr i64, ptr %ptr2, i64 3\n'
                          '  %extra = load i64, ptr %third, align 8\n' + DROP)
        self.assertTrue(analyze(wide)[1].local)
        self.assertEqual(specialize(wide, profile(wide)), wide)
        self.assertEqual(specialize(wide, static=True), wide)

    def test_profile_requires_exact_identity_and_training(self):
        stale = IR.replace("i64 9)", "i64 8)")
        self.assertNotEqual(stale, IR)
        for data in (None, "", profile(stale), profile(IR + "\n"),
                     profile(IR).replace("v1", "v2"),
                     profile(IR, "0 0 0\n1 1 1"),
                     profile(IR, "0 10 10\n1 10000 10000"),
                     profile(IR, "0 10 0\n1 18446744073709551616 18446744073709551616"),
                     profile(IR, "0 1 0\n1 10000 10001"),
                     profile(IR, "0 1 0\n1 10000 10000\n1 10000 10000"),
                     profile(IR, "0 1 0\n1 10000 10000\n2 1 1")):
            with self.subTest(profile=data):
                self.assertEqual(specialize(IR, data), IR)

    def test_both_training_cutoffs_are_inclusive(self):
        for cold, hot, selected in [(0, 255, False), (0, 256, True),
                                    (1792, 256, True), (1793, 256, False)]:
            with self.subTest(cold=cold, hot=hot):
                data = profile(IR, f"0 {cold} 0\n1 {hot} {hot}")
                self.assertEqual(WORKER in specialize(IR, data), selected)

    def test_forged_counts_cannot_prove_locality(self):
        cases = {
            "descriptor": IR.replace("ctor(i64 32, i64 0)", "ctor(i64 32, i64 255)"),
            "partial init": IR.replace("  store i64 %v1, ptr %ptr5, align 8\n", ""),
            "duplicate init": IR.replace("ptr %ptr5, align 8\n  %ptr6", "ptr %ptr4, align 8\n  %ptr6"),
            "outside allocation": IR.replace("ptr %ptr4, i64 2", "ptr %ptr4, i64 4", 1),
            "derived escape": IR.replace(DROP, "  call void @retain(ptr %ptr5)\n" + DROP),
            "pointer field": IR.replace("ctor(i64 32, i64 0)", "ctor(i64 32, i64 256)"),
            "extra use": IR.replace(DROP, "  call void @observe(i64 %v1)\n" + DROP),
            "missing drop": IR.replace(DROP, ""),
            "successor use": IR.replace(DROP, DROP + "  br label %exit\nexit:\n  call void @retain(ptr %ptr5)\n"),
            "duplicate drop": IR.replace(DROP, DROP * 2),
            "early drop": IR.replace(DROP, "").replace("  %ptr2 =", DROP + "  %ptr2 ="),
            "factory escape": IR.replace("  %v8 =", "  call void @retain(ptr %ptr6)\n  %v8 ="),
        }
        for reason, ir in cases.items():
            with self.subTest(reason=reason):
                self.assertNotEqual(ir, IR)
                self.assertFalse(any(site.local for site in analyze(ir)))
                self.assertEqual(specialize(ir, profile(ir)), ir)
                self.assertEqual(specialize(ir, None, static=True), ir)


if __name__ == "__main__":
    unittest.main()
