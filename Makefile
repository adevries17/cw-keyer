# cw-keyer: native test build. `make test` compiles the pure-logic core with
# bare g++ (no Arduino / ESP-IDF) and runs the suite on the host.

CXX      ?= g++
CXXFLAGS ?= -std=c++17 -Wall -Wextra -Werror -O2

SRC  := src/keyer.cpp
TEST := test/test_keyer.cpp
BIN  := test_keyer

.PHONY: test clean

test: $(BIN)
	./$(BIN)

$(BIN): $(SRC) src/keyer.h $(TEST) test/timeline.h
	$(CXX) $(CXXFLAGS) $(SRC) $(TEST) -o $(BIN)

clean:
	rm -f $(BIN)
