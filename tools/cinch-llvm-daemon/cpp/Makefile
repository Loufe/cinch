LLVM_CONFIG ?= llvm-config
CXX ?= clang++

cinch-llvm-daemon-native: llvm_daemon.cpp
	$(CXX) -std=c++17 -O2 llvm_daemon.cpp \
		$$($(LLVM_CONFIG) --cxxflags --ldflags --system-libs --libs core passes native target) \
		-o cinch-llvm-daemon-native

clean:
	rm -f cinch-llvm-daemon-native
