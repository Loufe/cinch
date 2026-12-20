// Rebuild real compiler instructions with IRBuilder. Parsing supplies the
// input graph, types, declarations, constants and block skeletons, so this
// measures instruction construction, not a complete replacement backend.
//
// Build with LLVM 20 (set LLVM_CONFIG to its llvm-config executable).
//   flags=$("$LLVM_CONFIG" --cxxflags --ldflags --libs --system-libs)
//   c++ -O2 bench_irbuilder.cpp $flags -o replay
//   ./replay <shard.ll> ...
//   ./replay --bitcode <shard.ll> | clang -x ir - -O2 -c -o shard.o
//
// Pass the .ll inputs selected by bench_bitcode, not both a module and
// its shards. Times are serial, excluding file reads and verification.
// Rebuilding includes replacing uses and deleting original instructions.
// NoFolder preserves the producer's operations even on constant inputs.
#include <chrono>
#include <llvm/Bitcode/BitcodeWriter.h>
#include <llvm/IR/IRBuilder.h>
#include <llvm/IR/NoFolder.h>
#include <llvm/IR/Verifier.h>
#include <llvm/IRReader/IRReader.h>
#include <llvm/Support/SourceMgr.h>
using namespace llvm;
using Builder = IRBuilder<NoFolder>;

static Value *build(Builder &b, Instruction &i) {
  auto op = [&](unsigned n) { return i.getOperand(n); };
  if (auto *x = dyn_cast<CallInst>(&i)) {
    if (x->hasOperandBundles())
      report_fatal_error("unexpected call bundle");
    SmallVector<Value *, 8> args(x->args());
    auto *call =
        b.CreateCall(x->getFunctionType(), x->getCalledOperand(), args);
    call->setAttributes(x->getAttributes());
    call->setCallingConv(x->getCallingConv());
    call->setTailCallKind(x->getTailCallKind());
    return call;
  }
  if (auto *x = dyn_cast<BranchInst>(&i)) {
    if (x->isUnconditional())
      return b.CreateBr(x->getSuccessor(0));
    return b.CreateCondBr(x->getCondition(), x->getSuccessor(0),
                          x->getSuccessor(1));
  }
  if (auto *x = dyn_cast<GetElementPtrInst>(&i)) {
    SmallVector<Value *, 4> indices(x->indices());
    return b.CreateGEP(x->getSourceElementType(), op(0), indices, "",
                       x->getNoWrapFlags());
  }
  if (auto *x = dyn_cast<LoadInst>(&i)) {
    auto *v =
        b.CreateAlignedLoad(i.getType(), op(0), x->getAlign(), x->isVolatile());
    v->setAtomic(x->getOrdering(), x->getSyncScopeID());
    return v;
  }
  if (auto *x = dyn_cast<StoreInst>(&i)) {
    auto *v =
        b.CreateAlignedStore(op(0), op(1), x->getAlign(), x->isVolatile());
    v->setAtomic(x->getOrdering(), x->getSyncScopeID());
    return v;
  }
  if (i.isCast())
    return b.CreateCast(Instruction::CastOps(i.getOpcode()), op(0),
                        i.getType());
  if (i.isBinaryOp())
    return b.CreateBinOp(Instruction::BinaryOps(i.getOpcode()), op(0), op(1));
  if (auto *x = dyn_cast<ICmpInst>(&i))
    return b.CreateICmp(x->getPredicate(), op(0), op(1));
  if (auto *x = dyn_cast<ReturnInst>(&i))
    return b.CreateRet(x->getReturnValue());
  if (auto *x = dyn_cast<PHINode>(&i)) {
    auto *v = b.CreatePHI(i.getType(), x->getNumIncomingValues());
    for (unsigned j = 0; j < x->getNumIncomingValues(); ++j)
      v->addIncoming(x->getIncomingValue(j), x->getIncomingBlock(j));
    return v;
  }
  if (isa<UnreachableInst>(i))
    return b.CreateUnreachable();
  if (auto *x = dyn_cast<AllocaInst>(&i)) {
    auto *v = b.CreateAlloca(x->getAllocatedType(), x->getAddressSpace(),
                             x->getArraySize());
    v->setAlignment(x->getAlign());
    return v;
  }
  if (auto *x = dyn_cast<SwitchInst>(&i)) {
    auto *v = b.CreateSwitch(x->getCondition(), x->getDefaultDest(),
                             x->getNumCases());
    for (auto c : x->cases())
      v->addCase(c.getCaseValue(), c.getCaseSuccessor());
    return v;
  }
  if (auto *x = dyn_cast<InsertValueInst>(&i))
    return b.CreateInsertValue(op(0), op(1), x->getIndices());
  if (auto *x = dyn_cast<ExtractValueInst>(&i))
    return b.CreateExtractValue(op(0), x->getIndices());
  if (isa<FreezeInst>(i))
    return b.CreateFreeze(op(0));
  if (isa<ExtractElementInst>(i))
    return b.CreateExtractElement(op(0), op(1));
  if (isa<InsertElementInst>(i))
    return b.CreateInsertElement(op(0), op(1), op(2));
  if (auto *x = dyn_cast<ShuffleVectorInst>(&i))
    return b.CreateShuffleVector(op(0), op(1), x->getShuffleMask());
  if (isa<SelectInst>(i))
    return b.CreateSelect(op(0), op(1), op(2));
  if (auto *x = dyn_cast<AtomicRMWInst>(&i)) {
    auto *v = b.CreateAtomicRMW(x->getOperation(), op(0), op(1), x->getAlign(),
                                x->getOrdering(), x->getSyncScopeID());
    v->setVolatile(x->isVolatile());
    return v;
  }
  if (auto *x = dyn_cast<FenceInst>(&i))
    return b.CreateFence(x->getOrdering(), x->getSyncScopeID());
  i.print(errs());
  report_fatal_error("unsupported instruction");
}
static SmallVector<char, 0> encode(Module &m) {
  SmallVector<char, 0> bytes;
  raw_svector_ostream stream(bytes);
  WriteBitcodeToFile(m, stream);
  return bytes;
}

int main(int argc, char **argv) {
  using Clock = std::chrono::steady_clock;
  Clock::duration parse{}, rebuild{}, write{};
  size_t instructions = 0, bytes = 0;
  if (argc < 2)
    return 2;
  bool pipe = StringRef(argv[1]) == "--bitcode";
  if (pipe && argc != 3)
    return 2;
  for (int n = pipe ? 2 : 1; n < argc; ++n) {
    LLVMContext ctx;
    SMDiagnostic diag;
    auto input = MemoryBuffer::getFile(argv[n]);
    if (!input) {
      errs() << argv[n] << ": " << input.getError().message() << "\n";
      return 1;
    }
    auto t = Clock::now();
    auto m = parseIR(**input, diag, ctx);
    parse += Clock::now() - t;
    if (!m) {
      diag.print(argv[0], errs());
      return 1;
    }
    auto before = encode(*m);
    // Insert at the original position and redirect uses immediately.
    // Forward references (including PHI backedges) are patched when
    // their definitions are rebuilt, independent of block traversal order.
    Builder b(ctx);
    t = Clock::now();
    for (auto &fn : *m) {
      for (auto &block : fn) {
        for (auto &i : make_early_inc_range(block)) {
          b.SetInsertPoint(&i);
          auto *v = cast<Instruction>(build(b, i));
          v->copyIRFlags(&i);
          v->copyMetadata(i);
          v->takeName(&i);
          i.replaceAllUsesWith(v);
          i.eraseFromParent();
          ++instructions;
        }
      }
    }
    rebuild += Clock::now() - t;
    if (verifyModule(*m, &errs()))
      return 1;
    t = Clock::now();
    auto after = encode(*m);
    write += Clock::now() - t;
    bytes += after.size();
    if (before != after) {
      errs() << "bitcode changed for " << argv[n] << "\n";
      return 1;
    }
    if (pipe) {
      outs().write(after.data(), after.size());
      outs().flush();
      return outs().has_error() ? 1 : 0;
    }
  }
  auto ms = [](auto d) {
    return std::chrono::duration<double, std::milli>(d).count();
  };
  outs() << argc - 1 << " shards, " << instructions << " instructions, "
         << bytes << " bytes identical, parse " << ms(parse) << " ms, rebuild "
         << ms(rebuild) << " ms, serialize " << ms(write) << " ms\n";
}
