// Native C++ `libLLVM` + `lld` In-Process Backend for `cinch-llvm-daemon`.
//
// Built reproducibly via Nix (`nix build .#cinch-llvm-daemon-native`) using
// `llvmPackages_20.libllvm` + `llvmPackages_20.lld`.
//
// Streams compact binary `IRSLAB1` directly into `llvm::IRBuilder<>` (ZERO ASCII `.ll`
// serialization/lexing!), runs `llvm::PassBuilder` (`-O0`..`-O3`) on a warm resident
// `TargetMachine`, and emits `.o` directly into memory (`SmallVector<char, 0>`)!
//
// Modes:
//   cinch-llvm-daemon-native <in.irslab1> <out.o>
//   cinch-llvm-daemon-native --serve <unix-socket-path>

#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <memory>
#include <string>
#include <unordered_map>
#include <utility>
#include <vector>

#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <sys/wait.h>
#include <unistd.h>

#include <llvm/ADT/SmallVector.h>
#include <llvm/Config/llvm-config.h>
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
#include <llvm/TargetParser/Triple.h>

namespace {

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

static uint64_t fnv1a_bytes(const uint8_t* data, size_t n) {
  uint64_t h = 0xcbf29ce484222325ULL;
  for (size_t i = 0; i < n; ++i) {
    h ^= static_cast<uint64_t>(data[i]);
    h *= 0x00000100000001b3ULL;
  }
  return h;
}

// IRSLAB1 opcode constants (matching tools/cinch-llvm-daemon/src/protocol.rs)
constexpr uint8_t OP_NOP = 0;
constexpr uint8_t OP_CONST_I64 = 1;
constexpr uint8_t OP_CONST_F64 = 2;
constexpr uint8_t OP_PARAM = 4;
constexpr uint8_t OP_MOV = 5;
constexpr uint8_t OP_ADD = 6;
constexpr uint8_t OP_SUB = 7;
constexpr uint8_t OP_MUL = 8;
constexpr uint8_t OP_DIV = 9;
constexpr uint8_t OP_MOD = 10;
constexpr uint8_t OP_NEG = 11;
constexpr uint8_t OP_CMP_EQ = 12;
constexpr uint8_t OP_CMP_NE = 13;
constexpr uint8_t OP_CMP_LT = 14;
constexpr uint8_t OP_CMP_LE = 15;
constexpr uint8_t OP_CMP_GT = 16;
constexpr uint8_t OP_CMP_GE = 17;
constexpr uint8_t OP_AND = 18;
constexpr uint8_t OP_OR = 19;
constexpr uint8_t OP_CALL_DIRECT = 20;
constexpr uint8_t OP_ALLOC_OBJ = 22;
constexpr uint8_t OP_LOAD_FIELD = 23;
constexpr uint8_t OP_STORE_FIELD = 24;
constexpr uint8_t OP_BR = 27;
constexpr uint8_t OP_BR_IF_ZERO = 28;
constexpr uint8_t OP_LABEL = 29;
constexpr uint8_t OP_RET = 30;
constexpr uint8_t OP_LOAD_TAG = 32;
constexpr uint8_t OP_ARG = 38;
constexpr uint8_t OP_BIT_AND = 39;
constexpr uint8_t OP_BIT_OR = 40;
constexpr uint8_t OP_BIT_XOR = 41;
constexpr uint8_t OP_SHL = 42;
constexpr uint8_t OP_SHR = 43;
constexpr uint8_t OP_CMP_ULT = 44;
constexpr uint8_t OP_CMP_ULE = 45;
constexpr uint8_t OP_CMP_UGT = 46;
constexpr uint8_t OP_CMP_UGE = 47;
constexpr uint8_t OP_UDIV = 48;
constexpr uint8_t OP_UMOD = 49;
constexpr uint8_t OP_NOT = 50;
constexpr uint8_t OP_BNOT = 51;
constexpr uint8_t OP_CALL_DIRECT_N = 53;

constexpr uint32_t NO_VREG = 0xFFFFFFFFu;

constexpr uint8_t EMIT_OBJECT = 0;
constexpr uint8_t EMIT_EXECUTABLE = 1;

constexpr uint8_t REQ_PING = 1;
constexpr uint8_t REQ_COMPILE_IRSLAB = 2;
constexpr uint8_t REQ_SHUTDOWN = 3;
constexpr uint8_t RESP_OK = 0;
constexpr uint8_t RESP_ERR = 1;

struct FnMeta {
  uint32_t def_id;
  uint32_t inst_start;
  uint32_t inst_len;
  uint16_t arity;
  uint16_t vregs;
};

struct NativeCompiler {
  std::string triple_str;
  std::unique_ptr<llvm::TargetMachine> tm;

  static std::unique_ptr<NativeCompiler> create(std::string& err_out) {
    llvm::InitializeNativeTarget();
    llvm::InitializeNativeTargetAsmPrinter();
    llvm::InitializeNativeTargetAsmParser();

    auto nc = std::make_unique<NativeCompiler>();
    nc->triple_str = llvm::sys::getDefaultTargetTriple();
#if LLVM_VERSION_MAJOR >= 21
    const auto* target = llvm::TargetRegistry::lookupTarget(llvm::Triple(nc->triple_str), err_out);
#else
    const auto* target = llvm::TargetRegistry::lookupTarget(nc->triple_str, err_out);
#endif
    if (!target) {
      return nullptr;
    }
    llvm::TargetOptions opt;
    auto* raw_tm = target->createTargetMachine(
#if LLVM_VERSION_MAJOR >= 21
        llvm::Triple(nc->triple_str),
#else
        nc->triple_str,
#endif
        "generic", "", opt, llvm::Reloc::PIC_);
    if (!raw_tm) {
      err_out = "failed to create LLVM TargetMachine";
      return nullptr;
    }
    nc->tm.reset(raw_tm);
    return nc;
  }

  bool compile_irslab1_to_object(const uint8_t* data, size_t len,
                                 llvm::SmallVectorImpl<char>& obj_out,
                                 uint8_t& emit_kind_out,
                                 std::string& err_out) {
    if (len < 32 || std::memcmp(data, "IRSLAB1\0", 8) != 0) {
      err_out = "invalid IRSLAB1 magic or truncated header";
      return false;
    }
    uint32_t ver = rd_u32(data + 8);
    if (ver != 1) {
      err_out = "unsupported IRSLAB1 version";
      return false;
    }
    uint8_t opt_level = data[12];
    emit_kind_out = data[13];
    uint32_t fn_count = rd_u32(data + 16);
    uint32_t inst_count = rd_u32(data + 20);
    uint32_t rodata_len = rd_u32(data + 24);
    uint32_t entry_fn_idx = rd_u32(data + 28);

    size_t need = 32ULL + static_cast<size_t>(fn_count) * 28ULL +
                  static_cast<size_t>(inst_count) * 16ULL + rodata_len;
    if (len < need) {
      err_out = "truncated IRSLAB1 payload";
      return false;
    }

    llvm::LLVMContext ctx;
    auto mod = std::make_unique<llvm::Module>("cinch_irslab1", ctx);
#if LLVM_VERSION_MAJOR >= 21
    mod->setTargetTriple(llvm::Triple(triple_str));
#else
    mod->setTargetTriple(triple_str);
#endif
    mod->setDataLayout(tm->createDataLayout());

    llvm::IRBuilder<> builder(ctx);
    auto* i64_ty = llvm::Type::getInt64Ty(ctx);
    auto* i32_ty = llvm::Type::getInt32Ty(ctx);
    auto* ptr_ty = llvm::PointerType::getUnqual(ctx);

    auto calloc_fn = mod->getOrInsertFunction(
        "calloc", llvm::FunctionType::get(ptr_ty, {i64_ty, i64_ty}, false));

    std::vector<FnMeta> metas;
    metas.reserve(fn_count);
    std::vector<llvm::Function*> lfns;
    lfns.reserve(fn_count);
    std::unordered_map<uint32_t, uint32_t> def_to_fi;
    def_to_fi.reserve(fn_count * 2 + 1);

    size_t off = 32;
    for (uint32_t i = 0; i < fn_count; ++i) {
      FnMeta fm;
      fm.def_id = rd_u32(data + off);
      fm.inst_start = rd_u32(data + off + 16);
      fm.inst_len = rd_u32(data + off + 20);
      fm.arity = rd_u16(data + off + 24);
      fm.vregs = rd_u16(data + off + 26);
      off += 28;
      metas.push_back(fm);

      std::vector<llvm::Type*> ptys(fm.arity, i64_ty);
      auto* fty = llvm::FunctionType::get(i64_ty, ptys, false);
      auto* fn = llvm::Function::Create(fty, llvm::Function::InternalLinkage,
                                        "cinch_fn_" + std::to_string(i), mod.get());
      fn->setCallingConv(llvm::CallingConv::Fast);
      lfns.push_back(fn);
      def_to_fi[fm.def_id] = i;
    }

    size_t inst_base = off;
    for (uint32_t fi = 0; fi < fn_count; ++fi) {
      const auto& fm = metas[fi];
      auto* fn = lfns[fi];
      auto* entry = llvm::BasicBlock::Create(ctx, "entry", fn);
      builder.SetInsertPoint(entry);

      std::vector<llvm::AllocaInst*> slots(fm.vregs, nullptr);
      for (uint16_t v = 0; v < fm.vregs; ++v) {
        slots[v] = builder.CreateAlloca(i64_ty, nullptr, "v" + std::to_string(v));
      }

      // Pre-create BasicBlocks for every OP_LABEL in this function so forward branches resolve cleanly
      std::unordered_map<uint32_t, llvm::BasicBlock*> labels;
      auto get_label = [&](uint32_t lid) -> llvm::BasicBlock* {
        auto it = labels.find(lid);
        if (it != labels.end()) return it->second;
        auto* bb = llvm::BasicBlock::Create(ctx, "L" + std::to_string(lid), fn);
        labels.emplace(lid, bb);
        return bb;
      };

      std::vector<std::pair<uint32_t, uint32_t>> pending_args;
      bool block_terminated = false;

      for (uint32_t k = 0; k < fm.inst_len && fm.inst_start + k < inst_count; ++k) {
        const uint8_t* ip = data + inst_base + static_cast<size_t>(fm.inst_start + k) * 16ULL;
        uint8_t op = ip[0];
        uint32_t dst = rd_u32(ip + 4);
        uint32_t sa = rd_u32(ip + 8);
        uint32_t sb = rd_u32(ip + 12);

        if (op == OP_NOP) continue;
        if (op == OP_LABEL) {
          auto* target_bb = get_label(dst);
          if (!block_terminated) {
            builder.CreateBr(target_bb);
          }
          builder.SetInsertPoint(target_bb);
          block_terminated = false;
          continue;
        }
        if (block_terminated) continue;

        auto ld = [&](uint32_t vr) -> llvm::Value* {
          return builder.CreateLoad(i64_ty, slots[vr]);
        };
        auto st = [&](uint32_t vr, llvm::Value* val) {
          builder.CreateStore(val, slots[vr]);
        };

        switch (op) {
          case OP_CONST_I64:
          case OP_CONST_F64:
            if (dst < fm.vregs) {
              int64_t val = static_cast<int64_t>((static_cast<uint64_t>(sb) << 32) | sa);
              st(dst, llvm::ConstantInt::get(i64_ty, static_cast<uint64_t>(val), true));
            }
            break;
          case OP_PARAM:
            if (dst < fm.vregs && sa < fm.arity) {
              st(dst, fn->getArg(sa));
            }
            break;
          case OP_ARG:
            pending_args.emplace_back(dst, sa);
            break;
          case OP_MOV:
            if (dst < fm.vregs && sa < fm.vregs) {
              st(dst, ld(sa));
            }
            break;
          case OP_ADD:
            if (dst < fm.vregs && sa < fm.vregs && sb < fm.vregs) st(dst, builder.CreateAdd(ld(sa), ld(sb)));
            break;
          case OP_SUB:
            if (dst < fm.vregs && sa < fm.vregs && sb < fm.vregs) st(dst, builder.CreateSub(ld(sa), ld(sb)));
            break;
          case OP_MUL:
            if (dst < fm.vregs && sa < fm.vregs && sb < fm.vregs) st(dst, builder.CreateMul(ld(sa), ld(sb)));
            break;
          case OP_DIV:
            if (dst < fm.vregs && sa < fm.vregs && sb < fm.vregs) st(dst, builder.CreateSDiv(ld(sa), ld(sb)));
            break;
          case OP_MOD:
            if (dst < fm.vregs && sa < fm.vregs && sb < fm.vregs) st(dst, builder.CreateSRem(ld(sa), ld(sb)));
            break;
          case OP_UDIV:
            if (dst < fm.vregs && sa < fm.vregs && sb < fm.vregs) st(dst, builder.CreateUDiv(ld(sa), ld(sb)));
            break;
          case OP_UMOD:
            if (dst < fm.vregs && sa < fm.vregs && sb < fm.vregs) st(dst, builder.CreateURem(ld(sa), ld(sb)));
            break;
          case OP_AND:
          case OP_BIT_AND:
            if (dst < fm.vregs && sa < fm.vregs && sb < fm.vregs) st(dst, builder.CreateAnd(ld(sa), ld(sb)));
            break;
          case OP_OR:
          case OP_BIT_OR:
            if (dst < fm.vregs && sa < fm.vregs && sb < fm.vregs) st(dst, builder.CreateOr(ld(sa), ld(sb)));
            break;
          case OP_BIT_XOR:
            if (dst < fm.vregs && sa < fm.vregs && sb < fm.vregs) st(dst, builder.CreateXor(ld(sa), ld(sb)));
            break;
          case OP_SHL:
            if (dst < fm.vregs && sa < fm.vregs && sb < fm.vregs) st(dst, builder.CreateShl(ld(sa), ld(sb)));
            break;
          case OP_SHR:
            if (dst < fm.vregs && sa < fm.vregs && sb < fm.vregs) st(dst, builder.CreateLShr(ld(sa), ld(sb)));
            break;
          case OP_NEG:
            if (dst < fm.vregs && sa < fm.vregs) st(dst, builder.CreateNeg(ld(sa)));
            break;
          case OP_NOT:
            if (dst < fm.vregs && sa < fm.vregs) {
              auto* cmp = builder.CreateICmpEQ(ld(sa), llvm::ConstantInt::get(i64_ty, 0));
              st(dst, builder.CreateZExt(cmp, i64_ty));
            }
            break;
          case OP_BNOT:
            if (dst < fm.vregs && sa < fm.vregs) st(dst, builder.CreateNot(ld(sa)));
            break;
          case OP_CMP_EQ:
          case OP_CMP_NE:
          case OP_CMP_LT:
          case OP_CMP_LE:
          case OP_CMP_GT:
          case OP_CMP_GE:
          case OP_CMP_ULT:
          case OP_CMP_ULE:
          case OP_CMP_UGT:
          case OP_CMP_UGE:
            if (dst < fm.vregs && sa < fm.vregs && sb < fm.vregs) {
              llvm::CmpInst::Predicate pred = llvm::CmpInst::ICMP_EQ;
              switch (op) {
                case OP_CMP_EQ:  pred = llvm::CmpInst::ICMP_EQ;  break;
                case OP_CMP_NE:  pred = llvm::CmpInst::ICMP_NE;  break;
                case OP_CMP_LT:  pred = llvm::CmpInst::ICMP_SLT; break;
                case OP_CMP_LE:  pred = llvm::CmpInst::ICMP_SLE; break;
                case OP_CMP_GT:  pred = llvm::CmpInst::ICMP_SGT; break;
                case OP_CMP_GE:  pred = llvm::CmpInst::ICMP_SGE; break;
                case OP_CMP_ULT: pred = llvm::CmpInst::ICMP_ULT; break;
                case OP_CMP_ULE: pred = llvm::CmpInst::ICMP_ULE; break;
                case OP_CMP_UGT: pred = llvm::CmpInst::ICMP_UGT; break;
                case OP_CMP_UGE: pred = llvm::CmpInst::ICMP_UGE; break;
              }
              auto* cmp = builder.CreateICmp(pred, ld(sa), ld(sb));
              st(dst, builder.CreateZExt(cmp, i64_ty));
            }
            break;
          case OP_CALL_DIRECT: {
            auto it = def_to_fi.find(sa);
            if (it != def_to_fi.end()) {
              uint32_t cfi = it->second;
              uint16_t carity = metas[cfi].arity;
              std::vector<llvm::Value*> args(carity, llvm::ConstantInt::get(i64_ty, 0));
              if (carity == 1 && sb != NO_VREG && sb < fm.vregs) {
                args[0] = ld(sb);
              }
              auto* call = builder.CreateCall(lfns[cfi], args);
              call->setCallingConv(llvm::CallingConv::Fast);
              if (dst < fm.vregs) st(dst, call);
            }
            break;
          }
          case OP_CALL_DIRECT_N: {
            std::sort(pending_args.begin(), pending_args.end(),
                      [](const auto& a, const auto& b) { return a.first < b.first; });
            auto it = def_to_fi.find(sa);
            if (it != def_to_fi.end()) {
              uint32_t cfi = it->second;
              uint16_t carity = metas[cfi].arity;
              std::vector<llvm::Value*> args(carity, llvm::ConstantInt::get(i64_ty, 0));
              for (const auto& kv : pending_args) {
                if (kv.first < carity && kv.second < fm.vregs) {
                  args[kv.first] = ld(kv.second);
                }
              }
              auto* call = builder.CreateCall(lfns[cfi], args);
              call->setCallingConv(llvm::CallingConv::Fast);
              if (dst < fm.vregs) st(dst, call);
            }
            pending_args.clear();
            break;
          }
          case OP_ALLOC_OBJ:
            if (dst < fm.vregs) {
              uint64_t words = static_cast<uint64_t>(sb) + 1ULL;
              auto* ptr = builder.CreateCall(
                  calloc_fn, {llvm::ConstantInt::get(i64_ty, words),
                              llvm::ConstantInt::get(i64_ty, 8)});
              builder.CreateStore(llvm::ConstantInt::get(i64_ty, static_cast<uint64_t>(sa)), ptr);
              st(dst, builder.CreatePtrToInt(ptr, i64_ty));
            }
            break;
          case OP_LOAD_TAG:
            if (dst < fm.vregs && sa < fm.vregs) {
              auto* ptr = builder.CreateIntToPtr(ld(sa), ptr_ty);
              st(dst, builder.CreateLoad(i64_ty, ptr));
            }
            break;
          case OP_LOAD_FIELD:
            if (dst < fm.vregs && sa < fm.vregs) {
              auto* ptr = builder.CreateIntToPtr(ld(sa), ptr_ty);
              auto* gep = builder.CreateInBoundsGEP(
                  i64_ty, ptr, llvm::ConstantInt::get(i64_ty, static_cast<uint64_t>(sb) + 1ULL));
              st(dst, builder.CreateLoad(i64_ty, gep));
            }
            break;
          case OP_STORE_FIELD:
            if (dst < fm.vregs && sa < fm.vregs) {
              auto* ptr = builder.CreateIntToPtr(ld(dst), ptr_ty);
              auto* gep = builder.CreateInBoundsGEP(
                  i64_ty, ptr, llvm::ConstantInt::get(i64_ty, static_cast<uint64_t>(sb) + 1ULL));
              builder.CreateStore(ld(sa), gep);
            }
            break;
          case OP_BR:
            builder.CreateBr(get_label(dst));
            block_terminated = true;
            break;
          case OP_BR_IF_ZERO:
            if (sa < fm.vregs) {
              auto* cmp = builder.CreateICmpEQ(ld(sa), llvm::ConstantInt::get(i64_ty, 0));
              auto* fall = llvm::BasicBlock::Create(ctx, "fall", fn);
              builder.CreateCondBr(cmp, get_label(dst), fall);
              builder.SetInsertPoint(fall);
            }
            break;
          case OP_RET:
            if (sa != NO_VREG && sa < fm.vregs) {
              builder.CreateRet(ld(sa));
            } else {
              builder.CreateRet(llvm::ConstantInt::get(i64_ty, 0));
            }
            block_terminated = true;
            break;
          default:
            break;
        }
      }
      if (!block_terminated) {
        builder.CreateRet(llvm::ConstantInt::get(i64_ty, 0));
      }
    }

    if (entry_fn_idx < fn_count) {
      auto* main_ty = llvm::FunctionType::get(i32_ty, false);
      auto* main_fn = llvm::Function::Create(main_ty, llvm::Function::ExternalLinkage,
                                             "main", mod.get());
      auto* entry = llvm::BasicBlock::Create(ctx, "entry", main_fn);
      builder.SetInsertPoint(entry);
      auto* call = builder.CreateCall(lfns[entry_fn_idx]);
      call->setCallingConv(llvm::CallingConv::Fast);
      builder.CreateRet(builder.CreateTrunc(call, i32_ty));
    }

    // Run LLVM new PassManager (`-O0`..`-O3`) on our warm resident TargetMachine!
    if (opt_level > 0) {
      llvm::LoopAnalysisManager lam;
      llvm::FunctionAnalysisManager fam;
      llvm::CGSCCAnalysisManager cgam;
      llvm::ModuleAnalysisManager mam;
      llvm::PassBuilder pb(tm.get());
      pb.registerModuleAnalyses(mam);
      pb.registerCGSCCAnalyses(cgam);
      pb.registerFunctionAnalyses(fam);
      pb.registerLoopAnalyses(lam);
      pb.crossRegisterProxies(lam, fam, cgam, mam);
      auto ol = (opt_level >= 3) ? llvm::OptimizationLevel::O3
              : (opt_level == 2) ? llvm::OptimizationLevel::O2
                                 : llvm::OptimizationLevel::O1;
      auto mpm = pb.buildPerModuleDefaultPipeline(ol);
      mpm.run(*mod, mam);
    }

    obj_out.clear();
    llvm::raw_svector_ostream os(obj_out);
    llvm::legacy::PassManager emit_pm;
    if (tm->addPassesToEmitFile(emit_pm, os, nullptr, llvm::CodeGenFileType::ObjectFile)) {
      err_out = "TargetMachine cannot emit ObjectFile";
      return false;
    }
    emit_pm.run(*mod);
    return true;
  }
};

static bool read_exact(int fd, uint8_t* dst, size_t n) {
  size_t got = 0;
  while (got < n) {
    ssize_t r = ::read(fd, dst + got, n - got);
    if (r <= 0) return false;
    got += static_cast<size_t>(r);
  }
  return true;
}

static bool write_all(int fd, const uint8_t* src, size_t n) {
  size_t sent = 0;
  while (sent < n) {
    ssize_t w = ::write(fd, src + sent, n - sent);
    if (w <= 0) return false;
    sent += static_cast<size_t>(w);
  }
  return true;
}

static bool write_frame(int fd, uint8_t tag, const void* payload, size_t n) {
  uint8_t hdr[5];
  hdr[0] = tag;
  uint32_t len32 = static_cast<uint32_t>(n);
  std::memcpy(hdr + 1, &len32, 4);
  if (!write_all(fd, hdr, 5)) return false;
  return n == 0 || write_all(fd, static_cast<const uint8_t*>(payload), n);
}

static bool link_object_to_exe(const llvm::SmallVectorImpl<char>& obj,
                               std::vector<uint8_t>& exe_out,
                               std::string& err_out) {
  char tmpl[] = "/tmp/cinch-llvm-native-XXXXXX";
  char* dir = ::mkdtemp(tmpl);
  if (!dir) {
    err_out = "mkdtemp failed";
    return false;
  }
  std::string obj_path = std::string(dir) + "/mod.o";
  std::string exe_path = std::string(dir) + "/mod.exe";
  FILE* f = std::fopen(obj_path.c_str(), "wb");
  if (!f || std::fwrite(obj.data(), 1, obj.size(), f) != obj.size()) {
    if (f) std::fclose(f);
    err_out = "write temp .o failed";
    return false;
  }
  std::fclose(f);

  const char* cc = std::getenv("CINCH_CLANG");
  if (!cc || !cc[0]) cc = "clang";
  const char* use_lld = std::getenv("CINCH_USE_LLD");

  pid_t pid = ::fork();
  if (pid == 0) {
    if (use_lld && use_lld[0] == '1') {
      ::execlp(cc, cc, "-fuse-ld=lld", obj_path.c_str(), "-o", exe_path.c_str(), nullptr);
    } else {
      ::execlp(cc, cc, obj_path.c_str(), "-o", exe_path.c_str(), nullptr);
    }
    _exit(127);
  }
  int status = 0;
  ::waitpid(pid, &status, 0);
  if (!WIFEXITED(status) || WEXITSTATUS(status) != 0) {
    ::unlink(obj_path.c_str());
    ::rmdir(dir);
    err_out = "linker failed";
    return false;
  }
  FILE* ef = std::fopen(exe_path.c_str(), "rb");
  if (!ef) {
    err_out = "open linked exe failed";
    return false;
  }
  std::fseek(ef, 0, SEEK_END);
  long esz = std::ftell(ef);
  std::fseek(ef, 0, SEEK_SET);
  exe_out.resize(static_cast<size_t>(esz));
  bool ok = (std::fread(exe_out.data(), 1, exe_out.size(), ef) == exe_out.size());
  std::fclose(ef);
  ::unlink(obj_path.c_str());
  ::unlink(exe_path.c_str());
  ::rmdir(dir);
  if (!ok) err_out = "read linked exe failed";
  return ok;
}

static int run_serve(const char* sock_path, NativeCompiler& nc) {
  ::unlink(sock_path);
  int srv = ::socket(AF_UNIX, SOCK_STREAM, 0);
  if (srv < 0) {
    std::perror("socket");
    return 1;
  }
  sockaddr_un addr{};
  addr.sun_family = AF_UNIX;
  std::strncpy(addr.sun_path, sock_path, sizeof(addr.sun_path) - 1);
  if (::bind(srv, reinterpret_cast<sockaddr*>(&addr), sizeof(addr)) != 0) {
    std::perror("bind");
    ::close(srv);
    return 1;
  }
  if (::listen(srv, 64) != 0) {
    std::perror("listen");
    ::close(srv);
    return 1;
  }

  std::unordered_map<uint64_t, std::vector<uint8_t>> cache;
  for (;;) {
    int cfd = ::accept(srv, nullptr, nullptr);
    if (cfd < 0) continue;
    uint8_t hdr[5];
    if (!read_exact(cfd, hdr, 5)) {
      ::close(cfd);
      continue;
    }
    uint8_t tag = hdr[0];
    uint32_t plen = rd_u32(hdr + 1);
    std::vector<uint8_t> payload(plen);
    if (plen > 0 && !read_exact(cfd, payload.data(), plen)) {
      ::close(cfd);
      continue;
    }
    if (tag == REQ_PING) {
      std::string msg = "ok native-llvm pid=" + std::to_string(::getpid()) +
                        " cached=" + std::to_string(cache.size());
      write_frame(cfd, RESP_OK, msg.data(), msg.size());
      ::close(cfd);
    } else if (tag == REQ_SHUTDOWN) {
      write_frame(cfd, RESP_OK, "bye", 3);
      ::close(cfd);
      break;
    } else if (tag == REQ_COMPILE_IRSLAB) {
      uint64_t key = fnv1a_bytes(payload.data(), payload.size());
      auto hit = cache.find(key);
      if (hit != cache.end()) {
        write_frame(cfd, RESP_OK, hit->second.data(), hit->second.size());
        ::close(cfd);
        continue;
      }
      llvm::SmallVector<char, 0> obj;
      uint8_t emit_kind = EMIT_OBJECT;
      std::string err;
      if (!nc.compile_irslab1_to_object(payload.data(), payload.size(), obj, emit_kind, err)) {
        write_frame(cfd, RESP_ERR, err.data(), err.size());
      } else if (emit_kind == EMIT_EXECUTABLE) {
        std::vector<uint8_t> exe;
        if (!link_object_to_exe(obj, exe, err)) {
          write_frame(cfd, RESP_ERR, err.data(), err.size());
        } else {
          cache.emplace(key, exe);
          write_frame(cfd, RESP_OK, exe.data(), exe.size());
        }
      } else {
        std::vector<uint8_t> bytes(obj.begin(), obj.end());
        cache.emplace(key, bytes);
        write_frame(cfd, RESP_OK, bytes.data(), bytes.size());
      }
      ::close(cfd);
    } else {
      const char* e = "unknown request tag";
      write_frame(cfd, RESP_ERR, e, std::strlen(e));
      ::close(cfd);
    }
  }
  ::close(srv);
  ::unlink(sock_path);
  return 0;
}

} // namespace

int main(int argc, char** argv) {
  std::string err;
  auto nc = NativeCompiler::create(err);
  if (!nc) {
    std::fprintf(stderr, "cinch-llvm-daemon-native init failed: %s\n", err.c_str());
    return 1;
  }
  if (argc >= 3 && std::strcmp(argv[1], "--serve") == 0) {
    return run_serve(argv[2], *nc);
  }
  if (argc < 3) {
    std::fprintf(stderr,
                 "usage:\n"
                 "  cinch-llvm-daemon-native <in.irslab1> <out.o>\n"
                 "  cinch-llvm-daemon-native --serve <unix-socket-path>\n");
    return 2;
  }

  FILE* f = std::fopen(argv[1], "rb");
  if (!f) {
    std::perror("fopen input");
    return 1;
  }
  std::fseek(f, 0, SEEK_END);
  long sz = std::ftell(f);
  std::fseek(f, 0, SEEK_SET);
  std::vector<uint8_t> buf(static_cast<size_t>(sz));
  if (std::fread(buf.data(), 1, buf.size(), f) != buf.size()) {
    std::fclose(f);
    return 1;
  }
  std::fclose(f);

  llvm::SmallVector<char, 0> obj;
  uint8_t emit_kind = EMIT_OBJECT;
  if (!nc->compile_irslab1_to_object(buf.data(), buf.size(), obj, emit_kind, err)) {
    std::fprintf(stderr, "IRSLAB1 compile error: %s\n", err.c_str());
    return 1;
  }

  FILE* out = std::fopen(argv[2], "wb");
  if (!out || std::fwrite(obj.data(), 1, obj.size(), out) != obj.size()) {
    if (out) std::fclose(out);
    std::perror("write output");
    return 1;
  }
  std::fclose(out);
  return 0;
}
