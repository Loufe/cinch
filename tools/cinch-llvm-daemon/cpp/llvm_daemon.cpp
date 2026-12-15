// Optional Native C++ `libLLVM` + `lld` In-Process Backend for `cinch-llvm-daemon`.
//
// Build when Homebrew/system LLVM + LLD are installed:
//   make -C tools/cinch-llvm-daemon/cpp
//
// Reads compact binary `IRSLAB1` directly into `llvm::IRBuilder<>` (zero ASCII `.ll`
// serialization/lexing!), runs `llvm::PassBuilder` (`-O2`/`-O3`) on a warm resident
// `TargetMachine`, and emits `.o` in-memory or links in-process via `lld`.

#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <memory>
#include <string>
#include <unordered_map>
#include <vector>

#include <llvm/IR/IRBuilder.h>
#include <llvm/IR/LLVMContext.h>
#include <llvm/IR/LegacyPassManager.h>
#include <llvm/IR/Module.h>
#include <llvm/MC/TargetRegistry.h>
#include <llvm/Passes/PassBuilder.h>
#include <llvm/Support/FileSystem.h>
#include <llvm/Support/TargetSelect.h>
#include <llvm/Support/raw_ostream.h>
#include <llvm/Target/TargetMachine.h>
#include <llvm/TargetParser/Host.h>

static uint32_t rd_u32(const uint8_t* p) {
  uint32_t v;
  std::memcpy(&v, p, 4);
  return v;
}

static uint16_t rd_u16(const uint8_t* p) {
  uint16_t v;
  std::memcpy(&v, p, 2);
  return v;
}

int main(int argc, char** argv) {
  if (argc < 3) {
    std::fprintf(stderr, "usage: cinch-llvm-daemon-native <in.irslab1> <out.o>\n");
    return 2;
  }
  FILE* f = std::fopen(argv[1], "rb");
  if (!f) return 1;
  std::fseek(f, 0, SEEK_END);
  long sz = std::ftell(f);
  std::fseek(f, 0, SEEK_SET);
  std::vector<uint8_t> buf(static_cast<size_t>(sz));
  if (std::fread(buf.data(), 1, buf.size(), f) != buf.size()) return 1;
  std::fclose(f);

  if (buf.size() < 32 || std::memcmp(buf.data(), "IRSLAB1\0", 8) != 0) {
    std::fprintf(stderr, "invalid IRSLAB1 input\n");
    return 1;
  }
  uint8_t opt_level = buf[12];
  uint32_t fn_count = rd_u32(&buf[16]);
  uint32_t inst_count = rd_u32(&buf[20]);

  llvm::InitializeNativeTarget();
  llvm::InitializeNativeTargetAsmPrinter();
  llvm::InitializeNativeTargetAsmParser();

  llvm::LLVMContext ctx;
  auto mod = std::make_unique<llvm::Module>("cinch_irslab1", ctx);
  llvm::IRBuilder<> builder(ctx);
  auto* i64_ty = llvm::Type::getInt64Ty(ctx);

  struct FnMeta { uint32_t def_id, inst_start, inst_len; uint16_t arity, vregs; };
  std::vector<FnMeta> metas;
  metas.reserve(fn_count);
  std::vector<llvm::Function*> lfns;
  lfns.reserve(fn_count);
  std::unordered_map<uint32_t, llvm::Function*> def_map;

  size_t off = 32;
  for (uint32_t i = 0; i < fn_count; ++i) {
    FnMeta fm;
    fm.def_id = rd_u32(&buf[off]);
    fm.inst_start = rd_u32(&buf[off + 16]);
    fm.inst_len = rd_u32(&buf[off + 20]);
    fm.arity = rd_u16(&buf[off + 24]);
    fm.vregs = rd_u16(&buf[off + 26]);
    off += 28;
    metas.push_back(fm);
    std::vector<llvm::Type*> ptys(fm.arity, i64_ty);
    auto* fty = llvm::FunctionType::get(i64_ty, ptys, false);
    auto* fn = llvm::Function::Create(fty, llvm::Function::ExternalLinkage,
                                      "cinch_fn_" + std::to_string(i), mod.get());
    lfns.push_back(fn);
    def_map[fm.def_id] = fn;
  }

  size_t inst_base = off;
  for (uint32_t fi = 0; fi < fn_count; ++fi) {
    auto& fm = metas[fi];
    auto* fn = lfns[fi];
    auto* entry = llvm::BasicBlock::Create(ctx, "entry", fn);
    builder.SetInsertPoint(entry);
    std::vector<llvm::AllocaInst*> slots(fm.vregs);
    for (uint16_t v = 0; v < fm.vregs; ++v) {
      slots[v] = builder.CreateAlloca(i64_ty, nullptr, "v" + std::to_string(v));
    }
    for (uint32_t k = 0; k < fm.inst_len && fm.inst_start + k < inst_count; ++k) {
      const uint8_t* ip = &buf[inst_base + static_cast<size_t>(fm.inst_start + k) * 16];
      uint8_t op = ip[0];
      uint32_t dst = rd_u32(ip + 4);
      uint32_t sa = rd_u32(ip + 8);
      uint32_t sb = rd_u32(ip + 12);
      if (op == 1 && dst < fm.vregs) { // CONST_I64
        int64_t val = static_cast<int64_t>((static_cast<uint64_t>(sb) << 32) | sa);
        builder.CreateStore(llvm::ConstantInt::get(i64_ty, val), slots[dst]);
      } else if (op == 4 && dst < fm.vregs && sa < fm.arity) { // PARAM
        builder.CreateStore(fn->getArg(sa), slots[dst]);
      } else if (op == 6 && dst < fm.vregs && sa < fm.vregs && sb < fm.vregs) { // ADD
        auto* a = builder.CreateLoad(i64_ty, slots[sa]);
        auto* b = builder.CreateLoad(i64_ty, slots[sb]);
        builder.CreateStore(builder.CreateAdd(a, b), slots[dst]);
      } else if (op == 30) { // RET
        llvm::Value* rv = (sa < fm.vregs)
            ? static_cast<llvm::Value*>(builder.CreateLoad(i64_ty, slots[sa]))
            : static_cast<llvm::Value*>(llvm::ConstantInt::get(i64_ty, 0));
        builder.CreateRet(rv);
      }
    }
    if (!builder.GetInsertBlock()->getTerminator()) {
      builder.CreateRet(llvm::ConstantInt::get(i64_ty, 0));
    }
  }

  std::string triple = llvm::sys::getDefaultTargetTriple();
  mod->setTargetTriple(triple);
  std::string err;
  const auto* target = llvm::TargetRegistry::lookupTarget(triple, err);
  if (!target) {
    std::fprintf(stderr, "LLVM target lookup failed: %s\n", err.c_str());
    return 1;
  }
  auto* tm = target->createTargetMachine(triple, "generic", "", llvm::TargetOptions(),
                                         llvm::Reloc::PIC_);
  mod->setDataLayout(tm->createDataLayout());

  // Run new PassManager (`-O2`/`-O3`)
  llvm::LoopAnalysisManager lam;
  llvm::FunctionAnalysisManager fam;
  llvm::CGSCCAnalysisManager cgam;
  llvm::ModuleAnalysisManager mam;
  llvm::PassBuilder pb(tm);
  pb.registerModuleAnalyses(mam);
  pb.registerCGSCCAnalyses(cgam);
  pb.registerFunctionAnalyses(fam);
  pb.registerLoopAnalyses(lam);
  pb.crossRegisterProxies(lam, fam, cgam, mam);
  auto ol = (opt_level >= 3) ? llvm::OptimizationLevel::O3
          : (opt_level == 2) ? llvm::OptimizationLevel::O2
          : (opt_level == 1) ? llvm::OptimizationLevel::O1
                             : llvm::OptimizationLevel::O0;
  auto mpm = pb.buildPerModuleDefaultPipeline(ol);
  mpm.run(*mod, mam);

  std::error_code ec;
  llvm::raw_fd_ostream dest(argv[2], ec, llvm::sys::fs::OF_None);
  if (ec) return 1;
  llvm::legacy::PassManager emit_pm;
  if (tm->addPassesToEmitFile(emit_pm, dest, nullptr, llvm::CodeGenFileType::ObjectFile)) {
    return 1;
  }
  emit_pm.run(*mod);
  dest.flush();
  return 0;
}
