LLVM_CONFIG ?= llvm-config
CXX ?= clang++
LLVM_LIBS ?= $(shell $(LLVM_CONFIG) --link-shared --libs 2>/dev/null || $(LLVM_CONFIG) --libs core passes native target)

cinch-llvm-daemon-native: llvm_daemon.cpp
	$(CXX) -std=c++17 -O2 llvm_daemon.cpp \
		$$($(LLVM_CONFIG) --cxxflags --ldflags) \
		$(LLVM_LIBS) \
		$$($(LLVM_CONFIG) --system-libs) \
		-o cinch-llvm-daemon-native

clean:
	rm -f cinch-llvm-daemon-native
