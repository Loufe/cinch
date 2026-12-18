// Cost of probing a prebuilt answer domain with 128-bit projection keys.
// Only a filter. The caller must compare types and check evidence on hits.
// Both backends get the same flat table. Excluding flattening, hashing and
// pipeline compilation gives Metal a favorable estimate of the crossover.
#import <Foundation/Foundation.h>
#import <Metal/Metal.h>
#include <simd/simd.h>
#include <dispatch/dispatch.h>
#include <algorithm>
#include <chrono>
#include <cstdio>
#include <cstring>
#include <random>
#include <vector>

using Key = simd_uint4;
using Clock = std::chrono::steady_clock;

static const char *shader = R"metal(
#include <metal_stdlib>
using namespace metal;
kernel void probe(device const uint4 *table [[buffer(0)]],
                  device const uint4 *keys [[buffer(1)]],
                  device uchar *hits [[buffer(2)]],
                  constant uint &mask [[buffer(3)]],
                  uint i [[thread_position_in_grid]]) {
    const uint4 k = keys[i];
    uint j = k.x & mask;
    while (table[j].x && any(table[j] != k)) j = (j + 1) & mask;
    hits[i] = table[j].x != 0;
}
)metal";

static double median(std::vector<double> &times) {
    std::sort(times.begin(), times.end());
    return times[times.size() / 2];
}

static void probe(const Key *table, const Key *keys, uint8_t *hits,
                  uint32_t mask, uint32_t begin, uint32_t end) {
    for (uint32_t i = begin; i < end; ++i) {
        const Key k = keys[i];
        uint32_t j = k.x & mask;
        while (table[j].x && !simd_equal(table[j], k)) j = (j + 1) & mask;
        hits[i] = table[j].x != 0;
    }
}

int main() {
    @autoreleasepool {
        id<MTLDevice> dev = MTLCreateSystemDefaultDevice();
        if (!dev) { fprintf(stderr, "Metal device required\n"); return 1; }
        NSError *err = nil;
        auto lib = [dev newLibraryWithSource:[NSString stringWithUTF8String:shader] options:nil error:&err];
        if (!lib) { NSLog(@"%@", err); return 1; }
        auto fn = [lib newFunctionWithName:@"probe"];
        auto pipeline = [dev newComputePipelineStateWithFunction:fn error:&err];
        auto queue = [dev newCommandQueue];
        if (!pipeline || !queue) { NSLog(@"%@", err); return 1; }
        printf("%s, median microseconds (15 warm trials)\n", dev.name.UTF8String);
        printf("queries,CPU,Parallel,Metal\n");
        std::mt19937 rng(12345);
        auto key = [&]() -> Key {
            Key k = {uint32_t(rng()), uint32_t(rng()), uint32_t(rng()), uint32_t(rng())};
            if (!k.x) k.x = 1; // Reserve zero for vacant buckets in this benchmark.
            return k;
        };
        for (uint32_t n = 16; n <= 65536; n *= 2) {
            uint32_t mask = 2 * n - 1;
            std::vector<Key> table(2 * n), keys(n);
            std::vector<uint8_t> cpu(n), parallel(n), gpu(n);
            for (uint32_t i = 0; i < n; ++i) {
                Key k = key();
                uint32_t j = k.x & mask;
                while (table[j].x) j = (j + 1) & mask;
                table[j] = k;
                keys[i] = i % 2 ? k : key();
            }
            // Allocate once per size. Charge for copying the flat index
            // and queries into shared memory, dispatch and returning hits.
            auto buckets = [dev newBufferWithLength:table.size()*sizeof(Key) options:MTLResourceStorageModeShared];
            auto queries = [dev newBufferWithLength:n*sizeof(Key) options:MTLResourceStorageModeShared];
            auto hits = [dev newBufferWithLength:n options:MTLResourceStorageModeShared];
            if (!buckets || !queries || !hits) return 1;
            std::vector<double> host, multi, metal;
            const auto bucketsPtr = table.data(), keysPtr = keys.data();
            auto out = parallel.data();
            for (int rep = 0; rep < 17; ++rep) {
                auto start = Clock::now();
                probe(bucketsPtr, keysPtr, cpu.data(), mask, 0, n);
                auto serialEnd = Clock::now();
                constexpr uint32_t chunk = 1024;
                dispatch_apply((n + chunk - 1) / chunk, DISPATCH_APPLY_AUTO, ^(size_t block) {
                    const uint32_t begin = static_cast<uint32_t>(block) * chunk;
                    probe(bucketsPtr, keysPtr, out, mask, begin, std::min(n, begin + chunk));
                });
                auto middle = Clock::now();
                @autoreleasepool {
                    memcpy(buckets.contents, table.data(), table.size()*sizeof(Key));
                    memcpy(queries.contents, keys.data(), n*sizeof(Key));
                    auto cmd = [queue commandBuffer];
                    auto enc = [cmd computeCommandEncoder];
                    [enc setComputePipelineState:pipeline];
                    [enc setBuffer:buckets offset:0 atIndex:0];
                    [enc setBuffer:queries offset:0 atIndex:1];
                    [enc setBuffer:hits offset:0 atIndex:2];
                    [enc setBytes:&mask length:sizeof(mask) atIndex:3];
                    [enc dispatchThreads:MTLSizeMake(n,1,1) threadsPerThreadgroup:MTLSizeMake(128,1,1)];
                    [enc endEncoding];
                    [cmd commit];
                    [cmd waitUntilCompleted];
                    if (cmd.status != MTLCommandBufferStatusCompleted) { NSLog(@"%@", cmd.error); return 1; }
                    memcpy(gpu.data(), hits.contents, n);
                }
                auto end = Clock::now();
                if (cpu != gpu || cpu != parallel) { fprintf(stderr, "mismatch at %u\n", n); return 1; }
                if (rep >= 2) {
                    using Micros = std::chrono::duration<double, std::micro>;
                    host.push_back(Micros(serialEnd - start).count());
                    multi.push_back(Micros(middle - serialEnd).count());
                    metal.push_back(Micros(end - middle).count());
                }
            }
            printf("%u,%.3f,%.3f,%.3f\n", n, median(host), median(multi), median(metal));
        }
    }
}
