#include <atomic>
#include <cstdint>
#include <cstdlib>
#include <thread>
#include <vector>

int main(int argc, char **argv) {
    if (argc != 3) return 2;
    const auto count = std::atoll(argv[1]);
    const int workers = std::atoi(argv[2]);
    std::atomic<std::int64_t> cell{0};
    auto bump = [&] {
        for (long long i = 0; i < count; ++i)
            cell.fetch_add(1, std::memory_order_relaxed);
    };
    if (workers == 1) {
        bump();
    } else {
        std::vector<std::thread> threads;
        for (int i = 0; i < workers; ++i) threads.emplace_back(bump);
        for (auto &t : threads) t.join();
    }
    return cell.load(std::memory_order_relaxed) == count * workers ? 0 : 1;
}
